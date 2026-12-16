use std::path::Path;

/// Filename/path fragments that almost never identify the main game
/// executable.
const EXCLUDED_NAME_FRAGMENTS: [&str; 15] = [
    "unins",
    "uninstall",
    "setup",
    "install",
    "redist",
    "vcredist",
    "directx",
    "dxsetup",
    "crashhandler",
    "crashpad",
    "updater",
    "update",
    "launcherpatcher",
    "helper",
    "service",
];

/// Filenames that are almost always a launcher wrapper rather than the game
/// itself; still candidates, but scored lower than a co-located asset-heavy
/// exe.
const LAUNCHER_NAME_FRAGMENTS: [&str; 4] = ["launcher", "launch", "start", "play"];

/// Program Files subfolder names that are Windows/vendor shared-component
/// directories rather than application installs — `scan_known_roots` would
/// otherwise treat any of these as a "game" the moment it contains some
/// `.exe` (shared redistributable bits, driver helpers, etc), which is how
/// folders like "Common Files" ended up in the library.
const EXCLUDED_INSTALL_FOLDER_NAMES: [&str; 13] = [
    "common files",
    "common files (x86)",
    "windowsapps",
    "windows defender",
    "windows defender advanced threat protection",
    "windows mail",
    "windows media player",
    "windows multimedia platform",
    "windows nt",
    "windows photo viewer",
    "windows portable devices",
    "windows sidebar",
    "internet explorer",
];

/// Matches an install folder (or registry `DisplayName`) against
/// well-known non-game software — utilities, runtimes, browsers, dev
/// tools, launchers/clients, drivers — so it never shows up in the library
/// as if it were a game. Necessarily a curated, non-exhaustive denylist
/// (there's no reliable signal that distinguishes "an installed .exe" from
/// "a game" besides a games database), matched as a substring so it also
/// catches versioned names like "7-Zip 26.02 (x64)".
const EXCLUDED_SOFTWARE_NAME_FRAGMENTS: [&str; 38] = [
    "7-zip",
    "winrar",
    "winzip",
    "notepad++",
    "vlc media player",
    "paint.net",
    "irfanview",
    "git version",
    "github desktop",
    "node.js",
    "python 3",
    "microsoft visual c++",
    "microsoft .net",
    "microsoft edge",
    "microsoft edgewebview",
    "google chrome",
    "mozilla firefox",
    "adobe acrobat",
    "adobe reader",
    "java 8",
    "java se",
    "teamviewer",
    "anydesk",
    "zoom",
    "discord",
    "slack",
    "spotify",
    "epic games launcher",
    "gog galaxy",
    "ea app",
    "origin",
    "battle.net",
    "uplay",
    "ubisoft connect",
    "directx",
    "visual studio code",
    "cmake",
    "obs studio",
];

/// True if `name` (a folder name or registry `DisplayName`) matches a
/// well-known non-game directory/application.
pub fn is_excluded_software_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    EXCLUDED_INSTALL_FOLDER_NAMES.contains(&lower.as_str())
        || EXCLUDED_SOFTWARE_NAME_FRAGMENTS
            .iter()
            .any(|frag| lower.contains(frag))
}

/// Path fragments that mark a directory as belonging to a game storefront's
/// own library — the same positive signal `drive_scanner::known_install_roots`
/// scans directly. Shared here so `registry_scanner` can require it too:
/// the Uninstall registry lists every installed application, and the
/// denylist above can only ever catch software someone thought to add to
/// it, so pairing it with "is this even installed somewhere a game
/// storefront would put it" cuts out most of what's left (utilities, dev
/// tools, drivers, productivity apps) without needing a games database.
const GAME_LIBRARY_PATH_FRAGMENTS: [&str; 9] = [
    "steamapps\\common",
    "steamapps/common",
    "epic games",
    "gog games",
    "battle.net",
    "ubisoft game launcher\\games",
    "ubisoft game launcher/games",
    "\\games\\",
    "/games/",
];

/// True if `path` (an install location or executable path) sits under a
/// known game storefront's library folder.
pub fn is_in_known_game_library(path: &str) -> bool {
    let lower = path.to_lowercase();
    GAME_LIBRARY_PATH_FRAGMENTS
        .iter()
        .any(|frag| lower.contains(frag))
}

