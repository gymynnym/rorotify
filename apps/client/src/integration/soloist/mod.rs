use crate::config::AudioQuality;
use rust_i18n::t;
use std::{
    collections::VecDeque,
    fs,
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

pub mod install;
mod quality;
mod state;
mod track;
use super::playback::PlaybackCommand;
pub(super) use state::update_local_state;

pub struct Soloist {
    socket: WebSocket<TcpStream>,
    child: Option<ManagedChild>,
    log_path: Option<PathBuf>,
    deferred: VecDeque<Value>,
    single_track: bool,
    pub paired: bool,
    pub active: bool,
}

impl Soloist {
    pub fn start(key: &str, quality: AudioQuality, volume: u8) -> Result<Self> {
        Self::launch(key, None, quality, volume)
    }

    pub fn start_track(key: &str, uri: &str, quality: AudioQuality, volume: u8) -> Result<Self> {
        let mut local = Self::launch(key, Some(uri), quality, volume)?;
        local.wait_authenticated()?;
        Ok(local)
    }

    pub fn resume_track(
        key: &str,
        uri: &str,
        quality: AudioQuality,
        volume: u8,
        position_ms: u64,
    ) -> Result<Self> {
        if position_ms == 0 {
            return Self::start_track(key, uri, quality, volume);
        }
        let mut local = Self::start_track(key, uri, quality, 0)?;
        local.restore_position(position_ms, volume)?;
        Ok(local)
    }

    fn restore_position(&mut self, position_ms: u64, volume: u8) -> Result<()> {
        self.command(&PlaybackCommand::Refresh)?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if Instant::now() >= deadline {
                bail!("{}", t!("integration.soloist.ack_timeout"));
            }
            let Some(event) = self.read_socket()? else {
                continue;
            };
            match event["type"].as_str() {
                Some("error") => bail!("{}", t!("integration.soloist.rejected")),
                Some("playback_state" | "playback_changed") if event["status"] == "playing" => {
                    break;
                }
                _ => self.deferred.push_back(event),
            }
        }
        self.command(&PlaybackCommand::Seek(position_ms))?;
        self.deferred.retain(|event| {
            !matches!(
                event["type"].as_str(),
                Some(
                    "playback_state"
                        | "track_changed"
                        | "position_sync"
                        | "playback_changed"
                        | "volume_changed"
                )
            )
        });
        self.command(&PlaybackCommand::Volume(volume))?;
        self.command(&PlaybackCommand::Refresh)
    }

    pub fn playback_timed_out(&self) -> bool {
        self.log_path
            .as_ref()
            .and_then(|path| fs::read(path).ok())
            .is_some_and(|bytes| playback_timeout_reported(&String::from_utf8_lossy(&bytes)))
    }

    pub fn owned(&self) -> bool {
        self.child.is_some()
    }
    pub fn single_track(&self) -> bool {
        self.single_track
    }

    pub fn exit_status(&mut self) -> Result<Option<std::process::ExitStatus>> {
        self.child
            .as_mut()
            .map(|child| child.0.try_wait())
            .transpose()
            .map(Option::flatten)
            .map_err(Into::into)
    }

    pub fn wait_for_exit(&mut self) -> Result<Option<std::process::ExitStatus>> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let status = self.exit_status()?;
            if status.is_some() || Instant::now() >= deadline {
                return Ok(status);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn launch(key: &str, track: Option<&str>, quality: AudioQuality, volume: u8) -> Result<Self> {
        let root = install::install_directory()?;
        let cache = dirs::cache_dir()
            .with_context(|| t!("integration.soloist.cache_dir_missing"))?
            .join("rorotify")
            .join("soloist");
        Self::launch_in(key, track, quality, volume, &root, &cache)
    }

    pub(in crate::integration) fn launch_in(
        key: &str,
        track: Option<&str>,
        quality: AudioQuality,
        volume: u8,
        root: &Path,
        cache: &Path,
    ) -> Result<Self> {
        let state = root.join("state");
        fs::create_dir_all(&state)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&state, fs::Permissions::from_mode(0o700))?;
        }
        if let Ok(socket) = connect(&state) {
            if track.is_some() {
                bail!("{}", t!("integration.soloist.another_process"));
            }
            return Ok(Self {
                socket,
                child: None,
                log_path: None,
                deferred: VecDeque::new(),
                single_track: false,
                paired: false,
                active: false,
            });
        }
        let cache = quality::cache_directory(cache, quality);
        fs::create_dir_all(&cache)?;
        quality::apply(&state, quality)
            .with_context(|| t!("integration.soloist.audio_quality_failed"))?;
        let _ = fs::remove_file(state.join("ws.port"));
        let log_path = state.join("soloist.log");
        let (stdout, stderr, logging) = match open_log_file(&log_path) {
            Ok(file) => {
                let out = file
                    .try_clone()
                    .map(Stdio::from)
                    .unwrap_or_else(|_| Stdio::null());
                (out, Stdio::from(file), true)
            }
            Err(_) => (Stdio::null(), Stdio::null(), false),
        };
        let binary = resolve_binary(
            root,
            std::env::var_os("ROROTIFY_SOLOIST_BIN").map(PathBuf::from),
        );
        let mut command = launch_command(binary, key, &state, &cache, volume, track);
        command.stdin(Stdio::null()).stdout(stdout).stderr(stderr);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let child = command
            .spawn()
            .with_context(|| t!("integration.soloist.spawn_failed").into_owned())?;
        let mut child = ManagedChild(child);
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            if let Some(status) = child.0.try_wait()? {
                if status.code() == Some(10) {
                    bail!("{}", t!("integration.soloist.build_expired"));
                }
                let base = t!("integration.soloist.exited").into_owned();
                if let Some(detail) = exit_detail(&log_path, status, key) {
                    bail!("{base} ({detail})");
                }
                bail!("{base}");
            }
            if let Ok(socket) = connect(&state) {
                return Ok(Self {
                    socket,
                    child: Some(child),
                    log_path: logging.then_some(log_path),
                    deferred: VecDeque::new(),
                    single_track: track.is_some(),
                    paired: false,
                    active: false,
                });
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        bail!("{}", t!("integration.soloist.connect_failed"))
    }

    pub fn read(&mut self) -> Result<Option<Value>> {
        if let Some(value) = self.deferred.pop_front() {
            return Ok(Some(value));
        }
        self.read_socket()
    }

    fn read_socket(&mut self) -> Result<Option<Value>> {
        match self.socket.read() {
            Ok(Message::Text(text)) => Ok(Some(
                serde_json::from_str(text.as_ref())
                    .with_context(|| t!("integration.soloist.invalid_response"))?,
            )),
            Ok(Message::Close(_)) => bail!("{}", t!("integration.soloist.closed")),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(_) => bail!("{}", t!("integration.soloist.disconnected")),
        }
    }

    pub fn send(&mut self, name: &str, fields: Value) -> Result<()> {
        let mut message = fields;
        message["type"] = json!("command");
        message["command"] = json!(name);
        self.socket
            .send(Message::Text(message.to_string().into()))
            .with_context(|| t!("integration.soloist.send_failed"))
    }

    fn issue(&mut self, name: &str, fields: Value) -> Result<()> {
        self.wait_authenticated()?;
        self.send(name, fields)?;
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            if let Some(value) = self.read_socket()? {
                if value["type"] == "error" {
                    bail!("{}", t!("integration.soloist.rejected"));
                }
                if value["type"] == "command_result" && value["command"] == name {
                    return Ok(());
                }
                self.deferred.push_back(value);
            }
        }
        bail!("{}", t!("integration.soloist.ack_timeout"))
    }

    fn wait_authenticated(&mut self) -> Result<()> {
        if self.paired {
            return Ok(());
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Some(value) = self.read_socket()? {
                let paired = value["type"] == "auth_state" && value["logged_in"] == true;
                self.deferred.push_back(value);
                if paired {
                    self.paired = true;
                    return Ok(());
                }
            }
        }
        bail!("{}", t!("integration.soloist.session_restore_failed"))
    }

    pub fn command(&mut self, command: &PlaybackCommand) -> Result<()> {
        match command {
            PlaybackCommand::Play => self.issue("play", json!({})),
            PlaybackCommand::Pause => self.issue("pause", json!({})),
            PlaybackCommand::Volume(volume) => {
                self.issue("set_volume", json!({"volume":volume.min(&100)}))
            }
            PlaybackCommand::Seek(ms) => self.issue("seek", json!({"position_ms":ms})),
            PlaybackCommand::Transfer(id) if id == "@soloist" => self.issue("activate", json!({})),
            PlaybackCommand::Refresh => self.send("get_state", json!({})),
            _ => bail!("{}", t!("integration.soloist.local_queue_command")),
        }
    }
}

