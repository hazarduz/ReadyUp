use std::path::PathBuf;

/// `%LOCALAPPDATA%\ReadyUp` on Windows (falls back to the platform's local
/// data dir elsewhere, which keeps the crate testable/buildable off-Windows).
pub fn app_data_dir() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
    base.join("ReadyUp")
}

pub fn library_db_path() -> PathBuf {
    app_data_dir().join("library.db")
}

pub fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn scan_cache_path() -> PathBuf {
    app_data_dir().join("scan-cache.json")
}

pub fn art_cache_dir() -> PathBuf {
    app_data_dir().join("ArtCache")
}

pub fn art_cache_dir_for(game_id: uuid::Uuid) -> PathBuf {
    art_cache_dir().join(game_id.to_string())
}

pub fn ensure_app_data_dir() -> std::io::Result<()> {
    std::fs::create_dir_all(app_data_dir())
}
