// Keeps the keyboard inside an open dialog. Every dialog says it is one
// (aria-modal="true"); this moves focus into the newest, sends Tab round
// inside it, and gives focus back when the last one closes. A game pad has
// its own way of moving (padnav.js), and the fullscreen mode too.

const OPEN = '[aria-modal="true"]';
const OWN = "[data-pad-overlay], [data-fs-box]"; // these handle their keys themselves
const REACHABLE = 'a[href], button, input, select, textarea, summary, audio[controls], video[controls], [tabindex]';

/** Where Tab must be sent to stay among `items`; null when the browser's own next step is right. */
export function nextInTrap(items, active, back) {
  if (!items.length) return null;
  const first = items[0], last = items[items.length - 1];
  const outside = !items.includes(active);
  if (back) return outside || active === first ? last : null;
  return outside || active === last ? first : null;
}

const shown = (el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility !== "hidden";
const reachable = (box) => [...box.querySelectorAll(REACHABLE)].filter((el) => el.tabIndex >= 0 && !el.disabled && shown(el));
const newest = () => [...document.querySelectorAll(OPEN)].filter(shown).at(-1);

export function keepFocusInDialogs() {
  let box = null; // the dialog focus was last moved into
  let before = null; // what had focus before the first one opened

  document.addEventListener("keydown", (e) => {
    if (e.key !== "Tab" || e.ctrlKey || e.altKey || e.metaKey) return;
    const top = newest();
    if (!top || top.matches(OWN)) return;
    const active = document.activeElement;
    const items = reachable(top);
    // On the dialog itself or a part of it Tab doesn't stop at: the browser goes on from there.
    if (top.contains(active) && !items.includes(active) && !(e.shiftKey && active === top)) return;
    const next = nextInTrap(items, active, e.shiftKey);
    if (!next && items.length) return;
    e.preventDefault();
    next?.focus();
  }, true);

  document.addEventListener("focusin", (e) => { if (!newest()) before = e.target; });

  new MutationObserver(() => {
    const top = newest() ?? null;
    if (top === box) return;
    const closed = box;
    box = top;
    if ("pad" in document.documentElement.dataset) return;
    if (!top) {
      if (closed && document.activeElement === document.body && before?.isConnected) before.focus();
    } else if (!top.matches(OWN) && !top.contains(document.activeElement)) {
      // The dialog, not its first button: Enter must not press something unseen.
      if (!top.hasAttribute("tabindex")) top.tabIndex = -1;
      top.focus({ preventScroll: true });
    }
  }).observe(document.body, { childList: true, subtree: true });
}
