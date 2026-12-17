<script>
  import { size } from "./lib.js";
  import { count, plain, share } from "./dashboard.js";

  // Games per platform as bars, most first, each split into its verified
  // games and the rest; by space instead when asked. A bar opens that
  // platform in the library.
  let { platforms, bytes, open } = $props();

  let bySpace = $state(false);
  let all = $state(false);
  const SHOWN = 10;
  let spaceOf = $derived(new Map(bytes));
  let rows = $derived(
    [...platforms]
      .map((p) => ({ ...p, bytes: spaceOf.get(p.system) ?? 0 }))
      .sort((a, b) => (bySpace ? b.bytes - a.bytes : b.games - a.games) || a.name.localeCompare(b.name)),
  );
  let top = $derived(bySpace ? Math.max(1, ...rows.map((r) => r.bytes)) : Math.max(1, ...rows.map((r) => r.games)));
  let shown = $derived(all ? rows : rows.slice(0, SHOWN));
</script>

<article class="card">
  <div class="cardhead">
    <h3>Platforms</h3>
    <div class="switch" role="group" aria-label="Measure platforms by">
      <button class:on={!bySpace} aria-pressed={!bySpace} onclick={() => (bySpace = false)}>Games</button>
      <button class:on={bySpace} aria-pressed={bySpace} onclick={() => (bySpace = true)}>Space</button>
    </div>
  </div>
  {#if !rows.length}
    <p class="muted">No identified games yet. Scan a folder to fill the library.</p>
  {:else}
    {#if !bySpace}
      <p class="legend"><span class="key verified"></span>verified <span class="key rest"></span>other</p>
    {/if}
    <ul class="bars">
      {#each shown as p (p.system)}
        <li>
          <button
            class="row"
            onclick={() => open(p.system)}
            title={bySpace ? `${p.name}: ${size(p.bytes)}` : `${p.name}: ${count(p.games)} games, ${count(p.verified)} verified`}
          >
            <span class="name">{plain(p.name)}</span>
            <span class="track">
              {#if bySpace}
                <span class="fill" style:width={share(p.bytes, top)}></span>
              {:else}
                <span class="fill" style:width={share(p.verified, top)}></span><span class="fill rest" style:width={share(p.games - p.verified, top)}></span>
              {/if}
            </span>
            <span class="val">{bySpace ? size(p.bytes) : count(p.games)}</span>
          </button>
        </li>
      {/each}
    </ul>
    {#if rows.length > SHOWN}
      <button class="link" onclick={() => (all = !all)}>{all ? "Show fewer" : `Show all ${rows.length}`}</button>
    {/if}
  {/if}
</article>

<style>
  .cardhead { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; margin-bottom: 0.4rem; }
  .cardhead h3 { margin: 0 !important; }
  .switch { display: flex; border: 1px solid var(--line); border-radius: var(--radius-control); overflow: hidden; }
  .switch button { border: none; border-radius: 0; padding: 0.1rem 0.55rem; font-size: 0.75rem; background: none; }
  .switch button.on { background: var(--accent); color: var(--accent-text, white); }
  .muted { color: var(--muted); }
  .legend { display: flex; align-items: center; gap: 0.3rem; margin: 0 0 0.3rem; font-size: 0.72rem; color: var(--muted); }
  .key { display: inline-block; width: 0.7rem; height: 0.7rem; border-radius: 2px; background: var(--accent); }
  .key.rest { margin-left: 0.5rem; background: color-mix(in srgb, var(--accent) 40%, var(--panel)); }
  .bars { list-style: none; margin: 0; padding: 0; }
  .row { display: grid; grid-template-columns: minmax(6rem, 38%) 1fr auto; align-items: center; gap: 0.5rem; width: 100%; padding: 0.18rem 0.2rem; border: none; background: none; font: inherit; font-size: 0.8rem; text-align: left; color: var(--text); border-radius: var(--radius-small); }
  .row:hover { background: var(--accent-bg); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track { display: flex; gap: 2px; height: 0.7rem; }
  .fill { display: block; height: 100%; background: var(--accent); border-radius: 0 4px 4px 0; }
  .fill:has(+ .rest) { border-radius: 0; }
  .fill.rest { background: color-mix(in srgb, var(--accent) 40%, var(--panel)); }
  .fill[style*="width: 0%"] { display: none; }
  .val { font-variant-numeric: tabular-nums; color: var(--muted); min-width: 3.5rem; text-align: right; }
</style>
