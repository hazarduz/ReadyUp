import { api } from "../api";
import { ART_ASSET_TYPES, type ArtAssetType, type ArtCandidate } from "../types";
import { getState, upsertGame } from "../store";
import { getNavigationHandlers, setNavigationHandlers } from "../focus";

let overlay: HTMLElement | null = null;
let previousHandlers: Parameters<typeof setNavigationHandlers>[0] | null = null;

export function openArtPicker(gameId: string, initialType: ArtAssetType = "box_art"): void {
  const game = getState().games.find((g) => g.id === gameId);
  if (!game) return;

  closeArtPicker();

  overlay = document.createElement("div");
  overlay.className = "modal-overlay";
  overlay.innerHTML = `
    <div class="modal art-picker">
      <h2>Change Game Art — ${escapeHtml(game.title)}</h2>
      <div class="art-type-tabs">
        ${ART_ASSET_TYPES.map(
          (type) =>
            `<button data-focusable class="tab${type === initialType ? " active" : ""}" data-type="${type}">${type.replace("_", " ")}</button>`,
        ).join("")}
      </div>
      <div class="art-picker-actions">
        <button data-focusable class="button" id="browse-local-button">Browse local file…</button>
        <button data-focusable class="button" id="search-remote-button">Search SteamGridDB</button>
      </div>
      <div class="art-results" id="art-results"></div>
      <button data-focusable class="button ghost modal-close" id="close-art-picker">Close</button>
    </div>
  `;
  document.body.appendChild(overlay);

  let currentType = initialType;

  const tabs = overlay.querySelectorAll<HTMLButtonElement>(".tab");
  tabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      tabs.forEach((t) => t.classList.remove("active"));
      tab.classList.add("active");
      currentType = tab.dataset.type as ArtAssetType;
      clearResults();
    });
  });

  overlay.querySelector("#browse-local-button")?.addEventListener("click", async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({
      multiple: false,
      filters: [{ name: "Image", extensions: ["png", "jpg", "jpeg", "webp", "ico"] }],
    });
    if (typeof path === "string") {
      const updated = await api.applyLocalArt(gameId, currentType, path);
      upsertGame(updated);
      closeArtPicker();
    }
  });

  overlay.querySelector("#search-remote-button")?.addEventListener("click", async () => {
    const results = await api.searchArt(game.title, currentType);
    renderResults(results, gameId, currentType);
  });

  overlay.querySelector("#close-art-picker")?.addEventListener("click", closeArtPicker);
  overlay.addEventListener("click", (event) => {
    if (event.target === overlay) closeArtPicker();
  });

  previousHandlers = getNavigationHandlers();
  setNavigationHandlers({
    onBack: closeArtPicker,
    onAccept: () => {
      const el = document.activeElement as HTMLElement | null;
      el?.click();
    },
  });

  overlay.querySelector<HTMLElement>("[data-focusable]")?.focus();
}

function renderResults(results: ArtCandidate[], gameId: string, assetType: ArtAssetType): void {
  const container = overlay?.querySelector<HTMLElement>("#art-results");
  if (!container) return;
  if (results.length === 0) {
    container.innerHTML = `<p class="empty-state">No results found.</p>`;
    return;
  }
  container.innerHTML = "";
  for (const candidate of results) {
    const button = document.createElement("button");
    button.className = "art-result";
    button.dataset.focusable = "true";
    button.innerHTML = `<img src="${candidate.thumbnail_url}" alt="" loading="lazy" />`;
    button.addEventListener("click", async () => {
      const updated = await api.applyRemoteArt(gameId, assetType, candidate);
      upsertGame(updated);
      closeArtPicker();
    });
    container.appendChild(button);
  }
}

function clearResults(): void {
  const container = overlay?.querySelector<HTMLElement>("#art-results");
  if (container) container.innerHTML = "";
}

export function closeArtPicker(): void {
  overlay?.remove();
  overlay = null;
  if (previousHandlers) {
    setNavigationHandlers(previousHandlers);
    previousHandlers = null;
  }
}

function escapeHtml(value: string): string {
  const div = document.createElement("div");
  div.textContent = value;
  return div.innerHTML;
}
