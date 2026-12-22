// Game pads in the desktop UI. The core reads the pads (gilrs) and sends
// "pad" events; this turns them into what the keyboard and mouse already
// do, all over the window: the d-pad or left stick moves the focus to the
// nearest thing that way (pad/focus.js), A presses it, B goes back, the
// shoulders turn tabs (or the library's platforms), the triggers jump to
// the first and last, the right stick scrolls. Whatever has the focus
// hears each press first, as a "pad" event it may keep (preventDefault).
import { fs } from "./fullscreen/fs.svelte.js";
import { justBack, ui } from "./ui.svelte.js";
import { pad, setField } from "./pad/pad.svelte.js";
import { focusOn, focusRow, focused, jump, move, ready, start, tabsFor, tell, watch } from "./pad/focus.js";
import { alive, kindOf, mainScroller, scrollersOf, topScope } from "./pad/scope.js";

// romforge hears the pads in the background too (an emulator, uQ's
// desktop or another app has the focus), and those presses aren't
// romforge's. Away only once the window said so (a blur) and it still has
// no focus, so a compositor that never says it is back can't lock the pad
// out.
let blurred = 0; // when the window last lost the focus
let back = 0; // and got it again
globalThis.addEventListener?.("blur", () => ((blurred = Date.now()), (back = 0)));
globalThis.addEventListener?.("focus", () => (back = Date.now()));
const away = () => blurred > 0 && !back && !document.hasFocus();

/// Whether the user came back to romforge's window while the game started
/// at `since` (ms) runs: the pad is the game's until then, and for a
/// moment after.
const cameBack = (since, now = Date.now()) => blurred > since && back > blurred && now - back > 700 && document.hasFocus();

// Pad mode ends with the mouse or a key. A page scrolling under a still
// mouse says it moved: only a new place on the screen counts.
let mouse = null;
function leave(e) {
  if (!e.isTrusted) return;
  if (e.type === "pointermove") {
    const was = mouse;
    mouse = [e.screenX, e.screenY];
    if (!was || (was[0] === mouse[0] && was[1] === mouse[1])) return;
  }
  if (!pad.on) return;
  pad.on = false;
  delete document.documentElement.dataset.pad;
  watch(false);
}
for (const type of ["pointermove", "pointerdown", "keydown"]) globalThis.addEventListener?.(type, leave, { capture: true, passive: true });

function enter() {
  if (pad.on) return false;
  pad.on = true;
  document.documentElement.dataset.pad = "";
  watch(true);
  return true;
}

function accept(el) {
  const kind = kindOf(el);
  if (el.disabled || kind === "range" || kind === "scroll") return;
  // A game that can't be played: on to its details.
  const tab = kind === "row" && document.querySelector('.app .detail [role="tab"][aria-selected="true"]');
  if (tab) return focusOn(tab);
  if (kind === "select") pad.choices = { el };
  else if (kind === "text") el.readOnly || (pad.typing = { el });
  else if (kind === "video") el.paused ? el.play() : el.pause();
  else el.click();
}

// B: out of a menu or dialog as its own way out does (its "not now"
// button, a click beside it, Escape); in the window, towards the sidebar.
function goBack(root, library) {
  if (root.getAttribute("role") === "menu") return root.parentElement.querySelector('[aria-haspopup="menu"]')?.click();
  if (!root.matches(".app")) {
    const out = root.querySelector("[data-pad-back]:not(:disabled)") ?? root.closest(".scrim");
    if (out) return out.click();
    return root.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  }
  const el = focused();
  if (el?.closest(".platforms")) return;
  if (library && !el?.closest("[data-pad-row]")) return start(root);
  focusOn(root.querySelector(".platforms .active") ?? root.querySelector(".platforms button"));
}

function turnTab(list, by) {
  const tabs = [...list.querySelectorAll('[role="tab"]:not(:disabled)')];
  const i = tabs.findIndex((t) => t.getAttribute("aria-selected") === "true");
  const next = tabs[(i + by + tabs.length) % tabs.length];
  if (!next) return;
  next.click();
  focusOn(next);
}

/// Do `action` (a pad's). `app`: { library: the library is on screen,
/// press(action): what the app itself does with the shoulders, Start and
/// Select (true when it did something), reveal(): scrolls the list to the
/// selected game and gives its id (null without one) }.
function padAction(action, app) {
  tell(() => app);
  if (!ready(enter()) && ["up", "down", "left", "right", "accept"].includes(action)) return;
  const root = topScope();
  const el = focused();
  const heard = new CustomEvent("pad", { detail: action, bubbles: true, cancelable: true });
  if (!(alive(el) && root.contains(el) ? el : root).dispatchEvent(heard)) return;
  const turn = { page_up: -1, page_down: 1 }[action];
  if (action === "back") return goBack(root, app.library);
  if (turn) {
    const tabs = tabsFor(el, root);
    if (tabs) return turnTab(tabs, turn);
    if (root.matches(".app") && app.library) return app.press(action);
    for (let i = 0; el && i < 8; i++) move(turn < 0 ? "up" : "down");
    return;
  }
  if (action === "menu" || action === "context") return void (root.matches(".app") && app.press(action));
  if (!el) return;
  if (action === "accept") accept(el);
  else if (action === "first" || action === "last") {
    if (app.library && el.closest("[data-pad-row]") && app.press(action)) focusRow(app.reveal());
    else jump(action);
  } else if (["up", "down", "left", "right"].includes(action)) {
    const side = { left: -1, right: 1 }[action];
    if (side && kindOf(el) === "range" && !el.disabled) {
      side < 0 ? el.stepDown() : el.stepUp();
      setField(el, el.value);
    } else move(action);
  }
}

/// One "pad" event from the core. `d`: the game running (`playing`), a
/// line for the status bar (`say`), and `app()` for [`padAction`].
export function hearPad(p, d) {
  if (p.kind === "connected") return d.say(`Game pad connected: ${p.name}`);
  if (p.kind === "disconnected") return d.say(`Game pad disconnected: ${p.name}`);
  if (fs.on) {
    if (p.kind === "action" && !away()) ((fs.padSeen = true), fs.pad?.(p.action));
    return;
  }
  const ours = !ui.splash && !justBack() && !away() && (!d.playing || cameBack(d.playing.started * 1000));
  if (p.kind === "scroll") padScroll(ours ? p.x : 0, ours ? p.y : 0);
  else if (ours) padAction(p.action, d.app());
}

// The right stick: scrolls what is around the focus while it is held,
// faster the further it goes.
let stick = { x: 0, y: 0 };
let rolling = false;
function padScroll(x, y) {
  stick = { x, y };
  if ((!x && !y) || rolling) return;
  ready(enter());
  rolling = true;
  requestAnimationFrame(roll);
}
function roll() {
  if ((!stick.x && !stick.y) || away()) return void (rolling = false);
  const root = topScope();
  const by = (n) => n * Math.abs(n) * 26;
  for (const [axis, n] of [["y", -stick.y], ["x", stick.x]]) {
    if (!n) continue;
    const el = focused();
    const s = (alive(el) && root.contains(el) && scrollersOf(el, root, axis)[0]) || mainScroller(root, axis);
    s?.scrollBy(axis === "y" ? { top: by(n) } : { left: by(n) });
  }
  requestAnimationFrame(roll);
}
