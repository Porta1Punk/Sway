use reqwest::{redirect::Policy, Client, Url};
use std::time::Duration;

const MAX_BYTES: usize = 5 * 1024 * 1024;

fn cover_url(input: &str) -> Option<Url> {
    let url = Url::parse(input).ok()?;
    (url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(
            url.host_str(),
            Some("i.scdn.co" | "mosaic.scdn.co" | "image-cdn-ak.spotifycdn.com")
        ))
    .then_some(url)
}

// WebView2 can display remote artwork even when CORS prevents sampling it.
// Fetch only public cover images, independently of the Spotify API session.
#[tauri::command]
pub async fn cover_bytes(url: String) -> Result<tauri::ipc::Response, ()> {
    let url = cover_url(&url).ok_or(())?;
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| ())?;
    let mut response = client.get(url).send().await.map_err(|_| ())?;
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next());
    if !response.status().is_success()
        || !matches!(
            mime,
            Some("image/jpeg" | "image/png" | "image/webp" | "image/avif")
        )
        || response
            .content_length()
            .is_some_and(|n| n > MAX_BYTES as u64)
    {
        return Err(());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| ())? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(tauri::ipc::Response::new(bytes))
}

#[test]
fn allows_only_public_spotify_cdn_urls() {
    assert!(cover_url("https://i.scdn.co/image/abc").is_some());
    for url in [
        "http://i.scdn.co/image/abc",
        "https://i.scdn.co.bad.test/",
        "https://i.scdn.co@bad.test/",
        "https://i.scdn.co:8080/",
        "https://api.spotify.com/v1/me",
    ] {
        assert!(cover_url(url).is_none());
    }
}
