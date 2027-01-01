// The fullscreen mode's menus: Start's (main), Select's (context), a
// game's options (North), and questions. Each is { title, items: [{ label,
// run }], index }; `run` does the item and returns the next menu, or
// nothing to close it. `act` holds what the items do (from Fullscreen).

import { listLabel } from "../listLabel.js";
import { displayTitle } from "../labels.js";
import { themeChoices, themeList, withTheme } from "./theme.svelte.js";
import { detailsMenu } from "./fsdetails.js";
import { versionKind, versionName } from "../versions.js";
import { bookshelfMenu } from "./fsshelf.js";
import { canStart, UNPACK_CHOICES } from "../unpack.js";
import { jobs } from "../jobs.svelte.js";
import { nextSort, sortLabel } from "./fshome.js";
import { fs } from "./fs.svelte.js";
import { active, choices, labelOf as filterLabel, NONE, passes } from "./fsfilter.js";
import { STATUSES, statusLabel } from "../lists.js";
import { inCollectionNow, marks, setInCollection, setStatus, statusOf } from "./marks.svelte.js";

// Not marked → playing → finished → dropped → not marked.
const nextStatus = (s) => [...STATUSES.map(([v]) => v), null][STATUSES.findIndex(([v]) => v === s) + 1];

// `now()` gives the sort and the art kind as they are: pressing either
// changes it and keeps the menu open on that item, as Start → Theme does.
export function mainMenu(act, now, index = 0) {
  const { sort, art } = now();
  const again = (change, label) => {
    change();
    const m = mainMenu(act, now);
    return { ...m, index: Math.max(0, m.items.findIndex((i) => i.label.startsWith(label))) };
  };
  return {
    title: "romforge",
    index,
    items: [
      { label: "Search", run: () => act.search() },
      { label: "Random game", run: () => act.random() },
      ...(act.music() ? [{ label: "Music…", run: () => musicMenu(act, act.music()) }] : []),
      { label: "Back to desktop", run: () => act.leave() },
      ...(act.themes() ? [{ label: "Theme…", run: () => themeMenu(act, act.themes()) }] : []),
      ...(act.filter ? [{ label: "Screen filter…", run: () => act.filter() }] : []),
      ...(act.framegen ? [{ label: "Frame generation…", run: () => act.framegen() }] : []),
      { label: "Details…", run: () => detailsMenu(act, act.details()) },
      ...(act.bookshelf?.() ? [{ label: "Bookshelf…", run: () => bookshelfMenu(act, act.bookshelf()) }] : []),
      { label: active(fs.filters) ? `Filters (${active(fs.filters)} on)…` : "Filters…", run: () => filterMenu(act.all()) },
      { label: `Sort: ${sortLabel(sort)} (change)`, run: () => again(() => act.sort(nextSort(sort)), "Sort:") },
      { label: `Art: ${art === "box3d" ? "3D box" : "Box"} (change)`, run: () => again(() => act.art(art === "box3d" ? "boxart" : "box3d"), "Art:") },
      ...(act.hidden?.() ? [{ label: "Hidden games…", run: () => act.hidden() }] : []),
      // A job cut off by quitting is said so first (its label, without the "…").
      { label: "Quit romforge", run: () => ask(jobs.active ? `${jobs.active.label.replace(/…$/, "")} is still running. Quit romforge and stop it?` : "Quit romforge?", () => act.quit()) },
    ],
  };
}

// Start → Filters…: genre, players and region, over every platform's
// games; each opens its choices (with how many games), Any first.
export function filterMenu(games, index = 0) {
  const pick = (kind, i) => ({
    title: { genre: "Genre", players: "Players", region: "Region" }[kind],
    index: 0,
    items: [[null, "Any", games.length], ...choices(kind, games)].map(([v, label, n]) => ({ label: `${label} (${n})`, run: () => ((fs.filters = { ...fs.filters, [kind]: v }), filterMenu(games, i)) })),
  });
  const item = (kind, name, i) => ({ label: `${name}: ${filterLabel(kind, fs.filters[kind])}`, run: () => pick(kind, i) });
  const left = games.filter((r) => passes(fs.filters, r)).length;
  return {
    title: active(fs.filters) ? `Filters: ${left} of ${games.length} games` : "Filters",
    index,
    items: [item("genre", "Genre", 0), item("players", "Players", 1), item("region", "Region", 2), ...(active(fs.filters) ? [{ label: "Clear the filters", run: () => ((fs.filters = { ...NONE }), filterMenu(games, 0)) }] : [])],
  };
}

