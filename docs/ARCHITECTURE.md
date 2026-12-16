# ReadyUp — Architecture

ReadyUp is a Windows desktop game launcher (Steam Big Picture–style) built
on **Rust** (backend/domain logic) and **Tauri 2** with a TypeScript/Vite
front end. This document describes the module breakdown, data model, event
flow, and the rationale behind the key technical decisions in the Rust +
Tauri rewrite.

## 1. Goals recap

- Scan local drives + registry for installed games, plus manual add.
- Auto-populate metadata (icon, description, publisher, playtime, art).
- Manual metadata editing and game-art replacement (SteamGridDB-Decky style).
- Windowed and full-screen ("Big Picture") modes.
- Full keyboard, mouse, and gamepad navigation.
- Scalable UI (manual scaling slider).

## 2. Framework choice

**Tauri 2 (Rust backend, web front end)** is the primary target:

- A Rust backend gives memory/thread safety and small, dependency-light
  binaries for filesystem/registry/process work (scanning, icon extraction,
  SQLite, HTTP) without a .NET runtime dependency.
- A web (HTML/CSS/TS) front end is the fastest path to a heavily re-skinned,
  animation-rich "Big Picture" UI — CSS handles theming/scaling/animation
  far more directly than a native Rust GUI toolkit (egui/iced/Slint) would
  at this UI's level of custom styling, and the standard web platform
  already has a mature focus/accessibility model to build directional
  navigation on top of.
- Tauri's IPC (`invoke`/`listen`) gives a clean, typed boundary between the
  trusted Rust backend (filesystem, registry, process spawn, network) and
  the front end, which runs with only the permissions explicitly granted in
  `src-tauri/capabilities/`.
- Ships as a native Windows binary using the OS's built-in WebView2 runtime
  — no Chromium bundling, no Node runtime in the shipped app.

A native Rust GUI toolkit remains a viable alternative if a zero-web-tech,
single-binary constraint becomes more important than UI iteration speed;
every crate under `crates/` is UI-framework-agnostic and would be reused
as-is (only `src-tauri` + `web/` would be rewritten).

## 3. Module breakdown

```
Cargo.toml (workspace)
 ├─ readyup-core       Domain models, traits, orchestration contracts.
 │                     No platform-specific APIs, no I/O. Everything else
 │                     depends on this.
 ├─ readyup-data        Persistence: SQLite (library DB), JSON (settings,
 │                     scan cache), file-system art cache.
 ├─ readyup-scanning    Drive/registry scanning, executable heuristics,
 │                     manual add, composite scan orchestration.
 ├─ readyup-metadata    MetadataProvider / ArtProvider implementations:
 │                     icon extraction, SteamGridDB art, IGDB metadata,
 │                     aggregation/merge logic.
 ├─ readyup-input       Gamepad polling (gilrs) + translation into semantic
 │                     NavigationCommands.
 ├─ src-tauri            Tauri app: commands, app state (DI composition
 │                     root), window/event wiring.
 └─ web/                 Vite + TypeScript front end: library grid, game
                        details/art editor, settings, full-screen shell,
                        directional focus manager.
```

Dependency direction is strictly one-way:

```
src-tauri
   │
   ├──> readyup-input
   ├──> readyup-metadata ──> readyup-core
   ├──> readyup-scanning ──> readyup-core
   └──> readyup-data ─────> readyup-core

readyup-core has no dependency on any other workspace crate.
web/ talks to src-tauri only through Tauri invoke()/listen(), never
directly to the filesystem, registry, or network.
```

This keeps scanning/metadata/input testable and reusable independent of the
UI, and lets `readyup-core` stay a plain data+contracts crate (it's the one
crate every unit test and every other crate can depend on without pulling
in SQLite, HTTP, or Windows APIs).

Windows-only code is isolated behind `cfg(windows)` with a stub on other
platforms (registry scanning returns an empty list; icon extraction and
gamepad polling return `None`), so `cargo check`/`test`/`clippy` work on any
OS — only the actual running application is Windows-only.

## 4. Data model

### 4.1 `Game` (`readyup_core::models::Game`)

