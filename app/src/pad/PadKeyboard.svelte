<script>
  import { pad, setField } from "./pad.svelte.js";
  import { LABELS, NAMES, press, rows } from "./keys.js";

  // Typing in a field with a pad: the field's text over an on-screen
  // keyboard. X deletes, Y is a space, the shoulders move the cursor,
  // Select turns capitals on, Start is Done; a real keyboard types too.
  // Done gives the field its text (and Enter, which its own search takes).
  let { el } = $props();
  // svelte-ignore state_referenced_locally
  const lines = el.tagName === "TEXTAREA";
  // svelte-ignore state_referenced_locally
  const [number, secret] = [el.type === "number", el.type === "password"];
  // svelte-ignore state_referenced_locally
  const label = el.getAttribute("aria-label") || el.labels?.[0]?.textContent?.trim() || el.placeholder || "Text";
  // svelte-ignore state_referenced_locally
  let now = $state.raw({ text: el.value, at: el.value.length });
  let shift = $state(false);
  let signs = $state(false);
  let keys = $derived(rows({ number, shift, signs, lines }));
  const seen = (t) => (secret ? "•".repeat(t.length) : t);

  const close = () => (pad.typing = null);
  function done() {
    const field = el; // gone from the props once closed
    close();
    if (!field.isConnected) return;
    setField(field, now.text);
    if (!lines) field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  }
  function key(k) {
    if (k === "done") done();
    else if (k === "shift") shift = !shift;
    else if (k === "signs") signs = !signs;
    else now = press(now, k);
  }
  function onpad(e) {
    const k = { west: "delete", north: number ? null : "space", menu: "done", context: number ? null : "shift", page_up: "left", page_down: "right" }[e.detail];
    if (k === undefined) return;
    e.preventDefault();
    if (k) key(k);
  }
  function typed(e) {
    if (!e.isTrusted || e.ctrlKey || e.metaKey || e.altKey) return;
    const k = { Backspace: "delete", ArrowLeft: "left", ArrowRight: "right", Enter: lines ? "enter" : "done" }[e.key] ?? (e.key.length === 1 ? e.key : null);
    if (e.key === "Escape") close();
    else if (k) key(k);
    else return;
    e.preventDefault();
    e.stopImmediatePropagation();
  }
</script>

<svelte:window onkeydowncapture={typed} />

<div class="scrim over" role="presentation" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label="Type: {label}" tabindex="-1" data-pad-overlay="keyboard" {onpad}>
    <p class="hint">{label}</p>
    <p class="text" class:lines>{seen(now.text.slice(0, now.at))}<span class="caret"></span>{seen(now.text.slice(now.at))}</p>
    <div class="keys">
      {#each keys as r, y}
        <div class="row">
          {#each r as k, x}
            <button class="key" class:long={k.length > 1} class:space={k === "space"} class:on={(k === "shift" && shift) || (k === "signs" && signs)} class:primary={k === "done"} data-pad-first={y === 1 && x === 0 ? "" : undefined} aria-label={NAMES[k]} onclick={() => key(k)}>{LABELS[k] ?? k}</button>
          {/each}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .over { z-index: 75; }
  .dialog { width: min(38rem, calc(100vw - 2rem)); }
  .hint { margin: 0 0 0.3rem; }
  .text { min-height: 1.5rem; max-height: 7rem; margin: 0 0 0.8rem; padding: 0.4rem 0.6rem; overflow: auto; overflow-wrap: anywhere; white-space: pre-wrap; font-size: 1.1rem; background: var(--bg); border: 1px solid var(--line); border-radius: var(--radius-control); }
  .lines { min-height: 4.5rem; }
  .caret { display: inline-block; width: 2px; height: 1.1em; margin: 0 -1px; vertical-align: -0.15em; background: var(--accent); }
  .keys { display: grid; gap: 0.35rem; }
  .row { display: flex; justify-content: center; gap: 0.35rem; }
  .key { flex: 0 1 3rem; min-width: 0; height: 2.6rem; padding: 0; font-size: 1.1rem; font-weight: 600; }
  .key.long { flex-basis: 3.6rem; font-size: 0.95rem; }
  .key.space { flex-basis: 11rem; }
  .key.on { background: var(--accent-bg); border-color: var(--accent); }
</style>