// Select: what can be done with the focused game, else the platform.
export function contextMenu(act, game, versions, index = 0) {
  const items = [];
  if (game && versions.length) items.push({ label: `Versions (${versions.length})`, run: () => versionsMenu(act, game, versions) });
  const at = items.length;
  if (game) items.push({ label: `Status: ${statusLabel(statusOf(game)) || "not marked"} (change)`, run: () => (setStatus(game, nextStatus(statusOf(game))), contextMenu(act, game, versions, at)) });
  if (game && lists().length) items.push({ label: "Collections…", run: () => collectionsMenu(game) });
  if (game) items.push({ label: "Hide this game", run: () => ask(`Hide ${displayTitle(game)}? Start → Hidden games shows it again.`, () => act.hide(game)) });
  if (game) items.push({ label: "Show in desktop", run: () => act.desktop(game) });
  items.push({ label: "Back to desktop", run: () => act.leave() });
  return { title: game ? displayTitle(game) : "Platform", index, items };
}

// The collections that are lists of games (a saved search holds what it finds).
const lists = () => [...marks.collections].filter(([, c]) => !c.search).map(([name]) => name);

// Select → Collections…: each one ticked when the game is in it; pressing
// puts it in or takes it out. Made in the window (the lists' drop-down).
function collectionsMenu(game, index = 0, now = new Map()) {
  const has = (name) => now.get(name) ?? inCollectionNow(name, game);
  return {
    title: `${displayTitle(game)}: collections`,
    index,
    items: lists().map((name, i) => ({ label: `${has(name) ? "☑" : "☐"} ${name}`, run: () => (setInCollection(name, game, !has(name)), collectionsMenu(game, i, new Map(now).set(name, !has(name)))) })),
  };
}

// North on a game: play it, play another version, see it on the desktop.
export function optionsMenu(act, game, versions) {
  const items = [];
  if (canStart(game)) items.push({ label: "Play", run: () => act.play(game) });
  if (versions.length) items.push({ label: `Play another version (${versions.length})`, run: () => versionsMenu(act, game, versions) });
  if (versions.length && game.can_play) items.push({ label: "Version to play…", run: () => act.alwaysRun(game) });
  if (game.can_play) items.push({ label: "Emulator…", run: () => act.emulator(game) });
  const own = { system: game.system, title: game.title, name: displayTitle(game) };
  if (game.can_play && act.filter) items.push({ label: "Screen filter…", run: () => act.filter(own) });
  if (game.can_play && act.framegen) items.push({ label: "Frame generation…", run: () => act.framegen(own) });
  items.push({ label: "Show in desktop", run: () => act.desktop(game) });
  return { title: displayTitle(game), index: 0, items };
}

export function versionsMenu(act, game, versions) {
  return {
    title: `${displayTitle(game)}: versions`,
    index: 0,
    items: versions.map((v) => ({
      label: `${listLabel(v)}${v.playable ? "" : " (not playable)"}`,
      run: () => (v.playable ? act.play(v) : undefined),
    })),
  };
}

// Play on a game with several versions: "Don't ask again" (off to start;
// ticked, the version played starts without asking next time), then each
// playable version, the main one first and focused.
export function playMenu(act, game, versions, always = false, index = 1) {
  return {
    title: `Play ${displayTitle(game)}`,
    index,
    items: [
      { label: `${always ? "☑" : "☐"} Don't ask again`, run: () => playMenu(act, game, versions, !always, 0) },
      ...versions.map((v) => ({ label: `Play ${versionName(v)} · ${versionKind(v)}`, run: () => act.playVersion(game, v, always) })),
    ],
  };
}

// North → Version to play…: the version Play always runs for a game (`kept`,
// or none), and asking again.
export function alwaysRunMenu(act, game, kept) {
  const items = kept
    ? [{ label: `Ask which version each time (now ${versionName(kept)})`, run: () => act.forgetAlwaysRun(game) }]
    : [{ label: "Play asks which version: tick Don't ask again there to keep one", run: () => undefined }];
  return { title: `${displayTitle(game)}: version to play`, index: 0, items };
}

// Play on a ScummVM game still in its archive: how to unpack it first
// (unpack.js' choices, the same as the desktop's).
export function unpackMenu(act, game) {
  return {
    title: `${displayTitle(game)} is still in its archive: unpack it to play`,
    index: 0,
    items: UNPACK_CHOICES.map((c) => ({ label: `${c.label} (${c.short})`, run: () => act.unpack(game, c.how) })),
  };
}

export function ask(title, yes) {
  return {
    title,
    index: 1,
    items: [
      { label: "Yes", run: yes },
      { label: "No", run: () => undefined },
    ],
  };
}

const next = (list, v) => list[(list.indexOf(v) + 1) % list.length];
const labelOf = (list, v) => list.find((c) => c.value === v)?.label ?? v;

