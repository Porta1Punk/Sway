use crate::spotify_client;
use crate::spotify_client::ApiError;
use serde_json::{json, Value};
pub fn build(
    action: &str,
    a: &Value,
) -> Result<(reqwest::Method, String, Option<Value>), ApiError> {
    let (method, mut path, body) = match action {
        "playback" => (
            "GET",
            "/me/player?additional_types=track,episode".into(),
            None,
        ),
        "queue" => ("GET", "/me/player/queue".into(), None),
        "playlists" => (
            "GET",
            format!(
                "/me/playlists?limit=20&offset={}",
                a["offset"].as_u64().unwrap_or(0)
            ),
            None,
        ),
        "play" => ("PUT", "/me/player/play".into(), None),
        "pause" => ("PUT", "/me/player/pause".into(), None),
        "next" => ("POST", "/me/player/next".into(), None),
        "previous" => ("POST", "/me/player/previous".into(), None),
        "seek" => (
            "PUT",
            format!(
                "/me/player/seek?position_ms={}",
                a["value"]
                    .as_u64()
                    .ok_or_else(|| ApiError::new("input", "Некорректная позиция"))?
            ),
            None,
        ),
        "volume" => (
            "PUT",
            format!(
                "/me/player/volume?volume_percent={}",
                a["value"]
                    .as_u64()
                    .filter(|v| *v <= 100)
                    .ok_or_else(|| ApiError::new("input", "Громкость должна быть от 0 до 100"))?
            ),
            None,
        ),
        "shuffle" => (
            "PUT",
            format!(
                "/me/player/shuffle?state={}",
                a["value"]
                    .as_bool()
                    .ok_or_else(|| ApiError::new("input", "Некорректный режим перемешивания"))?
            ),
            None,
        ),
        "repeat" => {
            let v = a["value"].as_str().unwrap_or_default();
            if !["off", "track", "context"].contains(&v) {
                return Err(ApiError::new("input", "Некорректный repeat"));
            }
            ("PUT", format!("/me/player/repeat?state={v}"), None)
        }
        "enqueue" => {
            let uri = spotify_client::track_uri(a["uri"].as_str().unwrap_or(""))?;
            let q: String = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("uri", &uri)
                .finish();
            ("POST", format!("/me/player/queue?{q}"), None)
        }
        "playlist_play" => {
            let uri = a["uri"].as_str().unwrap_or("");
            let v = uri.strip_prefix("spotify:playlist:").unwrap_or("");
            if v.len() != 22 || !v.bytes().all(|c| c.is_ascii_alphanumeric()) {
                return Err(ApiError::new("input", "Некорректный playlist URI"));
            }
            let mut body = json!({"context_uri":uri});
            if let Some(offset) = a.get("position") {
                let position = offset
                    .as_u64()
                    .ok_or_else(|| ApiError::new("input", "Некорректная позиция в плейлисте"))?;
                body["offset"] = json!({"position":position});
            }
            ("PUT", "/me/player/play".into(), Some(body))
        }
        _ => return Err(ApiError::new("input", "Неизвестная команда")),
    };
    if method != "GET" {
        if let Some(device) = a["device_id"].as_str() {
            if device.len() > 128
                || device.is_empty()
                || !device
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(ApiError::new("input", "Некорректное устройство"));
            }
            path.push(if path.contains('?') { '&' } else { '?' });
            path.push_str(
                &url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("device_id", device)
                    .finish(),
            );
        }
    }
    Ok((
        reqwest::Method::from_bytes(method.as_bytes())
            .map_err(|_| ApiError::new("input", "Метод"))?,
        path,
        body,
    ))
}

#[test]
fn malformed_controls_do_not_silently_change_playback() {
    for action in ["volume", "shuffle", "repeat", "seek"] {
        assert!(build(action, &Value::Null).is_err());
    }
    assert!(build("volume", &json!({"value":101})).is_err());
}
