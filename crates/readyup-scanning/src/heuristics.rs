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
}
