<script>
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { artSrc } from "./lib.js";
  import { duration } from "./labels.js";
  import Splash from "./Splash.svelte";
  import CheevosToasts from "./CheevosToasts.svelte";
  import { ui } from "./ui.svelte.js";
  import { accents, loadAccents } from "./accents.svelte.js";

  // A game while it runs (milestone 18, 1.6): a fullscreen splash with its
  // art from Play until the emulator's window takes over (it takes the
  // focus), then a bar with the game, how long it has run, and Stop, which
  // asks the emulator to quit first (it saves) and stops it only if it
  // doesn't. `ended` is called when the game ends (its play time is kept).
  // `stayFullscreen`: the fullscreen mode is on, so the window stays
  // fullscreen when the splash goes, and is made so again after the game.
  let { playing = $bindable(null), note = $bindable(""), error = $bindable(""), stayFullscreen = false, ended } = $props();

  const win = getCurrentWindow();
  let splash = $state(null);
  // The fullscreen mode doesn't act on the pad while a splash covers it.
  $effect(() => void (ui.splash = !!splash));
  // Each platform's colour, for the splash.
  loadAccents();
  // The hotkeys' one-line reminder (from romforge's table).
  let keysHint = $state("");
  invoke("hotkeys_view", { emulators: [] })
    .then((v) => (keysHint = v.hint))
    .catch(() => {});
  // The last game's art, for its exit splash.
  let lastArt = {};
  let exitTimer = null;
  let toasts = $state(null); // RetroAchievements' unlocks after a game
  let now = $state(Date.now());
  let stopping = $state(false);
  let fallback = null;

  /// Show the splash for `p` (what `launch` answered), with the game's
  /// `art` ({ box3d, boxart, platform }) when Details has it.
  export async function started(p, art) {
    playing = p;
    ui.playing = true;
    lastArt = { ...art, system: p.system, accent: accents[p.system] ?? "" };
    splash = { title: p.game, emulator: p.emulator, logo: null, ...lastArt };
    invoke("platform_logo", { system: p.system })
      .then((file) => file && ((lastArt.logo = artSrc(file)), splash && (splash.logo = lastArt.logo)))
      .catch(() => {});
    clearTimeout(fallback);
    // A slow starter (RPCS3 compiling, a big disc) gets longer than the
    // focus usually takes to move.
    fallback = setTimeout(() => hide(true), 30000);
    // Romforge's own fullscreen switch can move the focus: that isn't the
    // emulator's window, so focus changes count only a moment after.
    settling = Date.now() + 600;
    try {
      await win.setFullscreen(true);
    } catch {
      // Not allowed or not supported: the splash still covers the window.
    }
  }
  let settling = 0;

  // `away`: the game is up, so the window goes out of its way as Settings
  // says (to the tray, minimised, or left); it comes back when the game
  // ends (the backend shows it again).
  async function hide(away = false) {
    if (!splash) return;
    splash = null;
    clearTimeout(fallback);
    // Out of the way first, then out of fullscreen: no flash of the
    // windowed library over the game.
    if (away && playing) await invoke("tuck_away", { game: playing.game }).catch(() => {});
    try {
      if (!stayFullscreen) await win.setFullscreen(false);
    } catch {
      // As above.
    }
  }

  // The emulator's window taking the focus means it's up.
  $effect(() => {
    let off = null;
    let gone = false;
    win
      .onFocusChanged(({ payload: focused }) => !focused && Date.now() > settling && hide(true))
      .then((f) => (gone ? f() : (off = f)));
    return () => {
      gone = true;
      off?.();
    };
  });

  $effect(() => {
    let off = null;
    let gone = false;
    listen("game-ended", (e) => {
      const d = e.payload;
      hide();
      // A moment of "Back from …" (any key or click skips it).
      splash = { ...lastArt, title: d.playing.game, emulator: d.playing.emulator, kind: "exit", seconds: d.seconds };
      clearTimeout(exitTimer);
      exitTimer = setTimeout(() => splash?.kind === "exit" && (splash = null), 1500);
      if (stayFullscreen) win.setFullscreen(true).catch(() => {});
      // Asked for here too: by now the window is no longer minimised.
      win.setFocus().catch(() => {});
      playing = null;
      ui.playing = false;
      ui.returned = Date.now();
      if (d.failed) {
        const how = d.code === null ? "it was stopped by a signal (it crashed?)" : `exit code ${d.code}`;
        error = `${d.playing.emulator} closed straight away (${how}); check its setup in Emulator Settings.`;
      } else {
        note = `${d.playing.game}: played ${duration(d.seconds)}.`;
        toasts?.after(d.seconds); // what it earned on RetroAchievements
      }
      ended?.();
    }).then((f) => (gone ? f() : (off = f)));
    return () => {
      gone = true;
      off?.();
    };
  });

  // A game still running from before the page reloaded.
  invoke("now_playing").then((p) => p && ((playing = p), (ui.playing = true)));

  $effect(() => {
    if (!playing) return;
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  async function stop() {
    stopping = true;
    try {
      if (await invoke("stop_game")) note = "It didn't quit when asked, so it was stopped.";
    } catch (e) {
      error = String(e);
    }
    stopping = false;
  }
</script>

<svelte:window onkeydown={() => splash?.kind === "exit" && (splash = null)} onpointerdown={() => splash?.kind === "exit" && (splash = null)} />
{#if splash}<Splash {...splash} />{/if}
<CheevosToasts bind:this={toasts} />

{#if playing}
  <div class="playing" role="status">
    <span class="dot" aria-hidden="true"></span>
    <span class="what">Playing <strong>{playing.game}</strong> · {playing.emulator} · {duration(Math.max(0, Math.floor(now / 1000) - playing.started))}</span>
    {#if keysHint}<span class="keys" title="romforge's game pad hotkeys (Emulator Settings → Hotkeys)">{keysHint}</span>{/if}
    <button onclick={stop} disabled={stopping} title="Asks the emulator to quit (it saves first); stops it only if it hasn't after 10 seconds">{stopping ? "Stopping…" : "Stop"}</button>
  </div>
{/if}

<style>
  .playing { display: flex; align-items: center; gap: 0.6rem; padding: 0.25rem 0.75rem; border-bottom: 1px solid var(--line); background: var(--accent-bg); font-size: 0.85rem; }
  .what { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .keys { color: var(--muted); white-space: nowrap; }
  .dot { width: 0.55rem; height: 0.55rem; border-radius: 50%; background: var(--ok); }
</style>
