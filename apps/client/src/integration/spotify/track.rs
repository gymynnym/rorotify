use rorotify_core::Track;
use rust_i18n::t;
use serde_json::Value;

pub(super) fn parse_track(value: &Value) -> Option<Track> {
    let uri = value["uri"].as_str()?.to_owned();
    let images = value["album"]["images"]
        .as_array()
        .or_else(|| value["images"].as_array());
    let artwork_url = images.and_then(|images| album_artwork_url(images));
    Some(Track {
        uri,
        title: value["name"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| t!("integration.untitled").into_owned()),
        artist: value["artists"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_else(|| value["show"]["publisher"].as_str().unwrap_or("").to_owned()),
        album_id: value["album"]["id"].as_str().map(str::to_owned),
        album: value["album"]["name"]
            .as_str()
            .or_else(|| value["show"]["name"].as_str())
            .unwrap_or("")
            .to_owned(),
        duration_ms: value["duration_ms"].as_u64().unwrap_or(0),
        artwork_url,
    })
}

pub(super) fn album_artwork_url(images: &[Value]) -> Option<String> {
    images
        .iter()
        .filter(|image| image["url"].as_str().is_some_and(|url| !url.is_empty()))
        .max_by_key(|image| {
            image["width"]
                .as_u64()
                .or_else(|| image["height"].as_u64())
                .unwrap_or(0)
        })
        .and_then(|image| image["url"].as_str())
        .map(str::to_owned)
}

#[cfg(test)]
mod artwork_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn chooses_largest_valid_cover_regardless_of_api_order() {
        let images = json!([
            {"width":64,"height":64,"url":"thumbnail"},
            {"width":640,"height":640,"url":"full"},
            {"width":300,"height":300,"url":"medium"},
            {"width":1280,"url":null}
        ]);
        assert_eq!(
            album_artwork_url(images.as_array().unwrap()).as_deref(),
            Some("full")
        );
        let track =
            parse_track(&json!({"uri":"spotify:track:example","album":{"images":images}})).unwrap();
        assert_eq!(track.artwork_url.as_deref(), Some("full"));
        assert_eq!(album_artwork_url(&[]), None);
    }
}
