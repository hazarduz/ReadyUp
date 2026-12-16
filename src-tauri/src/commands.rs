use std::path::PathBuf;
use std::sync::Arc;

use readyup_core::{
    AppSettings, ArtAssetType, ArtCandidate, ArtProvider, ArtSource, Game, GameField, GameSource,
};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn to_cmd_err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[tauri::command]
pub async fn get_library(state: State<'_, AppState>) -> CmdResult<Vec<Game>> {
    state.repo.list().await.map_err(to_cmd_err)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> CmdResult<AppSettings> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
pub async fn update_settings(state: State<'_, AppState>, settings: AppSettings) -> CmdResult<()> {
    state
        .settings_store
        .save(&settings)
        .await
        .map_err(to_cmd_err)?;
    *state.settings.write().await = settings;
    Ok(())
}

#[tauri::command]
pub async fn update_game(state: State<'_, AppState>, mut game: Game) -> CmdResult<()> {
    // Any field present on the incoming payload that differs from what's
    // stored is treated as a manual edit, so future metadata enrichment
    // never silently overwrites it again.
    if let Some(existing) = state.repo.get(game.id).await.map_err(to_cmd_err)? {
        if game.title != existing.title {
            game.mark_edited(GameField::Title);
        }
        if game.description != existing.description {
            game.mark_edited(GameField::Description);
        }
        if game.publisher != existing.publisher {
            game.mark_edited(GameField::Publisher);
        }
        if game.developer != existing.developer {
            game.mark_edited(GameField::Developer);
        }
        if game.tags != existing.tags {
            game.mark_edited(GameField::Tags);
        }
        for field in existing.manually_edited_fields.iter() {
            game.manually_edited_fields.insert(*field);
        }
    }
    state.repo.upsert(&game).await.map_err(to_cmd_err)
}

#[tauri::command]
pub async fn set_favorite(state: State<'_, AppState>, id: Uuid, value: bool) -> CmdResult<()> {
    let mut game = state
        .repo
        .get(id)
        .await
        .map_err(to_cmd_err)?
        .ok_or("game not found")?;
    game.is_favorite = value;
    state.repo.upsert(&game).await.map_err(to_cmd_err)
}

#[tauri::command]
pub async fn set_hidden(state: State<'_, AppState>, id: Uuid, value: bool) -> CmdResult<()> {
    let mut game = state
        .repo
        .get(id)
        .await
        .map_err(to_cmd_err)?
        .ok_or("game not found")?;
    game.is_hidden = value;
    state.repo.upsert(&game).await.map_err(to_cmd_err)
}

#[tauri::command]
pub async fn delete_game(state: State<'_, AppState>, id: Uuid) -> CmdResult<()> {
    state.repo.delete(id).await.map_err(to_cmd_err)?;
    state.art_cache.remove_game(id).await.map_err(to_cmd_err)
}

#[tauri::command]
pub async fn manual_add_executable(state: State<'_, AppState>, path: String) -> CmdResult<Game> {
    let game =
        readyup_scanning::manual::add_from_executable(&PathBuf::from(path)).map_err(to_cmd_err)?;
    state.repo.upsert(&game).await.map_err(to_cmd_err)?;
    Ok(game)
}

#[tauri::command]
pub async fn manual_add_folder(state: State<'_, AppState>, path: String) -> CmdResult<Game> {
    let game =
        readyup_scanning::manual::add_from_folder(&PathBuf::from(path)).map_err(to_cmd_err)?;
    state.repo.upsert(&game).await.map_err(to_cmd_err)?;
    Ok(game)
}

/// Kicks off a full library scan in the background. Each newly discovered
/// game is persisted and emitted as `scan-game-found` as soon as it's
/// found (not after the whole scan completes), so the UI can populate
/// incrementally; `scan-complete` fires once every source has been
/// checked. Enrichment (icon extraction, SteamGridDB/IGDB) runs
/// fire-and-forget per game right after it's persisted.
#[tauri::command]
pub async fn start_scan(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let repo = state.repo.clone();
    let art_cache = state.art_cache.clone();
    let scan_cache_store = state.scan_cache_store.clone();
    let providers = state.metadata_providers().await;
    let art_provider = Arc::new(state.art_provider().await);

    prune_non_game_entries(&app, &repo, &art_cache).await?;

    let mut cache = scan_cache_store.load().await.map_err(to_cmd_err)?;
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);

    let scan_handle = tokio::spawn(async move {
        let result = readyup_scanning::scan_streaming(&mut cache, tx).await;
        let _ = scan_cache_store.save(&cache).await;
        result
    });

    let aggregator = Arc::new(readyup_metadata::MetadataAggregator::new(providers));

    while let Some(game) = rx.recv().await {
        // Don't clobber a game that's already in the library with a fresh
        // scan hit on the same executable path.
        let existing = repo
            .find_by_executable_path(&game.executable_path)
            .await
            .map_err(to_cmd_err)?;
        if existing.is_some() {
            continue;
        }

        repo.upsert(&game).await.map_err(to_cmd_err)?;
        let _ = app.emit("scan-game-found", &game);

        let app = app.clone();
        let repo = repo.clone();
        let art_cache = art_cache.clone();
        let aggregator = aggregator.clone();
        let art_provider = art_provider.clone();
        let game_id = game.id;
        let exe_path = game.executable_path.clone();
        tokio::spawn(async move {
            if let Some(mut current) = repo.get(game_id).await.ok().flatten() {
                aggregator.enrich(&mut current).await;

                if !current.is_field_locked(GameField::Icon)
                    && current.art_of(ArtAssetType::Icon).is_none()
                {
                    if let Some(bytes) = readyup_metadata::extract_icon_bytes(&exe_path).await {
                        if let Ok(asset) = art_cache
                            .import_bytes(
                                game_id,
                                ArtAssetType::Icon,
                                "png",
                                &bytes,
                                ArtSource::Extracted,
                            )
                            .await
                        {
                            current.set_art(asset);
                        }
                    }
                }

                fetch_remote_art((*art_provider).as_ref(), &art_cache, &mut current).await;

                let _ = repo.upsert(&current).await;
                let _ = app.emit("game-updated", &current);
            }
        });
    }

    let scan_result = scan_handle.await.map_err(to_cmd_err)?;
    scan_result.map_err(to_cmd_err)?;
    let _ = app.emit("scan-complete", ());
    Ok(())
}

