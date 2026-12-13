use super::{MAX_BYTES, Picture, now};
use anyhow::{Result, ensure};
use reqwest::{StatusCode, Url, blocking::Client, header::*};
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::{io::Read, time::Duration};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(super) struct Policy {
    pub expires: u64,
    pub validate: bool,
    pub no_store: bool,
    max_age: u64,
    etag: Option<String>,
    modified: Option<String>,
}

fn date(value: &str) -> Option<u64> {
    chrono::DateTime::parse_from_rfc2822(value)
        .ok()?
        .timestamp()
        .try_into()
        .ok()
}

impl Policy {
    fn update(mut self, headers: &HeaderMap, now: u64) -> Self {
        let header = |name| headers.get(name).and_then(|v| v.to_str().ok());
        let sent = header(DATE).and_then(date).unwrap_or(now);
        let age = header(AGE)
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or_default()
            .max(now.saturating_sub(sent));
        if headers.contains_key(CACHE_CONTROL) || headers.contains_key(EXPIRES) {
            self.max_age = header(EXPIRES)
                .and_then(date)
                .unwrap_or_default()
                .saturating_sub(sent);
            self.validate = false;
            let mut no_cache = false;
            for value in headers.get_all(CACHE_CONTROL) {
                for field in value.to_str().unwrap_or_default().split(',') {
                    let (key, value) = field.trim().split_once('=').unwrap_or((field.trim(), ""));
                    match key.trim().to_ascii_lowercase().as_str() {
                        "no-cache" => {
                            self.validate = true;
                            no_cache = true;
                        }
                        "must-revalidate" => self.validate = true,
                        "no-store" => self.no_store = true,
                        "max-age" => {
                            self.max_age =
                                value.trim().trim_matches('"').parse().unwrap_or_default()
                        }
                        _ => {}
                    }
                }
            }
            if no_cache {
                self.max_age = 0;
            }
        }
        self.expires = now.saturating_add(self.max_age.saturating_sub(age));
        if let Some(etag) = header(ETAG) {
            self.etag = Some(etag.into());
        }
        if let Some(modified) = header(LAST_MODIFIED) {
            self.modified = Some(modified.into());
        }
        self
    }
}

pub(super) fn client() -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .user_agent("rorotify")
        .build()?)
}

fn validate_url(url: &str) -> Result<Url> {
    let parsed = Url::parse(url)?;
    ensure!(
        parsed.scheme() == "https"
            && matches!(
                parsed.host_str(),
                Some(
                    "i.scdn.co"
                        | "mosaic.scdn.co"
                        | "image-cdn-ak.spotifycdn.com"
                        | "image-cdn-fa.spotifycdn.com"
                )
            )
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.port().is_none(),
        "{}",
        t!("integration.artwork.unsupported_url")
    );
    Ok(parsed)
}

pub(super) fn fetch(client: &Client, url: &str, previous: Option<Picture>) -> Result<Picture> {
    let mut request = client.get(validate_url(url)?);
    if let Some(old) = &previous {
        if let Some(etag) = &old.policy.etag {
            request = request.header(IF_NONE_MATCH, etag);
        }
        if let Some(modified) = &old.policy.modified {
            request = request.header(IF_MODIFIED_SINCE, modified);
        }
    }
    let response = request.send()?.error_for_status()?;
    if response.status() == StatusCode::NOT_MODIFIED
        && let Some(mut old) = previous
    {
        old.policy = old.policy.update(response.headers(), now());
        return Ok(old);
    }
    ensure!(
        response.status() == StatusCode::OK,
        "{}",
        t!("integration.artwork.download_failed")
    );
    let policy = Policy::default().update(response.headers(), now());
    let mut bytes = Vec::new();
    response.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    Picture::decode(bytes, policy)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_image_sources() {
        assert!(validate_url("https://i.scdn.co/image/example").is_ok());
        for url in [
            "http://i.scdn.co/a",
            "https://other.invalid/a",
            "https://foo@i.scdn.co/a",
            "https://i.scdn.co:8888/a",
        ] {
            assert!(validate_url(url).is_err());
        }
    }

    #[test]
    fn policy_uses_age_and_preserves_validators_on_revalidation() {
        let mut headers = HeaderMap::new();
        headers.insert(
            CACHE_CONTROL,
            HeaderValue::from_static("max-age=120, must-revalidate"),
        );
        headers.insert(AGE, HeaderValue::from_static("20"));
        headers.insert(ETAG, HeaderValue::from_static("tag"));
        let policy = Policy::default().update(&headers, 50);
        assert_eq!(policy.expires, 150);
        assert!(policy.validate);
        let refreshed = policy.update(&HeaderMap::new(), 180);
        assert_eq!(refreshed.expires, 300);
        assert_eq!(refreshed.etag.as_deref(), Some("tag"));
        headers.insert(
            CACHE_CONTROL,
            HeaderValue::from_static("no-cache, max-age=60, no-store"),
        );
        let restricted = refreshed.update(&headers, 200);
        assert!(restricted.validate && restricted.no_store && restricted.expires <= 200);
    }
}