impl Drop for Soloist {
    fn drop(&mut self) {
        let _ = self.socket.close(None);
        self.child.take();
    }
}

fn connect(state: &std::path::Path) -> Result<WebSocket<TcpStream>> {
    let port: u16 = fs::read_to_string(state.join("ws.port"))?.trim().parse()?;
    let stream = TcpStream::connect_timeout(
        &format!("127.0.0.1:{port}").parse()?,
        Duration::from_millis(300),
    )?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let (socket, _) = tungstenite::client(format!("ws://127.0.0.1:{port}"), stream)
        .map_err(|_| anyhow::anyhow!("{}", t!("integration.soloist.handshake_failed")))?;
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(16)))?;
    Ok(socket)
}

struct ManagedChild(Child);

impl Drop for ManagedChild {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_some() {
            return;
        }
        #[cfg(unix)]
        {
            // The owned child has not been reaped, so its PID cannot be reused here.
            unsafe {
                libc::kill(self.0.id() as libc::pid_t, libc::SIGTERM);
            }
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                if self.0.try_wait().ok().flatten().is_some() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn open_log_file(path: &std::path::Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn exit_detail(
    log_path: &std::path::Path,
    status: std::process::ExitStatus,
    secret_key: &str,
) -> Option<String> {
    let message = fs::read(log_path).ok().and_then(|bytes| {
        let log = String::from_utf8_lossy(&bytes);
        failure_message(&log, secret_key)
    });
    match (status.code(), message) {
        (Some(code), Some(line)) => Some(format!("code {code}: {line}")),
        (Some(code), None) => Some(format!("code {code}")),
        (None, Some(line)) => Some(line),
        (None, None) => None,
    }
}

fn playback_timeout_reported(log: &str) -> bool {
    failure_message(log, "")
        .is_some_and(|message| message.starts_with("single-track: playback made no progress for "))
}

fn failure_message(log: &str, secret_key: &str) -> Option<String> {
    let message = log
        .lines()
        .rev()
        .map(str::trim)
        .map(|line| match line.split_once(": ") {
            Some((prefix, message))
                if chrono::NaiveDateTime::parse_from_str(prefix, "%Y-%m-%d %H:%M:%S%.f")
                    .is_ok() =>
            {
                message
            }
            _ => line,
        })
        .find(|line| {
            !matches!(
                *line,
                "" | "shutting down"
                    | "api: websocket server stopped"
                    | "running"
                    | "restoring session"
            ) && !line.starts_with("ready, device_name=")
                && !line.starts_with("logged in as ")
                && !line.starts_with("api: websocket server listening on ")
                && !line.starts_with("client expires in ")
                && !line.starts_with("soloist ")
        })?;
    if message.contains("--single-track requires stored credentials") {
        return Some(t!("playback.status.select_device_hint").into_owned());
    }
    Some(if secret_key.is_empty() {
        message.to_owned()
    } else {
        message.replace(secret_key, "***")
    })
}

fn launch_command(
    binary: PathBuf,
    key: &str,
    state: &Path,
    cache: &Path,
    volume: u8,
    track: Option<&str>,
) -> std::process::Command {
    let initial_volume = volume.min(100).to_string();
    let mut command = std::process::Command::new(binary);
    command
        .args(["--device-name", "Rorotify", "--api-key", key])
        .arg("--data-dir")
        .arg(state)
        .arg("--cache-dir")
        .arg(cache)
        .args([
            "--cache-size",
            "100",
            "--ws",
            "127.0.0.1:0",
            "--initial-volume",
            &initial_volume,
        ]);
    if let Some(uri) = track {
        command.args(["--single-track", uri]);
    }
    command
}

fn binary_filename() -> String {
    format!("soloist{}", std::env::consts::EXE_SUFFIX)
}

fn resolve_binary(root: &std::path::Path, override_path: Option<PathBuf>) -> PathBuf {
    if let Some(path) = override_path.filter(|path| !path.as_os_str().is_empty()) {
        return path;
    }
    let name = binary_filename();
    let bundled = root.join(&name);
    if bundled.is_file() {
        return bundled;
    }
    if let Ok(current_exe) = std::env::current_exe()
        && let Some(exe_dir) = current_exe.parent()
    {
        let sibling = exe_dir.join(&name);
        if sibling.is_file() {
            return sibling;
        }
    }
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_final_diagnostic_identifies_a_playback_timeout() {
        let timeout = "single-track: playback made no progress for 60 seconds";
        let log = format!("{timeout}\nshutting down\napi: websocket server stopped\n");
        assert!(playback_timeout_reported(&log));
        assert!(!playback_timeout_reported(&format!(
            "{log}device disconnected"
        )));
        assert!(!playback_timeout_reported("shutting down"));
    }

    #[test]
    fn resume_seeks_after_playback_starts_before_restoring_volume() {
        use std::net::TcpListener;
        use tungstenite::protocol::Role;

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        for socket in [&client, &server] {
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
        }
        let peer = std::thread::spawn(move || {
            let mut socket = WebSocket::from_raw_socket(server, Role::Server, None);
            let receive = |socket: &mut WebSocket<TcpStream>| -> Value {
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap()
            };
            let send = |socket: &mut WebSocket<TcpStream>, value: Value| {
                socket
                    .send(Message::Text(value.to_string().into()))
                    .unwrap();
            };
            assert_eq!(receive(&mut socket)["command"], "get_state");
            send(
                &mut socket,
                json!({"type":"playback_state","status":"buffering"}),
            );
            send(
                &mut socket,
                json!({"type":"playback_changed","status":"playing"}),
            );
            let seek = receive(&mut socket);
            assert_eq!(seek["command"], "seek");
            assert_eq!(seek["position_ms"], 12_345);
            send(
                &mut socket,
                json!({"type":"position_sync","position":{"position_ms":0}}),
            );
            send(
                &mut socket,
                json!({"type":"command_result","command":"seek"}),
            );
            let volume = receive(&mut socket);
            assert_eq!(volume["command"], "set_volume");
            assert_eq!(volume["volume"], 65);
            send(
                &mut socket,
                json!({"type":"command_result","command":"set_volume"}),
            );
            assert_eq!(receive(&mut socket)["command"], "get_state");
        });
        let mut local = Soloist {
            socket: WebSocket::from_raw_socket(client, Role::Client, None),
            child: None,
            log_path: None,
            deferred: VecDeque::from([json!({"type":"auth_state","logged_in":true})]),
            single_track: true,
            paired: true,
            active: false,
        };
        local.restore_position(12_345, 65).unwrap();
        peer.join().unwrap();
        assert_eq!(local.deferred.len(), 1);
        assert_eq!(local.deferred[0]["type"], "auth_state");
    }

    #[test]
    fn missing_single_track_credentials_explain_how_to_pair() {
        let log = "--single-track requires stored credentials — run with --pair first\r\nshutting down\r\napi: websocket server stopped\r\n";
        assert_eq!(
            failure_message(log, "test-key").unwrap(),
            t!("playback.status.select_device_hint")
        );
    }

    #[test]
    fn shutdown_messages_do_not_mask_the_error_or_leak_the_api_key() {
        let timestamp = chrono::Local::now()
            .format("%Y-%m-%d %H:%M:%S%.3f")
            .to_string();
        let log = format!(
            "{timestamp}: login failed for test-key\r\n{timestamp}: shutting down\r\n{timestamp}: api: websocket server stopped\r\n"
        );
        assert_eq!(
            failure_message(&log, "test-key").as_deref(),
            Some("login failed for ***")
        );
        assert!(failure_message("shutting down\napi: websocket server stopped", "").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn dropping_a_managed_process_terminates_and_reaps_the_child() {
        let child = ManagedChild(
            std::process::Command::new("sleep")
                .arg("30")
                .spawn()
                .unwrap(),
        );
        let pid = child.0.id() as libc::pid_t;
        drop(child);
        let result = unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
        assert_eq!(result, -1);
        assert_eq!(
            std::io::Error::last_os_error().raw_os_error(),
            Some(libc::ECHILD)
        );
    }

    #[test]
    fn resolve_binary_prefers_override_then_app_data_with_platform_suffix() {
        let dir = tempfile::tempdir().unwrap();
        let override_bin = dir.path().join("custom-soloist");
        assert_eq!(
            resolve_binary(dir.path(), Some(override_bin.clone())),
            override_bin
        );

        let expected_name = binary_filename();
        assert_eq!(
            resolve_binary(dir.path(), None),
            PathBuf::from(&expected_name)
        );

        let local_bin = dir.path().join(&expected_name);
        fs::write(&local_bin, b"").unwrap();
        assert_eq!(resolve_binary(dir.path(), None), local_bin);
    }

    #[test]
    fn launch_command_passes_clamped_initial_volume_and_optional_single_track() {
        let state = Path::new("/tmp/state");
        let cache = Path::new("/tmp/cache");
        let args = |volume, track| {
            launch_command(PathBuf::from("soloist"), "key", state, cache, volume, track)
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };

        let single = args(75, Some("spotify:track:abc"));
        assert!(
            single
                .windows(2)
                .any(|pair| pair == ["--initial-volume", "75"])
        );
        assert!(
            single
                .windows(2)
                .any(|pair| pair == ["--single-track", "spotify:track:abc"])
        );

        let clamped = args(150, None);
        assert!(
            clamped
                .windows(2)
                .any(|pair| pair == ["--initial-volume", "100"])
        );
        assert!(!clamped.iter().any(|arg| arg == "--single-track"));

        let muted = args(0, Some("spotify:track:abc"));
        assert!(
            muted
                .windows(2)
                .any(|pair| pair == ["--initial-volume", "0"])
        );
    }
}
