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
pub async fn authorize(client: &str) -> Result<String, String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:43879")
        .await
        .map_err(|_| "Порт 43879 занят")?;
    let verifier = random();
    let state = random();
    let mut u =
        url::Url::parse("https://accounts.spotify.com/authorize").map_err(|_| "OAuth URL")?;
    u.query_pairs_mut().extend_pairs([("client_id",client),("response_type","code"),("redirect_uri",REDIRECT),("state",&state),("code_challenge_method","S256"),("code_challenge",&challenge(&verifier)),("scope","user-read-playback-state user-read-currently-playing user-modify-playback-state playlist-read-private playlist-read-collaborative")]);
    open::that(u.as_str()).map_err(|_| "Не удалось открыть браузер")?;
    let code=tokio::time::timeout(std::time::Duration::from_secs(180),async {
 loop {
 let (mut stream,_)=listener.accept().await.map_err(|_| "Ошибка callback")?;
 let mut b=[0u8;8192];
 let n=tokio::time::timeout(std::time::Duration::from_secs(5),stream.read(&mut b)).await.map_err(|_| "Таймаут callback")?.map_err(|_| "Ошибка callback")?;
 let req=String::from_utf8_lossy(&b[..n]); let target=req.split_whitespace().nth(1).unwrap_or("");
 if !target.starts_with("/callback?") { let _=stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").await; continue; }
 let result=callback(target,&state);
 let body=if result.is_ok() {"Sway: connected. You can close this tab."} else {"Sway: authorization failed. Return to the app."};
 let response=format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body);
 let _=stream.write_all(response.as_bytes()).await; break result;
 }
 }).await.map_err(|_| "Время входа истекло (180 с)")??;
    let response = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|_| "Ошибка HTTP клиента")?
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
    if !response.status().is_success() {
        return Err("Spotify отклонил обмен кода".into());
    }
    let t: serde_json::Value = response.json().await.map_err(|_| "Ошибка ответа OAuth")?;
    t["refresh_token"]
        .as_str()
        .map(str::to_owned)
        .ok_or("Нет refresh token".into())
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
        assert!(callback("/callback?code=x&state=bad", "good").is_err());
        assert!(callback("/callback?error=access_denied&state=s", "s").is_err());
        assert_eq!(callback("/callback?code=x&state=s", "s").unwrap(), "x");
    }
}