| Field              | Type                | Notes                                          |
|--------------------|---------------------|-------------------------------------------------|
| id                 | Uuid                | Stable identity, generated on first discovery.  |
| title              | String              | Display name; user-editable.                    |
| sorting_title      | String              | Normalized ("The Witcher 3" → "Witcher 3, The"). |
| description        | Option\<String\>    | Long-form summary.                              |
| publisher          | Option\<String\>    |                                                   |
| developer          | Option\<String\>    |                                                   |
| executable_path    | String              | Absolute path to the launch target.             |
| install_directory  | String              | Root folder used for re-scans / art lookup.      |
| source             | GameSource          | Registry, DriveScan, Manual, Steam, Epic, ...   |
| art                | Vec\<ArtAsset\>     | One entry per populated art slot.               |
| playtime_minutes   | i64                 | Accumulated playtime.                            |
| last_played_utc    | Option\<DateTime\>  |                                                   |
| date_added_utc     | DateTime            |                                                   |
| tags               | Vec\<String\>       | User/metadata tags.                              |
| launch_arguments   | Option\<String\>    | Optional CLI args passed on launch.              |
| is_hidden          | bool                | Soft-hide from library without deleting.         |
| is_favorite        | bool                |                                                   |
| manually_edited_fields | HashSet\<GameField\> | Fields the aggregator must never overwrite.  |

### 4.2 `ArtAsset`

One replaceable art slot (`ArtAssetType`: Icon, Banner, BoxArt, Background).
Stores `local_path`, optional `source_url`, dimensions, and provenance
(`ArtSource`: LocalFile, SteamGridDb, Extracted).

### 4.3 `MetadataRecord`

A provider's *proposed* field values for a game before merge, tagged with a
`confidence` (0.0–1.0) and `provider_name`, so the aggregator can prefer
higher-confidence/non-empty values. `Game.manually_edited_fields` is the
other half of that contract: the aggregator skips any field present in that
set regardless of confidence.

### 4.4 `AppSettings`

UI scale (0.75–1.5), preferred startup mode (Windowed/FullScreen), controller
deadzone, library folders, API keys for optional online providers
(SteamGridDB, IGDB), and raw-drive-scan opt-in — stored in
`%LOCALAPPDATA%\ReadyUp\settings.json`.

### 4.5 Storage (`readyup-data`)

- **SQLite** (`%LOCALAPPDATA%\ReadyUp\library.db`, via `rusqlite` with the
  bundled SQLite) for the `games` table — a handful of columns (id, title,
  sorting_title, executable_path, favorite/hidden flags, playtime, dates)
  are indexed for trivial favorites/search/sort queries, and the full `Game`
  (including nested `art`/`tags`/`manually_edited_fields`) is stored as a
  JSON blob in a `data` column, so adding a field to the domain model never
  needs a schema migration.
- **JSON** for `AppSettings` and the scan cache (`scan-cache.json`) — small,
  human-editable, no migration story needed.
- **File-system art cache** under `%LOCALAPPDATA%\ReadyUp\ArtCache\{gameId}\`
  — keeps the DB free of BLOBs; the front end loads art straight from disk
  via Tauri's `convertFileSrc`.

`ScanCache` (directory mtime/entry-count fingerprints, used to skip
unchanged install directories on re-scan) is defined in `readyup-core` as
plain data — `readyup-scanning` reads/writes it in memory, `readyup-data`
persists it to disk — so `readyup-scanning` doesn't need a dependency on
`readyup-data` just to use the cache.

## 5. Game scanning pipeline

```
                 readyup_scanning::scan_streaming()
        ┌───────────────────┼───────────────────┐
        ▼                   ▼                    ▼
┌───────────────┐  ┌──────────────────────┐  ┌─────────────────────┐
│drive_scanner    │  │registry_scanner       │  │manual                │
│(walks known     │  │(Uninstall registry    │  │(user-picked exe/dir) │
│install roots)   │  │keys, Windows only)     │  │                      │
└───────┬────────┘  └──────────────────────┘  └─────────────────────┘
        ▼
