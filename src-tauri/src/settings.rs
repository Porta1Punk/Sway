use serde::{Deserialize, Serialize};
use tauri::Manager;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub client_id: String,
    pub pinned: bool,
    pub effect: String,
    pub opacity: f64,
    pub start_hidden: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            pinned: false,
            effect: "acrylic".into(),
            opacity: 0.88,
            start_hidden: false,
        }
    }
}
pub fn load(app: &tauri::AppHandle) -> Settings {
    path(app)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or_default()
}
fn path(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|p| p.join("settings.json"))
}
pub fn save(app: &tauri::AppHandle, s: &Settings) -> Result<(), String> {
    let p = path(app).ok_or("Нет каталога настроек")?;
    std::fs::create_dir_all(p.parent().ok_or("Нет каталога")?).map_err(|e| e.to_string())?;
    std::fs::write(p, serde_json::to_vec(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
