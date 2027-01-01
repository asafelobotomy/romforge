// The library's selection: the games the toolbar's jobs act on. `sel` is
// { picked: Set of row ids, anchor: where a Shift run starts, focus: the
// row Details shows }; every function returns a new one. Headings are
// never picked.

const ids = (rows) => rows.filter((r) => !r.head).map((r) => r.id);

// The rows from `a` to `b` (either end), as listed.
function run(rows, a, b) {
  const list = ids(rows);
  let i = list.indexOf(a);
  const j = list.indexOf(b);
  if (i < 0) i = j;
  return new Set(list.slice(Math.min(i, j), Math.max(i, j) + 1));
}

export const none = () => ({ picked: new Set(), anchor: null, focus: null });

// A click: alone it picks one row; Ctrl (⌘) adds or drops one; Shift
// picks the run from the anchor (Ctrl+Shift adds the run).
export function click(sel, rows, id, e) {
  const add = e?.ctrlKey || e?.metaKey;
  if (e?.shiftKey && sel.anchor != null) {
    const r = run(rows, sel.anchor, id);
    return { picked: add ? new Set([...sel.picked, ...r]) : r, anchor: sel.anchor, focus: id };
  }
  if (add) {
    const picked = new Set(sel.picked);
    if (!picked.delete(id)) picked.add(id);
    return { picked, anchor: id, focus: id };
  }
  return { picked: new Set([id]), anchor: id, focus: id };
}

// The keys: arrows, Home, End, Page Up/Down move (with Shift they pick
// the run, with Ctrl only the focus moves); Ctrl+A picks everything
// listed, Ctrl+Shift+A nothing, Ctrl+I the others, Ctrl+Space adds or
// drops the focused row. Null for any other key. `step(id, key)`: where an
// arrow goes from a row in a view that isn't one column (the pictures: the
// one beside it, or under it), undefined where the list's order decides.
export function key(sel, rows, e, step = null) {
  const ctrl = e.ctrlKey || e.metaKey;
  const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  const list = ids(rows);
  if (ctrl && k === "a") return { ...sel, picked: e.shiftKey ? new Set() : new Set(list) };
  if (ctrl && k === "i") return { ...sel, picked: new Set(list.filter((id) => !sel.picked.has(id))) };
  if (ctrl && k === " " && sel.focus != null) return click(sel, rows, sel.focus, { ctrlKey: true });
  const i = list.indexOf(sel.focus);
  const page = 10;
  const to = {
    ArrowDown: i < 0 ? 0 : i + 1,
    ArrowUp: i < 0 ? 0 : i - 1,
    PageDown: i + page,
    PageUp: i - page,
    Home: 0,
    End: list.length - 1,
  }[k];
  const beside = list.length && i >= 0 ? step?.(sel.focus, k) : undefined;
  if ((to === undefined && beside === undefined) || !list.length) return null;
  const id = beside ?? list[Math.max(0, Math.min(list.length - 1, to))];
  if (e.shiftKey) {
    const anchor = sel.anchor ?? sel.focus ?? id;
    return { picked: run(rows, anchor, id), anchor, focus: id };
  }
  if (ctrl) return { ...sel, focus: id };
  return { picked: new Set([id]), anchor: id, focus: id };
}

// What the jobs get: the picked rows still listed (a filter or another
// platform hides the rest); a game whose versions are folded brings them
// along, since they can't be picked one by one.
// `members`: each group's rows ([`grouped`] in listing.js), so a folded
// game costs its own versions, not a pass over the library.
export function targets(picked, rows, members, isOpen) {
  const out = new Set();
  for (const r of rows) {
    if (r.head || !picked.has(r.id)) continue;
    out.add(r.id);
    if (r.main && r.group && !isOpen(r.group)) for (const m of members.get(r.group) ?? []) out.add(m.id);
  }
  return [...out];
}

// Enrich all: the identified games (by hash, by you, or by ScummVM's list,
// as RowStatus::identified says) that have neither metadata nor art yet.
// Unidentified files are left to Search; Enrich all (Full) fetches again for
// every game.
const identified = new Set(["verified", "by_you", "derivative", "detected"]);
export const unenriched = (rows) =>
  rows.filter((r) => r.system && identified.has(r.status) && !r.metadata && !r.art?.length).map((r) => r.id);

// Enrich's job: "chosen" (the selection), "all" ([`unenriched`]) or
// "full" (every game you have, fetching again what is there).
export function enrichJob(how, chosen, rows) {
  if (how === "full") return { label: "Fetching metadata and art again for every game…", args: { system: null, only: null, overwrite: true } };
  const only = how === "all" ? unenriched(rows) : chosen;
  if (!only.length) return { note: "Every identified game already has metadata or art: Enrich all (Full) fetches them again." };
  return { label: `Fetching metadata and art for ${only.length} games…`, args: { system: null, only } };
}
