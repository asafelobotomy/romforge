<script>
  import { plain } from "./dashboard.js";
  import PlatformMark from "./PlatformMark.svelte";

  // The newest games, each with its platform's badge; one opens its row.
  let { recent, platforms, icons = {}, iconStyle = "", open } = $props();
  let byKey = $derived(new Map(platforms.map((p) => [p.system, p])));
</script>

{#if recent.length}
  <ul class="list">
    {#each recent as r (r.id)}
      {@const p = byKey.get(r.system)}
      <li>
        <button class="row" onclick={() => open(r.system ?? "*")} title="{r.title} · {plain(r.system_name)}">
          {#if p}<PlatformMark system={p.system} short={p.short} {icons} {iconStyle} size={1.15} />{/if}
          <span class="title">{r.title}</span>
          {#if r.year}<span class="year">{r.year}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
{:else}
  <p class="muted">Nothing scanned yet.</p>
{/if}

<style>
  .muted { color: var(--muted); }
  .list { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr)); column-gap: 1rem; }
  .row { display: flex; align-items: center; gap: 0.5rem; width: 100%; padding: 0.22rem 0.15rem; border: none; border-bottom: 2px dotted var(--line); border-radius: 0; background: none; font: inherit; font-size: 0.84rem; color: var(--text); text-align: left; }
  .row:hover { background: var(--accent-bg); }
  .title { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .year { font: 700 0.7rem ui-monospace, monospace; color: var(--muted); }
</style>
