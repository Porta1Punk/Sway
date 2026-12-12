use super::*;
#[tokio::test]
async fn mutation_ack_latency_does_not_wait_for_response_body() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (started, ready) = tokio::sync::oneshot::channel();
    let (release_headers, headers) = tokio::sync::oneshot::channel();
    let (release_body, body) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut bytes = [0; 2048];
        assert!(stream.read(&mut bytes).await.unwrap() > 0);
        started.send(()).unwrap();
        headers.await.unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n")
            .await
            .unwrap();
        let _ = body.await;
    });
    let c = authenticated(&url);
    let begin = Instant::now();
    let command = tokio::spawn(async move {
        c.request("fixture", reqwest::Method::PUT, "/me/player/pause", None)
            .await
    });
    ready.await.unwrap();
    tokio::time::sleep(Duration::from_millis(150)).await;
    release_headers.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(2), command)
        .await
        .expect("ACK must not wait for body")
        .unwrap()
        .unwrap();
    println!(
        "mock mutation ACK {} ms (150 ms injected server delay)",
        begin.elapsed().as_millis()
    );
    release_body.send(()).ok();
    server.await.unwrap();
}
#[tokio::test]
async fn regional_playlist_denial_has_specific_recovery() {
    let (url, _, server) = mock(vec![
        (403, "", "Spotify is unavailable in this country"),
        (
            403,
            "",
            r#"{"error":{"message":"Spotify is unavailable in this country"}}"#,
        ),
    ])
    .await;
    let c = authenticated(&url);
    for _ in 0..2 {
        let error = c
            .request(
                "fixture",
                reqwest::Method::GET,
                "/me/playlists?limit=20",
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.kind, "region");
    }
    server.await.unwrap();
}
#[test]
fn playlist_offset_keeps_context_and_single_track_play_is_disabled() {
    let uri = "spotify:playlist:1234567890123456789012";
    let (_, path, body) = crate::commands::build(
        "playlist_play",
        &serde_json::json!({"uri":uri,"position":0}),
    )
    .unwrap();
    assert_eq!(path, "/me/player/play");
    assert_eq!(
        body,
        Some(serde_json::json!({"context_uri":uri,"offset":{"position":0}}))
    );
    assert!(crate::commands::build(
        "playlist_play",
        &serde_json::json!({"uri":uri,"position":-1})
    )
    .is_err());
    assert!(crate::commands::build(
        "play_now",
        &serde_json::json!({"uri":"spotify:track:1234567890123456789012"})
    )
    .is_err());
}
#[tokio::test]
async fn mutations_acknowledge_non_json_success_but_get_remains_strict() {
    for status in [200, 202, 204] {
        for body in [
            "",
            "OK",
            " ",
            "<html>applied</html>",
            r#"{"unexpected":"ack"}"#,
        ] {
            let (url, _, server) = mock(vec![(status, "", body)]).await;
            let c = authenticated(&url);
            assert!(c
                .request("fixture", reqwest::Method::PUT, "/me/player/pause", None)
                .await
                .unwrap()
                .is_null());
            server.await.unwrap();
        }
    }
    let(url,_,server)=mock(vec![(200,"","OK"),(403,"",r#"{"error":{"status":403,"reason":"RESTRICTION_VIOLATED","message":"Player command failed: Restriction violated"}}"#)]).await;
    let c = authenticated(&url);
    assert_eq!(
        c.request("fixture", reqwest::Method::GET, "/me/player?x", None)
            .await
            .unwrap_err()
            .kind,
        "response"
    );
    let e = c
        .request("fixture", reqwest::Method::PUT, "/me/player/pause", None)
        .await
        .unwrap_err();
    assert_eq!(e.kind, "forbidden");
    assert_eq!(
        e.diagnostic.unwrap().code.as_deref(),
        Some("RESTRICTION_VIOLATED")
    );
    server.await.unwrap();
}
#[tokio::test]
async fn timeouts_before_headers_and_during_body_are_classified_safely() {
    for body_phase in [false, true] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (release, wait) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = [0; 2048];
            assert!(stream.read(&mut buffer).await.unwrap() > 0);
            if body_phase {
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n")
                    .await
                    .unwrap();
            }
            wait.await.unwrap();
        });
        let mut c = authenticated(&url);
        c.http = reqwest::Client::builder()
            .timeout(Duration::from_millis(500))
            .build()
            .unwrap();
        let error = c
            .request("fixture", reqwest::Method::GET, "/me/player/queue", None)
            .await
            .unwrap_err();
        assert_eq!(error.kind, "timeout");
        assert_eq!(
            error.diagnostic.unwrap().status,
            if body_phase { Some(200) } else { None }
        );
        release.send(()).unwrap();
        server.await.unwrap();
    }
}
#[tokio::test]
async fn bodyless_reqwest_reproduces_411_and_all_commands_send_explicit_length() {
    let (url, log, server) = mock(vec![(
        411,
        "",
        r#"{"error":{"status":411,"message":"Length Required"}}"#,
    )])
    .await;
    reqwest::Client::new().put(&url).send().await.unwrap();
    server.await.unwrap();
    assert!(!log.lock().unwrap()[0]
        .to_lowercase()
        .contains("content-length:"));
    for (action, arg, method, path) in [
        ("play", serde_json::json!({}), "PUT", "/me/player/play"),
        ("pause", serde_json::json!({}), "PUT", "/me/player/pause"),
        ("next", serde_json::json!({}), "POST", "/me/player/next"),
        (
            "previous",
            serde_json::json!({}),
            "POST",
            "/me/player/previous",
        ),
        (
            "seek",
            serde_json::json!({"value":1234}),
            "PUT",
            "/me/player/seek?position_ms=1234",
        ),
        (
            "volume",
            serde_json::json!({"value":42}),
            "PUT",
            "/me/player/volume?volume_percent=42",
        ),
        (
            "shuffle",
            serde_json::json!({"value":true}),
            "PUT",
            "/me/player/shuffle?state=true",
        ),
        (
            "repeat",
            serde_json::json!({"value":"track"}),
            "PUT",
            "/me/player/repeat?state=track",
        ),
        (
            "playlist_play",
            serde_json::json!({"uri":"spotify:playlist:1234567890123456789012"}),
            "PUT",
            "/me/player/play",
        ),
    ] {
        for status in [204, 400, 401, 403, 404, 429, 503] {
            let responses = if status == 401 {
                vec![
                    (401, "", "{}"),
                    (200, "", r#"{"access_token":"new","expires_in":3600}"#),
                    (401, "", "{}"),
                ]
            } else {
                vec![(
                    status,
                    "Retry-After: 5\r\n",
                    if status == 204 {
                        ""
                    } else {
                        r#"{"error":{"status":400,"message":"Invalid request"}}"#
                    },
                )]
            };
            let (url, log, server) = mock(responses).await;
            let c = authenticated(&url);
            let (m, p, b) = crate::commands::build(action, &arg).unwrap();
            assert_eq!(m.as_str(), method);
            assert_eq!(p, path);
            let result = c.request("fixture", m, &p, b).await;
            assert_eq!(result.is_ok(), status == 204);
            if let Err(e) = result {
                assert_eq!(e.diagnostic.unwrap().status, Some(status));
            }
            server.await.unwrap();
            let requests = log.lock().unwrap();
            let first = requests[0].to_lowercase();
            assert!(first.starts_with(&format!("{} {}", method.to_lowercase(), path)));
            if action == "playlist_play" {
                assert!(first.contains("content-type: application/json"));
                assert!(first.contains("context_uri"));
            } else {
                assert!(first.contains("content-length: 0"));
            }
        }
    }
}
#[test]
fn safe_diagnostics_do_not_echo_secrets() {
    let c = Client::default();
    let d = c.trace(
        "fixture",
        &reqwest::Method::PUT,
        "/me/player/play?device_id=private-device",
        Some(403),
        br#"{"error":{"message":"Bearer secret-refresh","reason":"secret-access"}}"#,
        None,
    );
    let text = serde_json::to_string(&d).unwrap();
    assert!(!text.contains("secret"));
    assert!(!text.contains("private-device"));
    assert!(d.device_selected);
    assert_eq!(map_error(400, false, 0).kind, "request");
    assert_eq!(map_error(503, false, 0).kind, "server");
    let missing=c.trace("fixture",&reqwest::Method::PUT,"/me/player/pause",Some(404),br#"{"error":{"status":404,"message":"Player command failed: No active device found","reason":"NO_ACTIVE_DEVICE"}}"#,None);
    assert_eq!(missing.code.as_deref(), Some("NO_ACTIVE_DEVICE"));
    assert!(!missing.device_selected);
    assert!(crate::commands::build("unsupported", &serde_json::json!({})).is_err());
    let (_, path, _) =
        crate::commands::build("pause", &serde_json::json!({"device_id":"fixture-device"}))
            .unwrap();
    assert_eq!(path, "/me/player/pause?device_id=fixture-device");
    assert!(
        crate::commands::build("pause", &serde_json::json!({"device_id":"not/a/device"})).is_err()
    );
}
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
    c.session.get_mut().access = "fixture-access".into();
    c.session.get_mut().expires = Instant::now() + Duration::from_secs(3600);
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
    let (c, store) = client(&url);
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
    let c = authenticated(&url);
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
    let c = authenticated(&url);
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
        "playlist_items_access"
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
    c.session.get_mut().clear_session();
    assert!(c.session.get_mut().access.is_empty());
    assert!(c.session.get_mut().cooldown <= Instant::now());
    assert!(c.session.get_mut().cooldown_error.is_none());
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
    c.session.get_mut().cooldown = Instant::now();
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
    let (c, _) = client(&url);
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
    let c = authenticated(&url);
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
    let c = authenticated(&url);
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
#[tokio::test]
async fn parallel_429_keeps_longest_shared_cooldown() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let mut sockets = Vec::new();
        for _ in 0..2 {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut b = [0; 2048];
            assert!(s.read(&mut b).await.unwrap() > 0);
            sockets.push(s);
        }
        for (mut s, wait) in sockets.into_iter().zip([300, 1]) {
            s.write_all(format!("HTTP/1.1 429 Test\r\nRetry-After: {wait}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
        }
    });
    let c = authenticated(&url);
    let (a, b) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(
            c.request("id", reqwest::Method::GET, "/me/player/queue", None),
            c.request("id", reqwest::Method::PUT, "/me/player/pause", None)
        )
    })
    .await
    .unwrap();
    assert_eq!(a.unwrap_err().kind, "rate");
    assert_eq!(b.unwrap_err().kind, "rate");
    server.await.unwrap();
    let e = c
        .request("id", reqwest::Method::PUT, "/me/player/pause", None)
        .await
        .unwrap_err();
    assert!(e.retry_after.unwrap() >= 299);
}
// The first socket remains blocked until pause has reached the independent endpoint.
#[tokio::test]
async fn pause_bypasses_blocked_queue_and_old_session_responses_are_rejected() {
    for status in [200, 401, 429] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (started, ready) = tokio::sync::oneshot::channel();
        let (release, unblock) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut queue, _) = listener.accept().await.unwrap();
            let mut data = [0; 2048];
            let n = queue.read(&mut data).await.unwrap();
            assert!(String::from_utf8_lossy(&data[..n]).starts_with("GET /me/player/queue"));
            started.send(()).unwrap();
            let (mut pause, _) = tokio::time::timeout(Duration::from_secs(2), listener.accept())
                .await
                .expect("pause was blocked behind queue")
                .unwrap();
            let n = pause.read(&mut data).await.unwrap();
            assert!(String::from_utf8_lossy(&data[..n]).starts_with("PUT /me/player/pause"));
            pause
                .write_all(b"HTTP/1.1 204 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            unblock.await.unwrap();
            let body = r#"{"queue":[]}"#;
            queue.write_all(format!("HTTP/1.1 {status} Test\r\nRetry-After: 300\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        });
        let c = Arc::new(authenticated(&url));
        let read_client = c.clone();
        let read = tokio::spawn(async move {
            read_client
                .request("old", reqwest::Method::GET, "/me/player/queue", None)
                .await
        });
        ready.await.unwrap();
        tokio::time::timeout(
            Duration::from_secs(2),
            c.request("old", reqwest::Method::PUT, "/me/player/pause", None),
        )
        .await
        .unwrap()
        .unwrap();
        {
            let mut session = c.session.lock().await;
            session.clear_session();
            session.access = "reconnected".into();
            session.expires = Instant::now() + Duration::from_secs(3600);
        }
        release.send(()).unwrap();
        assert_eq!(read.await.unwrap().unwrap_err().kind, "auth");
        server.await.unwrap();
        let session = c.session.lock().await;
        assert_eq!(session.access, "reconnected");
        assert!(session.cooldown <= Instant::now());
    }
}
#[tokio::test]
async fn simultaneous_401_refreshes_once() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let mut old = Vec::new();
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut b = [0; 2048];
            assert!(stream.read(&mut b).await.unwrap() > 0);
            old.push(stream);
        }
        for mut s in old {
            s.write_all(b"HTTP/1.1 401 Test\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
        }
        let (mut token, _) = listener.accept().await.unwrap();
        let mut b = [0; 2048];
        let n = token.read(&mut b).await.unwrap();
        assert!(String::from_utf8_lossy(&b[..n]).starts_with("POST /token"));
        let body = r#"{"access_token":"new","expires_in":3600,"refresh_token":"rotated"}"#;
        token
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        for _ in 0..2 {
            let (mut s, _) = listener.accept().await.unwrap();
            let n = s.read(&mut b).await.unwrap();
            let request = String::from_utf8_lossy(&b[..n]);
            assert!(!request.starts_with("POST /token"));
            assert!(request.contains("Bearer new"));
            s.write_all(b"HTTP/1.1 204 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
        }
    });
    let (mut c, store) = client(&url);
    c.session.get_mut().access = "old".into();
    c.session.get_mut().expires = Instant::now() + Duration::from_secs(3600);
    let (a, b) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(
            c.request("id", reqwest::Method::GET, "/me/player/queue", None),
            c.request("id", reqwest::Method::PUT, "/me/player/pause", None)
        )
    })
    .await
    .unwrap();
    a.unwrap();
    b.unwrap();
    server.await.unwrap();
    assert_eq!(store.read().unwrap(), "rotated");
}
