import { api, setFullScreen } from "../api";
import { getState, navigate, setSettings } from "../store";
import { setNavigationHandlers } from "../focus";
import { checkForUpdates, onUpdateStatus, type UpdateStatus } from "../updater";
import type { AppSettings } from "../types";

export function renderSettings(root: HTMLElement): void {
  const settings = getState().settings;
  if (!settings) return;

  root.innerHTML = "";
  const container = document.createElement("div");
  container.className = "settings-view";
  container.innerHTML = `
    <button data-focusable class="button ghost back-button" id="back-button">← Back</button>
    <h1>Settings</h1>

    <section class="settings-section">
      <h2>Display</h2>
      <label class="field-label">UI scale (${settings.ui_scale.toFixed(2)}×)
        <input data-focusable type="range" id="ui-scale" min="0.75" max="1.5" step="0.05" value="${settings.ui_scale}" />
      </label>
      <label class="field-label checkbox">
        <input data-focusable type="checkbox" id="startup-fullscreen" ${settings.startup_mode === "full_screen" ? "checked" : ""} />
        Start in full-screen (Big Picture) mode
      </label>
      <button data-focusable class="button" id="toggle-fullscreen-now">Toggle full screen now (Alt+Enter)</button>
    </section>

    <section class="settings-section">
      <h2>Controller</h2>
      <label class="field-label">Stick deadzone (${settings.controller_deadzone.toFixed(2)})
        <input data-focusable type="range" id="deadzone" min="0" max="0.5" step="0.01" value="${settings.controller_deadzone}" />
      </label>
    </section>

    <section class="settings-section">
      <h2>Scanning</h2>
      <label class="field-label checkbox">
        <input data-focusable type="checkbox" id="raw-scan" ${settings.enable_raw_drive_scan ? "checked" : ""} />
        Enable raw drive scan (slower, finds games outside known install roots)
      </label>
    </section>

    <section class="settings-section">
      <h2>Online providers (optional)</h2>
      <label class="field-label">SteamGridDB API key
        <input data-focusable class="text-input" id="steamgriddb-key" value="${attr(settings.steamgriddb_api_key ?? "")}" placeholder="Get one at steamgriddb.com" />
      </label>
      <label class="field-label">IGDB / Twitch client ID
        <input data-focusable class="text-input" id="igdb-client-id" value="${attr(settings.igdb_client_id ?? "")}" />
      </label>
      <label class="field-label">IGDB / Twitch client secret
        <input data-focusable class="text-input" type="password" id="igdb-client-secret" value="${attr(settings.igdb_client_secret ?? "")}" />
      </label>
    </section>

    <section class="settings-section">
      <h2>Updates</h2>
      <p id="update-status-text" class="field-label">Checking for updates…</p>
      <button data-focusable class="button" id="check-updates-button">Check for updates</button>
    </section>

    <div class="button-row">
      <button data-focusable class="button primary" id="save-settings">Save settings</button>
    </div>
  `;
  root.appendChild(container);

  const updateStatusText = container.querySelector<HTMLElement>("#update-status-text");
  onUpdateStatus((status) => {
    if (updateStatusText) updateStatusText.textContent = describeUpdateStatus(status);
  });
  container.querySelector("#check-updates-button")?.addEventListener("click", () => {
    void checkForUpdates();
  });

  container.querySelector("#back-button")?.addEventListener("click", () => {
    navigate({ name: "library" });
  });
  container.querySelector("#toggle-fullscreen-now")?.addEventListener("click", () => {
    void setFullScreen(true);
  });
  container.querySelector("#save-settings")?.addEventListener("click", () => {
    void saveSettings(container, settings);
  });

  setNavigationHandlers({
    onBack: () => navigate({ name: "library" }),
    onAccept: () => {
      const el = document.activeElement as HTMLElement | null;
      el?.click();
    },
  });

  container.querySelector<HTMLElement>("[data-focusable]")?.focus();
}

async function saveSettings(container: HTMLElement, current: AppSettings): Promise<void> {
  const uiScale = Number(container.querySelector<HTMLInputElement>("#ui-scale")?.value ?? current.ui_scale);
  const deadzone = Number(
    container.querySelector<HTMLInputElement>("#deadzone")?.value ?? current.controller_deadzone,
  );
  const startupFullscreen =
    container.querySelector<HTMLInputElement>("#startup-fullscreen")?.checked ?? false;
  const rawScan = container.querySelector<HTMLInputElement>("#raw-scan")?.checked ?? false;
  const steamgriddbKey =
    container.querySelector<HTMLInputElement>("#steamgriddb-key")?.value.trim() || null;
  const igdbClientId =
    container.querySelector<HTMLInputElement>("#igdb-client-id")?.value.trim() || null;
  const igdbClientSecret =
    container.querySelector<HTMLInputElement>("#igdb-client-secret")?.value.trim() || null;

  const updated: AppSettings = {
    ...current,
    ui_scale: uiScale,
    controller_deadzone: deadzone,
    startup_mode: startupFullscreen ? "full_screen" : "windowed",
    enable_raw_drive_scan: rawScan,
    steamgriddb_api_key: steamgriddbKey,
    igdb_client_id: igdbClientId,
    igdb_client_secret: igdbClientSecret,
  };

  await api.updateSettings(updated);
  setSettings(updated);
  applyUiScale(updated.ui_scale);
}

export function applyUiScale(scale: number): void {
  // A layout-level transform (not just a CSS `zoom`) so it composes with
  // DPI scaling the same way the original WPF `LayoutTransform` did; `rem`
  // is already the base unit for every size in style.css, so adjusting the
  // root font-size rescales the whole UI's layout, not just pixels.
  document.documentElement.style.fontSize = `${scale * 16}px`;
}

function describeUpdateStatus(status: UpdateStatus): string {
  switch (status.phase) {
    case "checking":
      return "Checking for updates…";
    case "available":
      return `Version ${status.version} is available — use the banner to update and restart.`;
    case "installing":
      return "Downloading and installing the update…";
    case "error":
      return `Couldn't check for updates: ${status.message}`;
    case "idle":
    default:
      return "You're on the latest version.";
  }
}

function attr(value: string): string {
  const div = document.createElement("div");
  div.textContent = value;
  return div.innerHTML.replace(/"/g, "&quot;");
}
