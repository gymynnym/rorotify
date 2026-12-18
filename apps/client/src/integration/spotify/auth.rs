use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::RngCore;
use reqwest::blocking::Client;
use rust_i18n::t;
use serde_json::Value;
use sha2::{Digest, Sha256};
use url::Url;

use crate::integration::credentials::Credentials;

const DEFAULT_CALLBACK_PORT: u16 = 43821;
const CALLBACK_PORT_ATTEMPTS: u16 = 10;
const CALLBACK_PATH: &str = "/callback";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
pub const SCOPES: &str = "user-read-playback-state user-modify-playback-state user-library-read user-library-modify playlist-read-private playlist-read-collaborative playlist-modify-public playlist-modify-private";

pub struct PkceLogin {
    pub auth_url: String,
    client_id: String,
    redirect_uri: String,
    verifier: String,
    state: String,
    listener: TcpListener,
}

impl PkceLogin {
    pub fn start() -> Result<Self> {
        let client_id = Credentials::load_client_id()?;
        let listener = bind_callback_listener(DEFAULT_CALLBACK_PORT, CALLBACK_PORT_ATTEMPTS)
            .with_context(|| t!("auth.error.callback_bind_failed"))?;
        listener
            .set_nonblocking(true)
            .with_context(|| t!("auth.error.callback_bind_failed"))?;
        let port = listener
            .local_addr()
            .with_context(|| t!("auth.error.callback_bind_failed"))?
            .port();
        let redirect_uri = format!("http://127.0.0.1:{port}{CALLBACK_PATH}");
        let verifier = random_token(64);
        let state = random_token(32);
        let auth_url = authorize_url(&client_id, &redirect_uri, &verifier, &state)?;
        Ok(Self {
            auth_url,
            client_id,
            redirect_uri,
            verifier,
            state,
            listener,
        })
    }

    pub fn complete(self, cancel: Arc<AtomicBool>) -> Result<()> {
        let deadline = Instant::now() + LOGIN_TIMEOUT;
        let (mut stream, code) = loop {
            if cancel.load(Ordering::Relaxed) {
                bail!("{}", t!("auth.error.cancelled"));
            }
            if Instant::now() >= deadline {
                bail!("{}", t!("auth.error.timed_out"));
            }
            match self.listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
                    let request = read_request_line(&mut stream)?;
                    match parse_callback(&request, &self.state) {
                        CallbackOutcome::Ignore => {
                            write_html_response(&mut stream, "404 Not Found", "Not Found");
                        }
                        CallbackOutcome::Code(code) => break (stream, code),
                        CallbackOutcome::Denied(reason) => {
                            let message = t!("auth.error.denied", reason = reason).into_owned();
                            write_html_response(&mut stream, "400 Bad Request", &message);
                            bail!("{message}");
                        }
                        CallbackOutcome::Invalid => {
                            let message = t!("auth.error.invalid_callback").into_owned();
                            write_html_response(&mut stream, "400 Bad Request", &message);
                            bail!("{message}");
                        }
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100));
                }
                Err(error) => {
                    return Err(error).with_context(|| t!("auth.error.callback_read_failed"));
                }
            }
        };

        let exchange = exchange_code(&self.client_id, &code, &self.redirect_uri, &self.verifier);
        match exchange {
            Ok(token) => {
                Credentials::save_session(&self.client_id, &token)?;
                let message = t!("auth.browser_success").into_owned();
                write_html_response(&mut stream, "200 OK", &message);
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                write_html_response(&mut stream, "500 Internal Server Error", &message);
                Err(error)
            }
        }
    }
}

enum CallbackOutcome {
    Ignore,
    Code(String),
    Denied(String),
    Invalid,
}

fn bind_callback_listener(start_port: u16, attempts: u16) -> io::Result<TcpListener> {
    let mut port = start_port;
    for _ in 0..attempts {
        if port == 0 {
            break;
        }
        match TcpListener::bind(("127.0.0.1", port)) {
            Ok(listener) => return Ok(listener),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied
                ) =>
            {
                let Some(next) = port.checked_add(1) else {
                    break;
                };
                port = next;
            }
            Err(error) => return Err(error),
        }
    }
    TcpListener::bind(("127.0.0.1", 0))
}

