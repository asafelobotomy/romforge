<script>
  import { pad } from "./pad.svelte.js";

  // Along the bottom while a game pad is used: what each button does on
  // what has the focus, and that thing's tooltip (a pad can't hover).
  const NAMES = { accept: "Ⓐ", back: "Ⓑ", north: "Ⓨ", west: "Ⓧ", menu: "☰ Start", context: "⧉ Select", page: "LB / RB", triggers: "LT / RT", move: "✛", side: "◀ ▶", stick: "Right stick" };
</script>

<footer class="padbar">
  <span class="tip">{pad.tip}</span>
  <span class="keys">{#each pad.hints as [button, label]}<span class="item"><kbd>{NAMES[button]}</kbd> {label}</span>{/each}</span>
</footer>

<style>
  /* Over the dialogs' scrims (app.css leaves them the room): it names
     their buttons. */
  .padbar { position: relative; z-index: 80; display: flex; align-items: center; gap: 1rem; flex: none; box-sizing: border-box; height: 2.1rem; padding: 0 0.75rem; border-top: 1px solid var(--line); background: var(--panel); font-size: 0.85rem; white-space: nowrap; }
  .tip { flex: 1 1 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  .keys { display: flex; gap: 0.9rem; flex: none; }
  .item { display: inline-flex; align-items: center; gap: 0.3rem; }
  kbd { padding: 0 0.35rem; border: 1px solid var(--line); border-radius: var(--radius-small); background: var(--bg); font: inherit; font-weight: 600; }
</style>
