use serde::{Deserialize, Serialize};
use std::io::Write;
use tauri::Manager;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub client_id: String,
    pub pinned: bool,
    pub effect: String,
    pub theme: String,
    pub opacity: f64,
    pub start_hidden: bool,
    pub revision: u64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            pinned: false,
            effect: "acrylic".into(),
            theme: "auto".into(),
            opacity: 0.88,
            start_hidden: false,
            revision: 0,
        }
    }
}
pub fn load(app: &tauri::AppHandle) -> Settings {
    path(app).map(|p| load_path(&p)).unwrap_or_default()
}
fn valid_theme(theme: &str) -> bool {
    matches!(
        theme,
        "auto"
            | "midnight"
            | "ocean"
            | "forest"
            | "plum"
            | "rose"
            | "sunset"
            | "coffee"
            | "graphite"
            | "ink"
    )
}
fn load_path(p: &std::path::Path) -> Settings {
    let Ok(bytes) = std::fs::read(p) else {
        return Settings::default();
    };
    let mut s: Settings = serde_json::from_slice(&bytes)
        .or_else(|_| {
            let backup = std::fs::read(p.with_extension("json.bak")).unwrap_or_default();
            serde_json::from_slice(&backup)
        })
        .unwrap_or_default();
    if !valid_theme(&s.theme) {
        s.theme = "auto".into();
    }
    if !(0.7..=1.0).contains(&s.opacity) {
        s.opacity = Settings::default().opacity;
    }
    if !["acrylic", "mica", "plain"].contains(&s.effect.as_str()) {
        s.effect = "plain".into();
    }
    if s.client_id.len() != 32 || !s.client_id.bytes().all(|b| b.is_ascii_hexdigit()) {
        s.client_id.clear();
    }
    s
}
fn path(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|p| p.join("settings.json"))
}
pub fn save(app: &tauri::AppHandle, s: &Settings) -> Result<(), String> {
    let p = path(app).ok_or("Нет каталога настроек")?;
    save_path(&p, s)
}
fn save_path(p: &std::path::Path, s: &Settings) -> Result<(), String> {
    write_atomic(p, s)?;
    // A failed backup must never roll back an already committed login.
    let backup = p.with_extension("json.bak");
    if write_atomic(&backup, s).is_err() {
        let _ = std::fs::remove_file(backup);
    }
    Ok(())
}
fn write_atomic(p: &std::path::Path, s: &Settings) -> Result<(), String> {
    let parent = p.parent().ok_or("Нет каталога")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    tmp.write_all(&serde_json::to_vec(s).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    tmp.as_file().sync_all().map_err(|e| e.to_string())?;
    tmp.persist(p).map_err(|e| e.to_string())?;
    Ok(())
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    pub pinned: Option<bool>,
    pub effect: Option<String>,
    pub theme: Option<String>,
    pub opacity: Option<f64>,
    pub start_hidden: Option<bool>,
}
pub fn patched(old: &Settings, p: Patch) -> Result<Settings, String> {
    let mut s = old.clone();
    if let Some(theme) = p.theme {
        if !valid_theme(&theme) {
            return Err("Неизвестная тема".into());
        }
        s.theme = theme;
    }
    if let Some(v) = p.pinned {
        s.pinned = v;
    }
    if let Some(v) = p.effect {
        s.effect = v;
    }
    if let Some(v) = p.opacity {
        s.opacity = v;
    }
    if let Some(v) = p.start_hidden {
        s.start_hidden = v;
    }
    if !s.opacity.is_finite()
        || !(0.7..=1.0).contains(&s.opacity)
        || !["acrylic", "mica", "plain"].contains(&s.effect.as_str())
    {
        return Err("Некорректные настройки".into());
    }
    s.revision = old.revision.saturating_add(1);
    Ok(s)
}
pub fn commit<F: FnMut(bool) -> Result<(), String>, P: FnOnce(&Settings) -> Result<(), String>>(
    old: &mut Settings,
    next: Settings,
    mut apply_pin: F,
    persist: P,
) -> Result<(), String> {
    apply_pin(next.pinned)?;
    if let Err(e) = persist(&next) {
        return match apply_pin(old.pinned) {
            Ok(()) => Err(e),
            Err(rollback) => Err(format!("{e}; ошибка восстановления окна: {rollback}")),
        };
    }
    *old = next;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_settings_keep_their_effect_and_gain_album_theme() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        std::fs::write(&file, br#"{"effect":"mica","opacity":0.95}"#).unwrap();
        let old = load_path(&file);
        assert_eq!(old.theme, "auto");
        let selected = patched(
            &old,
            Patch {
                theme: Some("forest".into()),
                ..Default::default()
            },
        )
        .unwrap();
        save_path(&file, &selected).unwrap();
        let saved = load_path(&file);
        assert_eq!(saved.theme, "forest");
        assert_eq!(saved.effect, "mica");
        assert_eq!(saved.opacity, 0.95);
        assert!(patched(
            &saved,
            Patch {
                theme: Some("bad".into()),
                ..Default::default()
            }
        )
        .is_err());
    }
    #[test]
    fn restores_latest_settings_after_corruption_but_respects_reset() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        let s = Settings {
            pinned: true,
            client_id: "a".repeat(32),
            ..Default::default()
        };
        save_path(&p, &s).unwrap();
        std::fs::write(&p, b"{").unwrap();
        assert_eq!(load_path(&p).client_id, s.client_id);
        save_path(&p, &Settings::default()).unwrap();
        std::fs::write(&p, b"{").unwrap();
        assert!(load_path(&p).client_id.is_empty());
        std::fs::write(&p, br#"{"opacity":0,"client_id":"bad","effect":"bad"}"#).unwrap();
        let restored = load_path(&p);
        assert_eq!(restored.opacity, 0.88);
        assert_eq!(restored.effect, "plain");
        assert!(restored.client_id.is_empty());
        std::fs::remove_file(&p).unwrap();
        assert!(!load_path(&p).pinned);
    }
    #[test]
    fn failed_save_restores_window_without_changing_confirmed_settings() {
        let mut old = Settings::default();
        let next = patched(
            &old,
            Patch {
                pinned: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        let window = std::cell::Cell::new(false);
        assert!(commit(
            &mut old,
            next,
            |p| {
                window.set(p);
                Ok(())
            },
            |_| Err("disk full".into())
        )
        .is_err());
        assert!(!old.pinned);
        assert_eq!(old.revision, 0);
        assert!(!window.get());
    }
    #[test]
    fn failed_window_update_does_not_write_settings() {
        let mut old = Settings::default();
        let next = patched(
            &old,
            Patch {
                pinned: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        let wrote = std::cell::Cell::new(false);
        assert!(commit(
            &mut old,
            next,
            |_| Err("window error".into()),
            |_| {
                wrote.set(true);
                Ok(())
            }
        )
        .is_err());
        assert!(!wrote.get());
        assert!(!old.pinned);
    }
    #[test]
    fn atomic_replace_and_failure() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        save_path(&p, &Settings::default()).unwrap();
        let s = patched(
            &Settings::default(),
            Patch {
                pinned: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        save_path(&p, &s).unwrap();
        let read: Settings = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
        assert!(read.pinned);
        assert!(save_path(&p.join("invalid"), &s).is_err());
        assert!(
            serde_json::from_slice::<Settings>(&std::fs::read(p).unwrap())
                .unwrap()
                .pinned
        );
    }
    #[test]
    fn patch_preserves_account_and_rejects_invalid() {
        let s = Settings {
            client_id: "public-id".into(),
            ..Default::default()
        };
        assert_eq!(
            patched(
                &s,
                Patch {
                    pinned: Some(true),
                    ..Default::default()
                }
            )
            .unwrap()
            .client_id,
            "public-id"
        );
        assert!(patched(
            &s,
            Patch {
                opacity: Some(f64::NAN),
                ..Default::default()
            }
        )
        .is_err());
        assert!(serde_json::from_str::<Patch>(r#"{"client_id":"other"}"#).is_err());
    }
}
