<script>
  // What a jump through the games landed on (a letter, a year), shown
  // large for a moment. `at`: { text, n } (n counts the jumps, so the
  // same letter shows again).
  let { at = null } = $props();
  let shown = $state(null);
  let timer = null;
  $effect(() => {
    if (!at?.text) return;
    shown = at.text;
    clearTimeout(timer);
    timer = setTimeout(() => (shown = null), 900);
  });
  $effect(() => () => clearTimeout(timer));
</script>

{#if shown}<div class="jump" aria-live="polite">{shown}</div>{/if}

<style>
  .jump { position: fixed; left: 50%; top: 50%; transform: translate(-50%, -50%); min-width: 16vh; padding: 2vh 4vh; border: 1px solid var(--fs-line); border-radius: var(--fs-radius); background: var(--fs-panel); color: var(--fs-text); font-size: calc(12vh * var(--fs-scale)); font-weight: 700; line-height: 1; text-align: center; z-index: 25; pointer-events: none; }
</style>
