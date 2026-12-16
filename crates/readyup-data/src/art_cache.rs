use std::path::{Path, PathBuf};

use readyup_core::{ArtAsset, ArtAssetType, ArtSource, CoreError, CoreResult};
use tokio::fs;
use uuid::Uuid;

/// Manages `%LOCALAPPDATA%\ReadyUp\ArtCache\{gameId}\`. Keeps the SQLite
/// library free of BLOBs; the front end loads art straight from disk by
/// path so a replaced file is picked up without any extra invalidation
/// beyond a cache-busting query string.
pub struct ArtCache {
    root: PathBuf,
}

impl ArtCache {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn dir_for(&self, game_id: Uuid) -> PathBuf {
        self.root.join(game_id.to_string())
    }

    fn extension_for(path_or_url: &str) -> &str {
        Path::new(path_or_url)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
    }

    /// Copies a local file into the art cache for `game_id`/`asset_type`.
    pub async fn import_local_file(
        &self,
        game_id: Uuid,
        asset_type: ArtAssetType,
        source_path: &Path,
    ) -> CoreResult<ArtAsset> {
        let dir = self.dir_for(game_id);
        fs::create_dir_all(&dir).await?;
        let source_path_str = source_path.to_string_lossy();
        let ext = Self::extension_for(source_path_str.as_ref());
        let dest = dir.join(format!("{}.{ext}", asset_type.file_stem()));
        fs::copy(source_path, &dest).await?;
        Ok(ArtAsset {
            asset_type,
            local_path: dest.to_string_lossy().into_owned(),
            source_url: None,
            source: ArtSource::LocalFile,
            width: None,
            height: None,
        })
    }

    /// Downloads a remote image (e.g. a SteamGridDB search result) into the
    /// art cache for `game_id`/`asset_type`.
    pub async fn import_remote(
        &self,
        game_id: Uuid,
        asset_type: ArtAssetType,
        url: &str,
        bytes: &[u8],
        source: ArtSource,
    ) -> CoreResult<ArtAsset> {
        let dir = self.dir_for(game_id);
        fs::create_dir_all(&dir).await?;
        let ext = Self::extension_for(url);
        let dest = dir.join(format!("{}.{ext}", asset_type.file_stem()));
        fs::write(&dest, bytes).await?;
        Ok(ArtAsset {
            asset_type,
            local_path: dest.to_string_lossy().into_owned(),
            source_url: Some(url.to_string()),
            source,
            width: None,
            height: None,
        })
    }

    /// Writes already-decoded bytes (e.g. an extracted executable icon)
    /// directly into the cache.
    pub async fn import_bytes(
        &self,
        game_id: Uuid,
        asset_type: ArtAssetType,
        ext: &str,
        bytes: &[u8],
        source: ArtSource,
    ) -> CoreResult<ArtAsset> {
        let dir = self.dir_for(game_id);
        fs::create_dir_all(&dir).await?;
        let dest = dir.join(format!("{}.{ext}", asset_type.file_stem()));
        fs::write(&dest, bytes).await?;
        Ok(ArtAsset {
            asset_type,
            local_path: dest.to_string_lossy().into_owned(),
            source_url: None,
            source,
            width: None,
            height: None,
        })
    }

    pub async fn remove_game(&self, game_id: Uuid) -> CoreResult<()> {
        let dir = self.dir_for(game_id);
        match fs::remove_dir_all(&dir).await {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::Io(e)),
        }
    }
}
