import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

import type {
  ArtAsset,
  ArtAssetType,
  ArtCandidate,
  AppSettings,
  Game,
  NavigationCommand,
} from "./types";

export const api = {
  getLibrary: () => invoke<Game[]>("get_library"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) => invoke<void>("update_settings", { settings }),
  updateGame: (game: Game) => invoke<void>("update_game", { game }),
  setFavorite: (id: string, value: boolean) => invoke<void>("set_favorite", { id, value }),
  setHidden: (id: string, value: boolean) => invoke<void>("set_hidden", { id, value }),
  deleteGame: (id: string) => invoke<void>("delete_game", { id }),
  manualAddExecutable: (path: string) => invoke<Game>("manual_add_executable", { path }),
  manualAddFolder: (path: string) => invoke<Game>("manual_add_folder", { path }),
  startScan: () => invoke<void>("start_scan"),
  rescanArt: () => invoke<void>("rescan_art"),
  launchGame: (id: string) => invoke<void>("launch_game", { id }),
  searchArt: (query: string, assetType: ArtAssetType) =>
    invoke<ArtCandidate[]>("search_art", { query, assetType }),
  applyLocalArt: (gameId: string, assetType: ArtAssetType, path: string) =>
    invoke<Game>("apply_local_art", { gameId, assetType, path }),
  applyRemoteArt: (gameId: string, assetType: ArtAssetType, candidate: ArtCandidate) =>
    invoke<Game>("apply_remote_art", { gameId, assetType, candidate }),
};

/** Converts a local filesystem art path into a URL Tauri's webview can load. */
export function artAssetSrc(asset: ArtAsset | undefined): string | undefined {
  if (!asset) return undefined;
  return convertFileSrc(asset.local_path);
}

export function onGameFound(handler: (game: Game) => void): Promise<UnlistenFn> {
  return listen<Game>("scan-game-found", (event) => handler(event.payload));
}

export function onGameUpdated(handler: (game: Game) => void): Promise<UnlistenFn> {
  return listen<Game>("game-updated", (event) => handler(event.payload));
}

export function onGameRemoved(handler: (id: string) => void): Promise<UnlistenFn> {
  return listen<string>("game-removed", (event) => handler(event.payload));
}

export function onScanComplete(handler: () => void): Promise<UnlistenFn> {
  return listen("scan-complete", () => handler());
}

export function onArtRescanComplete(handler: () => void): Promise<UnlistenFn> {
  return listen("art-rescan-complete", () => handler());
}

export function onNavCommand(handler: (command: NavigationCommand) => void): Promise<UnlistenFn> {
  return listen<NavigationCommand>("nav-command", (event) => handler(event.payload));
}

export async function toggleFullScreen(): Promise<boolean> {
  const win = getCurrentWindow();
  const isFullscreen = await win.isFullscreen();
  await win.setFullscreen(!isFullscreen);
  return !isFullscreen;
}

export async function setFullScreen(value: boolean): Promise<void> {
  await getCurrentWindow().setFullscreen(value);
}
