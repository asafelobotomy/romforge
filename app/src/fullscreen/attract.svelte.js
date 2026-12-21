import { invoke } from "@tauri-apps/api/core";
import { startMusic, stopMusic, pauseMusic } from "./music.svelte.js";

// The fullscreen mode's attract mode and screensaver (stage 2, step 6),
// both off unless Settings turns them on: after a while with no input,
// games are shown in turn; later the screen dims. Any input wakes it, and
// that press does nothing else.
export const idle = $state({ mode: null });

let times = { attract: 0, saver: 0 };
let timer = null;
let paused = false;

function arm() {
  clearTimeout(timer);
  if (paused || !times.attract) return;
  timer = setTimeout(() => {
    idle.mode = "attract";
    if (times.saver) timer = setTimeout(() => (idle.mode = "saver"), times.saver);
  }, times.attract);
}

// Milliseconds before attract mode and then before the screensaver (0:
// never).
export function setIdle(attract, saver) {
  times = { attract, saver };
  arm();
}

// Input: whether it only woke the screen (then it is used up).
export function poke() {
  const woke = idle.mode !== null;
  idle.mode = null;
  arm();
  return woke;
}

// No attract mode while a game runs or the mode is closed.
export function pauseIdle(on) {
  paused = on;
  if (on) {
    clearTimeout(timer);
    idle.mode = null;
  } else arm();
}

// While the fullscreen mode is open (called as it sets up): attract mode
// and the screensaver as `settings` (a promise) or the command line set
// them, held while a game runs (`playing()`); music the same way.
export function followIdle(settings, playing) {
  $effect(() => {
    Promise.all([invoke("start_options_now").catch(() => ({})), settings]).then(([o, s]) => {
      const attract = o?.attract_seconds ? o.attract_seconds * 1000 : (s?.attract_minutes ?? 0) * 60000;
      setIdle(attract, (s?.screensaver_minutes ?? 0) * 60000);
    });
    return () => pauseIdle(true);
  });
  $effect(() => pauseIdle(!!playing()));
  $effect(() => {
    startMusic();
    return () => stopMusic();
  });
  $effect(() => pauseMusic(!!playing()));
}
