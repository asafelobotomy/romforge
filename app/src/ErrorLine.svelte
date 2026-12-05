<script>
  import CopyButton from "./CopyButton.svelte";

  // A line saying what failed (role="alert", in the error colour) with uQ's "Copy to clipboard"
  // button beside it. `copy` is what the button copies: the line itself unless set.
  let { text = "", copy = text, cls = "err" } = $props();
</script>

<p class="{cls} errline" role="alert"><span>{text}</span><CopyButton text={copy} /></p>

<style>
  .errline { display: flex; align-items: flex-start; gap: 0; color: var(--bad); }
  .errline span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
</style>
