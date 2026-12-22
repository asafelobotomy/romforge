// The fullscreen mode's home lists (stage 2, step 6): the platforms along
// the top, with All games and, when they have games, Favourites, Recently
// played and Most played first; and the games of whichever is picked.
// Pure, so it is tested in Node. A game is keyed by its system and title,
// as favourites and play time are kept.

import { displayTitle, sortTitle } from "../labels.js";
import { inCollection } from "../lists.js";
import { passes } from "./fsfilter.js";

export const gameKey = (r) => `${r.system}\t${r.title}`;

// marks: { favourites: Set of keys, played: Map key → { seconds, sessions, last_played } }
export function virtualPlatforms(all, marks) {
  const n = (f) => all.filter(f).length;
  const fav = n((r) => marks.favourites.has(gameKey(r)));
  const played = n((r) => marks.played.has(gameKey(r)));
  return [
    { system: "*", name: "All games", short: "ALL", games: all.length },
    ...(fav ? [{ system: "*fav", name: "Favourites", short: "★", games: fav }] : []),
    ...(played ? [{ system: "*recent", name: "Recently played", short: "RECENT", games: Math.min(played, RECENT) }] : []),
    ...(played ? [{ system: "*most", name: "Most played", short: "MOST", games: Math.min(played, RECENT) }] : []),
    ...[...(marks.collections ?? [])]
      .map(([name, c]) => ({ system: `*c:${name}`, name, short: name.slice(0, 6).toUpperCase(), games: n((r) => inCollection(c, r, [r])) }))
      .filter((p) => p.games),
  ];
}

// The platforms that are a history of play.
export const HISTORY = ["*recent", "*most"];

// How many Recently played and Most played list.
export const RECENT = 50;

// Each game's title worked out once (kept while its row is), not twice
// per comparison of a sort; compared as localeCompare does.
const titles = new WeakMap();
const titleOf = (r) => {
  let t = titles.get(r);
  if (t === undefined) titles.set(r, (t = sortTitle(displayTitle(r)).toLowerCase()));
  return t;
};
// Numbers by value ("Mega Man 2" before "Mega Man 10"), as the
// desktop's list sorts (sort.js).
const byTitle = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" }).compare;

// The orders a platform's games can be in: [value, label].
export const SORTS = [
  ["title", "Title"],
  ["year", "Year"],
  ["platform", "Platform"],
  ["played", "Most played"],
  ["recent", "Last played"],
];
export const nextSort = (sort) => SORTS[(SORTS.findIndex(([v]) => v === sort) + 1) % SORTS.length][0];
export const sortLabel = (sort) => SORTS.find(([v]) => v === sort)?.[1] ?? "Title";

// The games of platform `key`, in `sort` order (one of SORTS; ties, and
// games the order says nothing of, by title); the history lists keep
// their own order (latest, or longest played, first).
export function gamesFor(key, every, marks, sort, filters = null) {
  const all = filters ? every.filter((r) => passes(filters, r)) : every;
  const played = (r) => marks.played.get(gameKey(r));
  if (key === "*recent" || key === "*most") {
    const by = key === "*recent" ? (p) => p.last_played : (p) => p.seconds;
    return all
      .filter(played)
      .sort((a, b) => by(played(b)) - by(played(a)) || byTitle(titleOf(a), titleOf(b)))
      .slice(0, RECENT);
  }
  const held = key.startsWith("*c:") ? marks.collections?.get(key.slice(3)) : null;
  return all
    .filter((r) => key === "*" || (key === "*fav" ? marks.favourites.has(gameKey(r)) : held ? inCollection(held, r, [r]) : r.system === key))
    .sort((a, b) => (ORDER[sort]?.(a, b, played) ?? 0) || byTitle(titleOf(a), titleOf(b)));
}

const ORDER = {
  year: (a, b) => (a.year ?? 9999) - (b.year ?? 9999),
  platform: (a, b) => byTitle(a.system_name ?? "", b.system_name ?? ""),
  played: (a, b, played) => (played(b)?.seconds ?? 0) - (played(a)?.seconds ?? 0),
  recent: (a, b, played) => (played(b)?.last_played ?? 0) - (played(a)?.last_played ?? 0),
};

// How many games a shelf of history or favourites holds.
export const SHELF = 20;

// The shelves layout: a platform's games (`games`, as gamesFor gave them)
// as rows: those played lately (latest first), the favourites, then all
// of them under `name`. A row with no games isn't there, nor one that
// would repeat the platform itself (`key`): Favourites has no favourites
// row, Recently and Most played no row of those played lately.
export function shelvesFor(games, marks, name, key = "") {
  const played = (r) => marks.played.get(gameKey(r));
  const recent = games.filter(played).sort((a, b) => played(b).last_played - played(a).last_played).slice(0, SHELF);
  const fav = games.filter((r) => marks.favourites.has(gameKey(r))).slice(0, SHELF);
  return [
    { key: "recent", name: "Recently played", games: HISTORY.includes(key) ? [] : recent },
    { key: "fav", name: "Favourites", games: key === "*fav" ? [] : fav },
    { key: "all", name, games },
  ].filter((s) => s.games.length);
}
