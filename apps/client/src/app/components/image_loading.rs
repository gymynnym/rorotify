use base64::Engine;
use std::{io::Read, time::Duration};

pub(in crate::app) fn image_bytes(url: &str, limit: usize) -> Option<Vec<u8>> {
    let bytes = if let Some((_, encoded)) = url
        .strip_prefix("data:image/")
        .and_then(|value| value.split_once(";base64,"))
    {
        if encoded.len() > limit.saturating_mul(4) / 3 + 4 {
            return None;
        }
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .ok()?
    } else {
        let client = reqwest::blocking::Client::builder()
            .https_only(true)
            .timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok()?;
        let response = client.get(url).send().ok()?.error_for_status().ok()?;
        let mut bytes = Vec::new();
        response
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        bytes
    };
    (bytes.len() <= limit && (bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xff\xd8")))
        .then_some(bytes)
}
