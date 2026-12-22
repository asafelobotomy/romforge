// The lists a platform's games can be cut down to (Favourites, Recently
// played, Most played, Never played, Playing, Finished, Dropped, Hidden),
// what is hidden, and jumping
// through a long list by letter. Pure, so it is tested in Node. A game is
// keyed by its system and title, as favourites and play time are kept.
// `marks`: { favourites, hidden: Sets of keys, hiddenPlatforms: Set of
// system keys, played: Map key → { seconds, sessions, last_played },
// status: Map key → "playing" | "finished" | "dropped" }.

import { gameKey } from "./fullscreen/fshome.js";
import { displayTitle, sortTitle } from "./labels.js";

export const LISTS = [
  ["all", "All"],
  ["fav", "Favourites"],
  ["recent", "Recently played"],
  ["most", "Most played"],
  ["never", "Never played"],
  ["playing", "Playing"],
  ["finished", "Finished"],
  ["dropped", "Dropped"],
  ["hidden", "Hidden"],
];

// How far along a game is, as its player marks it: [value, label].
export const STATUSES = [
  ["playing", "Playing"],
  ["finished", "Finished"],
  ["dropped", "Dropped"],
];
export const statusLabel = (s) => STATUSES.find(([v]) => v === s)?.[1] ?? "";

// Hidden by itself or with its whole platform.
export const hiddenRow = (r, marks) => marks.hidden.has(gameKey(r)) || marks.hiddenPlatforms.has(r.system);

// A game's play time: its own and its versions' (`group`: its rows).
function playOf(group, marks) {
  let seconds = 0;
  let last = 0;
  for (const m of group) {
    const p = marks.played.get(gameKey(m));
    if (!p) continue;
    seconds += p.seconds;
    last = Math.max(last, p.last_played);
  }
  return last ? { seconds, last } : null;
}

// What the filter asks for: the text a title must hold, and the words
// it must not ("soccer -fifa": soccer games but FIFA's; a lone "-" or a
// hyphen inside a word is plain text).
export function filterWords(filter) {
  const lacks = [];
  const has = filter
    .toLowerCase()
    .replace(/(^|\s)-(\S+)/g, (_, space, word) => (lacks.push(word), space))
    .replace(/\s+/g, " ")
    .trim();
  return { has, lacks };
}

// A row's titles as the filter reads them, worked out once per row (kept
// while the row is), not on each letter typed.
const filterText = new WeakMap();
export function lowered(r) {
  let t = filterText.get(r);
  if (t === undefined) {
    t = `${r.title.toLowerCase()}\n${(r.name?.title || "").toLowerCase()}`;
    filterText.set(r, t);
  }
  return t;
}

// The collection a list names ("c:<name>"), if it is one. `marks.collections`:
// Map name → { search, words (its filter, read), games: Set of keys }.
export const collectionOf = (list, marks) => (list?.startsWith?.("c:") ? (marks.collections?.get(list.slice(2)) ?? null) : null);

// Whether a collection holds game `r` (`group`: its rows): one of its
// games, or for a saved search a title its filter finds.
export function inCollection(c, r, group) {
  if (!c.search) return c.games.has(gameKey(r));
  return group.some((m) => (!c.words.has || lowered(m).includes(c.words.has)) && !c.words.lacks.some((w) => lowered(m).includes(w)));
}

// Whether list `list` holds game `r` (`group`: its rows). A hidden game
// is in Hidden and nowhere else.
export function inList(list, r, group, marks) {
  if (hiddenRow(r, marks)) return list === "hidden";
  if (list === "fav") return marks.favourites.has(gameKey(r));
  if (list === "recent" || list === "most") return !!playOf(group, marks);
  if (list === "never") return !playOf(group, marks);
  const c = collectionOf(list, marks);
  if (c) return inCollection(c, r, group);
  if (STATUSES.some(([s]) => s === list)) return marks.status?.get(gameKey(r)) === list;
  return list === "all";
}

// The games of a list in its order: Recently played latest first, Most
// played longest first, the others as the library is sorted.
export function inOrder(list, games, groupOf, marks) {
  if (list !== "recent" && list !== "most") return games;
  const by = list === "recent" ? "last" : "seconds";
  const of = new Map(games.map((r) => [r, playOf(groupOf(r), marks)?.[by] ?? 0]));
  return [...games].sort((a, b) => of.get(b) - of.get(a));
}

// The sidebar's platforms without the hidden ones, each counting only
// the games shown. One whose games are all hidden goes too.
export function shownPlatforms(platforms, rows, marks) {
  if (!marks.hidden.size && !marks.hiddenPlatforms.size) return platforms;
  const gone = new Map();
  for (const r of rows) if (r.main && !r.unmatched && marks.hidden.has(gameKey(r))) gone.set(r.system, (gone.get(r.system) ?? 0) + 1);
  return platforms
    .filter((p) => !p.system || !marks.hiddenPlatforms.has(p.system))
    .map((p) => (gone.has(p.system) ? { ...p, games: Math.max(0, p.games - gone.get(p.system)) } : p))
    .filter((p) => !p.system || p.games > 0 || !gone.has(p.system));
}

// The letter a title is filed under: A to Z, or # for anything else.
export function letterOf(title) {
  const c = (title ?? "").trim().normalize("NFD").charAt(0).toUpperCase();
  return c >= "A" && c <= "Z" ? c : "#";
}

// What a game is filed under in a list sorted by `sort` ("title": its
// letter; "year": its year; else nothing, and the jump goes to the ends).
export function fileUnder(r, sort) {
  if (sort === "title") return letterOf(sortTitle(displayTitle(r)));
  if (sort === "year") return r.year ?? "?";
  if (sort === "platform") return r.system_name ?? "";
  return null;
}

// Jump from `index` to the first of the next (`dir` 1) or the previous
// (-1) run of equal `keys`: the next letter's first game, or back to this
// letter's first and then the one before. Past the last run: the last
// one. Without keys (null): the first or the last.
export function jumpTo(keys, index, dir) {
  const last = keys.length - 1;
  if (last < 0) return 0;
  const i = Math.max(0, Math.min(last, index));
  if (keys[i] === null) return dir > 0 ? last : 0;
  if (dir > 0) {
    for (let j = i + 1; j <= last; j++) if (keys[j] !== keys[i]) return j;
    return last;
  }
  let j = i;
  while (j > 0 && keys[j - 1] === keys[i]) j--;
  if (j < i || j === 0) return j;
  let k = j - 1;
  while (k > 0 && keys[k - 1] === keys[j - 1]) k--;
  return k;
}

// Typing in the list: the first game whose title starts with what was
// typed (`typed`, lower case), else the first holding it as a word.
export function typedMatch(rows, typed) {
  const games = rows.filter((r) => !r.head && r.main);
  const t = (r) => displayTitle(r).toLowerCase();
  return (games.find((r) => t(r).startsWith(typed)) ?? games.find((r) => t(r).includes(` ${typed}`)))?.id ?? null;
}

// The fullscreen mode's triggers: from game `index` of `games` (sorted by
// `sort`; `plain`: a list with no such order) to the next or previous
// letter or year. Returns { index, under } (what it landed on, to show).
export function jumpGame(games, index, dir, sort, plain = false) {
  const keys = games.map((g) => (plain ? null : fileUnder(g, sort)));
  const to = jumpTo(keys, index, dir);
  return { index: to, under: keys[to] === null ? "" : String(keys[to]) };
}
