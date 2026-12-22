import { canStart } from "./unpack.js";
import { click } from "./selection.js";
import { pad } from "./pad/pad.svelte.js";
import { fileUnder, jumpTo, typedMatch } from "./lists.js";

// A game pad on the desktop's library. `d` holds what App knows and does
// (its state is passed in, not imported).

/// The shoulders (platforms), the triggers (the next and the previous
/// letter of a list sorted by title, year or platform as `d.sort` says;
/// the first and last game of any other), Start (Settings) and Select
/// (Emulator Settings), neither while a job runs (`d.busy`). True when it
/// did something.
export function desktopPad(action, d) {
  const games = d.rows.filter((r) => !r.head);
  if (action === "page_up" || action === "page_down") {
    const all = ["*", ...d.platforms.map((p) => p.system ?? "")];
    const i = Math.max(0, all.indexOf(d.platform));
    d.setPlatform(all[(i + (action === "page_down" ? 1 : all.length - 1)) % all.length]);
  } else if ((action === "first" || action === "last") && games.length) {
    // A version is filed with its game (the row above it).
    let under = null;
    const keys = games.map((r) => (r.main ? (under = fileUnder(r, d.sort)) : under));
    d.reveal(games[jumpTo(keys, games.findIndex((r) => r.id === d.focus), action === "last" ? 1 : -1)].id);
  } else if (action === "menu" || action === "context") {
    // Not while a job runs, as the toolbar's buttons.
    if (d.busy) return false;
    action === "menu" ? d.settings.openSettings() : d.emulators.openEmulatorSettings();
  }
  else return false;
  return true;
}

/// What a pad does on a game's row (list or pictures): "focus" when it
/// arrives there, A plays, Y starts picking several (then adds and drops
/// one), X opens or closes its versions, B ends the picking. True when the
/// press was the row's.
export function rowPad(action, id, d) {
  const r = d.rows.find((x) => x.id === id);
  if (!r || r.head) return false;
  const sel = d.sel;
  if (action === "focus") {
    if (pad.picking) d.select({ ...sel, focus: id });
    else if (id !== sel.focus || !sel.picked.has(id)) d.select(click(sel, d.rows, id));
  } else if (action === "accept") {
    if (!canStart(r)) return false;
    if (!d.playing) d.play();
  } else if (action === "north") {
    if (pad.picking) d.select(click(sel, d.rows, id, { ctrlKey: true }));
    pad.picking = !pad.picking || d.count() > 0;
  } else if (action === "west") {
    if (!r.group) return false;
    // Closing them from one of the versions: to the game itself.
    if (!r.main && d.isOpen(r.group)) d.select(click(sel, d.rows, d.rows.find((x) => x.main && x.group === r.group)?.id ?? id));
    d.toggle(r.group);
  } else if (action === "back" && pad.picking) {
    pad.picking = false;
    d.select(click(sel, d.rows, id));
  } else return false;
  return true;
}

// What was typed in the list lately (letters typed within a second of
// each other make one word).
let typed = { text: "", at: 0 };

/// A letter or digit typed on the list: the id of the first game whose
/// title starts with what was typed lately, or null.
function typedGame(e, rows) {
  if (e.key.length !== 1 || e.ctrlKey || e.metaKey || e.altKey || (e.key === " " && !typed.text)) return null;
  const now = Date.now();
  typed = { text: (now - typed.at < 1000 ? typed.text : "") + e.key.toLowerCase(), at: now };
  return typedMatch(rows, typed.text);
}

/// A key on the library that isn't a selection key: Enter plays the
/// selected game ("play") when the focus is on a game's row or on nothing
/// (a button elsewhere keeps its own Enter), Ctrl+F goes to the filter
/// from anywhere but a question, and typing a title goes to that game
/// (its id, as { game }). `at`: the element with the focus; `free`: the
/// key is no one else's (a field's, a page being read).
export function libraryKey(e, at, free, rows = []) {
  if (e.repeat || e.altKey || e.defaultPrevented) return null;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f" && !at?.closest?.('[role="dialog"], .scrim')) {
    const box = document.querySelector(".app .list .search");
    if (!box) return null;
    e.preventDefault();
    box.focus();
    box.select();
    return "filter";
  }
  const list = !at || at === document.body || !!at.closest?.("[data-pad-row]");
  if (!free || !list) return null;
  if (e.key === "Enter" && !e.ctrlKey && !e.metaKey && !e.shiftKey) return "play";
  const game = typedGame(e, rows);
  return game ? (e.preventDefault(), { game }) : null;
}
