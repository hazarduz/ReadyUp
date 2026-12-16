use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Where a `Game` entry originally came from. Used to weight scan-source
/// trust during merges and to show provenance in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameSource {
    Registry,
    DriveScan,
    Manual,
    Steam,
    Epic,
    Gog,
    BattleNet,
}

/// One of the four replaceable art slots for a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtAssetType {
    Icon,
    Banner,
    BoxArt,
    Background,
}

impl ArtAssetType {
    pub const ALL: [ArtAssetType; 4] = [
        ArtAssetType::Icon,
        ArtAssetType::Banner,
        ArtAssetType::BoxArt,
        ArtAssetType::Background,
    ];

    pub fn file_stem(self) -> &'static str {
        match self {
            ArtAssetType::Icon => "icon",
            ArtAssetType::Banner => "banner",
            ArtAssetType::BoxArt => "boxart",
            ArtAssetType::Background => "background",
        }
    }
}

/// Provenance of a stored art asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtSource {
    LocalFile,
    SteamGridDb,
    Extracted,
}

/// A single replaceable art slot attached to a game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtAsset {
    pub asset_type: ArtAssetType,
    pub local_path: String,
    pub source_url: Option<String>,
    pub source: ArtSource,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Which `Game` fields a user has manually edited. The metadata aggregator
/// must never silently overwrite a field flagged here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameField {
    Title,
    Description,
    Publisher,
    Developer,
    Tags,
    Icon,
    Banner,
    BoxArt,
    Background,
}

/// Core domain entity: one installed/known game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub id: Uuid,
    pub title: String,
    pub sorting_title: String,
    pub description: Option<String>,
    pub publisher: Option<String>,
    pub developer: Option<String>,
    pub executable_path: String,
    pub install_directory: String,
    pub source: GameSource,
    pub art: Vec<ArtAsset>,
    pub playtime_minutes: i64,
    pub last_played_utc: Option<DateTime<Utc>>,
    pub date_added_utc: DateTime<Utc>,
    pub tags: Vec<String>,
    pub launch_arguments: Option<String>,
    pub is_hidden: bool,
    pub is_favorite: bool,
    /// Fields the user has manually edited; the aggregator skips these.
    pub manually_edited_fields: HashSet<GameField>,
}

impl Game {
    pub fn new(
        title: impl Into<String>,
        executable_path: impl Into<String>,
        install_directory: impl Into<String>,
        source: GameSource,
    ) -> Self {
        let title = title.into();
        let sorting_title = sorting_title_for(&title);
        Self {
            id: Uuid::new_v4(),
            title,
            sorting_title,
            description: None,
            publisher: None,
            developer: None,
            executable_path: executable_path.into(),
            install_directory: install_directory.into(),
            source,
            art: Vec::new(),
            playtime_minutes: 0,
            last_played_utc: None,
            date_added_utc: Utc::now(),
            tags: Vec::new(),
            launch_arguments: None,
            is_hidden: false,
            is_favorite: false,
            manually_edited_fields: HashSet::new(),
        }
    }

    pub fn art_of(&self, asset_type: ArtAssetType) -> Option<&ArtAsset> {
        self.art.iter().find(|a| a.asset_type == asset_type)
    }

    pub fn set_art(&mut self, asset: ArtAsset) {
        self.art.retain(|a| a.asset_type != asset.asset_type);
        self.art.push(asset);
    }

    pub fn mark_edited(&mut self, field: GameField) {
        self.manually_edited_fields.insert(field);
    }

    pub fn is_field_locked(&self, field: GameField) -> bool {
        self.manually_edited_fields.contains(&field)
    }
}

/// Normalizes a display title into an article-stripped sort key, e.g.
/// `"The Witcher 3"` -> `"Witcher 3, The"`.
pub fn sorting_title_for(title: &str) -> String {
    const ARTICLES: [&str; 3] = ["the ", "a ", "an "];
    let lower = title.to_lowercase();
    for article in ARTICLES {
        if lower.starts_with(article) {
            let original_rest = &title[article.len()..];
            return format!("{original_rest}, {}", &title[..article.len() - 1]);
        }
    }
    title.to_string()
}

/// A provider's proposed field values for a game, prior to merging.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetadataRecord {
    pub provider_name: String,
    pub confidence: f32,
    pub title: Option<String>,
    pub description: Option<String>,
    pub publisher: Option<String>,
    pub developer: Option<String>,
    pub tags: Vec<String>,
    pub art: Vec<ArtAsset>,
}

/// Startup window mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    Windowed,
    FullScreen,
}

/// Persisted application settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub ui_scale: f32,
    pub startup_mode: WindowMode,
    pub controller_deadzone: f32,
    pub library_folders: Vec<String>,
    pub steamgriddb_api_key: Option<String>,
    pub igdb_client_id: Option<String>,
    pub igdb_client_secret: Option<String>,
    pub enable_raw_drive_scan: bool,
    pub raw_drive_scan_max_depth: u32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            ui_scale: 1.0,
            startup_mode: WindowMode::Windowed,
            controller_deadzone: 0.2,
            library_folders: Vec::new(),
            steamgriddb_api_key: None,
            igdb_client_id: None,
            igdb_client_secret: None,
            enable_raw_drive_scan: false,
            raw_drive_scan_max_depth: 3,
        }
    }
}

/// Semantic navigation command, produced by keyboard/gamepad input and
/// consumed by the front end's roving-focus manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavigationCommand {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    OpenOptions,
    Menu,
    ToggleFullScreen,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorting_title_strips_leading_article() {
        assert_eq!(sorting_title_for("The Witcher 3"), "Witcher 3, The");
        assert_eq!(sorting_title_for("A Short Hike"), "Short Hike, A");
        assert_eq!(sorting_title_for("Celeste"), "Celeste");
    }

    #[test]
    fn manually_edited_fields_lock_aggregation() {
        let mut game = Game::new(
            "Celeste",
            "C:/Games/Celeste/Celeste.exe",
            "C:/Games/Celeste",
            GameSource::Manual,
        );
        assert!(!game.is_field_locked(GameField::Title));
        game.mark_edited(GameField::Title);
        assert!(game.is_field_locked(GameField::Title));
    }
}