/// Removes already-saved library entries that today's scan heuristics would
/// now reject — the name denylist and, for registry-sourced entries, the
/// game-library-path requirement. Both only gate *new* scan hits as they
/// come in, so without this pass something saved before a filter existed
/// (or before a list was extended) would stay in the library forever, even
/// after re-scanning. Only prunes auto-discovered entries — a manually
/// added game with a name/path that happens to match is left alone, since
/// the user explicitly chose to add it.
async fn prune_non_game_entries(
    app: &AppHandle,
    repo: &Arc<dyn readyup_core::GameRepository>,
    art_cache: &readyup_data::ArtCache,
) -> CmdResult<()> {
    let games = repo.list().await.map_err(to_cmd_err)?;
    for game in games {
        let should_prune = match game.source {
            GameSource::DriveScan => {
                readyup_scanning::heuristics::is_excluded_software_name(&game.title)
            }
            GameSource::Registry => {
                readyup_scanning::heuristics::is_excluded_software_name(&game.title)
                    || (!readyup_scanning::heuristics::is_in_known_game_library(
                        &game.install_directory,
                    ) && !readyup_scanning::heuristics::is_in_known_game_library(
                        &game.executable_path,
                    ))
            }
            _ => false,
        };
        if !should_prune {
            continue;
        }
        repo.delete(game.id).await.map_err(to_cmd_err)?;
        let _ = art_cache.remove_game(game.id).await;
        let _ = app.emit("game-removed", game.id);
    }
    Ok(())
}

