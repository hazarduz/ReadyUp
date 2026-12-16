# ReadyUp

A modern, Steam Big Picture–style video game launcher for Windows, built on
**Rust** and **Tauri 2** with a TypeScript/Vite front end. ReadyUp scans your
drives and the registry for installed games (plus manual add), fetches and
lets you edit metadata and box art/banners/icons/backgrounds, and is fully
navigable with keyboard, mouse, or a gamepad in both windowed and full-screen
("Big Picture") modes.

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the full module
breakdown, data model, and event flow.

> This is a from-scratch Rust + Tauri rewrite of the original .NET/WPF
> ReadyUp. The domain model and feature set carry over; the implementation
> and UI do not.

## Download

Prebuilt Windows installers are published as a GitHub Release whenever the
app version is bumped on `main` — no sign-in required, unlike Actions
artifacts:

**[Download the latest release](https://github.com/hazarduz/ReadyUp/releases/latest)**
(`.msi` or the `.exe` NSIS installer; either one installs ReadyUp).

ReadyUp also checks for updates on startup (and from Settings) and can
download and install new releases in place.

## Features

- **Game discovery** — scans known install roots (Steam/Epic/GOG/Battle.net/
  Program Files/custom folders), the Windows Uninstall registry, and
  optionally a depth-limited raw drive walk; plus manual add by exe or folder.
- **Metadata** — icon extraction from the game's executable, and optional
  online enrichment (IGDB descriptions/publisher/developer, SteamGridDB art),
  all merged without ever overwriting a field you've manually edited.
- **Game-art replacement** — right-click a tile (desktop) or press **Y**
  (gamepad) to open *Change Game Art* with tabs for icon/banner/box
  art/background — browse a local file or search SteamGridDB.
- **Windowed + full-screen ("Big Picture")** modes, toggled via Alt+Enter,
  the Settings page, or Start (full-screen → windowed, gamepad).
- **Full controller support** — D-pad/stick directional navigation with
  key-repeat, A to select, B to back out, Y for game options, Start for the
  main menu — routed through the same roving-focus model the keyboard and
  mouse use, so all three input methods stay in sync.
- **Manual UI scaling** (0.75×–1.5×) via a settings slider.

## Project layout

```
Cargo.toml                   Rust workspace root
crates/
  readyup-core/               Domain models + service traits (no I/O, no platform APIs)
  readyup-data/                SQLite library DB, JSON settings/scan-cache, art cache
  readyup-scanning/            Drive scanner, Windows registry scanner, executable heuristics, manual add
  readyup-metadata/            Icon extraction, SteamGridDB + IGDB providers, aggregator
  readyup-input/               Gamepad polling (gilrs, Windows-only) -> NavigationCommand
src-tauri/                     Tauri app: commands, app state, composition root
web/                           Vite + TypeScript front end (library grid, details, settings, art picker)
docs/
  ARCHITECTURE.md              Full architecture writeup
```

Dependencies flow one way: `src-tauri` → `{readyup-data, readyup-scanning,
readyup-metadata, readyup-input}` → `readyup-core`. The web front end talks
to `src-tauri` exclusively through Tauri `invoke()` commands and
`listen()` events — it has no direct access to the filesystem or network
beyond what Tauri's plugin permission system (`src-tauri/capabilities/`)
grants.

Windows-only code (registry scanning, icon extraction, gamepad polling) is
behind `cfg(windows)` with cross-platform stubs, so the whole workspace
builds, lints, and unit-tests on any OS; only the Windows build is a fully
functional application (the gamepad/registry/icon-extraction pieces
no-op elsewhere, by design).

## Requirements

- Windows 10/11 (x64) to run the built app.
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain).
- [Node.js](https://nodejs.org/) 20+ and npm, for the front end.
- The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for
  your platform (on Windows: the WebView2 runtime, which ships with modern
  Windows 10/11, and the MSVC build tools).

## Building & running

```powershell
npm install                 # installs the Tauri CLI at the repo root
npm --prefix web install    # installs the front-end dependencies

npm run tauri dev           # dev mode: hot-reloading front end + debug build
npm run tauri build         # release build + installer (NSIS/MSI) under target/release/bundle
```

Or work on the pieces independently:

```powershell
cargo check --workspace     # type-check every crate (works on any OS)
cargo test --workspace      # run unit tests
cargo clippy --workspace --all-targets
```

On first run ReadyUp creates `%LOCALAPPDATA%\ReadyUp\` for its library
database (`library.db`), settings (`settings.json`), scan cache
(`scan-cache.json`), and art cache (`ArtCache\`).

### Optional online providers

Both are optional — the app is fully usable offline via local heuristics
(icon extraction). Configure keys in **Settings**:

- **SteamGridDB** — art search (banners/box art/backgrounds/icons). Get a
  free API key at steamgriddb.com (account → Preferences → API).
- **IGDB** — descriptions/publisher/developer. Requires a Twitch developer
  application (id.twitch.tv/oauth2 client credentials) — IGDB authenticates
  through Twitch.

## Key dependencies

| Crate/package | Purpose |
|---|---|
| `rusqlite` (bundled) | Library database |
| `winreg` (Windows only) | Uninstall-key registry scanning |
| `windows` (Windows only) | Executable icon extraction (`ExtractIconExW`) |
| `image` | PNG encode/decode for extracted icons and art |
| `gilrs` (Windows only) | Gamepad polling |
| `reqwest` | SteamGridDB/IGDB HTTP clients |
| `tauri` 2 + `tauri-plugin-dialog`/`tauri-plugin-opener` | App shell, native file/folder picker |
| `@tauri-apps/api` | Front-end bindings to Tauri commands/events |

## Controller reference

| Input | Action |
|---|---|
| D-Pad / Left Stick | Navigate |
| A | Select / Launch |
| B | Back / Close overlay |
| Y | Open game options (Change Game Art) |
| Start | Open main menu (windowed) / exit Big Picture (full-screen) |
| Alt+Enter (keyboard) | Toggle windowed ⇄ full-screen |

## Roadmap

Cloud save sync, achievements aggregation, deeper playtime analytics,
native Steam/Epic/GOG library import, community themes, and controller
vibration feedback — see [`docs/ARCHITECTURE.md § 13`](docs/ARCHITECTURE.md#13-future-expansion).
