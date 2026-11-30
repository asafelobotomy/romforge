// Which on-screen keyboard the search uses (uQ's, `uq_osk_*`, or
// romforge's own). Pure, so it is tested in Node.
//
// uQ's when uQ has one and it can be used the way the search was opened:
// uQ drives it with the controller (`state.drives`), or it was opened by
// pointer or touch. Opened from the keyboard, nothing pops up over it.
export function wantsUq(state, input) {
  return !!state && (state.drives || input === "pointer");
}

// A pad action while uQ's keyboard is up: "ignore" while uQ drives it
// (the press was uQ's), else "take" (no uQ controller: romforge's own
// keyboard takes over and the press goes to it).
export function uqPad(state) {
  return state?.drives ? "ignore" : "take";
}
