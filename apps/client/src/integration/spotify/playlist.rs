use anyhow::{Context, Result, ensure};
use reqwest::Method;
use rust_i18n::t;
use serde_json::{Value, json};

use super::Spotify;
use crate::integration::catalog::Collection;

pub const MAX_PLAYLIST_NAME_LEN: usize = 100;
pub const MAX_PLAYLIST_DESCRIPTION_LEN: usize = 300;

pub(crate) fn is_valid_playlist_id(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub(crate) fn is_valid_track_uri(uri: &str) -> bool {
    uri.strip_prefix("spotify:track:")
        .is_some_and(is_valid_playlist_id)
}

pub(crate) fn validate_playlist_details(name: &str, description: &str) -> Result<(String, String)> {
    let name = name.trim();
    ensure!(
        !name.is_empty(),
        "{}",
        t!("library.error.playlist_name_required")
    );
    ensure!(
        name.chars().count() <= MAX_PLAYLIST_NAME_LEN,
        "{}",
        t!(
            "library.error.playlist_name_too_long",
            max = MAX_PLAYLIST_NAME_LEN
        )
    );
    let description = description.trim();
    ensure!(
        description.chars().count() <= MAX_PLAYLIST_DESCRIPTION_LEN,
        "{}",
        t!(
            "library.error.playlist_description_too_long",
            max = MAX_PLAYLIST_DESCRIPTION_LEN
        )
    );
    Ok((name.to_owned(), description.to_owned()))
}

pub(crate) fn spotify_insert_before(from: usize, target_slot: usize) -> usize {
    if target_slot > from {
        target_slot + 1
    } else {
        target_slot
    }
}

impl Spotify {
    pub fn create_playlist(
        &mut self,
        name: &str,
        description: &str,
        public: bool,
    ) -> Result<Collection> {
        let (path, body) = build_create_request(name, description, public)?;
        let value: Value = self
            .request(Method::POST, &path, Some(body))?
            .json()
            .with_context(|| t!("integration.catalog.parse_failed"))?;
        super::catalog::parse_playlist(&value)
    }

    pub fn update_playlist_details(
        &mut self,
        playlist_id: &str,
        name: &str,
        description: &str,
        public: Option<bool>,
    ) -> Result<()> {
        let (path, body) = build_update_details_request(playlist_id, name, description, public)?;
        self.request(Method::PUT, &path, Some(body))?;
        Ok(())
    }

    pub fn delete_playlist(&mut self, playlist_id: &str) -> Result<()> {
        let uris = [build_delete_uri(playlist_id)?];
        self.remove_library_items(&uris)
    }

    pub fn add_playlist_items(
        &mut self,
        playlist_id: &str,
        uris: &[String],
    ) -> Result<Option<String>> {
        let (path, body) = build_add_request(playlist_id, uris)?;
        let response = self.request(Method::POST, &path, Some(body))?;
        Ok(parse_snapshot_id(response.json().ok()))
    }

    pub fn remove_playlist_items(
        &mut self,
        playlist_id: &str,
        uris: &[String],
        snapshot_id: Option<&str>,
    ) -> Result<Option<String>> {
        let (path, body) = build_remove_request(playlist_id, uris, snapshot_id)?;
        let response = self.request(Method::DELETE, &path, Some(body))?;
        Ok(parse_snapshot_id(response.json().ok()))
    }

    pub fn reorder_playlist_item(
        &mut self,
        playlist_id: &str,
        from: usize,
        target_slot: usize,
        snapshot_id: Option<&str>,
    ) -> Result<Option<String>> {
        let (path, body) = build_reorder_request(playlist_id, from, target_slot, snapshot_id)?;
        let response = self.request(Method::PUT, &path, Some(body))?;
        Ok(parse_snapshot_id(response.json().ok()))
    }
}

fn build_create_request(name: &str, description: &str, public: bool) -> Result<(String, Value)> {
    let (name, description) = validate_playlist_details(name, description)?;
    Ok((
        "me/playlists".to_owned(),
        json!({
            "name": name,
            "description": description,
            "public": public,
        }),
    ))
}

fn build_update_details_request(
    playlist_id: &str,
    name: &str,
    description: &str,
    public: Option<bool>,
) -> Result<(String, Value)> {
    ensure!(
        is_valid_playlist_id(playlist_id),
        "{}",
        t!("integration.catalog.invalid_collection_uri")
    );
    let (name, description) = validate_playlist_details(name, description)?;
    let mut body = json!({
        "name": name,
        "description": description,
    });
    if let Some(public) = public {
        body["public"] = Value::Bool(public);
    }
    Ok((format!("playlists/{playlist_id}"), body))
}

fn build_delete_uri(playlist_id: &str) -> Result<String> {
    ensure!(
        is_valid_playlist_id(playlist_id),
        "{}",
        t!("integration.catalog.invalid_collection_uri")
    );
    Ok(format!("spotify:playlist:{playlist_id}"))
}

fn build_add_request(playlist_id: &str, uris: &[String]) -> Result<(String, Value)> {
    ensure!(
        is_valid_playlist_id(playlist_id),
        "{}",
        t!("integration.catalog.invalid_collection_uri")
    );
    ensure!(
        !uris.is_empty(),
        "{}",
        t!("integration.catalog.invalid_uri")
    );
    for uri in uris {
        ensure!(
            is_valid_track_uri(uri),
            "{}",
            t!("integration.catalog.malformed_track_uri")
        );
    }
    Ok((
        format!("playlists/{playlist_id}/items"),
        json!({ "uris": uris }),
    ))
}

fn build_remove_request(
    playlist_id: &str,
    uris: &[String],
    snapshot_id: Option<&str>,
) -> Result<(String, Value)> {
    ensure!(
        is_valid_playlist_id(playlist_id),
        "{}",
        t!("integration.catalog.invalid_collection_uri")
    );
    ensure!(
        !uris.is_empty(),
        "{}",
        t!("integration.catalog.invalid_uri")
    );
    let mut items = Vec::with_capacity(uris.len());
    for uri in uris {
        ensure!(
            is_valid_track_uri(uri),
            "{}",
            t!("integration.catalog.malformed_track_uri")
        );
        items.push(json!({ "uri": uri }));
    }
    let mut body = json!({ "items": items });
    if let Some(snapshot) = snapshot_id.filter(|value| !value.is_empty()) {
        body["snapshot_id"] = Value::String(snapshot.to_owned());
    }
    Ok((format!("playlists/{playlist_id}/items"), body))
}

fn build_reorder_request(
    playlist_id: &str,
    from: usize,
    target_slot: usize,
    snapshot_id: Option<&str>,
) -> Result<(String, Value)> {
    ensure!(
        is_valid_playlist_id(playlist_id),
        "{}",
        t!("integration.catalog.invalid_collection_uri")
    );
    let insert_before = spotify_insert_before(from, target_slot);
    let mut body = json!({
        "range_start": from,
        "insert_before": insert_before,
        "range_length": 1,
    });
    if let Some(snapshot) = snapshot_id.filter(|value| !value.is_empty()) {
        body["snapshot_id"] = Value::String(snapshot.to_owned());
    }
    Ok((format!("playlists/{playlist_id}/items"), body))
}

fn parse_snapshot_id(value: Option<Value>) -> Option<String> {
    value
        .and_then(|json| json["snapshot_id"].as_str().map(str::to_owned))
        .filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spotify_insert_before_accounts_for_forward_and_backward_moves() {
        assert_eq!(spotify_insert_before(0, 2), 3);
        assert_eq!(spotify_insert_before(0, 3), 4);
        assert_eq!(spotify_insert_before(2, 0), 0);
        assert_eq!(spotify_insert_before(2, 1), 1);
    }

    #[test]
    fn playlist_mutation_requests_validate_ids_and_use_items_endpoint() {
        let playlist = "P".repeat(22);
        let track = format!("spotify:track:{}", "T".repeat(22));

        let (add_path, add_body) =
            build_add_request(&playlist, std::slice::from_ref(&track)).unwrap();
        assert_eq!(add_path, format!("playlists/{playlist}/items"));
        assert_eq!(add_body, json!({ "uris": [track] }));
        assert!(build_add_request("bad", std::slice::from_ref(&track)).is_err());
        assert!(build_add_request(&playlist, &["spotify:album:invalid".into()]).is_err());

        let (remove_path, remove_body) =
            build_remove_request(&playlist, std::slice::from_ref(&track), Some("snap-1")).unwrap();
        assert_eq!(remove_path, format!("playlists/{playlist}/items"));
        assert_eq!(
            remove_body,
            json!({ "items": [{ "uri": track }], "snapshot_id": "snap-1" })
        );

        let (reorder_path, reorder_body) =
            build_reorder_request(&playlist, 0, 2, Some("snap-2")).unwrap();
        assert_eq!(reorder_path, format!("playlists/{playlist}/items"));
        assert_eq!(
            reorder_body,
            json!({
                "range_start": 0,
                "insert_before": 3,
                "range_length": 1,
                "snapshot_id": "snap-2"
            })
        );
    }

    #[test]
    fn playlist_create_and_details_requests_validate_fields() {
        let playlist = "P".repeat(22);

        let (create_path, create_body) =
            build_create_request("  Road Trip  ", "  Weekend drive  ", false).unwrap();
        assert_eq!(create_path, "me/playlists");
        assert_eq!(
            create_body,
            json!({
                "name": "Road Trip",
                "description": "Weekend drive",
                "public": false,
            })
        );

        let (update_path, update_body) =
            build_update_details_request(&playlist, "Focus", "", Some(true)).unwrap();
        assert_eq!(update_path, format!("playlists/{playlist}"));
        assert_eq!(
            update_body,
            json!({
                "name": "Focus",
                "description": "",
                "public": true,
            })
        );

        let (_, collab_body) =
            build_update_details_request(&playlist, "Shared", "Team list", None).unwrap();
        assert_eq!(
            collab_body,
            json!({
                "name": "Shared",
                "description": "Team list",
            })
        );

        assert!(build_create_request("   ", "", true).is_err());
        assert!(build_create_request(&"a".repeat(MAX_PLAYLIST_NAME_LEN + 1), "", true).is_err());
        assert!(
            build_create_request("Ok", &"b".repeat(MAX_PLAYLIST_DESCRIPTION_LEN + 1), true)
                .is_err()
        );
        assert!(build_update_details_request("bad", "Ok", "", Some(false)).is_err());
        assert_eq!(
            build_delete_uri(&playlist).unwrap(),
            format!("spotify:playlist:{playlist}")
        );
        assert!(build_delete_uri("bad").is_err());
    }
}