/// Fills in any still-missing (and unlocked) art fields from SteamGridDB,
/// taking the first search hit for each asset type. IGDB only ever supplies
/// text metadata (see `IgdbProvider::enrich`, which always returns an empty
/// `art` vec), so without this step automatic enrichment — both the initial
/// scan and `rescan_art` — never produces box art, banners or backgrounds,
/// only the executable icon pulled via `extract_icon_bytes`. This mirrors
/// `apply_remote_art`'s download/import, but picks the top match
/// automatically instead of presenting candidates for the user to choose,
/// and (unlike a manual pick) does not lock the field, so a later manual
/// edit or re-scan can still replace it.
async fn fetch_remote_art(
    art_provider: Option<&readyup_metadata::SteamGridDbProvider>,
    art_cache: &readyup_data::ArtCache,
    game: &mut Game,
) {
    let Some(provider) = art_provider else {
        return;
    };

    for asset_type in ArtAssetType::ALL {
        let field = match asset_type {
            ArtAssetType::Icon => GameField::Icon,
            ArtAssetType::Banner => GameField::Banner,
            ArtAssetType::BoxArt => GameField::BoxArt,
            ArtAssetType::Background => GameField::Background,
        };
        if game.is_field_locked(field) || game.art_of(asset_type).is_some() {
            continue;
        }

        let Ok(candidates) = provider.search(&game.title, asset_type).await else {
            continue;
        };
        let Some(candidate) = candidates.into_iter().next() else {
            continue;
        };
        let Ok(response) = reqwest::get(&candidate.full_url).await else {
            continue;
        };
        let Ok(bytes) = response.bytes().await else {
            continue;
        };
        if let Ok(asset) = art_cache
            .import_remote(
                game.id,
                asset_type,
                &candidate.full_url,
                &bytes,
                ArtSource::SteamGridDb,
            )
            .await
        {
            game.set_art(asset);
        }
    }
}

/// Re-fetches artwork for every game already in the library. Unlike the
/// enrichment that runs during `start_scan`, this clears any unlocked art
/// fields first so a game that previously came up empty (or whose art has
/// since gone stale) gets a fresh lookup instead of being skipped because
/// it already has *something* set. Manually-edited art is never touched.
#[tauri::command]
pub async fn rescan_art(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let repo = state.repo.clone();
    let art_cache = state.art_cache.clone();
    let providers = state.metadata_providers().await;
    let aggregator = Arc::new(readyup_metadata::MetadataAggregator::new(providers));
    let art_provider = Arc::new(state.art_provider().await);

    let games = state.repo.list().await.map_err(to_cmd_err)?;

    let mut handles = Vec::with_capacity(games.len());
    for mut game in games {
        let app = app.clone();
        let repo = repo.clone();
        let art_cache = art_cache.clone();
        let aggregator = aggregator.clone();
        let art_provider = art_provider.clone();

        handles.push(tokio::spawn(async move {
            for asset_type in ArtAssetType::ALL {
                let field = match asset_type {
                    ArtAssetType::Icon => GameField::Icon,
                    ArtAssetType::Banner => GameField::Banner,
                    ArtAssetType::BoxArt => GameField::BoxArt,
                    ArtAssetType::Background => GameField::Background,
                };
                if !game.is_field_locked(field) {
                    game.art.retain(|a| a.asset_type != asset_type);
                }
            }

            if !game.is_field_locked(GameField::Icon) {
                if let Some(bytes) =
                    readyup_metadata::extract_icon_bytes(&game.executable_path).await
                {
                    if let Ok(asset) = art_cache
                        .import_bytes(
                            game.id,
                            ArtAssetType::Icon,
                            "png",
                            &bytes,
                            ArtSource::Extracted,
                        )
                        .await
                    {
                        game.set_art(asset);
                    }
                }
            }

            aggregator.enrich(&mut game).await;
            fetch_remote_art((*art_provider).as_ref(), &art_cache, &mut game).await;

            let _ = repo.upsert(&game).await;
            let _ = app.emit("game-updated", &game);
        }));
    }

    for handle in handles {
        let _ = handle.await;
    }

    let _ = app.emit("art-rescan-complete", ());
    Ok(())
}

