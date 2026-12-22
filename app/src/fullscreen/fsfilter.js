// The fullscreen mode's filters (Start → Filters…): by genre, by number
// of players and by region, over whichever platform is shown. Pure, so
// it is tested in Node. `filters`: { genre, players, region }, each null
// when off. A game's genre and players are what Enrich gathered; its
// regions are its name's.

export const NONE = { genre: null, players: null, region: null };

// A game's genres: "Action, Adventure" and "Action/Adventure" are two.
export const genresOf = (r) =>
  (r.genre ?? "")
    .split(/[,;/|]/)
    .map((g) => g.trim())
    .filter(Boolean);

// The most players a game takes ("1-4": 4), or null when it isn't known.
export function playersOf(r) {
  const n = (String(r.players ?? "").match(/\d+/g) ?? []).map(Number).filter((x) => x > 0 && x < 100);
  return n.length ? Math.max(...n) : null;
}

export const regionsOf = (r) => r.name?.region_codes ?? [];

// The choices for players: [value, label].
export const PLAYERS = [
  [1, "One player only"],
  [2, "Two or more"],
  [3, "Three or more"],
  [4, "Four or more"],
];

export function passes(filters, r) {
  if (!filters) return true;
  if (filters.genre && !genresOf(r).some((g) => g.toLowerCase() === filters.genre.toLowerCase())) return false;
  if (filters.players) {
    const n = playersOf(r);
    if (n === null || (filters.players === 1 ? n !== 1 : n < filters.players)) return false;
  }
  return !filters.region || regionsOf(r).includes(filters.region);
}

export const active = (filters) => ["genre", "players", "region"].filter((k) => filters?.[k]).length;

// What can be picked for `kind` among `games`: [value, label, how many],
// the most games first (players: in PLAYERS' order), none with no game.
export function choices(kind, games) {
  if (kind === "players") return PLAYERS.map(([v, label]) => [v, label, games.filter((r) => passes({ players: v }, r)).length]).filter((c) => c[2]);
  const count = new Map();
  for (const r of games) for (const v of new Set(kind === "genre" ? genresOf(r) : regionsOf(r))) count.set(v, (count.get(v) ?? 0) + 1);
  return [...count].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([v, n]) => [v, v, n]);
}

export const labelOf = (kind, v) => (v === null || v === undefined ? "Any" : kind === "players" ? (PLAYERS.find(([p]) => p === v)?.[1] ?? String(v)) : String(v));