// Start → Theme: the theme, its colours, layout, text size and options.
// Pressing an item changes it at once (and it is kept); `index` stays on
// the item pressed. `view` is themes_view; `act.theme(selection)` keeps one.
export function themeMenu(act, view, index = 0) {
  const c = themeChoices(view);
  if (!c) return { title: "Theme", index: 0, items: [{ label: "No theme to show", run: () => undefined }] };
  const again = (change, i) => {
    const s = { ...view.selection, ...change };
    act.theme(s);
    return themeMenu(act, { ...view, selection: s }, i);
  };
  const values = (list) => list.map((x) => x.value);
  const items = [
    { label: `Theme: ${c.manifest.name}`, run: () => themesMenu(act, view) },
    { label: "Get themes…", run: () => act.store() },
    { label: `Colours: ${labelOf(c.schemes, c.scheme)}`, run: () => again({ scheme: next(values(c.schemes), c.scheme) }, 2) },
  ];
  if (c.layouts.length > 1) items.push({ label: `Layout: ${labelOf(c.layouts, c.layout)}`, run: () => again({ layout: next(values(c.layouts), c.layout) }, 3) });
  const sizeAt = items.length;
  items.push({ label: `Text size: ${c.textSize}%`, run: () => again({ text_size: next(c.textSizes, c.textSize) }, sizeAt) });
  for (const o of c.options) {
    const at = items.length;
    items.push({ label: `${o.label}: ${labelOf(o.choices, o.value)}`, run: () => again(c.withOption(o.key, next(values(o.choices), o.value)), at) });
  }
  return { title: "Theme", index, items };
}

// The themes to pick from (a refused one isn't listed here; Settings says why).
export function themesMenu(act, view) {
  const usable = themeList(view);
  return {
    title: "Pick a theme",
    index: Math.max(0, usable.findIndex((t) => t.id === view.selection.theme)),
    items: usable.map((t) => ({
      label: t.label,
      run: () => {
        const s = { ...view.selection, ...withTheme(t.id) };
        act.theme(s);
        return themeMenu(act, { ...view, selection: s });
      },
    })),
  };
}

// Start → Theme → Get themes: the community index (themes_available).
// A theme to get asks first, with its licence; one there is used.
export function storeMenu(act, available) {
  if (!available) return { title: "Get themes", index: 0, items: [{ label: "The list couldn't be fetched (offline?)", run: () => undefined }] };
  const state = (t) =>
    ({ not_installed: "", installed: " (installed)", update_available: " (update)", taken: " (name taken)", refused: " (can't install)" })[t.status.state] ?? "";
  const items = available.themes.map((t) => ({
    label: `${t.name} ${t.version}${state(t)}`,
    run: () => {
      const s = t.status.state;
      if (s === "installed") return ask(`Use ${t.name} now?`, () => act.useTheme(t.id));
      if (s !== "not_installed" && s !== "update_available") return undefined;
      return ask(`${t.name} by ${t.author || "unknown"}, licence ${t.licence}. Download it?`, () => act.install(t));
    },
  }));
  if (!items.length) items.push({ label: "No themes in the list yet", run: () => undefined });
  return { title: "Get themes", index: 0, items };
}

// The emulator a game plays in (stage 2, step 6): romforge's choice, or
// one of the installed ones for its platform, kept for that game.
export function emulatorMenu(act, game, { picked, choices }) {
  const items = [
    { label: `${picked ? "" : "✓ "}The platform's emulator`, run: () => act.setEmulator(game, null) },
    ...choices.map((name) => ({ label: `${picked === name ? "✓ " : ""}${name.replace(/^retroarch:/, "RetroArch: ")}`, run: () => act.setEmulator(game, name) })),
  ];
  return { title: `${displayTitle(game)}: emulator`, index: Math.max(0, choices.indexOf(picked) + 1), items };
}

// Start → Music (stage 2, step 6): the track playing, next, pause, volume.
export function musicMenu(act, m, index = 0) {
  const again = (f, i) => (f(), musicMenu(act, act.music(), i));
  return {
    title: m.title ? `Music: ${m.title}` : "Music",
    index,
    items: [
      { label: "Next track", run: () => again(act.nextTrack, 0) },
      { label: m.playing ? "Pause" : "Play", run: () => again(act.toggleMusic, 1) },
      { label: `Volume: ${m.volume}% (louder)`, run: () => again(() => act.volume(m.volume >= 100 ? 0 : m.volume + 10), 2) },
    ],
  };
}

// Start → Hidden games: each hidden platform and game, to show again.
export function hiddenMenu(act, games, platforms, index = 0) {
  const again = (run, i) => () => (run(), act.hidden() && { ...act.hidden(), index: i });
  return {
    title: "Hidden: choose one to show it again",
    index,
    items: [
      ...platforms.map((p, i) => ({ label: `${p.name} (the whole platform)`, run: again(() => act.showPlatform(p), i) })),
      ...games.map((g, i) => ({ label: `${displayTitle(g)} · ${g.system_name ?? g.system}`, run: again(() => act.unhide(g), platforms.length + i) })),
    ],
  };
}
