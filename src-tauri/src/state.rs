use std::sync::Arc;

use readyup_core::{AppSettings, GameRepository, SettingsStore};
use readyup_data::{ArtCache, JsonSettingsStore, ScanCacheStore, SqliteGameRepository};
use tokio::sync::RwLock;

/// Shared application state, constructed once at startup and handed to
/// every Tauri command via `tauri::State<AppState>`.
pub struct AppState {
    pub repo: Arc<dyn GameRepository>,
    pub settings_store: Arc<dyn SettingsStore>,
    pub settings: RwLock<AppSettings>,
    pub art_cache: Arc<ArtCache>,
    pub scan_cache_store: Arc<ScanCacheStore>,
}

impl AppState {
    pub async fn new() -> anyhow::Result<Self> {
        readyup_data::paths::ensure_app_data_dir()?;

        let repo = Arc::new(SqliteGameRepository::open(
            &readyup_data::paths::library_db_path(),
        )?);
        let settings_store = Arc::new(JsonSettingsStore::new(readyup_data::paths::settings_path()));
        let settings = settings_store.load().await.unwrap_or_default();
        let art_cache = Arc::new(ArtCache::new(readyup_data::paths::art_cache_dir()));
        let scan_cache_store =
            Arc::new(ScanCacheStore::new(readyup_data::paths::scan_cache_path()));

        Ok(Self {
            repo,
            settings_store,
            settings: RwLock::new(settings),
            art_cache,
            scan_cache_store,
        })
    }

    /// Builds the current set of metadata providers based on which API keys
    /// are configured. Rebuilt per-call (rather than cached) since keys can
    /// change at runtime via Settings.
    pub async fn metadata_providers(&self) -> Vec<Box<dyn readyup_core::MetadataProvider>> {
        let settings = self.settings.read().await;
        let mut providers: Vec<Box<dyn readyup_core::MetadataProvider>> =
            vec![Box::new(readyup_metadata::LocalHeuristicProvider)];
        if let (Some(id), Some(secret)) = (&settings.igdb_client_id, &settings.igdb_client_secret) {
            if !id.is_empty() && !secret.is_empty() {
                providers.push(Box::new(readyup_metadata::IgdbProvider::new(
                    id.clone(),
                    secret.clone(),
                )));
            }
        }
        providers
    }

    pub async fn art_provider(&self) -> Option<readyup_metadata::SteamGridDbProvider> {
        let settings = self.settings.read().await;
        settings
            .steamgriddb_api_key
            .clone()
            .filter(|k| !k.is_empty())
            .map(readyup_metadata::SteamGridDbProvider::new)
    }
}