┌────────────────────┐
│heuristics            │  scores candidate .exe files (excludes
│                     │  uninstallers/redistributables/launchers by
│                     │  filename & path patterns, prefers exe co-located
│                     │  with game assets, matches folder name to title)
└─────────┬───────────┘
          ▼
┌────────────────────┐        each unique Game sent on an
│     ScanCache         │◄──── mpsc::Sender<Game> as it's
│ (skip unchanged dirs │      found, deduped by normalized
│  via mtime/size hash)│      executable path
└──────────────────────┘
```

`scan_streaming()` runs the registry scan (most trusted source — real
installs register themselves) and the known-install-root drive scan, dedupes
by normalized executable path, and sends each unique `Game` on an
`mpsc::Sender<Game>` as soon as it's found, so `src-tauri::commands::start_scan`
can persist + emit it to the front end incrementally instead of blocking on
a full scan. An opt-in, depth-limited raw drive walk (`raw_drive_scan`) is
available for anything installed outside the known roots.

## 6. Metadata pipeline

```
Game ──> MetadataAggregator::enrich(&mut game)
           │  (all providers run concurrently, 8s per-provider timeout)
           ├─> LocalHeuristicProvider        (confidence floor; icon
           │                                  extraction is a separate call,
           │                                  extract_icon_bytes, since
           │                                  MetadataRecord has no raw-bytes
           │                                  field)
           ├─> SteamGridDbProvider            (banner/box-art/hero/icon
           │                                  search, optional — requires
           │                                  API key, invoked on demand via
           │                                  the "Change Game Art" flow,
           │                                  not automatically per scan)
           └─> IgdbProvider                   (description, publisher/
                                               developer, optional —
                                               requires a Twitch app)
