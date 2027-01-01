<script>
  // The help bar along the bottom of the fullscreen mode, always on: what
  // each button does on this screen, as a pad's buttons once one was seen,
  // else as keys. An item for one button is a button itself, for a mouse
  // or a touch screen: `press(action)` does what that button does.
  import { invoke } from "@tauri-apps/api/core";
  import { KEY_LABELS } from "./fsnav.js";
  import { helpBar } from "./fshelp.js";

  // `shown`: what is on screen, as fshelp.js' helpBar takes it.
  let { shown, pad = false, press } = $props();
  // Quit's chord, from romforge's hotkeys table.
  let quitChord = $state("");
  invoke("hotkeys_view", { emulators: [] })
    .then((v) => (quitChord = v.quit_chord))
    .catch(() => {});
  let items = $derived(helpBar({ ...shown, quitChord }));
  const ONE = ["accept", "back", "north", "west", "menu", "context"];

  const PAD = { accept: "Ⓐ", back: "Ⓑ", north: "Ⓨ", west: "Ⓧ", menu: "☰ Start", context: "⧉ Select", page: "LB / RB", jump: "LT / RT", move: "✛", side: "◀ ▶" };
</script>

<footer class="help" data-fs-help>
  {#each items as [button, label]}
    {#if press && ONE.includes(button)}
      <button class="item" data-fs-help-button={button} onclick={() => press(button)}><kbd>{(pad ? PAD : KEY_LABELS)[button]}</kbd> {label}</button>
    {:else}
      <span class="item"><kbd>{(pad ? PAD : KEY_LABELS)[button] ?? button}</kbd> {label}</span>
    {/if}
  {/each}
</footer>

<style>
  /* Over the scrims of menus and the box taken out: it names their buttons. */
  .help { position: relative; z-index: 6; display: flex; flex-wrap: wrap; justify-content: center; gap: 0.8vh 2.4vw; padding: 1.4vh 2vw; border-top: 1px solid var(--fs-line); background: color-mix(in srgb, var(--fs-panel) 80%, transparent); font-size: calc(1.9vh * var(--fs-scale)); color: var(--fs-muted); }
  .item { display: inline-flex; align-items: center; gap: 0.5vw; }
  button.item { padding: 0; border: 0; background: none; color: inherit; font: inherit; cursor: pointer; }
  @media (hover: hover) {
    button.item:hover { color: var(--fs-text); }
    button.item:hover kbd { border-color: var(--fs-focus); }
  }
  kbd { padding: 0.2vh 0.6vw; border: 1px solid var(--fs-line); border-radius: calc(var(--fs-radius) * 0.6); background: var(--fs-bg); color: var(--fs-text); font: inherit; font-weight: 600; }
</style>
