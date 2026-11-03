use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
pub const REDIRECT: &str = "http://127.0.0.1:43879/callback";
pub fn random() -> String {
    let mut b = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}
pub fn challenge(v: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(v.as_bytes()))
}
pub fn callback(target: &str, state: &str) -> Result<String, String> {
    let u = url::Url::parse(&format!("http://127.0.0.1{target}"))
        .map_err(|_| "Некорректный callback")?;
    let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
    for key in ["state", "code", "error"] {
        if u.query_pairs().filter(|(k, _)| k == key).count() > 1 {
            return Err("Повторяющийся параметр callback".into());
        }
    }
    if u.path() != "/callback" || q.get("state").map(String::as_str) != Some(state) {
        return Err("OAuth state не совпадает".into());
    }
    if q.contains_key("error") {
        return Err("Доступ Spotify отклонён".into());
    }
    q.get("code")
        .filter(|v| !v.is_empty())
        .cloned()
        .ok_or("Отсутствует OAuth code".into())
}
pub async fn authorize<F>(
    client: &str,
    mut cancel: tokio::sync::watch::Receiver<bool>,
    commit: F,
) -> Result<(), String>
where
    F: FnOnce(&str) -> Result<(), String>,
{
    if *cancel.borrow() {
        return Err("Авторизация отменена".into());
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:43879")
        .await
        .map_err(|_| "Порт 43879 занят")?;
    let verifier = random();
    let state = random();
    let mut u =
        url::Url::parse("https://accounts.spotify.com/authorize").map_err(|_| "OAuth URL")?;
    u.query_pairs_mut().extend_pairs([("client_id",client),("response_type","code"),("redirect_uri",REDIRECT),("state",&state),("code_challenge_method","S256"),("code_challenge",&challenge(&verifier)),("scope","user-read-playback-state user-read-currently-playing user-modify-playback-state playlist-read-private playlist-read-collaborative")]);
    open::that(u.as_str()).map_err(|_| "Не удалось открыть браузер")?;
    let flow = async {
        let (code, mut stream) = receive(&listener, &state).await?;
        let result = async {
            let r = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .map_err(|_| "Ошибка HTTP")?
                .post("https://accounts.spotify.com/api/token")
                .form(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", REDIRECT),
                    ("client_id", client),
                    ("code_verifier", &verifier),
                ])
                .send()
                .await
                .map_err(|_| "Нет связи с Spotify")?;
            if !r.status().is_success() {
                return Err("Spotify отклонил обмен кода".into());
            }
            let t: serde_json::Value = r.json().await.map_err(|_| "Ошибка ответа OAuth")?;
            let token = t["refresh_token"]
                .as_str()
                .filter(|t| !t.is_empty())
                .ok_or("Нет refresh token")?;
            Ok::<String, String>(token.to_owned())
        }
        .await;
        match result {
            Ok(token) => Ok((token, stream)),
            Err(e) => {
                respond(
                    &mut stream,
                    400,
                    "Sway: token exchange failed. Return to the app.",
                )
                .await;
                Err(e)
            }
        }
    };
    let (token, mut stream) =
        wait_flow(flow, &mut cancel, std::time::Duration::from_secs(180)).await?;
    // Commit is the point of completion. Cancellation cannot report a timeout after persistence.
    let result = commit(&token);
    finish(&mut stream, &result).await;
    result
}
async fn finish(stream: &mut tokio::net::TcpStream, result: &Result<(), String>) {
    respond(
        stream,
        if result.is_ok() { 200 } else { 400 },
        if result.is_ok() {
            "Sway: connected. You can close this tab."
        } else {
            "Sway: persistence failed. Return to the app."
        },
    )
    .await;
}
async fn wait_flow<T, F: std::future::Future<Output = Result<T, String>>>(
    flow: F,
    cancel: &mut tokio::sync::watch::Receiver<bool>,
    duration: std::time::Duration,
) -> Result<T, String> {
    if *cancel.borrow() {
        return Err("Авторизация отменена".into());
    }
    tokio::select! {result=tokio::time::timeout(duration,flow)=>result.map_err(|_|"Время входа истекло (180 с)")?,_=cancel.changed()=>Err("Авторизация отменена".into())}
}
async fn respond(stream: &mut tokio::net::TcpStream, status: u16, body: &str) {
    let response=format!("HTTP/1.1 {status} {}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",if status==200{"OK"}else{"Bad Request"},body.len());
    let _ = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        stream.write_all(response.as_bytes()),
    )
    .await;
}
async fn read_target(stream: &mut tokio::net::TcpStream) -> Result<String, String> {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let n = stream
            .read(&mut chunk)
            .await
            .map_err(|_| "Ошибка callback")?;
        if n == 0 {
            return Err("Неполный callback".into());
        }
        bytes.extend_from_slice(&chunk[..n]);
        if bytes.len() > 8192 {
            return Err("Слишком большой callback".into());
        }
        if bytes.windows(4).any(|s| s == b"\r\n\r\n") {
            break;
        }
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| "Некорректный HTTP")?;
    let first = text.lines().next().unwrap_or("");
    let parts: Vec<_> = first.split_whitespace().collect();
    if parts.len() != 3
        || parts[0] != "GET"
        || !parts[1].starts_with("/callback?")
        || !parts[2].starts_with("HTTP/1.")
    {
        return Err("Некорректный запрос callback".into());
    }
    Ok(parts[1].into())
}
async fn receive(
    listener: &tokio::net::TcpListener,
    state: &str,
) -> Result<(String, tokio::net::TcpStream), String> {
    loop {
        let (mut stream, _) = listener.accept().await.map_err(|_| "Ошибка callback")?;
        let target =
            match tokio::time::timeout(std::time::Duration::from_secs(5), read_target(&mut stream))
                .await
            {
                Ok(Ok(t)) => t,
                _ => {
                    respond(&mut stream, 400, "Invalid callback request").await;
                    continue;
                }
            };
        let u = url::Url::parse(&format!("http://127.0.0.1{target}"))
            .map_err(|_| "Некорректный callback")?;
        let pairs: Vec<_> = u.query_pairs().collect();
        if pairs.iter().filter(|(k, _)| k == "state").count() != 1
            || !pairs.iter().any(|(k, v)| k == "state" && v == state)
        {
            respond(&mut stream, 400, "Invalid OAuth state").await;
            continue;
        }
        match callback(&target, state) {
            Ok(code) => return Ok((code, stream)),
            Err(e) => {
                respond(
                    &mut stream,
                    400,
                    "Spotify access denied or malformed callback",
                )
                .await;
                if pairs.iter().any(|(k, _)| k == "error") {
                    return Err(e);
                }
                continue;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pkce_rfc7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
    #[test]
    fn state_and_denial() {
        assert!(callback("/callback?state=s&code=x&code=y", "s").is_err());
        assert!(callback("/callback?code=x&state=bad", "good").is_err());
        assert!(callback("/callback?error=access_denied&state=s", "s").is_err());
        assert_eq!(callback("/callback?code=x&state=s", "s").unwrap(), "x");
    }
    #[tokio::test]
    async fn cancellation_and_timeout() {
        let (tx, mut rx) = tokio::sync::watch::channel(false);
        tx.send(true).unwrap();
        assert!(authorize("fixture-client", rx.clone(), |_| panic!(
            "cancelled login must not commit"
        ))
        .await
        .unwrap_err()
        .contains("отменена"));
        assert!(wait_flow(
            std::future::pending::<Result<(), String>>(),
            &mut rx,
            std::time::Duration::from_secs(1)
        )
        .await
        .unwrap_err()
        .contains("отменена"));
        let (_tx, mut rx) = tokio::sync::watch::channel(false);
        assert!(wait_flow(
            std::future::pending::<Result<(), String>>(),
            &mut rx,
            std::time::Duration::from_millis(1)
        )
        .await
        .unwrap_err()
        .contains("истекло"));
    }
    #[tokio::test]
    async fn invalid_requests_do_not_end_login_and_fragmented_callback_works() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (code, mut stream) = receive(&listener, "expected").await.unwrap();
            assert_eq!(code, "fixture-code");
            respond(&mut stream, 400, "Exchange failed").await;
        });
        for target in [
            "POST /callback?state=expected&code=x HTTP/1.1",
            "GET /callback?state=wrong&code=x HTTP/1.1",
            "GET /callback?state=expected&code=x&code=y HTTP/1.1",
        ] {
            let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
            stream
                .write_all(format!("{target}\r\nHost: 127.0.0.1\r\n\r\n").as_bytes())
                .await
                .unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).await.unwrap();
            assert!(response.contains("400"));
        }
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        stream
            .write_all(b"GET /callback?state=expected&code=fixture-code HTTP/1.1\r\nHost:")
            .await
            .unwrap();
        tokio::task::yield_now().await;
        stream.write_all(b" 127.0.0.1\r\n\r\n").await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        assert!(response.contains("Exchange failed"));
        assert!(!response.contains("connected"));
        server.await.unwrap();
    }
    #[tokio::test]
    async fn completion_reports_persistence_result() {
        for success in [false, true] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let task = tokio::spawn(async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let result = if success {
                    Ok(())
                } else {
                    Err("disk error".into())
                };
                finish(&mut stream, &result).await;
            });
            let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).await.unwrap();
            assert_eq!(response.contains("connected"), success);
            assert!(response.starts_with(if success {
                "HTTP/1.1 200"
            } else {
                "HTTP/1.1 400"
            }));
            task.await.unwrap();
        }
    }
}
