<script>
  import { duration } from "../labels.js";

  // A game running from the fullscreen mode, for when romforge is looked
  // at meanwhile (the desktop's Playing bar is under the mode): the game,
  // its emulator, how long it has run, Stop, which asks first, and frame
  // generation, whose changes reach the game at once when it started with it.
  // `playing` is what `launch` answered; `stop()` asks.
  let { playing, stop, framegen } = $props();
  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
</script>

<div class="scrim" data-fs-playing role="status">
  <div class="card">
    <p class="what">Playing</p>
    <h2 data-fs-title>{playing.game}</h2>
    <p class="meta">{playing.emulator} · {duration(Math.max(0, Math.floor(now / 1000) - playing.started))}</p>
    <button onclick={stop}>Stop the game…</button>
    <button class="quiet" onclick={framegen}>Frame generation…</button>
  </div>
</div>

<style>
  .scrim { position: absolute; inset: 0; z-index: 4; display: grid; place-items: center; background: var(--fs-scrim); }
  .card { display: grid; gap: 1.4vh; justify-items: center; min-width: 32vw; max-width: 60vw; padding: 4vh 3vw; border-radius: calc(var(--fs-radius) * 1.6); background: var(--fs-panel); border: 1px solid var(--fs-line); box-shadow: 0 3vh 6vh var(--fs-shadow); text-align: center; }
  .what { margin: 0; color: var(--fs-muted); font-size: calc(2vh * var(--fs-scale)); }
  h2 { margin: 0; font-size: calc(3.6vh * var(--fs-scale)); font-family: var(--fs-title-font); }
  .meta { margin: 0; color: var(--fs-muted); font-size: calc(2.2vh * var(--fs-scale)); }
  button { margin-top: 1.4vh; padding: 1.2vh 2.4vw; border: 0.3vh solid var(--fs-focus); border-radius: var(--fs-radius); background: color-mix(in srgb, var(--fs-focus) 15%, transparent); color: var(--fs-text); font: inherit; font-size: calc(2.4vh * var(--fs-scale)); cursor: pointer; }
  button.quiet { margin-top: 0; border-color: transparent; background: none; }
</style>
