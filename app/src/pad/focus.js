// The pad's focus on the desktop: which thing has it, moving it, and
// keeping it somewhere sensible as dialogs open and close and lists
// change under it.
import { pad } from "./pad.svelte.js";
import { closest, nearest } from "./spatial.js";
import { alive, canScroll, kindOf, paneOf, reachable, scrollersOf, topScope } from "./scope.js";
import { hints } from "./hints.js";

let cur = null;
let at = null; // cur's place when it was last looked at
let pane = null; // and its part of the screen
let scope = null; // the dialog, menu or window it was in
let last = new WeakMap(); // scope -> what had the focus in it
// The app's say in the pad bar: { library } (padnav.js).
let about = () => ({});

export const tell = (f) => (about = f);
export const focused = () => cur;

/// The nearest row of tabs around the focus.
export function tabsFor(el, root) {
  const stop = el ? paneOf(el, root) : root;
  for (let n = el ?? root; n; n = n.parentElement) {
    const list = [...n.querySelectorAll('[role="tablist"]')].find(alive);
    if (list) return list;
    if (n === stop) return null;
  }
  return null;
}

function describe() {
  const kind = kindOf(cur);
  const row = cur?.closest("[data-pad-row]");
  pad.tip = cur?.closest("[title]")?.title ?? "";
  const now = hints({
    kind,
    overlay: scope?.dataset.padOverlay ?? null,
    scope: scope?.matches(".app") ? "app" : (scope?.getAttribute("role") ?? "app"),
    tabs: !!scope && !!tabsFor(cur, scope),
    fold: row?.dataset.padFold !== undefined,
    play: row?.dataset.padPlay !== undefined,
    sidebar: !!cur?.closest(".platforms"),
    picking: pad.picking,
    library: !!about().library,
  });
  // The page is watched: only a change is drawn.
  if (JSON.stringify(now) !== JSON.stringify(pad.hints)) pad.hints = now;
}

/// Focus `el`. `quiet`: it only gets the focus back, so a game's row isn't
/// picked anew.
export function focusOn(el, quiet = false) {
  cur?.removeAttribute("data-pad-focus");
  cur = el;
  scope = topScope();
  if (!el) return describe();
  last.set(scope, el);
  // A text that only scrolls takes the focus, but not from Tab.
  if (el.tabIndex < 0 && !el.hasAttribute("tabindex")) el.tabIndex = -1;
  el.focus({ preventScroll: true });
  el.setAttribute("data-pad-focus", "");
  if (!quiet) el.dispatchEvent(new CustomEvent("padfocus", { bubbles: true }));
  el.scrollIntoView({ block: "nearest", inline: "nearest" });
  at = el.getBoundingClientRect();
  pane = paneOf(el, scope);
  describe();
}

/// Focus the library's row `id` once the list has drawn it.
export function focusRow(id, tries = 20) {
  const el = [...document.querySelectorAll(".app [data-pad-row]")].find((e) => e.dataset.padRow === String(id));
  if (el) focusOn(el, true);
  else if (tries && pad.on) requestAnimationFrame(() => focusRow(id, tries - 1));
}

/// The focus where a dialog, a menu or the window begins (the library:
/// its selected game, scrolled to).
export function start(root = topScope()) {
  const find = (q) => [...root.querySelectorAll(q)].find((e) => alive(e) && !e.disabled);
  const game = root.matches(".app") && !find("[data-pad-row].focus") && about().reveal?.();
  if (game) return focusRow(game);
  const first = root.matches(".app")
    ? (find("[data-pad-row].focus") ?? find("[data-pad-row]") ?? find(".platforms .active"))
    : (find("[data-pad-first]") ?? find('[role="tab"][aria-selected="true"]'));
  // A dialog with nothing to press (a manual's box) hears the pad itself.
  focusOn(first ?? reachable(root)[0] ?? (root.matches(".app") ? null : root));
}

/// After the page changed: into a dialog that opened, back to where the
/// focus was when one closed, or on to what is nearest when the focused
/// thing went. A button only switched off keeps its place.
export function settle() {
  const root = topScope();
  if (root !== scope) {
    const was = last.get(root);
    if (alive(was)) return focusOn(was, true);
    if (!root.matches(".app")) return start(root);
  } else if (!cur || alive(cur)) return cur && describe();
  if (!at || !pane?.isConnected || last.get(root)?.dataset.padRow !== undefined) return start(root);
  const near = reachable(pane);
  const i = closest(at, near.map((e) => e.getBoundingClientRect()));
  i < 0 ? start(root) : focusOn(near[i], true);
}

