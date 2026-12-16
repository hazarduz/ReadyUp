import { api, artAssetSrc } from "../api";
import { artOf, type ArtAssetType, type Game } from "../types";
import { getState, navigate } from "../store";
import { setNavigationHandlers } from "../focus";
import { openArtPicker } from "./artPicker";

export function renderDetails(root: HTMLElement, gameId: string): void {
  const game = getState().games.find((g) => g.id === gameId);
  if (!game) {
    navigate({ name: "library" });
    return;
  }

  root.innerHTML = "";
  const background = artOf(game, "background") ?? artOf(game, "banner");
  const backgroundSrc = artAssetSrc(background);

  const container = document.createElement("div");
  container.className = "details-view";
  if (backgroundSrc) {
    container.style.setProperty("--details-background", `url("${backgroundSrc}")`);
    container.classList.add("has-background");
  }

  const minutes = game.playtime_minutes;
  const playtime =
    minutes >= 60 ? `${Math.floor(minutes / 60)}h ${minutes % 60}m` : `${minutes}m`;

  container.innerHTML = `
    <button data-focusable class="button ghost back-button" id="back-button">← Back</button>
    <div class="details-card">
      <div class="art-column">
        ${artCell(game, "box_art")}
        ${artCell(game, "icon")}
      </div>
      <div class="info-column">
        <input data-focusable class="title-input" id="title-input" value="${attr(game.title)}" />
        <div class="meta-row">
          <span>${escapeHtml(game.publisher ?? "Unknown publisher")}</span>
          <span>&middot;</span>
          <span>Played ${playtime}</span>
        </div>
        <textarea data-focusable class="description-input" id="description-input" rows="4" placeholder="Description">${escapeHtml(game.description ?? "")}</textarea>
        <label class="field-label">Launch arguments
          <input data-focusable class="text-input" id="launch-args-input" value="${attr(game.launch_arguments ?? "")}" />
        </label>
        <div class="button-row">
          <button data-focusable class="button primary" id="launch-button">Launch</button>
          <button data-focusable class="button" id="favorite-button">${game.is_favorite ? "★ Favorited" : "☆ Favorite"}</button>
          <button data-focusable class="button" id="change-art-button">Change Game Art</button>
          <button data-focusable class="button ghost" id="hide-button">${game.is_hidden ? "Unhide" : "Hide"}</button>
          <button data-focusable class="button danger" id="remove-button">Remove</button>
          <button data-focusable class="button primary" id="save-button">Save changes</button>
        </div>
      </div>
    </div>
  `;
  root.appendChild(container);

  wireActions(container, game);

  setNavigationHandlers({
    onBack: () => navigate({ name: "library" }),
    onOpenOptions: () => openArtPicker(game.id),
    onAccept: () => {
      const el = document.activeElement as HTMLElement | null;
      el?.click();
    },
  });

  container.querySelector<HTMLElement>("[data-focusable]")?.focus();
}

function artCell(game: Game, type: ArtAssetType): string {
  const asset = artOf(game, type);
  const src = artAssetSrc(asset);
  return `
    <button data-focusable class="art-cell" data-art-type="${type}">
      ${src ? `<img src="${src}" alt="${type}" />` : `<span class="art-placeholder">${type.replace("_", " ")}</span>`}
    </button>
  `;
}

function wireActions(container: HTMLElement, game: Game): void {
  container.querySelector("#back-button")?.addEventListener("click", () => {
    navigate({ name: "library" });
  });

  container.querySelector("#launch-button")?.addEventListener("click", () => {
    void api.launchGame(game.id);
  });

  container.querySelector("#favorite-button")?.addEventListener("click", () => {
    void api.setFavorite(game.id, !game.is_favorite);
  });

  container.querySelector("#hide-button")?.addEventListener("click", () => {
    void api.setHidden(game.id, !game.is_hidden);
    navigate({ name: "library" });
  });

  container.querySelector("#remove-button")?.addEventListener("click", () => {
    if (confirm(`Remove "${game.title}" from your library? This doesn't uninstall the game.`)) {
      void api.deleteGame(game.id).then(() => navigate({ name: "library" }));
    }
  });

  container.querySelectorAll<HTMLElement>("[data-art-type]").forEach((el) => {
    el.addEventListener("click", () => {
      openArtPicker(game.id, el.dataset.artType as ArtAssetType);
    });
  });

  container.querySelector("#save-button")?.addEventListener("click", () => {
    const title =
      container.querySelector<HTMLInputElement>("#title-input")?.value.trim() || game.title;
    const description =
      container.querySelector<HTMLTextAreaElement>("#description-input")?.value.trim() || null;
    const launchArgs =
      container.querySelector<HTMLInputElement>("#launch-args-input")?.value.trim() || null;

    const updated: Game = {
      ...game,
      title,
      description,
      launch_arguments: launchArgs,
    };
    void api.updateGame(updated);
  });
}

function escapeHtml(value: string): string {
  const div = document.createElement("div");
  div.textContent = value;
  return div.innerHTML;
}

function attr(value: string): string {
  return escapeHtml(value).replace(/"/g, "&quot;");
}
