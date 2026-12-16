import type { NavigationCommand } from "./types";

type Direction = "up" | "down" | "left" | "right";

/**
 * Roving-focus directional navigation for a "Big Picture"-style UI: finds
 * every `[data-focusable]` element currently in the DOM and moves browser
 * focus to the best candidate in the requested direction, using the same
 * geometric approach keyboard/gamepad navigation libraries typically use
 * (minimize perpendicular offset, then distance, among elements actually
 * ahead of the current one in that direction).
 *
 * This keeps keyboard arrows, gamepad d-pad/stick, and mouse hover all
 * converging on one focus model, same as the original WPF app's
 * `GamepadFocusBehavior` routed through WPF's native focus system.
 */
export function moveFocus(direction: Direction): void {
  const candidates = Array.from(
    document.querySelectorAll<HTMLElement>("[data-focusable]"),
  ).filter((el) => el.offsetParent !== null);
  if (candidates.length === 0) return;

  const current = document.activeElement as HTMLElement | null;
  if (!current || !candidates.includes(current)) {
    candidates[0].focus();
    return;
  }

  const currentRect = current.getBoundingClientRect();
  const currentCenter = {
    x: currentRect.left + currentRect.width / 2,
    y: currentRect.top + currentRect.height / 2,
  };

  let best: HTMLElement | null = null;
  let bestScore = Infinity;

  for (const candidate of candidates) {
    if (candidate === current) continue;
    const rect = candidate.getBoundingClientRect();
    const center = { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    const dx = center.x - currentCenter.x;
    const dy = center.y - currentCenter.y;

    let primary: number;
    let perpendicular: number;
    switch (direction) {
      case "up":
        if (dy >= -1) continue;
        primary = -dy;
        perpendicular = Math.abs(dx);
        break;
      case "down":
        if (dy <= 1) continue;
        primary = dy;
        perpendicular = Math.abs(dx);
        break;
      case "left":
        if (dx >= -1) continue;
        primary = -dx;
        perpendicular = Math.abs(dy);
        break;
      case "right":
        if (dx <= 1) continue;
        primary = dx;
        perpendicular = Math.abs(dy);
        break;
    }

    // Weight perpendicular offset heavily so navigation stays within the
    // same row/column until nothing remains in that direction, then falls
    // through to the nearest element overall.
    const score = perpendicular * 3 + primary;
    if (score < bestScore) {
      bestScore = score;
      best = candidate;
    }
  }

  best?.focus();
  best?.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
}

/** Routes a semantic `NavigationCommand` (from keyboard or gamepad) to the
 * focus manager plus an "activate"/"dismiss" callback the active view
 * supplies for Accept/Back/OpenOptions/Menu. */
export interface NavigationHandlers {
  onAccept?: () => void;
  onBack?: () => void;
  onOpenOptions?: () => void;
  onMenu?: () => void;
  onToggleFullScreen?: () => void;
}

let activeHandlers: NavigationHandlers = {};

export function setNavigationHandlers(handlers: NavigationHandlers): void {
  activeHandlers = handlers;
}

export function getNavigationHandlers(): NavigationHandlers {
  return activeHandlers;
}

export function dispatchNavigationCommand(command: NavigationCommand): void {
  switch (command) {
    case "up":
    case "down":
    case "left":
    case "right":
      moveFocus(command);
      break;
    case "accept":
      activeHandlers.onAccept?.();
      break;
    case "back":
      activeHandlers.onBack?.();
      break;
    case "open_options":
      activeHandlers.onOpenOptions?.();
      break;
    case "menu":
      activeHandlers.onMenu?.();
      break;
    case "toggle_full_screen":
      activeHandlers.onToggleFullScreen?.();
      break;
  }
}

const KEY_TO_COMMAND: Record<string, NavigationCommand> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Enter: "accept",
  Escape: "back",
  Backspace: "back",
};

export function installKeyboardNavigation(): void {
  window.addEventListener("keydown", (event) => {
    // Alt+Enter is handled by main.ts directly (it needs the Tauri window
    // handle to actually flip full-screen state, which this module
    // intentionally has no dependency on).
    if (event.altKey && event.key === "Enter") return;

    // Don't steal arrow/enter navigation while the user is typing in a
    // text field, text area, or similar editable control.
    const target = event.target as HTMLElement | null;
    const isEditing =
      target?.tagName === "INPUT" || target?.tagName === "TEXTAREA" || target?.isContentEditable;
    if (isEditing && event.key !== "Escape") return;

    const command = KEY_TO_COMMAND[event.key];
    if (command) {
      event.preventDefault();
      dispatchNavigationCommand(command);
    }
  });
}
