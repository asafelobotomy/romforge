// The desktop's game pad mode: on from a pad press until the mouse or a
// key is used. While it is on the focus has a thick ring, the pad bar says
// what the buttons do, and romforge asks with its own dialogs, which a pad
// can use (the system's can't be).
export const pad = $state({
  on: false,
  // The pad bar: its items (hints.js), and the focused thing's tooltip.
  hints: [],
  tip: "",
  // Several games being picked: moving no longer drops the others.
  picking: false,
  // What PadLayer shows: a drop-down's choices ({ el }), the on-screen
  // keyboard ({ el }), a question or a file picker ({ ...options, done }).
  choices: null,
  typing: null,
  question: null,
  files: null,
});

/// Give a field its value as typing does: its bindings and handlers run.
export function setField(el, value) {
  if (el instanceof HTMLSelectElement) el.selectedIndex = value;
  else el.value = value;
  for (const type of ["input", "change"]) el.dispatchEvent(new Event(type, { bubbles: true }));
}
