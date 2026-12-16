use std::path::{Path, PathBuf};

use readyup_core::{CoreResult, Game, GameSource, ScanCache};
use walkdir::WalkDir;

use crate::heuristics::{clean_title, is_excluded_software_name, score_executable};

/// Well-known game install roots, scanned before falling back to a raw
/// drive walk. Paths that don't exist on this machine are silently skipped.
///
/// Deliberately *not* included: the plain `Program Files`/`Program Files
/// (x86)` roots. Walking those treats every installed desktop application
/// as a game candidate — that's how utilities and shared Windows
/// components (7-Zip, "Common Files", ...) ended up in the library. Game
/// storefronts' own dedicated library folders (Steam's `steamapps/common`,
/// Epic Games, GOG Games, a user's `Games` folder) are a much stronger
/// positive signal that a subfolder is actually a game install, so only
/// those are scanned here; `registry_scanner` (with its own denylist)
/// remains the fallback for games installed elsewhere.
pub fn known_install_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for drive in ["C", "D", "E", "F"] {
        roots.push(PathBuf::from(format!(
            "{drive}:/SteamLibrary/steamapps/common"
        )));
        roots.push(PathBuf::from(format!(
            "{drive}:/Program Files (x86)/Steam/steamapps/common"
        )));
        roots.push(PathBuf::from(format!("{drive}:/Epic Games")));
        roots.push(PathBuf::from(format!("{drive}:/GOG Games")));
        roots.push(PathBuf::from(format!("{drive}:/Games")));
    }
    roots.retain(|p| p.is_dir());
    roots
}

/// Scans one game-install directory (one level below a root such as
/// `steamapps/common`) for the most likely launch executable, returning a
/// `Game` candidate if a plausible one is found.
pub fn scan_install_dir(install_dir: &Path) -> Option<Game> {
    let folder_name = install_dir.file_name()?.to_string_lossy();
    if is_excluded_software_name(&folder_name) {
        return None;
    }

    let mut best: Option<(i32, PathBuf)> = None;

    for entry in WalkDir::new(install_dir)
        .max_depth(3)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("exe") {
            continue;
        }
        if let Some(score) = score_executable(install_dir, path) {
            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((score, path.to_path_buf()));
            }
        }
    }

    let (_, exe_path) = best?;
    let title = clean_title(&folder_name);

    Some(Game::new(
        title,
        exe_path.to_string_lossy(),
        install_dir.to_string_lossy(),
        GameSource::DriveScan,
    ))
}

/// Scans every immediate subdirectory of every known install root. Uses
/// `cache` to skip directories whose mtime/entry-count fingerprint hasn't
/// changed since the last scan.
pub fn scan_known_roots(cache: &mut ScanCache) -> CoreResult<Vec<Game>> {
    let mut games = Vec::new();

    for root in known_install_roots() {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }

            let metadata = std::fs::metadata(&path)?;
            let modified = metadata
                .modified()
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let entry_count = std::fs::read_dir(&path)
                .map(|r| r.count() as u64)
                .unwrap_or(0);

            let key = path.to_string_lossy().to_string();
            if !cache.mark_and_check_changed(&key, modified, entry_count) {
                continue;
            }

            if let Some(game) = scan_install_dir(&path) {
                games.push(game);
            }
        }
    }

    Ok(games)
}

/// Opt-in, depth-limited raw walk of a whole drive letter for anything
/// installed outside the known roots. Expensive; only run when the user has
/// explicitly enabled it in settings.
pub fn raw_drive_scan(drive_root: &Path, max_depth: usize) -> Vec<Game> {
    let mut games = Vec::new();
    for entry in WalkDir::new(drive_root)
        .max_depth(max_depth)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_dir() {
            if let Some(game) = scan_install_dir(entry.path()) {
                games.push(game);
            }
        }
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_best_executable_in_install_dir() {
        let dir = tempfile::tempdir().unwrap();
        let install_dir = dir.path().join("Celeste");
        std::fs::create_dir_all(&install_dir).unwrap();
        std::fs::write(install_dir.join("Celeste.exe"), b"").unwrap();
        std::fs::write(install_dir.join("unins000.exe"), b"").unwrap();

        let game = scan_install_dir(&install_dir).unwrap();
        assert_eq!(game.title, "Celeste");
        assert!(game.executable_path.ends_with("Celeste.exe"));
    }
}
