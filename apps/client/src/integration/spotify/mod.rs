use rust_i18n::t;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use chrono::Utc;
use reqwest::{
    Method, StatusCode,
    blocking::{Client, RequestBuilder, Response},
    header::CONTENT_LENGTH,
};
use serde_json::{Value, json};

pub(crate) mod auth;
mod backoff;
mod catalog;
mod library;
mod playlist;
mod track;
pub(crate) use library::is_valid_library_uri;
pub(crate) use playlist::validate_playlist_details;
use rorotify_core::{Device, PlaybackState};

static TOKEN_REFRESH: std::sync::Mutex<()> = std::sync::Mutex::new(());

use super::{
    credentials::Credentials,
    playback::{PlaybackCommand, parse_repeat_mode},
};

pub struct Spotify {
    pub credentials: Credentials,
    http: Client,
}

impl Spotify {
    pub fn new(credentials: Credentials) -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(4))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("rorotify")
            .build()?;
        Ok(Self { credentials, http })
    }

    fn refresh(&mut self) -> Result<()> {
        let _guard = TOKEN_REFRESH
            .lock()
            .map_err(|_| anyhow::anyhow!("{}", t!("integration.spotify.refresh_build_failed")))?;
        let latest = Credentials::from_paths(
            self.credentials.config_path.clone(),
            self.credentials.state_path.clone(),
        )?;
        if latest.access_token != self.credentials.access_token
            && latest
                .expiry
                .is_some_and(|expiry| expiry > Utc::now() + chrono::Duration::seconds(30))
        {
            self.credentials = latest;
            return Ok(());
        }
        self.credentials = latest;
        let response = self
            .http
            .post("https://accounts.spotify.com/api/token")
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", self.credentials.refresh_token.as_str()),
                ("client_id", self.credentials.client_id.as_str()),
            ])
            .send()
            .with_context(|| t!("integration.spotify.auth_connect_failed"))?;
        if !response.status().is_success() {
            bail!("{}", t!("integration.spotify.session_refresh_failed"));
        }
        let token: Value = response
            .json()
            .with_context(|| t!("integration.spotify.auth_parse_failed"))?;
        self.credentials.save_refresh(&token)
    }

    fn request(&mut self, method: Method, path: &str, body: Option<Value>) -> Result<Response> {
        if let Some(limit) = backoff::get(&self.credentials.state_path, path) {
            bail!(backoff::message(
                path,
                limit
                    .until
                    .saturating_duration_since(Instant::now())
                    .as_secs()
                    + 1,
                limit.quota
            ));
        }
        if self
            .credentials
            .expiry
            .is_some_and(|e| e <= Utc::now() + chrono::Duration::seconds(30))
        {
            self.refresh()?;
        }
        for attempt in 0..2 {
            let response = self
                .api_request(method.clone(), path, body.as_ref())
                .send()
                .with_context(|| t!("integration.spotify.connect_failed"))?;
            match response.status() {
                StatusCode::UNAUTHORIZED if attempt == 0 => {
                    self.refresh()?;
                    continue;
                }
                StatusCode::UNAUTHORIZED => {
                    bail!("{}", t!("integration.spotify.auth_required"))
                }
                StatusCode::FORBIDDEN => {
                    if path.starts_with("me/player") {
                        bail!("{}", t!("integration.spotify.playback_forbidden"))
                    }
                    if method != Method::GET && path.starts_with("me/library") {
                        bail!("{}", t!("integration.spotify.library_modify_forbidden"))
                    }
                    if method != Method::GET
                        && (path.starts_with("playlists/") || path.starts_with("me/playlists"))
                    {
                        bail!("{}", t!("integration.spotify.playlist_modify_forbidden"))
                    }
                    bail!("{}", t!("integration.spotify.read_forbidden"))
                }
                StatusCode::NOT_FOUND => {
                    if path.starts_with("me/player") {
                        bail!("{}", t!("integration.spotify.no_active_device"))
                    }
                    bail!("{}", t!("integration.spotify.not_found"))
                }
                StatusCode::TOO_MANY_REQUESTS => {
                    let delay = response
                        .headers()
                        .get("Retry-After")
                        .and_then(|h| h.to_str().ok())
                        .and_then(|h| h.parse::<u64>().ok())
                        .unwrap_or(30)
                        .max(1);
                    let body: Value = response.json().unwrap_or(Value::Null);
                    let quota = body["error"]["reason"]
                        .as_str()
                        .or_else(|| body["reason"].as_str())
                        == Some("QUOTA_EXCEEDED");
                    backoff::register(&self.credentials.state_path, path, delay, quota);
                    bail!(backoff::message(path, delay, quota));
                }
                status if !status.is_success() => {
                    bail!(
                        "{}",
                        t!("integration.spotify.http_error", status = status.as_u16())
                    )
                }
                _ => return Ok(response),
            }
        }
        unreachable!()
    }

    fn api_request(&self, method: Method, path: &str, body: Option<&Value>) -> RequestBuilder {
        let requires_length = matches!(method, Method::PUT | Method::POST | Method::DELETE);
        let request = self
            .http
            .request(method, format!("https://api.spotify.com/v1/{path}"))
            .bearer_auth(&self.credentials.access_token);
        match body {
            Some(body) => request.json(body),
            None if requires_length => request.header(CONTENT_LENGTH, 0),
            None => request,
        }
    }

    pub fn state(&mut self) -> Result<PlaybackState> {
        let response = self.request(Method::GET, "me/player", None)?;
        if response.status() == StatusCode::NO_CONTENT {
            return Ok(PlaybackState::default());
        }
        let value: Value = response
            .json()
            .with_context(|| t!("integration.spotify.playback_parse_failed"))?;
        Ok(PlaybackState {
            track: track::parse_track(&value["item"]),
            playing: value["is_playing"].as_bool().unwrap_or(false),
            position_ms: value["progress_ms"].as_u64().unwrap_or(0),
            observed_at: Instant::now(),
            shuffle: value["shuffle_state"].as_bool().unwrap_or(false),
            repeat: parse_repeat_mode(value["repeat_state"].as_str().unwrap_or("off")),
            device: parse_device(&value["device"]),
            volume: parse_volume(&value["device"]),
        })
    }
    pub(super) fn retry_deadline(&self, path: &str) -> Option<Instant> {
        backoff::get(&self.credentials.state_path, path).map(|limit| limit.until)
    }

    pub fn user_profile(&mut self) -> Result<(String, String, Option<String>)> {
        let value: Value = self.request(Method::GET, "me", None)?.json()?;
        let id = value["id"].as_str().unwrap_or_default().to_owned();
        let name = value["display_name"]
            .as_str()
            .filter(|name| !name.is_empty())
            .or_else(|| value["id"].as_str())
            .with_context(|| t!("integration.spotify.profile_failed"))?
            .to_owned();
        let avatar = value["images"]
            .as_array()
            .and_then(|images| track::album_artwork_url(images));
        Ok((id, name, avatar))
    }

    pub fn devices(&mut self) -> Result<Vec<Device>> {
        let value: Value = self
            .request(Method::GET, "me/player/devices", None)?
            .json()?;
        Ok(value["devices"]
            .as_array()
            .map(|a| a.iter().filter_map(parse_device).collect())
            .unwrap_or_default())
    }

    pub fn command(&mut self, command: &PlaybackCommand) -> Result<()> {
        let (method, path, body) = match command {
            PlaybackCommand::Play => (Method::PUT, "me/player/play".to_owned(), None),
            PlaybackCommand::Pause => (Method::PUT, "me/player/pause".to_owned(), None),
            PlaybackCommand::Seek(ms) => (
                Method::PUT,
                format!("me/player/seek?position_ms={ms}"),
                None,
            ),
            PlaybackCommand::Volume(volume) => (
                Method::PUT,
                format!("me/player/volume?volume_percent={}", volume.min(&100)),
                None,
            ),
            PlaybackCommand::Transfer(id) => (
                Method::PUT,
                "me/player".to_owned(),
                Some(json!({"device_ids":[id], "play":false})),
            ),
            PlaybackCommand::PlayExternal {
                device_id,
                uris,
                position_ms,
            } => {
                let query = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("device_id", device_id)
                    .finish();
                (
                    Method::PUT,
                    format!("me/player/play?{query}"),
                    Some(json!({"uris": uris, "position_ms": position_ms})),
                )
            }
            PlaybackCommand::Refresh => return Ok(()),
            _ => bail!("{}", t!("integration.spotify.queue_not_forwarded")),
        };
        self.request(method, &path, body)?;
        Ok(())
    }
}

