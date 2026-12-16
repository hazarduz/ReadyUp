import { invoke } from "@tauri-apps/api/core";

interface UpdateInfo {
  version: string;
  notes: string | null;
  download_url: string;
}

export type UpdateStatus =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "available"; version: string; body: string | null }
  | { phase: "installing" }
  | { phase: "error"; message: string };

type Listener = (status: UpdateStatus) => void;

let status: UpdateStatus = { phase: "idle" };
let pendingDownloadUrl: string | null = null;
const listeners = new Set<Listener>();

function setStatus(next: UpdateStatus): void {
  status = next;
  for (const listener of listeners) listener(status);
}

export function onUpdateStatus(listener: Listener): () => void {
  listeners.add(listener);
  listener(status);
  return () => listeners.delete(listener);
}

export async function checkForUpdates(): Promise<void> {
  setStatus({ phase: "checking" });
  try {
    const update = await invoke<UpdateInfo | null>("check_for_update");
    if (update) {
      pendingDownloadUrl = update.download_url;
      setStatus({ phase: "available", version: update.version, body: update.notes });
    } else {
      pendingDownloadUrl = null;
      setStatus({ phase: "idle" });
    }
  } catch (error) {
    setStatus({ phase: "error", message: String(error) });
  }
}

export async function installPendingUpdate(): Promise<void> {
  if (!pendingDownloadUrl) return;
  setStatus({ phase: "installing" });
  try {
    await invoke("download_and_install_update", { downloadUrl: pendingDownloadUrl });
    // The Rust side quits the app once the installer has launched; if we're
    // still here, something went wrong (e.g. the app didn't actually exit).
  } catch (error) {
    setStatus({ phase: "error", message: String(error) });
  }
}