#[tauri::command]
pub async fn launch_game(app: AppHandle, state: State<'_, AppState>, id: Uuid) -> CmdResult<()> {
    let mut game = state
        .repo
        .get(id)
        .await
        .map_err(to_cmd_err)?
        .ok_or("game not found")?;

    let mut command = std::process::Command::new(&game.executable_path);
    command.current_dir(&game.install_directory);
    if let Some(args) = &game.launch_arguments {
        command.args(args.split_whitespace());
    }

    let mut child = command.spawn().map_err(to_cmd_err)?;
    game.last_played_utc = Some(chrono::Utc::now());
    state.repo.upsert(&game).await.map_err(to_cmd_err)?;
    let _ = app.emit("game-updated", &game);

    let repo = state.repo.clone();
    tokio::spawn(async move {
        let started = std::time::Instant::now();
        let _ = tokio::task::spawn_blocking(move || child.wait()).await;
        let elapsed_minutes = started.elapsed().as_secs() as i64 / 60;
        if let Ok(Some(mut game)) = repo.get(id).await {
            game.playtime_minutes += elapsed_minutes;
            let _ = repo.upsert(&game).await;
            let _ = app.emit("game-updated", &game);
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn search_art(
    state: State<'_, AppState>,
    query: String,
    asset_type: ArtAssetType,
) -> CmdResult<Vec<ArtCandidate>> {
    let provider = state
        .art_provider()
        .await
        .ok_or("SteamGridDB API key is not configured")?;
    provider
        .search(&query, asset_type)
        .await
        .map_err(to_cmd_err)
}

#[tauri::command]
pub async fn apply_local_art(
    state: State<'_, AppState>,
    game_id: Uuid,
    asset_type: ArtAssetType,
    path: String,
) -> CmdResult<Game> {
    let asset = state
        .art_cache
        .import_local_file(game_id, asset_type, &PathBuf::from(path))
        .await
        .map_err(to_cmd_err)?;
    apply_art_and_lock(&state, game_id, asset).await
}

#[tauri::command]
pub async fn apply_remote_art(
    state: State<'_, AppState>,
    game_id: Uuid,
    asset_type: ArtAssetType,
    candidate: ArtCandidate,
) -> CmdResult<Game> {
    let bytes = reqwest::get(&candidate.full_url)
        .await
        .map_err(to_cmd_err)?
        .bytes()
        .await
        .map_err(to_cmd_err)?;
    let asset = state
        .art_cache
        .import_remote(
            game_id,
            asset_type,
            &candidate.full_url,
            &bytes,
            ArtSource::SteamGridDb,
        )
        .await
        .map_err(to_cmd_err)?;
    apply_art_and_lock(&state, game_id, asset).await
}

async fn apply_art_and_lock(
    state: &State<'_, AppState>,
    game_id: Uuid,
    asset: readyup_core::ArtAsset,
) -> CmdResult<Game> {
    let mut game = state
        .repo
        .get(game_id)
        .await
        .map_err(to_cmd_err)?
        .ok_or("game not found")?;
    let field = match asset.asset_type {
        ArtAssetType::Icon => GameField::Icon,
        ArtAssetType::Banner => GameField::Banner,
        ArtAssetType::BoxArt => GameField::BoxArt,
        ArtAssetType::Background => GameField::Background,
    };
    game.set_art(asset);
    game.mark_edited(field);
    state.repo.upsert(&game).await.map_err(to_cmd_err)?;
    Ok(game)
}
