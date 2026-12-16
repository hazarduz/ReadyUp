use async_trait::async_trait;
use uuid::Uuid;

use crate::models::{AppSettings, ArtAssetType, Game, MetadataRecord};

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("storage error: {0}")]
    Storage(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("provider error: {0}")]
    Provider(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Persistence boundary for the game library. Implemented by
/// `readyup-data` over SQLite.
#[async_trait]
pub trait GameRepository: Send + Sync {
    async fn list(&self) -> CoreResult<Vec<Game>>;
    async fn get(&self, id: Uuid) -> CoreResult<Option<Game>>;
    async fn upsert(&self, game: &Game) -> CoreResult<()>;
    async fn delete(&self, id: Uuid) -> CoreResult<()>;
    async fn find_by_executable_path(&self, path: &str) -> CoreResult<Option<Game>>;
}

/// Persistence boundary for `AppSettings`. Implemented by `readyup-data`
/// over a JSON file.
#[async_trait]
pub trait SettingsStore: Send + Sync {
    async fn load(&self) -> CoreResult<AppSettings>;
    async fn save(&self, settings: &AppSettings) -> CoreResult<()>;
}

/// A text-metadata provider (local heuristics, IGDB, ...).
#[async_trait]
pub trait MetadataProvider: Send + Sync {
    fn name(&self) -> &'static str;
    async fn enrich(&self, game: &Game) -> CoreResult<MetadataRecord>;
}

/// An art provider (local extraction, SteamGridDB, ...).
#[async_trait]
pub trait ArtProvider: Send + Sync {
    fn name(&self) -> &'static str;

    /// Search for candidate art of the given type for a game title.
    /// Returns a list of remote candidates the UI can present for the user
    /// to pick from (used by the "Change Game Art" flow).
    async fn search(&self, query: &str, asset_type: ArtAssetType) -> CoreResult<Vec<ArtCandidate>>;
}

/// One remote art search result, prior to download.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ArtCandidate {
    pub thumbnail_url: String,
    pub full_url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub source: String,
}
