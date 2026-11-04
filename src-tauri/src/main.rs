#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod auth;
mod settings;
mod spotify_client;
use serde_json::{json, Value};
use spotify_client::{ApiError, Client};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, State,
};
struct Backend {
    auth_cancel: std::sync::Mutex<Option<tokio::sync::watch::Sender<bool>>>,
    client: Client,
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
fn apply_settings(
    app: &tauri::AppHandle,
    state: &Backend,
    patch: settings::Patch,
) -> Result<settings::Settings, String> {
    update_settings(app, state, |old| settings::patched(old, patch))
}
fn update_settings<F: FnOnce(&settings::Settings) -> Result<settings::Settings, String>>(
    app: &tauri::AppHandle,
    state: &Backend,
    build: F,
) -> Result<settings::Settings, String> {
    let mut guard = state.settings.lock().map_err(|_| "Ошибка настроек")?;
    let next = build(&guard)?;
    let w = app.get_webview_window("main").ok_or("Нет окна")?;
    let effect_changed = next.effect != guard.effect;
    settings::commit(
        &mut guard,
        next.clone(),
        |pin| w.set_always_on_top(pin).map_err(|e| e.to_string()),
        |value| settings::save(app, value),
    )?;
    if effect_changed {
        effects(&w, &next.effect);
    }
    let _ = app.emit("settings-changed", &next);
    Ok(next)
}
#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    state: State<Backend>,
    value: settings::Patch,
) -> Result<settings::Settings, String> {
    apply_settings(&app, &state, value)
}
#[tauri::command]
fn cancel_login(state: State<Backend>) -> Result<(), String> {
    if let Some(tx) = state
        .auth_cancel
        .lock()
        .map_err(|_| "Ошибка авторизации")?
        .as_ref()
    {
        let _ = tx.send(true);
    }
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
    let (tx, rx) = tokio::sync::watch::channel(false);
    {
        let mut pending = state.auth_cancel.lock().map_err(|_| "Ошибка авторизации")?;
        if pending.is_some() {
            return Err("Вход уже выполняется".into());
        }
        *pending = Some(tx);
    }
    let mut c = state.client.session.lock().await;
    let result = auth::authorize(&client_id, rx, |token| {
        let mut guard = state.settings.lock().map_err(|_| "Ошибка настроек")?;
        let mut next = guard.clone();
        next.client_id = client_id.clone();
        next.revision = next.revision.saturating_add(1);
        let entry = spotify_client::entry()?;
        let previous = match entry.get_password() {
            Ok(v) => Some(v),
            Err(keyring::Error::NoEntry) => None,
            Err(_) => return Err("Не удалось прочитать credential".into()),
        };
        entry
            .set_password(token)
            .map_err(|_| "Не удалось сохранить токен в Windows")?;
        if let Err(e) = settings::save(&app, &next) {
            match previous {
                Some(old) => {
                    entry
                        .set_password(&old)
                        .map_err(|_| "Ошибка восстановления credential")?;
                }
                None => {
                    entry
                        .delete_credential()
                        .map_err(|_| "Ошибка очистки credential")?;
                }
            }
            return Err(e);
        }
        *guard = next.clone();
        c.clear_session();
        let _ = app.emit("settings-changed", &next);
        Ok(())
    })
    .await;
    *state.auth_cancel.lock().map_err(|_| "Ошибка авторизации")? = None;
    result
}
#[tauri::command]
async fn disconnect(app: tauri::AppHandle, state: State<'_, Backend>) -> Result<(), String> {
    let mut c = state.client.session.lock().await;
    let mut guard = state.settings.lock().map_err(|_| "Ошибка настроек")?;
    let entry = spotify_client::entry()?;
    let previous = match entry.get_password() {
        Ok(v) => Some(v),
        Err(keyring::Error::NoEntry) => None,
        Err(_) => return Err("Не удалось прочитать credential".into()),
    };
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(_) => return Err("Не удалось удалить токен".into()),
    };
    let mut s = guard.clone();
    s.client_id.clear();
    s.revision = s.revision.saturating_add(1);
    if let Err(e) = settings::save(&app, &s) {
        if let Some(old) = previous {
            entry
                .set_password(&old)
                .map_err(|_| "Не удалось восстановить credential")?;
        }
        return Err(e);
    }
    c.clear_session();
    *guard = s.clone();
    let _ = app.emit("settings-changed", &s);
    Ok(())
}
#[tauri::command]
async fn spotify(
    state: State<'_, Backend>,
    action: String,
    arg: Option<Value>,
) -> Result<Value, ApiError> {
    let a = arg.unwrap_or(Value::Null);
    if action == "playlist_items" {
        let playlist_id = a["id"].as_str().unwrap_or("");
        if playlist_id.len() != 22 || !playlist_id.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err(ApiError::new("input", "Некорректный playlist ID"));
        }
        let session = state.client.session.lock().await;
        let epoch = session.generation;
        let id = lock_settings(&state)?.client_id;
        drop(session);
        let offset = a["offset"].as_u64().unwrap_or(0);
        return state
            .client
            .request_in_session(
                epoch,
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
    let session = state.client.session.lock().await;
    let epoch = session.generation;
    let id = lock_settings(&state)?.client_id;
    drop(session);
    if id.is_empty() {
        return Err(ApiError::new("auth", "Подключите Spotify"));
    }
    state
        .client
        .request_in_session(
            epoch,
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
                client: Client::default(),
                settings: std::sync::Mutex::new(s),
                auth_cancel: std::sync::Mutex::new(None),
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
                                let result = update_settings(app, &state, |s| {
                                    settings::patched(
                                        s,
                                        settings::Patch {
                                            pinned: Some(!s.pinned),
                                            ..Default::default()
                                        },
                                    )
                                });
                                if let Err(e) = result {
                                    let _ = app.emit("settings-error", e);
                                }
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
            cancel_login,
            disconnect,
            spotify,
            open_link
        ])
        .run(tauri::generate_context!())
        .expect("Sway runtime");
}
