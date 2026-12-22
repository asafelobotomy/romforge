import { invoke } from "@tauri-apps/api/core";
import { gameKey } from "./fshome.js";
import { filterWords } from "../lists.js";

// Favourites, play time and what is hidden, for the lists of both modes
// (Favourites, Recently played, Most played, Never played, Hidden): loaded
// when the app and the fullscreen mode open and again after a game ends.
export const marks = $state({ favourites: new Set(), played: new Map(), hidden: new Set(), hiddenPlatforms: new Set(), status: new Map(), collections: new Map(), steam: new Set() });

export async function loadMarks() {
  const m = await invoke("marks").catch(() => null);
  if (!m) return;
  marks.favourites = new Set(m.favourites.map(([system, title]) => gameKey({ system, title })));
  marks.played = new Map(m.played.map((p) => [gameKey(p), p]));
  marks.hidden = new Set((m.hidden ?? []).map(([system, title]) => gameKey({ system, title })));
  marks.hiddenPlatforms = new Set(m.hidden_platforms ?? []);
  marks.steam = new Set((m.steam ?? []).map(([system, title]) => gameKey({ system, title })));
  marks.collections = new Map((m.collections ?? []).map((c) => [c.name, { search: c.search, words: filterWords(c.search ?? ""), games: new Set(c.games.map(([system, title]) => gameKey({ system, title }))) }]));
  marks.status = new Map((m.status ?? []).map(([system, title, status]) => [gameKey({ system, title }), status]));
}

export const isFavourite = (r) => !!r && marks.favourites.has(gameKey(r));

// Favourite on or off, kept at once.
export async function toggleFavourite(r) {
  if (!r?.system) return;
  const on = !isFavourite(r);
  const next = new Set(marks.favourites);
  if (on) next.add(gameKey(r));
  else next.delete(gameKey(r));
  marks.favourites = next;
  await invoke("set_favourite", { system: r.system, title: r.title, on }).catch(() => loadMarks());
}

export const isHidden = (r) => !!r && (marks.hidden.has(gameKey(r)) || marks.hiddenPlatforms.has(r.system));

// Hide a game from the lists or show it again, kept at once.
export async function setHidden(r, on) {
  if (!r?.system) return;
  const next = new Set(marks.hidden);
  if (on) next.add(gameKey(r));
  else next.delete(gameKey(r));
  marks.hidden = next;
  await invoke("set_hidden", { system: r.system, title: r.title, on }).catch(() => loadMarks());
}

// The same for a whole platform.
export async function setPlatformHidden(system, on) {
  const next = new Set(marks.hiddenPlatforms);
  if (on) next.add(system);
  else next.delete(system);
  marks.hiddenPlatforms = next;
  await invoke("set_platform_hidden", { system, on }).catch(() => loadMarks());
}

// A Steam entry of the game's own (Settings → Steam writes Steam's list).
export const inSteam = (r) => !!r && marks.steam.has(gameKey(r));
export const setInSteam = (r, on) => invoke("set_in_steam", { system: r.system, title: r.title, on }).then(loadMarks);

export const statusOf = (r) => (r ? (marks.status.get(gameKey(r)) ?? null) : null);

// Mark a game playing, finished or dropped (null: no mark), kept at once.
export async function setStatus(r, status) {
  if (!r?.system) return;
  const next = new Map(marks.status);
  if (status) next.set(gameKey(r), status);
  else next.delete(gameKey(r));
  marks.status = next;
  await invoke("set_status", { system: r.system, title: r.title, status }).catch(() => loadMarks());
}

// Collections (lists.js): made, saved from a filter, taken away, and a
// game put in or taken out. Each is kept, then the marks are read again.
const kept = (cmd, args) => invoke(cmd, args).then(loadMarks);
export const createCollection = (name, search = null) => kept("set_collection", { name, search });
export const deleteCollection = (name) => kept("set_collection", { name, delete: true });
export const inCollectionNow = (name, r) => !!r && !!marks.collections.get(name)?.games.has(gameKey(r));
export const setInCollection = (name, r, on) => (r?.system ? kept("set_in_collection", { name, system: r.system, title: r.title, on }) : null);
