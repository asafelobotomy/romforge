import { sorted } from "./sort.js";
import { versionLines } from "./versions.js";
import { displayTitle, statusRank, sortTitle } from "./labels.js";
import { inList, inOrder } from "./lists.js";

// How the library is shown: a list, or cards of box art, 3D boxes or
// banners (kept for next time). Each one's icon is its key in uiicons.js.
export const VIEWS = [
  ["list", "List"],
  ["boxart", "Box art"],
  ["box3d", "3D box"],
  ["banner", "Banner"],
];

// The view a list had last time (`name`: "library" or "versions").
export function storedView(name) {
  try {
    const v = localStorage.getItem(`view:${name}`);
    return VIEWS.some(([k]) => k === v) ? v : "list";
  } catch {
    return "list";
  }
}

export function storeView(name, mode) {
  try {
    localStorage.setItem(`view:${name}`, mode);
  } catch {}
}

// The list's sort (games by it, and the versions under each heading).
const listGetters = {
  title: (r) => sortTitle(displayTitle(r)),
  platform: (r) => r.system_name,
  year: (r) => r.year,
  status: (r) => statusRank(r.status),
};

// A game of the library (not a version under it, nor a file nothing
// identified): what All games counts and full screen shows.
export const isGame = (r) => r.main && !r.unmatched;

// One row per game: its original (listed even when you only have
// translations, hacks or patches of it), expanding to its other versions
// under headings (regions, editions, translations, hacks, and patch
// files apart), each heading folding on its own. A group is listed when
// any of its versions matches the filter.
// The library sorted, and each group's rows in that order: what the list
// is cut from. Made again only when the library or the sort changes, not
// on each letter typed in the filter or each fold.
export function grouped(libRows, listSort) {
  const all = sorted(libRows, listSort, listGetters);
  const members = new Map();
  for (const r of all) {
    if (!r.group) continue;
    const m = members.get(r.group);
    if (m) m.push(r);
    else members.set(r.group, [r]);
  }
  return { all, members };
}

// `list` cuts the games down to one of lists.js' (by `marks`; hidden
// games show only in Hidden); the unidentified files have no lists.
export function libraryRows({ all, members }, platform, filter, isOpen, list = "all", marks = null) {
  const { has, lacks } = filterWords(filter);
  const groupOf = (r) => (r.group ? members.get(r.group) : [r]);
  const match = (r) =>
    // All games and each platform: games only; Unidentified: whatever
    // isn't matched yet (unknown files, CRC-only candidates, other
    // platforms' matches, patches for no game), whatever its platform.
    (platform === "*" ? !r.unmatched : platform === "" ? r.unmatched : r.system === platform && !r.unmatched) &&
    (!has || lowered(r).includes(has)) &&
    !lacks.some((w) => lowered(r).includes(w));
  const listed = marks && platform !== "";
  const games = all.filter((r) => r.main && groupOf(r).some(match) && (!listed || inList(list, r, groupOf(r), marks)));
  const out = [];
  for (const r of listed ? inOrder(list, games, groupOf, marks) : games) {
    out.push(r);
    if (r.group && isOpen(r.group)) out.push(...versionLines(r.group, groupOf(r).filter((m) => !m.main), isOpen));
  }
  return out;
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
function lowered(r) {
  let t = filterText.get(r);
  if (t === undefined) {
    t = `${r.title.toLowerCase()}\n${(r.name?.title || "").toLowerCase()}`;
    filterText.set(r, t);
  }
  return t;
}

// Whether a row is one of a platform's (its game's group, folded or not).
export const onPlatform = (lib, platform, id) => libraryRows(lib, platform, "", () => true).some((r) => r.id === id);

// Details' Versions tab: the shown game's whole group, its original
// first.
export function versionRows(r, libRows, listSort, isOpen) {
  if (!r?.group) return r ? [{ ...r, versions: 1 }] : [];
  const group = sorted(
    libRows.filter((m) => m.group === r.group),
    listSort,
    listGetters,
  );
  const main = group.find((m) => m.main) ?? r;
  // The original here never folds the library's group.
  return [{ ...main, versions: 1, depth: 0 }, ...versionLines(r.group, group.filter((m) => m !== main), isOpen)];
}
