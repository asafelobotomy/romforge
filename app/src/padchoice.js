// "Player 1's controller": the connected controllers as a select's choices
// (`[value, label]`), with the saved one kept when it isn't plugged in.

import { invoke } from "@tauri-apps/api/core";

/** The controllers connected now; none when they can't be read. */
export const connectedPads = () => invoke("pads").catch(() => []);

/** A saved value's name: `054c:0ce6 DualSense` is "DualSense". */
export const padName = (value) => value.replace(/^[0-9a-f]{4}:[0-9a-f]{4} /i, "");

export function padOptions(pads, saved = "") {
  const out = pads.filter((p) => !p.steam).map((p) => [p.value, p.name]);
  if (saved && !out.some(([v]) => v === saved)) out.push([saved, `${padName(saved)} (not connected)`]);
  return out;
}
