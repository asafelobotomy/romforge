<script>
  // Steam and GOG badges: where a game, or a remake, remaster or edition
  // of it, is sold on PC. `stores`: the row's badges ({ store, kinds }).
  // `links` (Details): its store pages; each badge then opens its page.
  // The marks are in storeMarks.js.
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { MARK, storeTip } from "./storeMarks.js";

  let { stores = [], links = null, size = 16, labels = false, error = $bindable() } = $props();

  const tip = storeTip;
  // The badge's page in Details: the original's, else the first.
  function pageOf(store) {
    const ls = (links ?? []).filter((l) => l.store === store);
    return ls.find((l) => l.kind === "original") ?? ls[0];
  }
  function go(e, store) {
    e.stopPropagation();
    const l = pageOf(store);
    if (l) openUrl(l.url).catch((err) => (error = String(err)));
  }
</script>

{#if stores?.length}
  <span class="stores">
    {#each stores.filter((b) => MARK[b.store]) as b (b.store)}
      {#if links && pageOf(b.store)}
        <button class="store {b.store}" class:labels title={tip(b)} aria-label={tip(b)} onclick={(e) => go(e, b.store)}>
          <svg viewBox="0 0 24 24" width={size} height={size} fill="currentColor" aria-hidden="true"><path d={MARK[b.store].path} /></svg>
          {#if labels}<span>{MARK[b.store].name}</span>{/if}
        </button>
      {:else}
        <span class="store {b.store}" class:labels title={tip(b)} role="img" aria-label={tip(b)}>
          <svg viewBox="0 0 24 24" width={size} height={size} fill="currentColor" aria-hidden="true"><path d={MARK[b.store].path} /></svg>
          {#if labels}<span>{MARK[b.store].name}</span>{/if}
        </span>
      {/if}
    {/each}
  </span>
{/if}

<style>
  .stores { display: inline-flex; gap: 0.2rem; align-items: center; vertical-align: middle; flex: none; }
  .store { display: inline-grid; place-items: center; color: var(--store-ink, var(--muted)); line-height: 0; }
  button.store { padding: 0.1rem; border: none; background: none; cursor: pointer; border-radius: var(--radius-tiny); }
  .store.labels, button.store.labels { display: inline-flex; gap: 0.3rem; padding: 0.1rem 0.45rem; border: 1px solid var(--line); line-height: 1.2; font-size: 0.8rem; color: var(--text); }
  .store.labels svg { color: var(--muted); }
  button.store:hover { background: var(--accent-bg); }
  button.store:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
</style>