fn parse_device(value: &Value) -> Option<Device> {
    Some(Device {
        id: value["id"].as_str()?.to_owned(),
        name: value["name"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| t!("integration.spotify_device_default").into_owned()),
        active: value["is_active"].as_bool().unwrap_or(false),
        restricted: value["is_restricted"].as_bool().unwrap_or(false),
    })
}

fn parse_volume(device: &Value) -> Option<u8> {
    if device["supports_volume"] == false {
        return None;
    }
    device["volume_percent"]
        .as_u64()
        .map(|volume| volume.min(100) as u8)
}

#[cfg(test)]
mod volume_tests {
    use super::*;
    #[test]
    fn respects_device_volume_support_and_unknown_values() {
        assert_eq!(
            parse_volume(&json!({"supports_volume":false,"volume_percent":50})),
            None
        );
        assert_eq!(
            parse_volume(&json!({"supports_volume":true,"volume_percent":null})),
            None
        );
        assert_eq!(parse_volume(&json!({"volume_percent":0})), Some(0));
        assert_eq!(parse_volume(&json!({"volume_percent":200})), Some(100));
    }
}

#[cfg(test)]
mod request_tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    fn spotify() -> Spotify {
        Spotify::new(Credentials {
            config_path: Default::default(),
            state_path: Default::default(),
            client_id: String::new(),
            access_token: "test-token".into(),
            refresh_token: String::new(),
            expiry: None,
            soloist_key: None,
        })
        .unwrap()
    }

    #[test]
    fn empty_mutations_send_explicit_zero_content_length() {
        let spotify = spotify();
        for (method, path) in [
            (
                Method::PUT,
                "me/library?uris=spotify%3Aalbum%3A4aawyAB9vmqN3uQ7FjRGTy",
            ),
            (
                Method::DELETE,
                "me/library?uris=spotify%3Atrack%3A7a3LWj5xSFhFRYmztS8wgK",
            ),
            (
                Method::PUT,
                "me/library?uris=spotify%3Aplaylist%3A37i9dQZF1DXcBWIGoYBM5M",
            ),
            (
                Method::DELETE,
                "me/library?uris=spotify%3Aplaylist%3A37i9dQZF1DXcBWIGoYBM5M",
            ),
            (Method::PUT, "me/player/pause"),
            (Method::POST, "me/player/next"),
        ] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = Vec::new();
                while !bytes.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    stream.read_exact(&mut byte).unwrap();
                    bytes.push(byte[0]);
                }
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .unwrap();
                String::from_utf8(bytes).unwrap()
            });
            let mut request = spotify
                .api_request(method.clone(), path, None)
                .build()
                .unwrap();
            *request.url_mut() = format!("http://{address}/{path}").parse().unwrap();
            spotify.http.execute(request).unwrap();
            let received = server.join().unwrap();
            assert!(received.starts_with(&format!("{method} /{path} HTTP/1.1\r\n")));
            assert!(
                received
                    .to_ascii_lowercase()
                    .contains("\r\ncontent-length: 0\r\n")
            );
            assert!(!received.to_ascii_lowercase().contains("transfer-encoding:"));
        }
    }

    #[test]
    fn reads_and_json_mutations_preserve_their_body_contracts() {
        let spotify = spotify();
        let read = spotify
            .api_request(Method::GET, "me/library/contains?uris=test", None)
            .build()
            .unwrap();
        assert!(!read.headers().contains_key(CONTENT_LENGTH));
        assert!(read.body().is_none());

        for method in [Method::PUT, Method::POST, Method::DELETE] {
            let body = json!({"uris": ["spotify:track:7a3LWj5xSFhFRYmztS8wgK"]});
            let request = spotify
                .api_request(method, "playlists/test/items", Some(&body))
                .build()
                .unwrap();
            assert_ne!(
                request
                    .headers()
                    .get(CONTENT_LENGTH)
                    .map(|value| value.as_bytes()),
                Some(b"0".as_slice())
            );
            assert_eq!(
                request.headers()[reqwest::header::CONTENT_TYPE],
                "application/json"
            );
            assert_eq!(
                serde_json::from_slice::<Value>(request.body().unwrap().as_bytes().unwrap())
                    .unwrap(),
                body
            );
        }
    }
}
