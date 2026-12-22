// What a pad can reach on the desktop right now: the part of the page on
// top (a dialog, an open menu, else the whole window), the things in it
// that take the focus, and what scrolls around them.

const FOCUSABLE = 'button, input, select, textarea, a[href], summary, video[controls], [tabindex]:not([tabindex="-1"])';

function shown(el) {
  if (el.checkVisibility && !el.checkVisibility({ visibilityProperty: true })) return false;
  const closed = el.closest("details:not([open])");
  if (closed && el !== closed.querySelector(":scope > summary")) return false;
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0;
}

// Still there to have the focus (a button may be off for the moment).
export const alive = (el) => !!el?.isConnected && shown(el);

const zOf = (el) => Number(getComputedStyle(el.closest(".scrim") ?? el).zIndex) || 0;

/// The dialog or menu on top, else the window (`.app`).
export function topScope() {
  let top = null;
  let z = -1;
  for (const el of document.querySelectorAll('.app [role="dialog"], .app [role="menu"]')) {
    if (!shown(el)) continue;
    const n = zOf(el);
    if (n >= z) [top, z] = [el, n];
  }
  return top ?? document.querySelector(".app");
}

/// The part of the window `el` is in: the sidebar, the list, Details, the
/// toolbar...; in a dialog, the dialog.
export const paneOf = (el, scope) => (scope.matches(".app") ? (el.closest(".app > .body > *") ?? el.closest(".app > *")) : null) ?? scope;

const scrolls = (el, axis = "y") => {
  const over = axis === "y" ? el.scrollHeight - el.clientHeight : el.scrollWidth - el.clientWidth;
  if (over < 2) return false;
  const o = getComputedStyle(el)[axis === "y" ? "overflowY" : "overflowX"];
  return o === "auto" || o === "scroll";
};

/// What scrolls around `el` (itself too), innermost first, within `scope`.
export function scrollersOf(el, scope, axis = "y") {
  const out = [];
  for (let n = el; n && scope.contains(n); n = n.parentElement) if (scrolls(n, axis)) out.push(n);
  return out;
}

/// Whether `el` can scroll `by` px further that way (a few px don't count).
export const canScroll = (el, by) => (by < 0 ? el.scrollTop > 4 : el.scrollHeight - el.clientHeight - el.scrollTop > 24);

/// Everything in `scope` that can take the focus. A part that scrolls but
/// holds nothing to press (a long text) counts too, so it can be read.
export function reachable(scope) {
  const els = [...scope.querySelectorAll(FOCUSABLE)].filter((e) => !e.disabled && e.tabIndex >= 0 && !e.closest("[data-pad-skip]") && shown(e));
  const texts = [...scope.querySelectorAll("div, ul, ol, dl, pre, p, section, aside")].filter(
    (e) => e.scrollHeight - e.clientHeight > 4 && e.clientHeight > 40 && scrolls(e) && !els.some((f) => e.contains(f) || f.contains(e)) && shown(e),
  );
  return els.concat(texts);
}

/// The biggest part on screen that scrolls, for the right stick when
/// nothing around the focus does.
export function mainScroller(scope, axis) {
  let best = null;
  let area = 0;
  for (const e of [scope, ...scope.querySelectorAll("div, ul, ol, pre, section, aside, nav")]) {
    const a = e.clientWidth * e.clientHeight;
    if (a > area && scrolls(e, axis) && shown(e)) [best, area] = [e, a];
  }
  return best;
}

/// What `el` is, for the pad bar and for what A does on it.
export function kindOf(el) {
  if (!el) return null;
  const own = el.closest("[data-pad-kind]");
  if (own === el) return el.dataset.padKind;
  if (el.tagName === "SELECT") return "select";
  if (el.tagName === "TEXTAREA") return "text";
  if (el.tagName === "VIDEO") return "video";
  if (el.tagName === "INPUT") return { range: "range", checkbox: "check", radio: "check", button: "button", submit: "button", file: "button" }[el.type] ?? "text";
  return el.matches("button, a, summary, [role], tr") ? "button" : "scroll";
}
