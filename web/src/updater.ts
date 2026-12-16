import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type UpdateStatus =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "available"; version: string; body: string | null }
  | { phase: "installing" }
  | { phase: "error"; message: string };

type Listener = (status: UpdateStatus) => void;

let status: UpdateStatus = { phase: "idle" };
let pending: Update | null = null;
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
    const update = await check();
    if (update) {
      pending = update;
      setStatus({ phase: "available", version: update.version, body: update.body ?? null });
    } else {
      setStatus({ phase: "idle" });
    }
  } catch (error) {
    setStatus({ phase: "error", message: String(error) });
  }
}

export async function installPendingUpdate(): Promise<void> {
  if (!pending) return;
  setStatus({ phase: "installing" });
  try {
    await pending.downloadAndInstall();
    await relaunch();
  } catch (error) {
    setStatus({ phase: "error", message: String(error) });
  }
}

export function dismissUpdate(): void {
  pending = null;
  setStatus({ phase: "idle" });
}
