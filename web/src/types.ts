// Mirrors the serde-serialized shape of the corresponding Rust types in
// `readyup-core::models`. Kept hand-written (rather than generated) since
// the surface is small and stable; if it drifts, `invoke<T>()` calls will
// just get the wrong TS type, not a runtime crash — worth revisiting with
// `tauri-specta` if the model grows much further.

export type GameSource =
  | "registry"
  | "drive_scan"
  | "manual"
  | "steam"
  | "epic"
  | "gog"
  | "battle_net";

export type ArtAssetType = "icon" | "banner" | "box_art" | "background";

export const ART_ASSET_TYPES: ArtAssetType[] = ["icon", "banner", "box_art", "background"];

export type ArtSource = "local_file" | "steam_grid_db" | "extracted";

export interface ArtAsset {
  asset_type: ArtAssetType;
  local_path: string;
  source_url: string | null;
  source: ArtSource;
  width: number | null;
  height: number | null;
}

export type GameField =
  | "title"
  | "description"
  | "publisher"
  | "developer"
  | "tags"
  | "icon"
  | "banner"
  | "box_art"
  | "background";

export interface Game {
  id: string;
  title: string;
  sorting_title: string;
  description: string | null;
  publisher: string | null;
  developer: string | null;
  executable_path: string;
  install_directory: string;
  source: GameSource;
  art: ArtAsset[];
  playtime_minutes: number;
  last_played_utc: string | null;
  date_added_utc: string;
  tags: string[];
  launch_arguments: string | null;
  is_hidden: boolean;
  is_favorite: boolean;
  manually_edited_fields: GameField[];
}

export type WindowMode = "windowed" | "full_screen";

export interface AppSettings {
  ui_scale: number;
  startup_mode: WindowMode;
  controller_deadzone: number;
  library_folders: string[];
  steamgriddb_api_key: string | null;
  igdb_client_id: string | null;
  igdb_client_secret: string | null;
  enable_raw_drive_scan: boolean;
  raw_drive_scan_max_depth: number;
}

export interface ArtCandidate {
  thumbnail_url: string;
  full_url: string;
  width: number | null;
  height: number | null;
  source: string;
}

export type NavigationCommand =
  | "up"
  | "down"
  | "left"
  | "right"
  | "accept"
  | "back"
  | "open_options"
  | "menu"
  | "toggle_full_screen";

export function artOf(game: Game, type: ArtAssetType): ArtAsset | undefined {
  return game.art.find((a) => a.asset_type === type);
}
