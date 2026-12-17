<script>
  // A save's own icon, animated as its console animated it: each frame
  // for its own time. Drawn with hard pixels at a whole multiple of its size.
  let { icon, size = 32, label = "" } = $props();

  let at = $state(0);
  $effect(() => {
    const frames = icon?.frames ?? [];
    at = 0;
    if (frames.length < 2) return;
    let timer;
    const next = () => {
      timer = setTimeout(() => {
        at = (at + 1) % frames.length;
        next();
      }, Math.max(60, icon.ms[at] || 160));
    };
    next();
    return () => clearTimeout(timer);
  });
</script>

{#if icon?.frames?.length}
  <img class="icon" src={icon.frames[at]} alt={label} width={size} height={size} />
{:else}
  <span class="icon none" style="width: {size}px; height: {size}px" aria-hidden="true"></span>
{/if}

<style>
  .icon { image-rendering: pixelated; display: block; flex: none; object-fit: contain; }
  .none { border-radius: 4px; background: var(--accent-bg, #8883); }
</style>
