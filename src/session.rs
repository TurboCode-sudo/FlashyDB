use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;

use crate::model::SessionState;

pub fn config_dir() -> PathBuf {
    ProjectDirs::from("dev", "flashydb", "FlashyDB")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".flashydb"))
}

pub fn session_path() -> PathBuf {
    config_dir().join("session.json")
}

pub fn load_session() -> SessionState {
    let path = session_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return SessionState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_session(state: &SessionState) -> Result<(), String> {
    let path = session_path();
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Session serialize error: {e}"))?;
    crate::vault::write_secret_file_atomic(&path, json.as_bytes())
        .map_err(|e| format!("Session write error: {e}"))
}
