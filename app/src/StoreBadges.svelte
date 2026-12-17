<script>
  // Steam and GOG badges: where a game, or a remake, remaster or edition
  // of it, is sold on PC. `stores`: the row's badges ({ store, kinds }).
  // `links` (Details): its store pages; each badge then opens its page.
  // The marks are Simple Icons' (CC0, release 16.41.0).
  import { openUrl } from "@tauri-apps/plugin-opener";

  let { stores = [], links = null, size = 16, labels = false, error = $bindable() } = $props();

  const MARK = {
    steam: { name: "Steam", path: "M11.979 0C5.678 0 .511 4.86.022 11.037l6.432 2.658c.545-.371 1.203-.59 1.912-.59.063 0 .125.004.188.006l2.861-4.142V8.91c0-2.495 2.028-4.524 4.524-4.524 2.494 0 4.524 2.031 4.524 4.527s-2.03 4.525-4.524 4.525h-.105l-4.076 2.911c0 .052.004.105.004.159 0 1.875-1.515 3.396-3.39 3.396-1.635 0-3.016-1.173-3.331-2.727L.436 15.27C1.862 20.307 6.486 24 11.979 24c6.627 0 11.999-5.373 11.999-12S18.605 0 11.979 0zM7.54 18.21l-1.473-.61c.262.543.714.999 1.314 1.25 1.297.539 2.793-.076 3.332-1.375.263-.63.264-1.319.005-1.949s-.75-1.121-1.377-1.383c-.624-.26-1.29-.249-1.878-.03l1.523.63c.956.4 1.409 1.5 1.009 2.455-.397.957-1.497 1.41-2.454 1.012H7.54zm11.415-9.303c0-1.662-1.353-3.015-3.015-3.015-1.665 0-3.015 1.353-3.015 3.015 0 1.665 1.35 3.015 3.015 3.015 1.663 0 3.015-1.35 3.015-3.015zm-5.273-.005c0-1.252 1.013-2.266 2.265-2.266 1.249 0 2.266 1.014 2.266 2.266 0 1.251-1.017 2.265-2.266 2.265-1.253 0-2.265-1.014-2.265-2.265z" },
    gog: { name: "GOG", path: "M7.15 15.24H4.36a.4.4 0 0 0-.4.4v2c0 .21.18.4.4.4h2.8v1.32h-3.5c-.56 0-1.02-.46-1.02-1.03v-3.39c0-.56.46-1.02 1.03-1.02h3.48v1.32zM8.16 11.54c0 .58-.47 1.05-1.05 1.05H2.63v-1.35h3.78a.4.4 0 0 0 .4-.4V6.39a.4.4 0 0 0-.4-.4H4.39a.4.4 0 0 0-.41.4v2.02c0 .23.18.4.4.4H6v1.35H3.68c-.58 0-1.05-.46-1.05-1.04V5.68c0-.57.47-1.04 1.05-1.04H7.1c.58 0 1.05.47 1.05 1.04v5.86zM21.36 19.36h-1.32v-4.12h-.93a.4.4 0 0 0-.4.4v3.72h-1.33v-4.12h-.93a.4.4 0 0 0-.4.4v3.72h-1.33v-4.42c0-.56.46-1.02 1.03-1.02h5.61v5.44zM21.37 11.54c0 .58-.47 1.05-1.05 1.05h-4.48v-1.35h3.78a.4.4 0 0 0 .4-.4V6.39a.4.4 0 0 0-.4-.4h-2.03a.4.4 0 0 0-.4.4v2.02c0 .23.18.4.4.4h1.62v1.35H16.9c-.58 0-1.05-.46-1.05-1.04V5.68c0-.57.47-1.04 1.05-1.04h3.43c.58 0 1.05.47 1.05 1.04v5.86zM13.72 4.64h-3.44c-.58 0-1.04.47-1.04 1.04v3.44c0 .58.46 1.04 1.04 1.04h3.44c.57 0 1.04-.46 1.04-1.04V5.68c0-.57-.47-1.04-1.04-1.04m-.3 1.75v2.02a.4.4 0 0 1-.4.4h-2.03a.4.4 0 0 1-.4-.4V6.4c0-.22.17-.4.4-.4H13c.23 0 .4.18.4.4zM12.63 13.92H9.24c-.57 0-1.03.46-1.03 1.02v3.39c0 .57.46 1.03 1.03 1.03h3.39c.57 0 1.03-.46 1.03-1.03v-3.39c0-.56-.46-1.02-1.03-1.02m-.3 1.72v2a.4.4 0 0 1-.4.4v-.01H9.94a.4.4 0 0 1-.4-.4v-1.99c0-.22.18-.4.4-.4h2c.22 0 .4.18.4.4zM23.49 1.1a1.74 1.74 0 0 0-1.24-.52H1.75A1.74 1.74 0 0 0 0 2.33v19.34a1.74 1.74 0 0 0 1.75 1.75h20.5A1.74 1.74 0 0 0 24 21.67V2.33c0-.48-.2-.92-.51-1.24m0 20.58a1.23 1.23 0 0 1-1.24 1.24H1.75A1.23 1.23 0 0 1 .5 21.67V2.33a1.23 1.23 0 0 1 1.24-1.24h20.5a1.24 1.24 0 0 1 1.24 1.24v19.34z" },
  };
  const KIND = { original: "the original", remake: "remake", remaster: "remaster", edition: "edition", version: "new version" };

  function tip(b) {
    return `${MARK[b.store].name}: ${b.kinds.map((k) => KIND[k] ?? k).join(", ")}`;
  }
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
