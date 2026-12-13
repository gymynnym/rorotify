use rorotify_core::Track;
use rust_i18n::t;
use serde_json::Value;

pub(super) fn parse_track(value: &Value) -> Option<Track> {
    let uri = value["uri"].as_str().filter(|s| !s.is_empty())?.to_owned();
    let decorations = &value["decorations"];
    Some(Track {
        uri,
        title: decorations["identity"]["name"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| t!("integration.untitled").into_owned()),
        artist: decorations["creators"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v["entity"]["decorations"]["identity"]["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
        album_id: decorations["parent"]["entity"]["uri"]
            .as_str()
            .and_then(|uri| uri.strip_prefix("spotify:album:"))
            .map(str::to_owned),
        album: decorations["parent"]["entity"]["decorations"]["identity"]["name"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        duration_ms: decorations["playback"]["duration_ms"].as_u64().unwrap_or(0),
        artwork_url: decorations["visual_identity"]["cover"]
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|v| v["size"] == "small")
                    .or_else(|| a.first())
            })
            .and_then(|v| v["url"].as_str())
            .map(str::to_owned),
    })
}
