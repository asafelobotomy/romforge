<script>
  // Search's results: one is always picked (a click, or the arrows, Home and
  // End from the list or the search box); Enter or a double click takes it.
  // `scraper`: where they come from (their last columns differ). `empty`:
  // what to say when there are none (a snippet).
  let { results, picked, scraper, pick, take, empty } = $props();
  let list = $state(null);

  /// The focus on the picked result (none: false).
  export function focus() {
    const row = list?.querySelector(".srow.sel");
    row?.focus();
    return !!row;
  }

  export function key(e) {
    const to = { ArrowDown: picked + 1, ArrowUp: picked - 1, Home: 0, End: results.length - 1 }[e.key];
    if (to === undefined || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    const i = Math.max(0, Math.min(results.length - 1, to));
    if (i !== picked) pick(i);
    const row = list?.querySelectorAll('[role="option"]')[i];
    row?.focus();
    row?.scrollIntoView({ block: "nearest" });
  }

  // The most a search gives (the core's TYPED_LIMIT).
  const MOST = 100;
  const dat = $derived(scraper === "dat");
</script>

<div class="stable" class:dat bind:this={list}>
  <div class="srow shead" aria-hidden="true">
    {#if results.length >= MOST}<span title="Type more of the title, or pick a platform, to narrow it">First {results.length}</span>{:else}<span>{results.length ? `${results.length} found` : "Results"}</span>{/if}<span>Year</span><span>Platform</span>
    <span title={dat ? "How strong a suggestion it is, from everything known of the file" : "Its item on Wikidata"}>{dat ? "Why" : "ID"}</span>
    <span class="score" title="How alike the titles are">Alike</span>
  </div>
  {#if results.length}
    <div role="listbox" aria-label="Search results">
      {#each results as r, i}
        <div
          class="srow"
          class:sel={i === picked}
          role="option"
          aria-selected={i === picked}
          tabindex={i === picked ? 0 : -1}
          onclick={() => pick(i)}
          ondblclick={() => take(r)}
          onkeydown={(e) => (e.key === "Enter" ? (e.preventDefault(), take(r)) : key(e))}
        >
          <span class="title">{r.title}</span>
          <span>{r.year ?? ""}</span>
          <span class="sys cut" title={r.system ?? ""}>{r.system ?? ""}</span>
          {#if dat}<span class="sys cut" title="{r.description}: never counted as verified">{r.description?.split(" · ")[0] ?? ""}</span>
          {:else}<span class="sys cut">{r.id}</span>{/if}
          <span class="score">{Math.round(r.score * 100)}%</span>
        </div>
      {/each}
    </div>
  {:else}
    <div class="hint none">{@render empty()}</div>
  {/if}
</div>

<style>
  .stable { border: 1px solid var(--line); border-radius: var(--radius-small); height: 17rem; overflow-y: auto; font-size: 0.85rem; }
  .srow { display: grid; grid-template-columns: minmax(0, 1fr) 2.4rem 4.5rem 5.5rem 2.6rem; gap: 0.4rem; padding: 0.2rem 0.5rem; cursor: default; align-items: baseline; }
  .dat .srow { grid-template-columns: minmax(0, 1fr) 2.4rem 4.5rem 9.5rem 2.6rem; }
  .srow:nth-child(even):not(.shead) { background: color-mix(in srgb, var(--line) 35%, transparent); }
  .srow.sel:not(.shead) { background: var(--accent-bg); }
  .srow:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .shead { position: sticky; top: 0; background: var(--panel); color: var(--muted); border-bottom: 1px solid var(--line); font-size: 0.8rem; }
  .title { overflow-wrap: anywhere; }
  .cut { overflow: hidden; text-overflow: ellipsis; }
  .score { color: var(--muted); font-size: 0.8rem; text-align: right; }
  .none { padding: 0.5rem; }
</style>
