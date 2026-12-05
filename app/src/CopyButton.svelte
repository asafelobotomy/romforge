<script>
  import UiIcon from "./UiIcon.svelte";
  import { copyText } from "./copyText.js";

  // uQ's "Copy to clipboard" (uq-copy) for an error, a code or an id: a small icon button that
  // copies `text` whole and shows a tick for a moment. Hover and focus take a choice's look.
  let { text = "" } = $props();
  let copied = $state(false);
  let timer;

  async function copy(e) {
    e.stopPropagation();
    if (await copyText(text)) {
      copied = true;
      clearTimeout(timer);
      timer = setTimeout(() => (copied = false), 1500);
    }
  }
</script>

{#if text}
  <button type="button" class="uqcopy" class:copied title={copied ? "Copied" : "Copy to clipboard"}
          aria-label={copied ? "Copied" : "Copy to clipboard"} onclick={copy}>
    <UiIcon name={copied ? "copied" : "copy"} size={16} />
  </button>
{/if}

<style>
  .uqcopy {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    margin-left: 6px;
    vertical-align: middle;
    border: 1px solid transparent;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--muted);
    cursor: pointer;
    transition: background-color 100ms ease-out;
  }
  .uqcopy:hover {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    border-color: color-mix(in srgb, color-mix(in srgb, var(--accent) 60%, var(--text)) 55%, transparent);
  }
  .uqcopy:focus-visible {
    outline: none;
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    border: 2px solid var(--accent);
  }
  .uqcopy.copied { color: var(--ok); }
  @media (prefers-reduced-motion: reduce) { .uqcopy { transition: none; } }
</style>
