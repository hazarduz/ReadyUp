import { api, artAssetSrc } from "../api";
import { artOf, type Game } from "../types";
import { getState, navigate, setRescanningArt, sortedVisibleGames } from "../store";
import { setNavigationHandlers } from "../focus";
import { openArtPicker } from "./artPicker";

let focusedGameId: string | null = null;

export function renderLibrary(root: HTMLElement): void {
  const games = sortedVisibleGames();
  const state = getState();

  root.innerHTML = "";

  const header = document.createElement("header");
  header.className = "library-header";
  header.innerHTML = `
    <h1>ReadyUp</h1>
    <div class="library-actions">
      <button data-focusable class="button" id="scan-button">${state.scanning ? "Scanning…" : "Scan for games"}</button>
      <button data-focusable class="button" id="rescan-art-button" ${state.rescanningArt ? "disabled" : ""}>${state.rescanningArt ? "Re-scanning artwork…" : "Re-scan artwork"}</button>
      <button data-focusable class="button" id="add-exe-button">Add executable…</button>
      <button data-focusable class="button" id="add-folder-button">Add folder…</button>
      <button data-focusable class="button ghost" id="settings-button">Settings</button>
    </div>
  `;
  root.appendChild(header);

  if (games.length === 0) {
    const empty = document.createElement("div");
    empty.className = "empty-state";
    empty.textContent = state.scanning
      ? "Scanning your drives and registry for installed games…"
      : "No games yet. Scan your library or add a game manually.";
    root.appendChild(empty);
  } else {
    const grid = document.createElement("div");
    grid.className = "game-grid";
    for (const game of games) {
      grid.appendChild(renderTile(game));
    }
    root.appendChild(grid);
  }

  wireHeaderActions(root);

  setNavigationHandlers({
    onAccept: () => {
      const el = document.activeElement as HTMLElement | null;
      el?.click();
    },
    onOpenOptions: () => {
      const id = (document.activeElement as HTMLElement | null)?.dataset.gameId;
      if (id) openArtPicker(id);
    },
    onBack: () => {},
  });

  restoreFocus(root);
}

function renderTile(game: Game): HTMLElement {
  const tile = document.createElement("button");
  tile.className = "game-tile";
  tile.dataset.focusable = "true";
  tile.dataset.gameId = game.id;
  tile.setAttribute("tabindex", "0");

  const boxArt = artOf(game, "box_art") ?? artOf(game, "banner") ?? artOf(game, "icon");
  const src = artAssetSrc(boxArt);

  tile.innerHTML = `
    ${src ? `<img src="${src}" alt="" draggable="false" />` : `<div class="tile-placeholder">${escapeHtml(game.title.slice(0, 1))}</div>`}
    <span class="tile-title">${escapeHtml(game.title)}</span>
    ${game.is_favorite ? '<span class="favorite-badge" title="Favorite">★</span>' : ""}
  `;

  tile.addEventListener("click", () => {
    focusedGameId = game.id;
    navigate({ name: "details", gameId: game.id });
  });
  tile.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    openArtPicker(game.id);
  });
  tile.addEventListener("focus", () => {
    focusedGameId = game.id;
  });

  return tile;
}

function wireHeaderActions(root: HTMLElement): void {
  root.querySelector<HTMLButtonElement>("#scan-button")?.addEventListener("click", () => {
    void api.startScan();
  });
  root.querySelector<HTMLButtonElement>("#rescan-art-button")?.addEventListener("click", () => {
    setRescanningArt(true);
    void api.rescanArt().finally(() => setRescanningArt(false));
  });
  root.querySelector<HTMLButtonElement>("#settings-button")?.addEventListener("click", () => {
    navigate({ name: "settings" });
  });
  root.querySelector<HTMLButtonElement>("#add-exe-button")?.addEventListener("click", async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({
      multiple: false,
      filters: [{ name: "Executable", extensions: ["exe"] }],
    });
    if (typeof path === "string") {
      await api.manualAddExecutable(path);
    }
  });
  root.querySelector<HTMLButtonElement>("#add-folder-button")?.addEventListener("click", async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({ directory: true, multiple: false });
    if (typeof path === "string") {
      await api.manualAddFolder(path);
    }
  });
}

function restoreFocus(root: HTMLElement): void {
  const target = focusedGameId
    ? root.querySelector<HTMLElement>(`[data-game-id="${CSS.escape(focusedGameId)}"]`)
    : null;
  (target ?? root.querySelector<HTMLElement>("[data-focusable]"))?.focus();
}

function escapeHtml(value: string): string {
  const div = document.createElement("div");
  div.textContent = value;
  return div.innerHTML;
}