fn random_token(byte_len: usize) -> String {
    let mut bytes = vec![0u8; byte_len];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn code_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn authorize_url(
    client_id: &str,
    redirect_uri: &str,
    verifier: &str,
    state: &str,
) -> Result<String> {
    let challenge = code_challenge(verifier);
    let url = Url::parse_with_params(
        "https://accounts.spotify.com/authorize",
        &[
            ("client_id", client_id),
            ("response_type", "code"),
            ("redirect_uri", redirect_uri),
            ("code_challenge_method", "S256"),
            ("code_challenge", challenge.as_str()),
            ("state", state),
            ("scope", SCOPES),
        ],
    )?;
    Ok(url.into())
}

fn read_request_line(stream: &mut TcpStream) -> Result<String> {
    let mut buffer = [0u8; 4096];
    let read = stream
        .read(&mut buffer)
        .with_context(|| t!("auth.error.callback_read_failed"))?;
    let raw = String::from_utf8_lossy(&buffer[..read]);
    Ok(raw.lines().next().unwrap_or_default().to_owned())
}

fn parse_callback(request_line: &str, expected_state: &str) -> CallbackOutcome {
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else {
        return CallbackOutcome::Invalid;
    };
    let Some(target) = parts.next() else {
        return CallbackOutcome::Invalid;
    };
    if method != "GET" {
        return CallbackOutcome::Ignore;
    }
    let Ok(url) = Url::parse(&format!("http://127.0.0.1{target}")) else {
        return CallbackOutcome::Invalid;
    };
    if url.path() != CALLBACK_PATH {
        return CallbackOutcome::Ignore;
    }
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" if !value.is_empty() => code = Some(value.into_owned()),
            "state" => state = Some(value.into_owned()),
            "error" if !value.is_empty() => error = Some(value.into_owned()),
            _ => {}
        }
    }
    if state.as_deref() != Some(expected_state) {
        return CallbackOutcome::Invalid;
    }
    if let Some(error) = error {
        return CallbackOutcome::Denied(error);
    }
    match code {
        Some(code) => CallbackOutcome::Code(code),
        None => CallbackOutcome::Invalid,
    }
}

fn exchange_code(client_id: &str, code: &str, redirect_uri: &str, verifier: &str) -> Result<Value> {
    let http = Client::builder()
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("rorotify")
        .build()?;
    let response = http
        .post("https://accounts.spotify.com/api/token")
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", client_id),
            ("code_verifier", verifier),
        ])
        .send()
        .with_context(|| t!("integration.spotify.auth_connect_failed"))?;
    if !response.status().is_success() {
        bail!("{}", t!("auth.error.token_exchange_failed"));
    }
    response
        .json()
        .with_context(|| t!("integration.spotify.auth_parse_failed"))
}

fn write_html_response(stream: &mut TcpStream, status: &str, message: &str) {
    let escaped = escape_html(message);
    let body = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Rorotify</title></head>\
         <body style=\"font-family:system-ui,sans-serif;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;\">\
         <p>{escaped}</p></body></html>"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc7636_sha256_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            code_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn authorize_url_includes_required_pkce_parameters() {
        let raw = authorize_url(
            "demo-client",
            "http://127.0.0.1:43821/callback",
            "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
            "csrf-state",
        )
        .unwrap();
        let parsed = Url::parse(&raw).unwrap();
        assert_eq!(parsed.scheme(), "https");
        assert_eq!(parsed.host_str(), Some("accounts.spotify.com"));
        assert_eq!(parsed.path(), "/authorize");
        let params: std::collections::BTreeMap<_, _> = parsed.query_pairs().into_owned().collect();
        assert_eq!(
            params.get("client_id").map(String::as_str),
            Some("demo-client")
        );
        assert_eq!(
            params.get("response_type").map(String::as_str),
            Some("code")
        );
        assert_eq!(
            params.get("redirect_uri").map(String::as_str),
            Some("http://127.0.0.1:43821/callback")
        );
        assert_eq!(
            params.get("code_challenge_method").map(String::as_str),
            Some("S256")
        );
        assert_eq!(
            params.get("code_challenge").map(String::as_str),
            Some("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM")
        );
        assert_eq!(params.get("state").map(String::as_str), Some("csrf-state"));
        assert_eq!(params.get("scope").map(String::as_str), Some(SCOPES));
    }

    #[test]
    fn callback_parser_handles_code_errors_state_and_other_paths() {
        assert!(matches!(
            parse_callback("GET /favicon.ico HTTP/1.1", "expected"),
            CallbackOutcome::Ignore
        ));
        assert!(matches!(
            parse_callback("GET /callback?code=abc&state=wrong HTTP/1.1", "expected"),
            CallbackOutcome::Invalid
        ));
        assert!(matches!(
            parse_callback(
                "GET /callback?error=access_denied&state=expected HTTP/1.1",
                "expected"
            ),
            CallbackOutcome::Denied(reason) if reason == "access_denied"
        ));
        assert!(matches!(
            parse_callback("GET /callback?code=auth-code&state=expected HTTP/1.1", "expected"),
            CallbackOutcome::Code(code) if code == "auth-code"
        ));
    }

    #[test]
    fn default_redirect_uri_matches_credentials_hint() {
        assert_eq!(
            crate::integration::credentials::SPOTIFY_REDIRECT_URI,
            format!("http://127.0.0.1:{DEFAULT_CALLBACK_PORT}{CALLBACK_PATH}")
        );
    }

    #[test]
    fn bind_callback_listener_advances_to_next_port_and_falls_back_to_ephemeral() {
        let (occupied_first, start_port) = loop {
            let first = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = first.local_addr().unwrap().port();
            let Some(next) = port.checked_add(1) else {
                continue;
            };
            if let Ok(second) = TcpListener::bind(("127.0.0.1", next)) {
                drop(second);
                break (first, port);
            }
        };

        let next_listener = bind_callback_listener(start_port, 3).unwrap();
        assert_eq!(next_listener.local_addr().unwrap().port(), start_port + 1);

        let fallback = bind_callback_listener(start_port, 2).unwrap();
        let fallback_port = fallback.local_addr().unwrap().port();
        assert_ne!(fallback_port, start_port);
        assert_ne!(fallback_port, start_port + 1);

        drop(next_listener);
        drop(occupied_first);
    }
}
