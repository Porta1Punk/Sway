#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod artwork;
mod auth;
mod media_signal;
mod settings;
mod spotify_client;
use serde_json::Value;
mod commands;
use spotify_client::{ApiError, Client};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, State,
};
struct Backend {
    effect_status: std::sync::Mutex<String>,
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
fn effects(w: &tauri::WebviewWindow, e: &str) -> String {
    frameless(w);
    let _ = window_vibrancy::clear_acrylic(w);
    let _ = window_vibrancy::clear_mica(w);
    let result = match e {
        "acrylic" => window_vibrancy::apply_acrylic(w, Some((15, 20, 30, 100))),
        "mica" => window_vibrancy::apply_mica(w, Some(true)),
        _ => return "plain".into(),
    };
    if result.is_ok() {
        e.into()
    } else {
        let _ = window_vibrancy::clear_acrylic(w);
        let _ = window_vibrancy::clear_mica(w);
        "plain".into()
    }
}
#[cfg(target_os = "windows")]
fn set_taskbar_icon(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn LoadIconW(instance: isize, name: *const u16) -> isize;
        fn SendMessageW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> isize;
    }
    const WM_SETICON: u32 = 0x80;
    const ICON_BIG: usize = 1;
    // Tauri embeds the ICO as resource 32512. LoadIconW returns a shared
    // handle owned by the module for the lifetime of the application.
    const APP_ICON: *const u16 = 32512usize as *const u16;
    let hwnd = window.hwnd()?;
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        if module != 0 {
            let icon = LoadIconW(module, APP_ICON);
            if icon != 0 {
                SendMessageW(hwnd.0 as isize, WM_SETICON, ICON_BIG, icon);
            }
        }
    }
    Ok(())
}
fn frameless(w: &tauri::WebviewWindow) {
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = w.hwnd() {
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: isize,
                attribute: u32,
                value: *const std::ffi::c_void,
                size: u32,
            ) -> i32;
        }
        let corner = 2u32;
        let border = 0xfffffffeu32;
        // Windows 11: preserve rounded corners while suppressing the DWM border.
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd.0 as isize, 33, (&corner as *const u32).cast(), 4);
            let _ = DwmSetWindowAttribute(hwnd.0 as isize, 34, (&border as *const u32).cast(), 4);
        }
    }
}
#[tauri::command]
fn get_effect_status(state: State<Backend>) -> String {
    state
        .effect_status
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "plain".into())
}
#[tauri::command]
fn preview_effect(
    app: tauri::AppHandle,
    state: State<Backend>,
    effect: String,
) -> Result<String, String> {
    if !["plain", "acrylic", "mica"].contains(&effect.as_str()) {
        return Err("Некорректный эффект".into());
    }
    let w = app.get_webview_window("main").ok_or("Нет окна")?;
    let actual = effects(&w, &effect);
    *state.effect_status.lock().map_err(|_| "Ошибка эффекта")? = actual.clone();
    Ok(actual)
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
        let actual = effects(&w, &next.effect);
        if let Ok(mut status) = state.effect_status.lock() {
            *status = actual.clone();
        }
        let _ = app.emit("effect-status", actual);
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
    let session = state.client.session.lock().await;
    let epoch = session.generation;
    let id = lock_settings(&state)?.client_id;
    drop(session);
    if id.is_empty() {
        return Err(ApiError::new("auth", "Подключите Spotify"));
    }
    if action == "playlist_items" {
        let playlist_id = a["id"].as_str().unwrap_or("");
        if playlist_id.len() != 22 || !playlist_id.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err(ApiError::new("input", "Некорректный playlist ID"));
        }
        let offset = a["offset"].as_u64().unwrap_or(0);
        return state
            .client
            .request_named(
                epoch,
                &id,
                reqwest::Method::GET,
                &format!("/playlists/{playlist_id}/items?limit=20&offset={offset}"),
                None,
                &action,
            )
            .await;
    }
    let (method, path, body) = commands::build(&action, &a)?;
    state
        .client
        .request_named(epoch, &id, method, &path, body, &action)
        .await
}
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    let u = url::Url::parse(&url).map_err(|_| "Некорректная ссылка")?;
    if !(u.scheme() == "https"
        && [Some("open.spotify.com"), Some("developer.spotify.com")].contains(&u.host_str())
        || url == "spotify:"
        || url == "https://support.spotify.com/article/country-region-settings/")
    {
        return Err("Ссылка не разрешена".into());
    }
    open::that(url).map_err(|_| "Не удалось открыть ссылку".into())
}
#[tauri::command]
fn get_diagnostics(state: State<Backend>) -> Vec<spotify_client::Diagnostic> {
    state.client.diagnostics()
}
#[tauri::command]
fn get_media_status(state: State<media_signal::Watcher>) -> String {
    state.status()
}
fn toggle_window(w: &tauri::WebviewWindow) {
    if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
        let _ = w.hide();
    } else {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(tauri_plugin_window_state::StateFlags::POSITION)
                .build(),
        )
        .setup(|app| {
            let s = settings::load(app.handle());
            let w = app.get_webview_window("main").ok_or("Нет окна")?;
            w.set_always_on_top(s.pinned)?;
            let actual_effect = effects(&w, &s.effect);
            if w.current_monitor()?.is_none() {
                w.center()?;
            }
            if s.start_hidden && !s.client_id.is_empty() {
                w.hide()?;
            }
            app.manage(Backend {
                effect_status: std::sync::Mutex::new(actual_effect),
                client: Client::default(),
                settings: std::sync::Mutex::new(s),
                auth_cancel: std::sync::Mutex::new(None),
            });
            app.manage(media_signal::start(app.handle().clone()));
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
            let icon = app
                .default_window_icon()
                .ok_or("Нет иконки приложения")?
                .clone();
            w.set_icon(icon.clone())?;
            #[cfg(target_os = "windows")]
            set_taskbar_icon(&w)?;
            TrayIconBuilder::new()
                .icon(icon)
                .tooltip("Sway")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(w) = tray.app_handle().get_webview_window("main") {
                            toggle_window(&w);
                        }
                    }
                })
                .on_menu_event(|app, e| {
                    if let Some(w) = app.get_webview_window("main") {
                        match e.id.as_ref() {
                            "show" => toggle_window(&w),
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
            artwork::cover_bytes,
            get_settings,
            get_effect_status,
            preview_effect,
            save_settings,
            login,
            cancel_login,
            disconnect,
            spotify,
            get_diagnostics,
            get_media_status,
            open_link
        ])
        .build(tauri::generate_context!())
        .expect("Sway runtime")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<media_signal::Watcher>().stop();
            }
        });
}
