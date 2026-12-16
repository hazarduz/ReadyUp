use std::path::PathBuf;

use async_trait::async_trait;
use readyup_core::{AppSettings, CoreError, CoreResult, SettingsStore};
use tokio::fs;

/// JSON-file-backed `SettingsStore` (`%LOCALAPPDATA%\ReadyUp\settings.json`).
pub struct JsonSettingsStore {
    path: PathBuf,
}

impl JsonSettingsStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

#[async_trait]
impl SettingsStore for JsonSettingsStore {
    async fn load(&self) -> CoreResult<AppSettings> {
        match fs::read_to_string(&self.path).await {
            Ok(contents) => {
                serde_json::from_str(&contents).map_err(|e| CoreError::Storage(e.to_string()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AppSettings::default()),
            Err(e) => Err(CoreError::Io(e)),
        }
    }

    async fn save(&self, settings: &AppSettings) -> CoreResult<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        fs::write(&self.path, json).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn round_trips_through_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettingsStore::new(dir.path().join("settings.json"));

        let loaded = store.load().await.unwrap();
        assert_eq!(loaded.ui_scale, 1.0);

        let settings = AppSettings {
            ui_scale: 1.25,
            ..AppSettings::default()
        };
        store.save(&settings).await.unwrap();

        let reloaded = store.load().await.unwrap();
        assert_eq!(reloaded.ui_scale, 1.25);
    }
}
