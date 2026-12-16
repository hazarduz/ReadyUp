use std::collections::HashSet;

use readyup_core::{CoreResult, Game, ScanCache};
use tokio::sync::mpsc;

use crate::{drive_scanner, registry_scanner};

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

/// Fans registry + known-install-root scanning out, dedupes by normalized
/// executable path (registry entries win ties, since they're the most
/// trustworthy source per the scan pipeline), and streams each unique
/// `Game` to `sender` as it's found so the UI can populate incrementally
/// instead of blocking on a full scan.
pub async fn scan_streaming(cache: &mut ScanCache, sender: mpsc::Sender<Game>) -> CoreResult<()> {
    let mut seen: HashSet<String> = HashSet::new();

    // Registry scan is the most trusted source; synchronous std APIs, so run
    // it on a blocking thread.
    let registry_games = tokio::task::spawn_blocking(registry_scanner::scan)
        .await
        .unwrap_or_default();
    for game in registry_games {
        let key = normalize_path(&game.executable_path);
        if seen.insert(key) {
            let _ = sender.send(game).await;
        }
    }

    let drive_games = drive_scanner::scan_known_roots(cache)?;
    for game in drive_games {
        let key = normalize_path(&game.executable_path);
        if seen.insert(key) {
            let _ = sender.send(game).await;
        }
    }

    Ok(())
}

/// Non-streaming convenience wrapper over [`scan_streaming`] for callers
/// that just want the final deduped list (e.g. tests, CLI `--scan-once`).
pub async fn scan_all(cache: &mut ScanCache) -> CoreResult<Vec<Game>> {
    let (tx, mut rx) = mpsc::channel(256);
    let mut cache_clone = cache.clone();
    let handle = tokio::spawn(async move {
        let result = scan_streaming(&mut cache_clone, tx).await;
        (cache_clone, result)
    });

    let mut games = Vec::new();
    while let Some(game) = rx.recv().await {
        games.push(game);
    }

    let (updated_cache, result) = handle
        .await
        .map_err(|e| readyup_core::CoreError::Storage(format!("scan task panicked: {e}")))?;
    *cache = updated_cache;
    result?;
    Ok(games)
}
