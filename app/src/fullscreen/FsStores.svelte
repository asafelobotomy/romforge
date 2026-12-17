<script>
  import { MARK, storeKinds, storeTip } from "../storeMarks.js";

  // Where the game, or a remake, remaster or edition of it, is sold on
  // PC, in the fullscreen mode: each store's mark and name, and what it
  // sells when that is not just the game itself ("Steam · remake").
  // `stores`: the row's badges ({ store, kinds }).
  let { stores = [] } = $props();
  let shown = $derived((stores ?? []).filter((b) => MARK[b.store]));
</script>

{#if shown.length}
  <p class="stores" data-fs-detail="stores">
    {#each shown as b (b.store)}
      {@const what = storeKinds(b)}
      <span class="store" data-fs-store={b.store} aria-label={storeTip(b)}>
        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d={MARK[b.store].path} /></svg>
        <span>{MARK[b.store].name}</span>
        {#if what}<span class="kind">{what}</span>{/if}
      </span>
    {/each}
  </p>
{/if}

<style>
  .stores { display: flex; flex-wrap: wrap; gap: 0.6vh 1.6vw; margin: 0; font-size: calc(1.9vh * var(--fs-scale)); }
  .store { display: inline-flex; align-items: center; gap: 0.5vw; }
  svg { width: 1.25em; height: 1.25em; flex: none; color: var(--fs-muted); }
  .kind { color: var(--fs-muted); }
</style>
