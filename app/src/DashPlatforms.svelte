<script>
  import { size } from "./lib.js";
  import { accents } from "./accents.svelte.js";
  import { count, plain, share } from "./dashboard.js";
  import PlatformMark from "./PlatformMark.svelte";

  // Games per platform as block bars in each maker's colour, most first,
  // verified games solid and the rest faded; by space instead when asked.
  // A row opens that platform in the library. The card scrolls when it is
  // shorter than the list.
  let { platforms, bytes, open, icons = {}, iconStyle = "" } = $props();

  let bySpace = $state(false);
  let spaceOf = $derived(new Map(bytes));
  let rows = $derived(
    [...platforms]
      .map((p) => ({ ...p, bytes: spaceOf.get(p.system) ?? 0 }))
      .sort((a, b) => (bySpace ? b.bytes - a.bytes : b.games - a.games) || a.name.localeCompare(b.name)),
  );
  let top = $derived(bySpace ? Math.max(1, ...rows.map((r) => r.bytes)) : Math.max(1, ...rows.map((r) => r.games)));
</script>

{#if !rows.length}
  <p class="muted">No identified games yet. Scan a folder to fill the library.</p>
{:else}
  <div class="top">
    <p class="legend">{#if !bySpace}<span class="key"></span>verified <span class="key rest"></span>other{/if}</p>
    <div class="switch" role="group" aria-label="Measure platforms by">
      <button class:on={!bySpace} aria-pressed={!bySpace} onclick={() => (bySpace = false)}>Games</button>
      <button class:on={bySpace} aria-pressed={bySpace} onclick={() => (bySpace = true)}>Space</button>
    </div>
  </div>
      <ul class="bars">
        {#each rows as p (p.system)}
          <li>
            <button
              class="row"
              style:--fill={accents[p.system] ?? "var(--accent)"}
              onclick={() => open(p.system)}
              title={bySpace ? `${p.name}: ${size(p.bytes)}` : `${p.name}: ${count(p.games)} games, ${count(p.verified)} verified`}
            >
              <PlatformMark system={p.system} short={p.short} {icons} {iconStyle} size={1.3} />
              <span class="name">{plain(p.name)}</span>
              <span class="track">
                {#if bySpace}
                  <span class="blocks" style:width={share(p.bytes, top)}></span>
                {:else}
                  <span class="blocks" style:width={share(p.verified, top)}></span><span class="blocks rest" style:width={share(p.games - p.verified, top)}></span>
                {/if}
              </span>
              <span class="val">{bySpace ? size(p.bytes) : count(p.games)}</span>
            </button>
          </li>
        {/each}
      </ul>
{/if}

<style>
  .top { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; margin-bottom: 0.3rem; }
  .switch { display: flex; border: 2px solid color-mix(in srgb, var(--text) 70%, transparent); border-radius: 2px; overflow: hidden; }
  .switch button { border: none; border-radius: 0; padding: 0 0.45rem; font: 700 0.66rem ui-monospace, monospace; letter-spacing: 0.08em; text-transform: uppercase; color: var(--text); background: none; }
  .switch button.on { background: var(--accent); color: var(--accent-text, #fff); }
  .muted { color: var(--muted); }
  .legend { display: flex; align-items: center; gap: 0.3rem; margin: 0; font-size: 0.72rem; color: var(--muted); }
  .key { display: inline-block; width: 0.7rem; height: 0.7rem; background: var(--muted); }
  .key.rest { margin-left: 0.5rem; opacity: 0.4; }
  .bars { list-style: none; margin: 0; padding: 0; }
  .row { display: grid; grid-template-columns: auto minmax(5rem, 36%) 1fr auto; align-items: center; gap: 0.5rem; width: 100%; padding: 0.16rem 0.2rem; border: none; background: none; font: inherit; font-size: 0.8rem; text-align: left; color: var(--text); border-radius: 2px; }
  .row:hover { background: var(--accent-bg); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track { display: flex; height: 0.75rem; }
  .blocks.rest { opacity: 0.4; }
  .val { font: 700 0.78rem ui-monospace, monospace; font-variant-numeric: tabular-nums; min-width: 3.5rem; text-align: right; }
</style>