```

Each provider implements `MetadataProvider` (text fields); `ArtProvider`
(image search) is implemented separately by `SteamGridDbProvider` and
invoked explicitly by the `search_art`/`apply_remote_art` commands rather
than automatically during a scan, since art search needs a user-reviewed
result (the "Change Game Art" picker), unlike text fields which can be
merged automatically. `MetadataAggregator::enrich` merges every provider's
`MetadataRecord`: non-empty + higher-confidence wins per field, and any
field present in `Game.manually_edited_fields` is skipped entirely.
Providers run concurrently via `futures::future::join_all` with a per-call
timeout so a slow/offline API never blocks the rest of enrichment.

## 7. Game-art replacement

- A tile's right-click (desktop) or the gamepad's **Y** button (routed
  through `NavigationCommand::OpenOptions`) opens the art picker modal
  (`web/src/views/artPicker.ts`) with tabs for Icon/Banner/Box Art/Background.
  Each tab offers *Browse local file* (native picker via
  `tauri-plugin-dialog`) and *Search SteamGridDB* (grid of thumbnails,
  click to apply).
- Applying a selection calls `apply_local_art`/`apply_remote_art`, which
  copies/downloads the image into `readyup_data::ArtCache`, updates the
  `Game.art` entry, marks the corresponding `GameField` as manually edited
  (so future automatic enrichment never overwrites it), persists, and emits
  a `game-updated` event — the front end's store re-renders any view
  showing that game immediately.

## 8. Controller support

`readyup-input` polls gamepads via [`gilrs`](https://crates.io/crates/gilrs)
(Windows only — covers XInput, DirectInput, and Bluetooth/DS4-style pads
uniformly, which is broader coverage than a hand-rolled XInput-only wrapper
for the same implementation cost) on a dedicated OS thread:

- Polls every ~8ms (matched to typical 120Hz+ vsync) so the UI never
  perceives input lag.
- D-pad and left-stick (with a configurable deadzone) map to directional
  `NavigationCommand`s with key-repeat: an initial 350ms delay, then a
  110ms repeat rate, the same feel as a keyboard's key repeat.
- `Button::South/East/North/Start` map to `Accept`/`Back`/`OpenOptions`/`Menu`.
- Commands are forwarded to the front end as Tauri `nav-command` events
  (`src-tauri/src/lib.rs`'s `setup` hook), where `web/src/focus.ts`'s
  `dispatchNavigationCommand` routes them through the exact same roving
  directional-focus manager (`moveFocus`) that keyboard arrow keys use — so
  gamepad, keyboard, and mouse hover all converge on one DOM focus model,
  and every view only wires `onAccept`/`onBack`/`onOpenOptions`/`onMenu`.

## 9. Windowed ⇄ full-screen switching

The front end calls Tauri's window API (`getCurrentWindow().setFullscreen()`)
directly — no separate full-screen window/shell to keep in sync, since the
entire UI is one webview whose CSS responds to a `body.big-picture` class
(`web/src/store.ts::setBigPicture`) for the larger, couch-distance-friendly
layout. Triggered by:

- **Alt+Enter** (handled in `web/src/main.ts`, not routed through the
  generic `NavigationCommand` dispatcher since it needs the Tauri window
  handle directly).
- The Settings page's "Toggle full screen now" button, or the startup-mode
  checkbox (read on launch in `main.ts::bootstrap`).
- **Start** on the gamepad, but only to *exit* Big Picture back to windowed
  — while windowed, Start instead opens Settings (the "main menu"), matching
  the original controller reference.

## 10. UI scaling

The Settings page's UI-scale slider (0.75×–1.5×) sets
`document.documentElement.style.fontSize` (`applyUiScale` in
`web/src/views/settings.ts`). Every size in `style.css` is expressed in
`rem`, so this one root-level change rescales the entire layout (not just a
visual zoom) — directly analogous to the original WPF `LayoutTransform`
approach, implemented with the web platform's native unit system instead of
a render-tree transform.

## 11. Event flow summary

```
User launches app
   → src-tauri's setup hook builds AppState synchronously
        (SqliteGameRepository, JsonSettingsStore, ArtCache, ScanCacheStore)
        before the window loads, so every command can assume it's ready
   → gamepad polling thread spawned, forwarding nav-command events
   → front end boots (web/src/main.ts::bootstrap)
        → installs keyboard navigation + nav-command/game-found/game-updated listeners
        → get_library() + get_settings() populate the initial store
        → applies UI scale, enters full-screen if the startup mode says to
        → kicks off start_scan() in the background (fire-and-forget)
             → readyup_scanning::scan_streaming() → per Game found:
                  → persisted immediately, "scan-game-found" emitted
                       (front end paints it right away)
                  → MetadataAggregator::enrich() + icon extraction run
                       fire-and-forget per game → persisted again →
                       "game-updated" emitted
   → user selects a game → launch_game() → std::process::Command::spawn()
        → last_played_utc persisted immediately, "game-updated" emitted
        → a background task awaits the child process exit, adds elapsed
          minutes to playtime_minutes, persists, emits "game-updated" again
```

## 12. Performance notes

- Scanning and metadata enrichment run entirely off any UI-blocking path:
  the Rust side uses `tokio::spawn`/`spawn_blocking` throughout, and the
  front end never awaits a scan to completion before rendering — each game
  paints as its `scan-game-found` event arrives.
- SQLite access runs on `spawn_blocking` from async command handlers, never
  blocking the Tokio runtime's worker threads.
- The library grid uses CSS Grid with `auto-fill`/`minmax` rather than
  virtualization; this is revisited if real-world libraries (hundreds of
  tiles) show it's needed — the DOM node count is modest enough that it
  likely isn't, but it's a known simplification versus the original WPF
  `VirtualizingStackPanel`.
- Gamepad polling runs on its own dedicated OS thread, isolated from the
  webview's render/layout work.

## 13. Future expansion

- Cloud save sync (per-game save-folder mapping + a pluggable backend:
  OneDrive/Drive/self-hosted).
- Achievements aggregation (read Steam/Xbox APIs where available, fall back
  to local heuristic achievement files).
- Deeper playtime analytics (sessions, heatmap calendar).
- Additional launcher-import providers (Steam/Epic/GOG/Battle.net library
  import instead of relying purely on filesystem+registry heuristics).
- Themes / community skins for the full-screen shell (the web front end
  makes this considerably more approachable than it was under WPF).
- Controller vibration feedback on navigation (gilrs force-feedback).
- Library-grid virtualization if real-world usage shows it's needed.
