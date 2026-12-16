import type { AppSettings, Game } from "./types";

export type View = { name: "library" } | { name: "details"; gameId: string } | { name: "settings" };

interface AppStore {
  games: Game[];
  settings: AppSettings | null;
  scanning: boolean;
  rescanningArt: boolean;
  view: View;
  bigPicture: boolean;
}

type Listener = () => void;

const state: AppStore = {
  games: [],
  settings: null,
  scanning: false,
  rescanningArt: false,
  view: { name: "library" },
  bigPicture: false,
};

const listeners = new Set<Listener>();

export function getState(): Readonly<AppStore> {
  return state;
}

export function subscribe(listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function notify(): void {
  for (const listener of listeners) listener();
}

export function setGames(games: Game[]): void {
  state.games = games;
  notify();
}

export function upsertGame(game: Game): void {
  const index = state.games.findIndex((g) => g.id === game.id);
  if (index >= 0) {
    state.games = [...state.games.slice(0, index), game, ...state.games.slice(index + 1)];
  } else {
    state.games = [...state.games, game];
  }
  notify();
}

export function removeGame(id: string): void {
  state.games = state.games.filter((g) => g.id !== id);
  notify();
}

export function setSettings(settings: AppSettings): void {
  state.settings = settings;
  notify();
}

export function setScanning(value: boolean): void {
  state.scanning = value;
  notify();
}

export function setRescanningArt(value: boolean): void {
  state.rescanningArt = value;
  notify();
}

export function navigate(view: View): void {
  state.view = view;
  notify();
}

export function setBigPicture(value: boolean): void {
  state.bigPicture = value;
  document.body.classList.toggle("big-picture", value);
  notify();
}

export function sortedVisibleGames(): Game[] {
  return [...state.games]
    .filter((g) => !g.is_hidden)
    .sort((a, b) => a.sorting_title.localeCompare(b.sorting_title));
}
