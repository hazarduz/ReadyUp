use std::path::PathBuf;

use readyup_core::{CoreResult, ScanCache};
use tokio::fs;

/// Persists `readyup_core::ScanCache` to `%LOCALAPPDATA%\ReadyUp\scan-cache.json`.
pub struct ScanCacheStore {
    path: PathBuf,
}

impl ScanCacheStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub async fn load(&self) -> CoreResult<ScanCache> {
        match fs::read_to_string(&self.path).await {
            Ok(contents) => Ok(serde_json::from_str(&contents).unwrap_or_default()),
            Err(_) => Ok(ScanCache::default()),
        }
    }

    pub async fn save(&self, cache: &ScanCache) -> CoreResult<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_string_pretty(cache).unwrap_or_default();
        fs::write(&self.path, json).await?;
        Ok(())
    }
}
