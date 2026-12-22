<script>
  import { pad, setField } from "./pad.svelte.js";

  // A drop-down's choices as a list a pad can move over (the browser's own
  // popup can't be opened or steered from here).
  let { el } = $props();
  const close = () => (pad.choices = null);
  // svelte-ignore state_referenced_locally
  const label = el.getAttribute("aria-label") || el.labels?.[0]?.textContent?.trim() || el.title || "Choose one";
  // Read once: the list is closed before the drop-down changes.
  // svelte-ignore state_referenced_locally
  const options = [...el.options].map((o, i) => ({ i, text: o.label, off: o.disabled || !!o.closest("optgroup")?.disabled, group: o.parentElement.label ?? "", on: o.selected }));
  function pick(i) {
    const field = el; // gone from the props once closed
    close();
    if (field.isConnected && i !== field.selectedIndex) setField(field, i);
  }
</script>

<div class="scrim over" role="presentation" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={label}>
    <h2>{label}</h2>
    {#each options as o, n (o.i)}
      {#if o.group && o.group !== options[n - 1]?.group}<p class="hint group">{o.group}</p>{/if}
      <button class="choice" class:on={o.on} aria-pressed={o.on} data-pad-first={o.on ? "" : undefined} disabled={o.off} onclick={() => pick(o.i)}>{o.text}<span aria-hidden="true">{o.on ? "✓" : ""}</span></button>
    {/each}
  </div>
</div>

<style>
  .over { z-index: 70; }
  .dialog { width: min(28rem, calc(100vw - 2rem)); }
  .group { margin: 0.6rem 0 0.2rem; }
  .choice { display: flex; justify-content: space-between; gap: 1rem; width: 100%; min-height: 2.1rem; align-items: center; border-color: transparent; text-align: left; }
  .choice.on { background: var(--accent-bg); }
</style>
