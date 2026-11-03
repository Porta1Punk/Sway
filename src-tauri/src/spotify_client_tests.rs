use super::*;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
#[derive(Clone)]
struct Memory(Arc<Mutex<String>>);
impl TokenStore for Memory {
    fn read(&self) -> Result<String, ApiError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn write(&self, t: &str) -> Result<(), ApiError> {
        *self.0.lock().unwrap() = t.into();
        Ok(())
    }
}
type Recorded = Arc<Mutex<Vec<String>>>;
async fn mock(
    responses: Vec<(u16, &str, &str)>,
) -> (String, Recorded, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let log = recorded.clone();
    let responses: Vec<_> = responses
        .into_iter()
        .map(|(s, h, b)| (s, h.to_string(), b.to_string()))
        .collect();
    let task = tokio::spawn(async move {
        for (status, headers, body) in responses {
            let (mut stream, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let mut data = Vec::new();
            let mut chunk = [0u8; 2048];
            loop {
                let n = stream.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                data.extend_from_slice(&chunk[..n]);
                if let Some(end) = data.windows(4).position(|s| s == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&data[..end]);
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if data.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            log.lock().unwrap().push(String::from_utf8(data).unwrap());
            let reply=format!("HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n{headers}\r\n{body}",body.len());
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    (url, recorded, task)
}
fn client(url: &str) -> (Client, Memory) {
    let store = Memory(Arc::new(Mutex::new("fixture-refresh".into())));
    let c = Client {
        api_base: url.into(),
        token_url: format!("{url}/token"),
        store: Box::new(store.clone()),
        ..Client::default()
    };
    (c, store)
}
fn authenticated(url: &str) -> Client {
    let (mut c, _) = client(url);
    c.access = "fixture-access".into();
    c.expires = Instant::now() + Duration::from_secs(3600);
    c
}
#[tokio::test]
async fn refresh_rotation_and_single_401_retry() {
    let (url, log, task) = mock(vec![
        (
            200,
            "",
            r#"{"access_token":"first","expires_in":3600,"refresh_token":"rotated-first"}"#,
        ),
        (401, "", r#"{"error":"expired"}"#),
        (
            200,
            "",
            r#"{"access_token":"second","expires_in":3600,"refresh_token":"rotated-second"}"#,
        ),
        (200, "", r#"{"queue":[]}"#),
    ])
    .await;
    let (mut c, store) = client(&url);
    assert_eq!(
        c.request("client", reqwest::Method::GET, "/me/player/queue", None)
            .await
            .unwrap()["queue"],
        serde_json::json!([])
    );
    task.await.unwrap();
    assert_eq!(store.read().unwrap(), "rotated-second");
    let requests = log.lock().unwrap();
    assert_eq!(requests.len(), 4);
    assert!(requests[2].contains("refresh_token=rotated-first"));
    assert!(requests[3].contains("Bearer second"));
}
#[tokio::test]
async fn second_401_is_not_retried_forever() {
    let (url, log, task) = mock(vec![
        (401, "", "{}"),
        (200, "", r#"{"access_token":"new","expires_in":3600}"#),
        (401, "", "{}"),
    ])
    .await;
    let mut c = authenticated(&url);
    assert_eq!(
        c.request("x", reqwest::Method::GET, "/me/player/queue", None)
            .await
            .unwrap_err()
            .kind,
        "auth"
    );
    task.await.unwrap();
    assert_eq!(log.lock().unwrap().len(), 3);
}
#[tokio::test]
async fn forbidden_is_not_retried() {
    let (url, log, task) = mock(vec![(403, "", "{}")]).await;
    let mut c = authenticated(&url);
    assert_eq!(
        c.request(
            "x",
            reqwest::Method::GET,
            "/playlists/id/items?offset=0",
            None
        )
        .await
        .unwrap_err()
        .kind,
        "forbidden"
    );
    task.await.unwrap();
    assert_eq!(log.lock().unwrap().len(), 1);
}
#[tokio::test]
async fn quota_cooldown_and_ui_duration_agree() {
    let (url, log, task) = mock(vec![(
        429,
        "Retry-After: 2\r\n",
        r#"{"error":{"reason":"QUOTA_EXCEEDED"}}"#,
    )])
    .await;
    let mut c = authenticated(&url);
    let first = c
        .request("x", reqwest::Method::GET, "/me/player/queue", None)
        .await
        .unwrap_err();
    assert_eq!(first.kind, "quota");
    assert_eq!(first.retry_after, Some(300));
    let second = c
        .request("x", reqwest::Method::GET, "/me/player/queue", None)
        .await
        .unwrap_err();
    assert_eq!(second.kind, "quota");
    assert_eq!(second.retry_after, Some(300));
    c.clear_session();
    assert!(c.access.is_empty());
    assert!(c.cooldown <= Instant::now());
    assert!(c.cooldown_error.is_none());
    task.await.unwrap();
    assert_eq!(log.lock().unwrap().len(), 1);
}
#[tokio::test]
async fn rate_limit_and_expiry() {
    let (url, _, task) = mock(vec![(429, "Retry-After: 7\r\n", "{}"), (204, "", "")]).await;
    let mut c = authenticated(&url);
    assert_eq!(
        c.request("x", reqwest::Method::GET, "/me/player?x", None)
            .await
            .unwrap_err()
            .retry_after,
        Some(7)
    );
    c.cooldown = Instant::now();
    assert!(c
        .request("x", reqwest::Method::GET, "/me/player?x", None)
        .await
        .unwrap()
        .is_null());
    task.await.unwrap();
}
#[tokio::test]
async fn token_endpoint_quota_is_also_respected() {
    let (url, _, task) = mock(vec![(
        429,
        "Retry-After: 1\r\n",
        r#"{"error":"QUOTA_EXCEEDED"}"#,
    )])
    .await;
    let (mut c, _) = client(&url);
    let e = c
        .request("x", reqwest::Method::GET, "/me/player/queue", None)
        .await
        .unwrap_err();
    assert_eq!(e.kind, "quota");
    assert_eq!(e.retry_after, Some(300));
    task.await.unwrap();
}
#[tokio::test]
async fn empty_and_unexpected_responses() {
    let (url, _, task) = mock(vec![
        (204, "", ""),
        (200, "", ""),
        (200, "", r#"{"items":42}"#),
        (200, "", "not-json"),
        (200, "", r#"{"is_playing":true,"item":{"name":"bad"}}"#),
    ])
    .await;
    let mut c = authenticated(&url);
    for _ in 0..2 {
        assert!(c
            .request("x", reqwest::Method::GET, "/me/player?x", None)
            .await
            .unwrap()
            .is_null());
    }
    for path in ["/me/playlists?offset=0", "/me/player/queue", "/me/player?x"] {
        assert_eq!(
            c.request("x", reqwest::Method::GET, path, None)
                .await
                .unwrap_err()
                .kind,
            "response"
        );
    }
    task.await.unwrap();
}
#[tokio::test]
async fn network_unavailable() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let mut c = authenticated(&url);
    assert_eq!(
        c.request("x", reqwest::Method::GET, "/me/player/queue", None)
            .await
            .unwrap_err()
            .kind,
        "network"
    );
}
#[test]
fn retry_header_defaults_and_bounds() {
    assert_eq!(retry_after("garbage"), 60);
    assert_eq!(retry_after("0"), 1);
    assert_eq!(retry_after("999999999999"), u32::MAX as u64);
    let date = httpdate::fmt_http_date(std::time::SystemTime::now() + Duration::from_secs(30));
    assert!((29..=31).contains(&retry_after(&date)));
}
