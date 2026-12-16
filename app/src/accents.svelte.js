import { invoke } from "@tauri-apps/api/core";

// Each platform's colour (romforge-core's System::accent, by maker): one
// table for the desktop's badges, the start splash and the fullscreen
// mode's shelves and boxes. Asked once; empty until it comes.
export const accents = $state({});
let asked = false;

export function loadAccents() {
  if (asked) return;
  asked = true;
  invoke("all_systems")
    .then((all) => Object.assign(accents, Object.fromEntries((all ?? []).map((s) => [s.key, s.accent]))))
    .catch(() => (asked = false));
}
