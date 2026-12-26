use anyhow::{Context, Result, ensure};
use reqwest::{Method, Url};
use rust_i18n::t;
use serde_json::Value;

use super::Spotify;

const MAX_LIBRARY_URIS: usize = 40;

impl Spotify {
    pub fn library_contains(&mut self, uris: &[String]) -> Result<Vec<bool>> {
        let mut results = Vec::with_capacity(uris.len());
        for chunk in uris.chunks(MAX_LIBRARY_URIS) {
            let path = library_path("me/library/contains", chunk)?;
            let value: Value = self
                .request(Method::GET, &path, None)?
                .json()
                .with_context(|| t!("integration.catalog.parse_failed"))?;
            results.extend(parse_contains(&value, chunk.len())?);
        }
        Ok(results)
    }

    pub fn save_library_items(&mut self, uris: &[String]) -> Result<()> {
        for chunk in uris.chunks(MAX_LIBRARY_URIS) {
            let path = library_path("me/library", chunk)?;
            self.request(Method::PUT, &path, None)?;
        }
        Ok(())
    }

    pub fn remove_library_items(&mut self, uris: &[String]) -> Result<()> {
        for chunk in uris.chunks(MAX_LIBRARY_URIS) {
            let path = library_path("me/library", chunk)?;
            self.request(Method::DELETE, &path, None)?;
        }
        Ok(())
    }
}

pub(crate) fn is_valid_library_uri(uri: &str) -> bool {
    let Some(id) = uri
        .strip_prefix("spotify:track:")
        .or_else(|| uri.strip_prefix("spotify:album:"))
        .or_else(|| uri.strip_prefix("spotify:playlist:"))
    else {
        return false;
    };
    id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn library_path(endpoint: &str, uris: &[String]) -> Result<String> {
    ensure!(
        !uris.is_empty(),
        "{}",
        t!("integration.catalog.invalid_uri")
    );
    ensure!(
        uris.len() <= MAX_LIBRARY_URIS,
        "{}",
        t!("integration.catalog.invalid_uri")
    );
    for uri in uris {
        ensure!(
            is_valid_library_uri(uri),
            "{}",
            t!("integration.catalog.invalid_uri")
        );
    }
    let joined = uris.join(",");
    let mut url = Url::parse(&format!("https://api.spotify.com/v1/{endpoint}"))?;
    url.query_pairs_mut().append_pair("uris", &joined);
    Ok(format!("{endpoint}?{}", url.query().unwrap_or_default()))
}

fn parse_contains(value: &Value, expected: usize) -> Result<Vec<bool>> {
    let items = value
        .as_array()
        .with_context(|| t!("integration.catalog.parse_failed"))?;
    ensure!(
        items.len() == expected,
        "{}",
        t!("integration.catalog.parse_failed")
    );
    items
        .iter()
        .map(|entry| {
            entry
                .as_bool()
                .with_context(|| t!("integration.catalog.parse_failed"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn library_path_validates_and_encodes_track_album_and_playlist_uris() {
        let track = format!("spotify:track:{}", "A".repeat(22));
        let album = format!("spotify:album:{}", "B".repeat(22));
        let playlist = format!("spotify:playlist:{}", "C".repeat(22));
        let path = library_path(
            "me/library/contains",
            &[track.clone(), album.clone(), playlist.clone()],
        )
        .unwrap();
        let url = Url::parse(&format!("https://api.spotify.com/v1/{path}")).unwrap();
        let pairs: std::collections::HashMap<_, _> = url.query_pairs().collect();
        assert_eq!(pairs["uris"], format!("{track},{album},{playlist}"));

        assert!(library_path("me/library", &[]).is_err());
        assert!(library_path("me/library", &["spotify:track:short".into()]).is_err());
        assert!(library_path("me/library", &["spotify:playlist:short".into()]).is_err());
        assert!(
            library_path(
                "me/library",
                &[format!("spotify:artist:{}", "A".repeat(22))]
            )
            .is_err()
        );
        assert!(library_path("me/library", &vec![track; MAX_LIBRARY_URIS + 1]).is_err());
    }

    #[test]
    fn parse_contains_enforces_boolean_array_length() {
        assert_eq!(
            parse_contains(&json!([true, false]), 2).unwrap(),
            vec![true, false]
        );
        assert!(parse_contains(&json!([true]), 2).is_err());
        assert!(parse_contains(&json!([true, "nope"]), 2).is_err());
        assert!(parse_contains(&json!({}), 1).is_err());
    }
}
