use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{Duration, Instant};
#[cfg(test)]
#[path = "spotify_client_tests.rs"]
mod integration_tests;
#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub kind: String,
    pub message: String,
    pub retry_after: Option<u64>,
}
impl ApiError {
    pub fn new(kind: &str, message: &str) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
            retry_after: None,
        }
    }
}
impl From<String> for ApiError {
    fn from(s: String) -> Self {
        Self::new("local", &s)
    }
}
pub fn map_error(status: u16, quota: bool, wait: u64) -> ApiError {
    let (k, m) = match status {
        401 => ("auth", "Войдите в Spotify заново"),
        403 => (
            "forbidden",
            "Нет доступа: проверьте scopes, Dev Mode и возможности устройства",
        ),
        404 => ("device", "Откройте Spotify и начните воспроизведение"),
        429 if quota => ("quota", "Квота Spotify исчерпана"),
        429 => ("rate", "Лимит Spotify: запросы временно приостановлены"),
        _ => ("network", "Spotify временно недоступен"),
    };
    let mut e = ApiError::new(k, m);
    if status == 429 {
        e.retry_after = Some(wait);
    }
    e
}
pub struct Client {
    pub http: reqwest::Client,
    pub access: String,
    pub expires: Instant,
    pub cooldown: Instant,
    cooldown_error: Option<ApiError>,
    api_base: String,
    token_url: String,
    store: Box<dyn TokenStore>,
}
pub trait TokenStore: Send + Sync {
    fn read(&self) -> Result<String, ApiError>;
    fn write(&self, token: &str) -> Result<(), ApiError>;
}
struct WindowsStore;
impl TokenStore for WindowsStore {
    fn read(&self) -> Result<String, ApiError> {
        entry()?
            .get_password()
            .map_err(|_| ApiError::new("auth", "Подключите Spotify"))
    }
    fn write(&self, token: &str) -> Result<(), ApiError> {
        entry()?
            .set_password(token)
            .map_err(|_| ApiError::new("storage", "Не удалось сохранить токен"))
    }
}
impl Default for Client {
    fn default() -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build()
                .expect("HTTP client"),
            access: String::new(),
            expires: Instant::now(),
            cooldown: Instant::now(),
            cooldown_error: None,
            api_base: "https://api.spotify.com/v1".into(),
            token_url: "https://accounts.spotify.com/api/token".into(),
            store: Box::new(WindowsStore),
        }
    }
}
pub fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("Sway", "spotify-refresh")
        .map_err(|_| "Хранилище Windows недоступно".into())
}
#[derive(Deserialize)]
struct Token {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}
impl Client {
    pub fn clear_session(&mut self) {
        self.access.clear();
        self.expires = Instant::now();
        self.cooldown = Instant::now();
        self.cooldown_error = None;
    }
    fn limited(&mut self, headers: &reqwest::header::HeaderMap, raw: &str) -> ApiError {
        let wait = headers
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(retry_after)
            .unwrap_or(60);
        let quota = raw.contains("QUOTA_EXCEEDED");
        let wait = if quota { wait.max(300) } else { wait };
        self.cooldown = Instant::now() + Duration::from_secs(wait);
        let e = map_error(429, quota, wait);
        self.cooldown_error = Some(e.clone());
        e
    }
    pub async fn refresh(&mut self, id: &str) -> Result<(), ApiError> {
        let refresh = self.store.read()?;
        let r = self
            .http
            .post(&self.token_url)
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", &refresh),
                ("client_id", id),
            ])
            .send()
            .await
            .map_err(|_| ApiError::new("network", "Нет связи с Spotify"))?;
        if !r.status().is_success() {
            if r.status().as_u16() == 429 {
                let headers = r.headers().clone();
                let raw = r.text().await.unwrap_or_default();
                return Err(self.limited(&headers, &raw));
            }
            if r.status().as_u16() == 400 {
                return Err(ApiError::new(
                    "auth",
                    "Сессия истекла. Отключите аккаунт в настройках и войдите снова.",
                ));
            }
            return Err(map_error(r.status().as_u16(), false, 60));
        }
        let t: Token = r
            .json()
            .await
            .map_err(|_| ApiError::new("response", "Некорректный ответ OAuth"))?;
        if t.access_token.is_empty() || t.expires_in == 0 {
            return Err(ApiError::new("response", "Некорректный ответ OAuth"));
        }
        if let Some(v) = t.refresh_token {
            if v.is_empty() {
                return Err(ApiError::new("response", "Пустой refresh token"));
            }
            self.store.write(&v)?;
        }
        self.access = t.access_token;
        self.expires = Instant::now() + Duration::from_secs(t.expires_in.saturating_sub(60));
        Ok(())
    }
    pub async fn request(
        &mut self,
        id: &str,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, ApiError> {
        if self.cooldown > Instant::now() {
            let mut e = self
                .cooldown_error
                .clone()
                .unwrap_or_else(|| ApiError::new("rate", "Ожидание лимита Spotify"));
            e.retry_after = Some(
                self.cooldown
                    .saturating_duration_since(Instant::now())
                    .as_secs()
                    + 1,
            );
            return Err(e);
        }
        if self.access.is_empty() || self.expires <= Instant::now() {
            self.refresh(id).await?;
        }
        for attempt in 0..2 {
            let mut req = self
                .http
                .request(method.clone(), format!("{}{path}", self.api_base))
                .bearer_auth(&self.access);
            if let Some(ref b) = body {
                req = req.json(b);
            }
            let r = req
                .send()
                .await
                .map_err(|_| ApiError::new("network", "Нет связи с Spotify"))?;
            let status = r.status().as_u16();
            if status == 401 && attempt == 0 {
                self.refresh(id).await?;
                continue;
            }
            if status == 204 {
                return Ok(Value::Null);
            }
            if status >= 400 {
                let headers = r.headers().clone();
                let raw = r.text().await.unwrap_or_default();
                if status == 429 {
                    return Err(self.limited(&headers, &raw));
                }
                return Err(map_error(status, false, 0));
            }
            let bytes = r
                .bytes()
                .await
                .map_err(|_| ApiError::new("network", "Ошибка чтения ответа"))?;
            if bytes.is_empty() {
                return Ok(Value::Null);
            }
            let value: Value = serde_json::from_slice(&bytes)
                .map_err(|_| ApiError::new("response", "Некорректный ответ Spotify"))?;
            validate(path, &value)?;
            return Ok(value);
        }
        Err(ApiError::new("auth", "Повторите вход"))
    }
}
fn retry_after(value: &str) -> u64 {
    value
        .parse::<u64>()
        .ok()
        .or_else(|| {
            httpdate::parse_http_date(value).ok().map(|t| {
                t.duration_since(std::time::SystemTime::now())
                    .unwrap_or_default()
                    .as_secs()
                    + 1
            })
        })
        .unwrap_or(60)
        .clamp(1, u32::MAX as u64)
}
fn validate(path: &str, v: &Value) -> Result<(), ApiError> {
    let ok = if path.starts_with("/me/player?") {
        v.is_object()
            && v["is_playing"].is_boolean()
            && (v["item"].is_null() || valid_item(&v["item"]))
    } else if path == "/me/player/queue" {
        v["queue"]
            .as_array()
            .is_some_and(|items| items.iter().all(valid_item))
    } else if path.starts_with("/me/playlists?") {
        v["items"].as_array().is_some_and(|items| {
            items.iter().all(|i| {
                i["name"].is_string()
                    && i["uri"].is_string()
                    && i["external_urls"]["spotify"].is_string()
            })
        }) && (v["next"].is_null() || v["next"].is_string())
    } else if path.contains("/items?") {
        v["items"].as_array().is_some_and(|items| {
            items.iter().all(|row| {
                row.is_object()
                    && (row["item"].is_null() || valid_item(&row["item"]))
                    && (row["track"].is_null() || valid_item(&row["track"]))
            })
        }) && (v["next"].is_null() || v["next"].is_string())
    } else {
        true
    };
    if ok {
        Ok(())
    } else {
        Err(ApiError::new(
            "response",
            "Неожиданная схема ответа Spotify",
        ))
    }
}
fn valid_item(v: &Value) -> bool {
    v["name"].is_string()
        && v["duration_ms"].is_u64()
        && (v["artists"].is_null()
            || v["artists"]
                .as_array()
                .is_some_and(|a| a.iter().all(|i| i["name"].is_string())))
}
pub fn track_uri(input: &str) -> Result<String, ApiError> {
    let id = if let Some(v) = input.trim().strip_prefix("spotify:track:") {
        v.to_string()
    } else {
        let u = url::Url::parse(input.trim())
            .map_err(|_| ApiError::new("input", "Вставьте Spotify track URI или ссылку"))?;
        if u.scheme() != "https" || u.host_str() != Some("open.spotify.com") {
            return Err(ApiError::new(
                "input",
                "Нужна ссылка open.spotify.com/track/…",
            ));
        }
        u.path().strip_prefix("/track/").unwrap_or("").to_string()
    };
    if id.len() != 22 || !id.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::new("input", "Некорректный ID трека"));
    }
    Ok(format!("spotify:track:{id}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn errors() {
        assert_eq!(map_error(429, true, 12).kind, "quota");
        assert_eq!(map_error(429, false, 12).retry_after, Some(12));
        assert_eq!(map_error(403, false, 0).kind, "forbidden");
    }
    #[test]
    fn uri() {
        assert!(track_uri("spotify:track:1234567890123456789012").is_ok());
        assert!(track_uri("https://evil.com/track/1234567890123456789012").is_err());
        assert!(track_uri("spotify:album:123").is_err());
    }
}