/// Ready for a press: whether something in the top scope has the focus
/// (else this press only shows where it is).
export function ready(fresh) {
  const root = topScope();
  // The mouse was used since: go on from what it focused.
  const a = document.activeElement;
  if (fresh && a !== cur && a !== document.body && root.contains(a) && reachable(root).includes(a)) {
    focusOn(a, true);
    return false;
  }
  if (root === scope && alive(cur)) {
    if (fresh) focusOn(cur, true);
    return !fresh;
  }
  settle();
  return false;
}

// Whether `el` shows (in part) in everything that scrolls between it and `s`.
function inView(rect, el, s) {
  for (const b of scrollersOf(el.parentElement, s)) {
    if (b === s && !s.matches(".app")) continue;
    const r = b.getBoundingClientRect();
    if (rect.bottom <= r.top || rect.top >= r.bottom || rect.right <= r.left || rect.left >= r.right) return false;
  }
  return true;
}

/// Move the focus one step `dir`. Things in the innermost part that
/// scrolls come first, then what is around it; a long text or picture on
/// the way scrolls past before the focus jumps over it.
export function move(dir) {
  const v = dir === "up" || dir === "down";
  const sign = dir === "up" ? -1 : 1;
  const from = cur.getBoundingClientRect();
  const all = reachable(scope)
    .filter((e) => e !== cur && !e.contains(cur))
    .map((el) => ({ el, rect: el.getBoundingClientRect(), near: paneOf(el, scope) === paneOf(cur, scope) }));
  // Into a row that holds buttons of its own, and back out to it.
  const inside = dir === "right" && all.find((c) => cur.contains(c.el) && inView(c.rect, c.el, scope));
  if (inside) return focusOn(inside.el);
  const outer = reachable(scope).find((e) => e !== cur && e.contains(cur));
  // Left and right stay out of the toolbar and the footer.
  const beside = (c) => v || c.near || (c.el.closest(".app > .body") && cur.closest(".app > .body"));
  const others = all.filter((c) => !cur.contains(c.el) && beside(c));
  const around = scrollersOf(cur, scope);
  // Scrolled away from the focus (the right stick): go on from what shows.
  const box = around.find((s) => s !== cur)?.getBoundingClientRect();
  if (v && box && (from.bottom <= box.top || from.top >= box.bottom)) {
    const s = around.find((x) => x !== cur);
    const here = others.filter((c) => s.contains(c.el) && c.rect.top >= box.top && c.rect.bottom <= box.bottom && inView(c.rect, c.el, s));
    here.sort((a, b) => (a.rect.top - b.rect.top) * sign);
    if (here.length) return focusOn(here[0].el);
  }
  if (!around.includes(scope)) around.push(scope);
  for (const s of around) {
    const pool = others.filter((c) => s.contains(c.el) && c.el !== s && inView(c.rect, c.el, s) && (v || !outer || outer.contains(c.el)));
    const best = pool[nearest(from, pool, dir)];
    if (v && (s !== scope || !s.matches(".app")) && canScroll(s, sign)) {
      const r = s.getBoundingClientRect();
      const far = best && (sign > 0 ? best.rect.top - r.bottom : r.top - best.rect.bottom);
      if (!best || far > r.height / 2) return s.scrollBy({ top: sign * r.height * 0.6, behavior: "auto" });
    }
    if (best) return enterPart(best);
  }
  if (dir === "left" && outer) focusOn(outer);
}

// Onto `best`; coming from elsewhere, the list, the sidebar and a row of
// tabs are entered at the game, the platform or the tab that is picked.
function enterPart({ el, near }) {
  const game = !near && el.dataset.padRow !== undefined && about().reveal?.();
  if (game) return focusRow(game);
  const side = !near && el.closest(".platforms")?.querySelector(".active");
  const tabs = el.closest('[role="tablist"]');
  const tab = tabs && !tabs.contains(cur) && tabs.querySelector('[role="tab"][aria-selected="true"]');
  focusOn(side || tab || el);
}

/// The first or last thing in the part that scrolls around the focus.
export function jump(end) {
  const s = scrollersOf(cur, scope).find((x) => x !== cur) ?? paneOf(cur, scope);
  const els = reachable(s);
  if (els.length) focusOn(els[end === "first" ? 0 : els.length - 1]);
}

// The page watched while a pad is used, so the focus follows it.
let watching = null;
let due = false;
export function watch(on) {
  if (!on) {
    watching?.disconnect();
    watching = null;
    cur?.removeAttribute("data-pad-focus");
    return;
  }
  if (watching) return;
  watching = new MutationObserver(() => {
    if (due) return;
    due = true;
    requestAnimationFrame(() => ((due = false), pad.on && settle()));
  });
  watching.observe(document.querySelector(".app"), { childList: true, subtree: true });
}
