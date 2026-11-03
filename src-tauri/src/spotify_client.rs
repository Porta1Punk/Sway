use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{Duration, Instant};
#[derive(Debug, Serialize)]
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
    pub async fn refresh(&mut self, id: &str) -> Result<(), ApiError> {
        let refresh = entry()?
            .get_password()
            .map_err(|_| ApiError::new("auth", "Подключите Spotify"))?;
        let r = self
            .http
            .post("https://accounts.spotify.com/api/token")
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
                let wait = r
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(60)
                    .max(1);
                self.cooldown = Instant::now() + Duration::from_secs(wait);
                return Err(map_error(429, false, wait));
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
        if let Some(v) = t.refresh_token {
            entry()?
                .set_password(&v)
                .map_err(|_| ApiError::new("storage", "Не удалось сохранить токен"))?;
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
            let mut e = ApiError::new("rate", "Ожидание лимита Spotify");
            e.retry_after = Some(self.cooldown.duration_since(Instant::now()).as_secs() + 1);
            return Err(e);
        }
        if self.access.is_empty() || self.expires <= Instant::now() {
            self.refresh(id).await?;
        }
        for attempt in 0..2 {
            let mut req = self
                .http
                .request(method.clone(), format!("https://api.spotify.com/v1{path}"))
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
            let wait = r
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(60)
                .max(1);
            if status >= 400 {
                let raw = r.text().await.unwrap_or_default();
                let quota = raw.contains("QUOTA_EXCEEDED");
                if status == 429 {
                    self.cooldown = Instant::now()
                        + Duration::from_secs(if quota { wait.max(300) } else { wait });
                }
                return Err(map_error(status, quota, wait));
            }
            let bytes = r
                .bytes()
                .await
                .map_err(|_| ApiError::new("network", "Ошибка чтения ответа"))?;
            if bytes.is_empty() {
                return Ok(Value::Null);
            }
            return serde_json::from_slice(&bytes)
                .map_err(|_| ApiError::new("response", "Некорректный ответ Spotify"));
        }
        Err(ApiError::new("auth", "Повторите вход"))
    }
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
