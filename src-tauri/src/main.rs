#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod auth;
mod playlists;
mod settings;
mod spotify_client;
use serde_json::{json, Value};
use spotify_client::{ApiError, Client};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, State,
};
struct Backend {
    client: tokio::sync::Mutex<Client>,
    settings: std::sync::Mutex<settings::Settings>,
}
fn lock_settings(s: &Backend) -> Result<settings::Settings, String> {
    s.settings
        .lock()
        .map(|s| s.clone())
        .map_err(|_| "Ошибка настроек".into())
}
#[tauri::command]
fn get_settings(state: State<Backend>) -> Result<settings::Settings, String> {
    lock_settings(&state)
}
fn effects(w: &tauri::WebviewWindow, e: &str) {
    let _ = window_vibrancy::clear_acrylic(w);
    let _ = window_vibrancy::clear_mica(w);
    match e {
        "acrylic" => {
            let _ = window_vibrancy::apply_acrylic(w, Some((20, 23, 29, 190)));
        }
        "mica" => {
            let _ = window_vibrancy::apply_mica(w, Some(true));
        }
        _ => {}
    }
}
#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    state: State<Backend>,
    mut value: settings::Settings,
) -> Result<(), String> {
    value.opacity = value.opacity.clamp(0.7, 1.0);
    if !["acrylic", "mica", "plain"].contains(&value.effect.as_str()) {
        return Err("Неизвестный эффект".into());
    }
    settings::save(&app, &value)?;
    if let Some(w) = app.get_webview_window("main") {
        w.set_always_on_top(value.pinned)
            .map_err(|e| e.to_string())?;
        effects(&w, &value.effect);
    }
    *state.settings.lock().map_err(|_| "Ошибка настроек")? = value;
    Ok(())
}
#[tauri::command]
async fn login(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    client_id: String,
) -> Result<(), String> {
    if client_id.len() != 32 || !client_id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Client ID должен содержать 32 шестнадцатеричных символа".into());
    }
    let mut c = state.client.lock().await;
    let token = auth::authorize(&client_id).await?;
    spotify_client::entry()?
        .set_password(&token)
        .map_err(|_| "Не удалось сохранить токен в Windows")?;
    let mut s = lock_settings(&state)?;
    s.client_id = client_id;
    settings::save(&app, &s)?;
    *state.settings.lock().map_err(|_| "Ошибка настроек")? = s;
    c.access.clear();
    Ok(())
}
#[tauri::command]
async fn disconnect(app: tauri::AppHandle, state: State<'_, Backend>) -> Result<(), String> {
    let mut c = state.client.lock().await;
    match spotify_client::entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(_) => return Err("Не удалось удалить токен".into()),
    };
    c.access.clear();
    let mut s = lock_settings(&state)?;
    s.client_id.clear();
    settings::save(&app, &s)?;
    *state.settings.lock().map_err(|_| "Ошибка настроек")? = s;
    Ok(())
}
#[tauri::command]
async fn spotify(
    state: State<'_, Backend>,
    action: String,
    arg: Option<Value>,
) -> Result<Value, ApiError> {
    let id = lock_settings(&state)?.client_id;
    let a = arg.unwrap_or(Value::Null);
    if action == "playlist_items" {
        let playlist_id = a["id"].as_str().unwrap_or("");
        if playlist_id.len() != 22 || !playlist_id.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err(ApiError::new("input", "Некорректный playlist ID"));
        }
        let mut client = state.client.lock().await;
        let metadata = client
            .request(
                &id,
                reqwest::Method::GET,
                &format!("/playlists/{playlist_id}"),
                None,
            )
            .await?;
        if !playlists::can_read(&metadata) {
            return Err(ApiError::new(
                "forbidden",
                "Содержимое этого плейлиста недоступно через API. Откройте его в Spotify.",
            ));
        }
        let offset = a["offset"].as_u64().unwrap_or(0).min(10000);
        return client
            .request(
                &id,
                reqwest::Method::GET,
                &format!("/playlists/{playlist_id}/items?limit=20&offset={offset}"),
                None,
            )
            .await;
    }
    let (method, path, body) = match action.as_str() {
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
                a["offset"].as_u64().unwrap_or(0).min(10000)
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
                a["value"].as_u64().unwrap_or(0).min(100)
            ),
            None,
        ),
        "shuffle" => (
            "PUT",
            format!(
                "/me/player/shuffle?state={}",
                a["value"].as_bool().unwrap_or(false)
            ),
            None,
        ),
        "repeat" => {
            let v = a["value"].as_str().unwrap_or("off");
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
            (
                "PUT",
                "/me/player/play".into(),
                Some(json!({"context_uri":uri})),
            )
        }
        _ => return Err(ApiError::new("input", "Неизвестная команда")),
    };
    state
        .client
        .lock()
        .await
        .request(
            &id,
            reqwest::Method::from_bytes(method.as_bytes())
                .map_err(|_| ApiError::new("input", "Метод"))?,
            &path,
            body,
        )
        .await
}
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    let u = url::Url::parse(&url).map_err(|_| "Некорректная ссылка")?;
    if !(u.scheme() == "https"
        && [Some("open.spotify.com"), Some("developer.spotify.com")].contains(&u.host_str())
        || url == "spotify:")
    {
        return Err("Ссылка не разрешена".into());
    }
    open::that(url).map_err(|_| "Не удалось открыть ссылку".into())
}
fn main() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(tauri_plugin_window_state::StateFlags::POSITION)
                .build(),
        )
        .setup(|app| {
            let s = settings::load(app.handle());
            let w = app.get_webview_window("main").ok_or("Нет окна")?;
            w.set_always_on_top(s.pinned)?;
            effects(&w, &s.effect);
            if w.current_monitor()?.is_none() {
                w.center()?;
            }
            if s.start_hidden {
                w.hide()?;
            }
            app.manage(Backend {
                client: tokio::sync::Mutex::new(Client::default()),
                settings: std::sync::Mutex::new(s),
            });
            let show = MenuItem::with_id(app, "show", "Показать / скрыть", true, None::<&str>)?;
            let pin = MenuItem::with_id(
                app,
                "pin",
                "Поверх всех окон: переключить",
                true,
                None::<&str>,
            )?;
            let exit = MenuItem::with_id(app, "exit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &pin, &exit])?;
            let mut pixels = vec![0u8; 32 * 32 * 4];
            for y in 0..32 {
                for x in 0..32 {
                    let i = (y * 32 + x) * 4;
                    let lit = (x as f64 - 16.0 - (y as f64 / 5.0).sin() * 7.0).abs() < 3.0;
                    pixels[i..i + 4].copy_from_slice(if lit {
                        &[200, 215, 241, 255]
                    } else {
                        &[30, 34, 43, 255]
                    });
                }
            }
            TrayIconBuilder::new()
                .icon(tauri::image::Image::new_owned(pixels, 32, 32))
                .tooltip("Sway")
                .menu(&menu)
                .on_menu_event(|app, e| {
                    if let Some(w) = app.get_webview_window("main") {
                        match e.id.as_ref() {
                            "show" => {
                                if w.is_visible().unwrap_or(false) {
                                    let _ = w.hide();
                                } else {
                                    let _ = w.show();
                                    let _ = w.set_focus();
                                }
                            }
                            "pin" => {
                                let state = app.state::<Backend>();
                                if let Ok(mut s) = state.settings.lock() {
                                    s.pinned = !s.pinned;
                                    let _ = w.set_always_on_top(s.pinned);
                                    let _ = settings::save(app, &s);
                                };
                            }
                            "exit" => app.exit(0),
                            _ => {}
                        }
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            login,
            disconnect,
            spotify,
            open_link
        ])
        .run(tauri::generate_context!())
        .expect("Sway runtime");
}
