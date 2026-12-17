<script>
  import { picture } from "./cheevos.js";

  // One of RetroAchievements' pictures (a game icon, a badge, the
  // account's picture), fetched into the cache when first shown; a plain
  // square until it is there, or if the site has none.
  let { path, size = 48, alt = "", round = false } = $props();
  let src = $state(null);
  $effect(() => {
    let live = true;
    src = null;
    picture(path).then((s) => live && (src = s));
    return () => (live = false);
  });
</script>

{#if src}
  <img {src} {alt} width={size} height={size} class:round loading="lazy" />
{:else}
  <span class="none" class:round style:width="{size}px" style:height="{size}px" aria-hidden="true"></span>
{/if}

<style>
  img, .none { display: block; flex: none; border-radius: var(--radius-control); object-fit: cover; }
  .none { background: var(--accent-bg); }
  .round { border-radius: 50%; }
</style>
