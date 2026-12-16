import {
  api,
  onArtRescanComplete,
  onGameFound,
  onGameRemoved,
  onGameUpdated,
  onNavCommand,
  onScanComplete,
  setFullScreen,
  toggleFullScreen,
} from "./api";
import { dispatchNavigationCommand, installKeyboardNavigation } from "./focus";
import {
  getState,
  navigate,
  removeGame,
  setBigPicture,
  setGames,
  setRescanningArt,
  setScanning,
  setSettings,
  subscribe,
  upsertGame,
} from "./store";
import { renderDetails } from "./views/details";
import { renderLibrary } from "./views/library";
import { applyUiScale, renderSettings } from "./views/settings";
import { checkForUpdates, installPendingUpdate, onUpdateStatus } from "./updater";

const appRoot = document.getElementById("app");
if (!appRoot) {
  throw new Error("#app root element is missing");
}

function render(): void {
  const view = getState().view;
  switch (view.name) {
    case "library":
      renderLibrary(appRoot!);
      break;
    case "details":
      renderDetails(appRoot!, view.gameId);
      break;
    case "settings":
      renderSettings(appRoot!);
      break;
  }
}

subscribe(render);

async function bootstrap(): Promise<void> {
  installKeyboardNavigation();

  window.addEventListener("keydown", (event) => {
    // installKeyboardNavigation already maps most keys to NavigationCommands
    // via dispatchNavigationCommand; Alt+Enter is handled there too, this
    // listener only needs to actually flip full-screen state since the
    // focus module has no Tauri window handle of its own.
    if (event.altKey && event.key === "Enter") {
      void toggleFullScreenNow();
    }
  });

  await onNavCommand((command) => {
    if (command === "toggle_full_screen") {
      void toggleFullScreenNow();
      return;
    }
    // Start is "open the main menu", except in Big Picture mode, where it
    // instead drops back to windowed (Big Picture is meant to stay
    // full-screen otherwise) — matches the original controller reference.
    if (command === "menu") {
      if (getState().bigPicture) {
        void toggleFullScreenNow();
      } else {
        navigate({ name: "settings" });
      }
      return;
    }
    dispatchNavigationCommand(command);
  });

  await onGameFound((game) => upsertGame(game));
  await onGameUpdated((game) => upsertGame(game));
  await onGameRemoved((id) => removeGame(id));
  await onScanComplete(() => setScanning(false));
  await onArtRescanComplete(() => setRescanningArt(false));

  const [games, settings] = await Promise.all([api.getLibrary(), api.getSettings()]);
  setGames(games);
  setSettings(settings);
  applyUiScale(settings.ui_scale);

  if (settings.startup_mode === "full_screen") {
    await setFullScreen(true);
    setBigPicture(true);
  }

  render();

  // Kick off a background scan on every launch so newly installed games
  // show up without the user remembering to click "Scan".
  setScanning(true);
  void api.startScan().finally(() => setScanning(false));

  installUpdateBanner();
  void checkForUpdates();
}

function installUpdateBanner(): void {
  const banner = document.createElement("div");
  banner.className = "update-banner";
  banner.hidden = true;
  document.body.appendChild(banner);

  onUpdateStatus((status) => {
    if (status.phase === "available") {
      banner.hidden = false;
      banner.innerHTML = `
        <span>A new version of ReadyUp is available (v${status.version}).</span>
        <button data-focusable class="button primary" id="update-banner-install">Update &amp; restart</button>
        <button data-focusable class="button ghost" id="update-banner-dismiss">Later</button>
      `;
      banner.querySelector("#update-banner-install")?.addEventListener("click", () => {
        void installPendingUpdate();
      });
      banner.querySelector("#update-banner-dismiss")?.addEventListener("click", () => {
        banner.hidden = true;
      });
    } else if (status.phase === "installing") {
      banner.hidden = false;
      banner.innerHTML = `<span>Downloading update…</span>`;
    } else {
      banner.hidden = true;
      banner.innerHTML = "";
    }
  });
}

async function toggleFullScreenNow(): Promise<void> {
  const nowFullscreen = await toggleFullScreen();
  setBigPicture(nowFullscreen);
}

void bootstrap();
