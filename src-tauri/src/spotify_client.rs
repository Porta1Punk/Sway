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
    pub diagnostic: Option<Box<Diagnostic>>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub action: String,
    pub method: String,
    pub endpoint: String,
    pub status: Option<u16>,
    pub code: Option<String>,
    pub spotify_message: Option<String>,
    pub retry_after: Option<u64>,
    pub device_selected: bool,
}
impl ApiError {
    pub fn new(kind: &str, message: &str) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
            retry_after: None,
            diagnostic: None,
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
        400 => (
            "request",
            "Spotify отклонил параметры или состояние воспроизведения",
        ),
        411 => (
            "request",
            "Spotify требует Content-Length для команды (HTTP 411)",
        ),
        401 => ("auth", "Войдите в Spotify заново"),
        403 => (
            "forbidden",
            "Нет доступа: проверьте scopes, Dev Mode и возможности устройства",
        ),
        404 => ("device", "Откройте Spotify и начните воспроизведение"),
        429 if quota => ("quota", "Квота Spotify исчерпана"),
        429 => ("rate", "Лимит Spotify: запросы временно приостановлены"),
        500..=599 => ("server", "Ошибка сервера Spotify"),
        _ => ("http", "Неожиданный HTTP-ответ Spotify"),
    };
    let mut e = ApiError::new(k, m);
    if status == 429 {
        e.retry_after = Some(wait);
    }
    e
}
pub struct Client {
    diagnostics: std::sync::Mutex<Vec<Diagnostic>>,
    pub http: reqwest::Client,
    pub session: tokio::sync::Mutex<Session>,
    api_base: String,
    token_url: String,
    store: Box<dyn TokenStore>,
}
pub struct Session {
    token_version: u64,
    pub generation: u64,
    pub access: String,
    pub expires: Instant,
    pub cooldown: Instant,
    cooldown_error: Option<ApiError>,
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
            diagnostics: std::sync::Mutex::new(Vec::new()),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build()
                .expect("HTTP client"),
            session: tokio::sync::Mutex::new(Session {
                token_version: 0,
                generation: 0,
                access: String::new(),
                expires: Instant::now(),
                cooldown: Instant::now(),
                cooldown_error: None,
            }),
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
impl Session {
    pub fn clear_session(&mut self) {
        self.generation = self.generation.wrapping_add(1);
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
        let deadline = Instant::now() + Duration::from_secs(wait);
        if deadline < self.cooldown {
            if quota {
                self.cooldown_error = Some(map_error(
                    429,
                    true,
                    self.cooldown
                        .saturating_duration_since(Instant::now())
                        .as_secs()
                        + 1,
                ));
            }
            return check_cooldown(self).unwrap_err();
        }
        let quota = quota
            || self.cooldown > Instant::now()
                && self
                    .cooldown_error
                    .as_ref()
                    .is_some_and(|e| e.kind == "quota");
        self.cooldown = deadline;
        let e = map_error(429, quota, wait);
        self.cooldown_error = Some(e.clone());
        e
    }
}
impl Client {
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.diagnostics
            .lock()
            .map(|v| v.clone())
            .unwrap_or_default()
    }
    fn trace(
        &self,
        action: &str,
        method: &reqwest::Method,
        path: &str,
        status: Option<u16>,
        raw: &[u8],
        retry: Option<u64>,
    ) -> Diagnostic {
        let endpoint = path.split('?').next().unwrap_or("");
        let endpoint = if endpoint.starts_with("/playlists/") {
            "/playlists/:id/items"
        } else {
            endpoint
        };
        let parsed: Value = serde_json::from_slice(raw).unwrap_or(Value::Null);
        let reason = parsed["error"]["reason"]
            .as_str()
            .or_else(|| parsed["error"].as_str());
        let code = reason
            .filter(|s| {
                [
                    "NO_ACTIVE_DEVICE",
                    "PREMIUM_REQUIRED",
                    "RESTRICTION_VIOLATED",
                    "QUOTA_EXCEEDED",
                    "UNKNOWN",
                    "DEVICE_NOT_CONTROLLABLE",
                ]
                .contains(s)
            })
            .map(str::to_owned);
        let message = parsed["error"]["message"]
            .as_str()
            .or_else(|| std::str::from_utf8(raw).ok().map(str::trim))
            .filter(|s| {
                [
                    "Player command failed: No active device found",
                    "Player command failed: Restriction violated",
                    "Spotify is unavailable in this country",
                    "Permissions missing",
                    "Insufficient client scope",
                    "Premium required",
                    "Invalid request",
                    "Device not found",
                ]
                .contains(s)
            })
            .map(str::to_owned);
        let d = Diagnostic {
            action: action.into(),
            method: method.to_string(),
            endpoint: endpoint.into(),
            status,
            code,
            spotify_message: message,
            retry_after: retry,
            device_selected: url::form_urlencoded::parse(
                path.split_once('?')
                    .map(|(_, q)| q)
                    .unwrap_or("")
                    .as_bytes(),
            )
            .any(|(k, _)| k == "device_id"),
        };
        if let Ok(mut rows) = self.diagnostics.lock() {
            if rows.len() >= 32 {
                rows.remove(0);
            }
            rows.push(d.clone());
        }
        d
    }
    async fn refresh(&self, state: &mut Session, id: &str) -> Result<(), ApiError> {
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
            .map_err(|e| transport_error(&e))?;
        if !r.status().is_success() {
            if r.status().as_u16() == 429 {
                let headers = r.headers().clone();
                let raw = r.text().await.unwrap_or_default();
                return Err(state.limited(&headers, &raw));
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
        state.access = t.access_token;
        state.token_version = state.token_version.wrapping_add(1);
        state.expires = Instant::now()
            + Duration::from_secs(t.expires_in.saturating_sub(60).min(u32::MAX as u64));
        Ok(())
    }
    #[cfg(test)]
    async fn request(
        &self,
        id: &str,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, ApiError> {
        let epoch = self.session.lock().await.generation;
        self.request_named(epoch, id, method, path, body, "fixture")
            .await
    }
    pub async fn request_named(
        &self,
        epoch: u64,
        id: &str,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
        action: &str,
    ) -> Result<Value, ApiError> {
        let mut rejected = None;
        for attempt in 0..2 {
            let (token, version) = {
                let mut state = self.session.lock().await;
                check_epoch(&state, epoch)?;
                check_cooldown(&state)?;
                if state.access.is_empty()
                    || state.expires <= Instant::now()
                    || rejected == Some(state.token_version)
                {
                    self.refresh(&mut state, id).await?;
                }
                (state.access.clone(), state.token_version)
            };
            let mut request = self
                .http
                .request(method.clone(), format!("{}{path}", self.api_base))
                .bearer_auth(&token);
            if let Some(ref b) = body {
                request = request.json(b);
            } else if method == reqwest::Method::PUT || method == reqwest::Method::POST {
                // Spotify's edge may reject bodyless mutations with 411 unless length is explicit.
                request = request
                    .header(reqwest::header::CONTENT_LENGTH, "0")
                    .body(Vec::new());
            }
            // No session lock during ordinary Spotify HTTP, including response bodies.
            let response = request.send().await;
            let response = match response {
                Ok(r) => r,
                Err(err) => {
                    let state = self.session.lock().await;
                    check_epoch(&state, epoch)?;
                    let mut error = ApiError::new(
                        if err.is_timeout() {
                            "timeout"
                        } else {
                            "network"
                        },
                        if err.is_timeout() {
                            "Истекло время запроса Spotify"
                        } else {
                            "Нет связи с Spotify"
                        },
                    );
                    error.diagnostic =
                        Some(Box::new(self.trace(action, &method, path, None, &[], None)));
                    return Err(error);
                }
            };
            let status = response.status().as_u16();
            let headers = response.headers().clone();
            // Playback mutations acknowledge application by status, never by a JSON payload.
            // Do not wait for or decode a response body these endpoints do not promise.
            if method != reqwest::Method::GET && (200..300).contains(&status) {
                let state = self.session.lock().await;
                check_epoch(&state, epoch)?;
                self.trace(action, &method, path, Some(status), &[], None);
                return Ok(Value::Null);
            }
            let bytes = response.bytes().await;
            let mut state = self.session.lock().await;
            check_epoch(&state, epoch)?;
            let bytes = bytes.map_err(|e| {
                let mut error = transport_error(&e);
                error.diagnostic = Some(Box::new(self.trace(
                    action,
                    &method,
                    path,
                    Some(status),
                    &[],
                    None,
                )));
                error
            })?;
            let retry = headers
                .get("retry-after")
                .and_then(|h| h.to_str().ok())
                .map(retry_after);
            let diagnostic = self.trace(action, &method, path, Some(status), &bytes, retry);
            if status == 429 {
                let mut e = state.limited(&headers, &String::from_utf8_lossy(&bytes));
                e.diagnostic = Some(Box::new(diagnostic));
                return Err(e);
            }
            if status == 401 && attempt == 0 {
                rejected = Some(version);
                continue;
            }
            if !(200..300).contains(&status) {
                let mut e = map_error(status, false, 0);
                e.message = format!("{} (HTTP {status})", e.message);
                match (status, diagnostic.spotify_message.as_deref()) {
                    (403, Some("Spotify is unavailable in this country")) => {
                        e = ApiError::new("region","Spotify недоступен в текущей стране (HTTP 403). Проверьте регион аккаунта и подключения.");
                    }
                    (403, _) if path.starts_with("/me/playlists") => {
                        e = ApiError::new("playlist_access","Spotify запретил чтение плейлистов (HTTP 403). Повторно войдите и разрешите доступ к плейлистам.");
                    }
                    (403, _) if path.starts_with("/playlists/") => {
                        e = ApiError::new("playlist_items_access","Spotify ограничил доступ к трекам этого плейлиста (HTTP 403). Откройте его в Spotify.");
                    }
                    (_, Some(msg)) => e.message = format!("{} · {msg}", e.message),
                    _ => {}
                }
                e.diagnostic = Some(Box::new(diagnostic));
                return Err(e);
            }
            if status == 204 || bytes.is_empty() {
                return Ok(Value::Null);
            }
            let value: Value = serde_json::from_slice(&bytes).map_err(|_| {
                let mut e = ApiError::new("response", "Некорректный JSON в ответе GET Spotify");
                e.diagnostic = Some(Box::new(diagnostic.clone()));
                e
            })?;
            validate(path, &value).map_err(|mut e| {
                e.diagnostic = Some(Box::new(diagnostic));
                e
            })?;
            return Ok(value);
        }
        Err(ApiError::new("auth", "Повторите вход"))
    }
}
fn transport_error(e: &reqwest::Error) -> ApiError {
    ApiError::new(
        if e.is_timeout() { "timeout" } else { "network" },
        if e.is_timeout() {
            "Истекло время запроса Spotify"
        } else {
            "Нет связи с Spotify"
        },
    )
}
fn check_epoch(state: &Session, epoch: u64) -> Result<(), ApiError> {
    if state.generation != epoch {
        Err(ApiError::new("auth", "Сессия изменена"))
    } else {
        Ok(())
    }
}
fn check_cooldown(state: &Session) -> Result<(), ApiError> {
    if state.cooldown > Instant::now() {
        let mut e = state
            .cooldown_error
            .clone()
            .unwrap_or_else(|| map_error(429, false, 60));
        e.retry_after = Some(
            state
                .cooldown
                .saturating_duration_since(Instant::now())
                .as_secs()
                + 1,
        );
        Err(e)
    } else {
        Ok(())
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
            && (v["progress_ms"].is_null() || v["progress_ms"].is_u64())
            && (v["device"].is_null()
                || (v["device"]["name"].is_string()
                    && (v["device"]["volume_percent"].is_null()
                        || v["device"]["volume_percent"]
                            .as_u64()
                            .is_some_and(|n| n <= 100))))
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
        let path = u.path().trim_end_matches('/');
        let path = match path.strip_prefix("/intl-").and_then(|s| s.split_once('/')) {
            Some((locale, rest))
                if locale.len() == 2 && locale.bytes().all(|b| b.is_ascii_alphabetic()) =>
            {
                rest
            }
            _ => path.strip_prefix('/').unwrap_or(""),
        };
        path.strip_prefix("track/").unwrap_or("").to_string()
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
        assert_eq!(
            track_uri("https://open.spotify.com/intl-ru/track/1234567890123456789012/?si=abc")
                .unwrap(),
            "spotify:track:1234567890123456789012"
        );
        assert!(track_uri("spotify:track:1234567890123456789012").is_ok());
        assert!(track_uri("https://evil.com/track/1234567890123456789012").is_err());
        assert!(track_uri("spotify:album:123").is_err());
    }
}