/// Scores how likely a candidate `.exe` is the "real" launch target for a
/// game installed under `install_dir`, higher is better. Returns `None` for
/// executables that should be excluded outright (uninstallers, redist
/// installers, etc).
pub fn score_executable(install_dir: &Path, exe_path: &Path) -> Option<i32> {
    let file_name = exe_path.file_stem()?.to_string_lossy().to_lowercase();

    if EXCLUDED_NAME_FRAGMENTS
        .iter()
        .any(|frag| file_name.contains(frag))
    {
        return None;
    }

    let mut score = 0;

    // Prefer executables directly inside the install root over deeply
    // nested ones (bin/x64/redist/etc subfolders).
    let depth = exe_path
        .strip_prefix(install_dir)
        .map(|rel| rel.components().count())
        .unwrap_or(1);
    score += (10 - depth as i32 * 2).max(0);

    // Prefer an exe whose name matches (or is contained in) the folder name.
    if let Some(folder_name) = install_dir.file_name().and_then(|n| n.to_str()) {
        let folder_name = folder_name.to_lowercase();
        if file_name == folder_name {
            score += 20;
        } else if folder_name.contains(&file_name) || file_name.contains(&folder_name) {
            score += 10;
        }
    }

    // Executables sitting alongside a lot of game assets (DLLs, data
    // archives) are more likely to be the real game than a bare launcher.
    if let Some(parent) = exe_path.parent() {
        let sibling_count = std::fs::read_dir(parent)
            .map(|entries| entries.count())
            .unwrap_or(0);
        if sibling_count > 5 {
            score += 5;
        }
    }

    if LAUNCHER_NAME_FRAGMENTS
        .iter()
        .any(|frag| file_name.contains(frag))
    {
        score -= 8;
    }

    Some(score)
}

/// Cleans up a raw executable/folder name into a presentable title, e.g.
/// `"some_game-win64-shipping"` -> `"Some Game"`.
pub fn clean_title(raw: &str) -> String {
    const NOISE_SUFFIXES: [&str; 6] = [
        "-win64-shipping",
        "-win32-shipping",
        "_win64_shipping",
        "win64",
        "win32",
        "x64",
    ];

    let mut cleaned = raw.to_lowercase();
    for suffix in NOISE_SUFFIXES {
        if let Some(stripped) = cleaned.strip_suffix(suffix) {
            cleaned = stripped.to_string();
        }
    }

    let cleaned = cleaned
        .replace(['_', '-', '.'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    title_case(&cleaned)
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn excludes_uninstallers() {
        let install_dir = PathBuf::from("/games/Celeste");
        let exe = install_dir.join("unins000.exe");
        assert_eq!(score_executable(&install_dir, &exe), None);
    }

    #[test]
    fn prefers_exe_matching_folder_name() {
        let install_dir = PathBuf::from("/games/Celeste");
        let matching = score_executable(&install_dir, &install_dir.join("celeste.exe")).unwrap();
        let other = score_executable(&install_dir, &install_dir.join("other.exe")).unwrap();
        assert!(matching > other);
    }

    #[test]
    fn clean_title_strips_shipping_suffix_and_underscores() {
        assert_eq!(clean_title("some_game-Win64-Shipping"), "Some Game");
        assert_eq!(clean_title("hollow_knight"), "Hollow Knight");
    }

    #[test]
    fn excludes_known_non_game_folders_and_software() {
        assert!(is_excluded_software_name("Common Files"));
        assert!(is_excluded_software_name("Common Files (x86)"));
        assert!(is_excluded_software_name("7-Zip 26.02 (x64)"));
        assert!(is_excluded_software_name("Git version 2.47.0"));
    }

    #[test]
    fn does_not_exclude_real_games() {
        assert!(!is_excluded_software_name("Celeste"));
        assert!(!is_excluded_software_name("Assassin's Creed Odyssey"));
        assert!(!is_excluded_software_name("Balatro"));
    }

    #[test]
    fn recognizes_known_game_library_paths() {
        assert!(is_in_known_game_library(
            r"C:\Program Files (x86)\Steam\steamapps\common\Celeste"
        ));
        assert!(is_in_known_game_library(r"D:\Epic Games\Fortnite"));
        assert!(is_in_known_game_library(r"C:\GOG Games\Cyberpunk 2077"));
        assert!(is_in_known_game_library(r"C:\Games\Celeste"));
    }

    #[test]
    fn does_not_recognize_ordinary_install_paths() {
        assert!(!is_in_known_game_library(
            r"C:\Program Files\7-Zip"
        ));
        assert!(!is_in_known_game_library(
            r"C:\Program Files (x86)\Common Files"
        ));
        assert!(!is_in_known_game_library(r"C:\Program Files\Git"));
    }
}
