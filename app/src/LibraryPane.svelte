<script>
  import { untrack } from "svelte";
  import PictureGrid from "./PictureGrid.svelte";
  import GameTable from "./GameTable.svelte";
  import SortButton from "./SortButton.svelte";
  import ViewSwitch from "./ViewSwitch.svelte";
  import { statusLabel } from "./labels.js";

  // The library's games: the filter, the view switch, the sort (for the
  // picture views; the list sorts by its headings) and the games as a list
  // or pictures. `table` is the view's instance (list or pictures), for
  // keyboard moves. `picked`: the selected rows; `chosen`: how many games
  // the toolbar's jobs would take.
  let {
    lib,
    rows,
    games,
    platform,
    selected,
    picked,
    chosen,
    isOpen,
    toggle,
    open,
    filter = $bindable(),
    listMode = $bindable(),
    listSort = $bindable(),
    table = $bindable(),
    regionFlags = true,
    icons = {},
    iconStyle = "",
    autoIdentify = null,
    padRow = null,
    searchAll = null,
  } = $props();

  // What is typed reaches the list a moment after the last letter (each
  // letter would cut the whole library again); clearing it, at once.
  let typed = $state(filter ?? "");
  $effect(() => {
    const t = typed;
    if (!t) return void (filter = "");
    const wait = setTimeout(() => (filter = t), 150);
    return () => clearTimeout(wait);
  });
  // Cleared from outside (a game shown from another page): the box too.
  $effect(() => void (filter === "" && untrack(() => typed) && (typed = "")));

  // A game pad on a game's row (App's rowPad); the rest of the pane is
  // padnav.js's.
  function onRow(e, action) {
    const id = e.target.dataset.padRow;
    if (id !== undefined && padRow?.(action, id)) e.preventDefault();
  }
</script>

<!-- A double click plays, as a pad's A does. -->
<section class="list" onpad={(e) => onRow(e, e.detail)} onpadfocus={(e) => onRow(e, "focus")} ondblclick={(e) => e.target.closest?.("[data-pad-row]") && padRow?.("accept", e.target.closest("[data-pad-row]").dataset.padRow)}>
  <div class="viewbar">
    <input class="search" placeholder="Filter by title" bind:value={typed} />
    <ViewSwitch bind:mode={listMode} label="View" />
  </div>
  {#if listMode !== "list" && lib.rows.length}
    <p class="sortbar">
      Sort:
      <SortButton label="Title" key="title" bind:sort={listSort} />
      <SortButton label="Platform" key="platform" bind:sort={listSort} />
      <SortButton label="Year" key="year" bind:sort={listSort} />
      <SortButton label="Status" key="status" bind:sort={listSort} />
    </p>
  {/if}
  {#if lib.rows.length === 0}
    <div class="empty">
      <h2>Add your first folder</h2>
      <p>Download DATs on the DATs screen, then add a folder of ROMs with the button above.</p>
    </div>
  {:else if rows.length === 0}
    <div class="empty">
      {#if filter}<p>No games match “{filter}”.</p>
      {:else if platform === "*"}<p>No games identified yet. Your files are under Unidentified: download DATs on the DATs screen, then Refresh.</p>
      {:else}<p>Nothing here yet.</p>{/if}
    </div>
  {:else if listMode !== "list"}
    <PictureGrid bind:this={table} {rows} mode={listMode} {selected} {picked} {isOpen} {open} {toggle} {statusLabel} {regionFlags} />
  {:else}
    <GameTable bind:this={table} {rows} {selected} {picked} platformCol={platform === "*"} {isOpen} {toggle} {open} {statusLabel} {regionFlags} {icons} {iconStyle} platforms={lib.platforms} bind:sort={listSort} />
  {/if}
  {#if lib.rows.length}
    <p class="foot">
      {platform === "" ? `${rows.filter((r) => r.main).length} not matched yet` : `${rows.filter((r) => r.main).length} of ${games} games`}
      {#if platform === "" && searchAll}
        · <button class="link" onclick={searchAll} title="Identify the unidentified files one by one, with suggestions">Search them one by one…</button>
      {/if}
      {#if platform === "" && autoIdentify}
        · <button class="link" onclick={autoIdentify} title="Name the unidentified files where several facts agree and nothing contradicts (never verified); you see the list first">Auto-identify…</button>
      {/if}
      <span class="picked" title="Ctrl+click or Shift+click to pick more; Ctrl+A picks everything listed, Ctrl+Shift+A nothing, Ctrl+I the others">{chosen ? ` · ${chosen} selected` : " · none selected"}</span>
    </p>
  {/if}
</section>

<style>
  .list { display: flex; flex-direction: column; min-height: 0; border-right: 1px solid var(--line); }
  .viewbar { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; margin: 0.5rem; }
  .viewbar .search { margin: 0; flex: 1; min-width: 8rem; }
  .list :global(.sortbar) { margin: 0 0.5rem 0.4rem; justify-content: flex-start; }
  .foot { margin: 0; padding: 0.3rem 0.6rem; font-size: 0.8rem; color: var(--muted); border-top: 1px solid var(--line); }
  .picked { color: var(--accent); }
  .foot .link { background: none; border: 0; padding: 0; color: var(--accent); font: inherit; cursor: pointer; text-decoration: underline; }
  .empty h2 { color: var(--text); }
  .list > .empty { flex: 1; }
</style>
