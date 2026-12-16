//! Scans the Windows `Uninstall` registry keys for installed applications.
//! Only compiled for Windows targets; other platforms get a stub that
//! returns an empty list so the workspace still builds/tests cross-platform.

use readyup_core::Game;

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use readyup_core::{Game, GameSource};
    use winreg::enums::*;
    use winreg::RegKey;

    const UNINSTALL_PATHS: [&str; 2] = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ];

    /// Reads `DisplayName`/`InstallLocation`/`Publisher`/`DisplayIcon` from
    /// every subkey of the HKLM/HKCU `Uninstall` registry trees.
    pub fn scan() -> Vec<Game> {
        let mut games = Vec::new();
        for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            let root = RegKey::predef(hive);
            for uninstall_path in UNINSTALL_PATHS {
                let Ok(uninstall_key) = root.open_subkey(uninstall_path) else {
                    continue;
                };
                for subkey_name in uninstall_key.enum_keys().filter_map(|k| k.ok()) {
                    let Ok(subkey) = uninstall_key.open_subkey(&subkey_name) else {
                        continue;
                    };
                    if let Some(game) = game_from_subkey(&subkey) {
                        games.push(game);
                    }
                }
            }
        }
        games
    }

    fn game_from_subkey(subkey: &RegKey) -> Option<Game> {
        let display_name: String = subkey.get_value("DisplayName").ok()?;
        if display_name.trim().is_empty() {
            return None;
        }

        // Skip Windows updates/runtimes/drivers that clutter Uninstall but
        // are never "games".
        let system_component: u32 = subkey.get_value("SystemComponent").unwrap_or(0);
        if system_component == 1 {
            return None;
        }

        // The Uninstall key lists every installed application, not just
        // games — skip well-known non-game software (utilities, runtimes,
        // browsers, launchers/clients, dev tools) so it doesn't end up in
        // the library next to actual games.
        if crate::heuristics::is_excluded_software_name(&display_name) {
            return None;
        }

        let install_location: String = subkey.get_value("InstallLocation").unwrap_or_default();
        let publisher: Option<String> = subkey.get_value("Publisher").ok();
        let display_icon: String = subkey.get_value("DisplayIcon").unwrap_or_default();

        let executable_path = if display_icon.ends_with(".exe") {
            display_icon
                .split(',')
                .next()
                .unwrap_or_default()
                .to_string()
        } else if !install_location.is_empty() {
            install_location.clone()
        } else {
            return None;
        };

        if executable_path.is_empty() {
            return None;
        }

        let install_directory = if !install_location.is_empty() {
            install_location
        } else {
            Path::new(&executable_path)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        };

        // The Uninstall key has no "this is a game" flag, so beyond the
        // denylist above, require a positive signal: the app has to be
        // installed somewhere a game storefront's own library would put
        // it (Steam, Epic, GOG, Battle.net, Ubisoft Connect, or a user's
        // own "Games" folder). This is the same folder set
        // `drive_scanner::known_install_roots` scans directly — it cuts
        // out the bulk of ordinary desktop software (which installs to a
        // vendor-named Program Files subfolder, not a game-library one)
        // without needing a games database or a per-app online lookup.
        // Trade-off: a standalone game installed outside all of those
        // (common for some indie/DRM-free installers) won't be
        // auto-discovered this way — the user can still use "Add
        // executable…"/"Add folder…" for those.
        if !crate::heuristics::is_in_known_game_library(&install_directory)
            && !crate::heuristics::is_in_known_game_library(&executable_path)
        {
            return None;
        }

        let mut game = Game::new(
            display_name,
            executable_path,
            install_directory,
            GameSource::Registry,
        );
        game.publisher = publisher;
        Some(game)
    }
}

#[cfg(windows)]
pub fn scan() -> Vec<Game> {
    imp::scan()
}

#[cfg(not(windows))]
pub fn scan() -> Vec<Game> {
    Vec::new()
}
