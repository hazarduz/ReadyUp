use std::path::Path;

use readyup_core::{CoreError, CoreResult, Game, GameSource};

use crate::heuristics::clean_title;

/// Builds a `Game` from a user-picked executable or install folder.
pub fn add_from_executable(exe_path: &Path) -> CoreResult<Game> {
    if exe_path.extension().and_then(|e| e.to_str()) != Some("exe") {
        return Err(CoreError::Storage(format!(
            "{} is not an .exe file",
            exe_path.display()
        )));
    }
    let install_dir = exe_path
        .parent()
        .ok_or_else(|| CoreError::Storage("executable has no parent directory".into()))?;
    let raw_name = exe_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    Ok(Game::new(
        clean_title(&raw_name),
        exe_path.to_string_lossy(),
        install_dir.to_string_lossy(),
        GameSource::Manual,
    ))
}

/// Builds a `Game` from a user-picked install folder by running the same
/// executable heuristics used by the drive scanner.
pub fn add_from_folder(install_dir: &Path) -> CoreResult<Game> {
    crate::drive_scanner::scan_install_dir(install_dir)
        .map(|mut game| {
            game.source = GameSource::Manual;
            game
        })
        .ok_or_else(|| {
            CoreError::Storage(format!(
                "no plausible game executable found under {}",
                install_dir.display()
            ))
        })
}
