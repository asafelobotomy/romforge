<script>
  import SortButton from "./SortButton.svelte";
  import StoreBadges from "./StoreBadges.svelte";
  import { artSrc } from "./lib.js";
  import { accents } from "./accents.svelte.js";
  import { listLabel } from "./listLabel.js";
  import { markOf } from "./labels.js";
  import { canStart } from "./unpack.js";
  import { isFavourite, statusOf } from "./fullscreen/marks.svelte.js";
  import { statusLabel as markLabel } from "./lists.js";

  // Games as a table: title, platform logo (`platformCol`: All games —
  // each platform's release stays its own row, logo to the right of the
  // name), year, and what has been gathered; versions fold out under
  // headings. With `scroll` (the library) only the rows in view are drawn;
  // without it (Details' Versions) every row is. `sort` is bindable.
  // `picked`: the selected rows (else just `selected`, which has the focus).
  // `regionFlags`: version rows show region/language as emojis (Settings).
  // `icons`: system key -> platform icon file (same as the sidebar).
  let {
    rows,
    selected,
    picked = null,
    platformCol = true,
    isOpen,
    toggle,
    open,
    statusLabel,
    regionFlags = true,
    icons = {},
    platforms = [],
    iconStyle = "",
    sort = $bindable(),
    scroll = true,
  } = $props();

  // Row height in px: must match .tr below.
  const ROW = 32;
  const HEAD = 28;
  let scroller = $state(null);
  let scrollTop = $state(0);
  let viewH = $state(600);
  let failed = $state(new Set());
  const first = $derived(scroll ? Math.max(0, Math.floor(scrollTop / ROW) - 10) : 0);
  const last = $derived(scroll ? Math.min(rows.length, Math.ceil((scrollTop + viewH) / ROW) + 10) : rows.length);

  /// Scroll row `j` into view (keyboard moves).
  export function reveal(j) {
    if (!scroller || !scroll) return;
    const top = j * ROW;
    if (top < scroller.scrollTop) scroller.scrollTop = top;
    else if (top + ROW + HEAD > scroller.scrollTop + viewH) scroller.scrollTop = top + ROW + HEAD - viewH;
  }


  // Platform logo for a main row in All games (versions share the parent's).
  function platformIcon(r) {
    if (!platformCol || r.head || !r.main || !r.system) return null;
    const path = icons[r.system];
    if (path && !failed.has(path)) return { path, src: artSrc(path), name: r.system_name || r.system };
    const p = platforms?.find((x) => x.system === r.system);
    return { path: null, src: null, name: r.system_name || r.system, short: p?.short ?? r.system };
  }
</script>

<div class="table" class:scroll class:allsys={platformCol} bind:this={scroller} bind:clientHeight={viewH} onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}>
  <div class="thead">
    <span>{#if sort}<SortButton label="Title" key="title" bind:sort />{:else}Title{/if}</span>
    {#if platformCol}<span class="plat" title="Platform">{#if sort}<SortButton label="Plat." key="platform" bind:sort title="Sort by platform" />{:else}Plat.{/if}</span>{/if}
    <span class="yr">{#if sort}<SortButton label="Year" key="year" bind:sort title="Sort by release year (from Enrich)" />{:else}Year{/if}</span>
    <span class="ind">{#if sort}<SortButton label="ID" key="status" bind:sort title="Sort by status: verified first" />{:else}ID{/if}</span>
    <span class="ind" title="Metadata">Info</span>
    <span class="ind" title="Box art">Box</span>
    <span class="ind" title="Title screen">Title</span>
    <span class="ind" title="In-game screenshot">Snap</span>
  </div>
  <div style="height: {first * ROW}px"></div>
  {#each rows.slice(first, last) as r (r.id)}
    <div class="trow">
      {#if r.head}
        <button class="tr cat" data-pad-kind="heading" style="padding-left: {0.7 + r.depth * 1.1}rem" onclick={() => toggle(r.key)} aria-expanded={isOpen(r.key)}>
          <span class="title">{isOpen(r.key) ? "▾" : "▸"} {r.label} <span class="nver">· {r.n}</span></span>
          {#if platformCol}<span class="plat"></span>{/if}
        </button>
      {:else}
        {#if r.main && r.versions > 1 && r.group && toggle}
          <button
            class="twisty"
            data-pad-skip={scroll ? "" : undefined}
            onclick={() => toggle(r.group)}
            aria-expanded={isOpen(r.group)}
            title="{r.versions - 1} more: other discs, regions, editions, translations, hacks and patches"
          >{isOpen(r.group) ? "▾" : "▸"}</button>
        {/if}
        {@const plat = platformIcon(r)}
        <button class="tr" data-pad-row={scroll ? r.id : undefined} data-pad-kind={scroll ? "row" : undefined} data-pad-fold={r.main && r.versions > 1 && r.group ? "" : undefined} data-pad-play={canStart(r) ? "" : undefined} class:sel={picked ? picked.has(r.id) : r.id === selected} class:focus={r.id === selected} class:version={!r.main} class:missing={r.status === "missing"} onclick={(e) => open(r.id, e)}>
          <span class="title" class:withstores={r.main && r.stores?.length} style={r.depth ? `padding-left: ${0.7 + r.depth * 1.1}rem` : undefined} title={r.main ? r.title : undefined}><span class="tname">{#if r.main && scroll && isFavourite(r)}<span class="fav" title="A favourite">★</span>{/if}{listLabel(r, regionFlags)}{#if r.main && r.versions > 1}{" "}<span class="nver">· {r.versions}</span>{/if}{#if r.main && scroll && statusOf(r)}{" "}<span class="nver">· {markLabel(statusOf(r)).toLowerCase()}</span>{/if}</span>{#if r.main}<StoreBadges stores={r.stores} />{/if}</span>
          {#if platformCol}
            <span class="plat" title={plat?.name}>
              {#if plat?.src}
                <img class="plogo" class:logo={iconStyle === "logo"} src={plat.src} alt={plat.name} onerror={() => (failed = new Set(failed).add(plat.path))} />
              {:else if plat?.short}
                <span class="pbadge small" style:--maker={accents[r.system]}>{plat.short}</span>
              {/if}
            </span>
          {/if}
          <span class="yr">{r.year ?? ""}</span>
          <span class="ind {r.status}" title={statusLabel[r.status]}>{markOf(r.status)}</span>
          <span class="ind" class:yes={r.metadata}>{r.metadata ? "✓" : "·"}</span>
          {#each ["boxart", "title", "snap"] as k}
            <span class="ind" class:yes={r.art.includes(k)}>{r.art.includes(k) ? "✓" : "·"}</span>
          {/each}
        </button>
      {/if}
    </div>
  {/each}
  <div style="height: {(rows.length - last) * ROW}px"></div>
</div>

<style>
  .table.scroll { flex: 1; overflow-y: auto; }
  .thead, .tr { display: grid; grid-template-columns: minmax(0, 1fr) 2.8rem repeat(5, 2.4rem); align-items: center; gap: 0.25rem; padding: 0.3rem 0.6rem; }
  .allsys .thead, .allsys .tr { grid-template-columns: minmax(0, 1fr) 2.4rem 2.8rem repeat(5, 2.4rem); }
  .yr { color: var(--muted); font-size: 0.8rem; text-align: center; font-variant-numeric: tabular-nums; }
  .thead { position: sticky; top: 0; background: var(--panel); font-size: 0.75rem; color: var(--muted); border-bottom: 1px solid var(--line); text-align: left; z-index: 2; }
  .trow { position: relative; text-align: left; }
  .twisty:hover { color: var(--text); }
  .twisty { position: absolute; left: 0; top: 0; height: 32px; width: 1.2rem; padding: 0; border: none; border-radius: 0; color: var(--muted); z-index: 1; background: none; }
  .tr { width: 100%; height: 32px; box-sizing: border-box; padding-top: 0; padding-bottom: 0; border: none; border-radius: 0; border-bottom: 1px solid var(--line); text-align: left; background: none; user-select: none; }
  .tr:hover { background: var(--accent-bg); }
  .tr.sel { background: var(--accent-bg); box-shadow: inset 3px 0 var(--accent); }
  .tr.focus { outline: 1px dotted var(--accent); outline-offset: -1px; }
  .title, .tname { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .title.withstores { display: flex; align-items: center; gap: 0.4rem; }
  .tname { min-width: 0; }
  .tr .title, .thead > :first-child { padding-left: 0.7rem; }
  .tr.version .title { padding-left: 1.8rem; }
  .tr.cat .title { color: var(--muted); font-size: 0.85rem; font-weight: 600; padding-left: 0; }
  .tr.missing .title { font-style: italic; color: var(--muted); }
  .plat { display: grid; place-items: center; min-width: 0; }
  .plogo { width: 1.35rem; height: 1.35rem; object-fit: contain; }
  .plogo.logo { padding: 1px; background: #f4f4f4; border-radius: var(--radius-tiny); box-sizing: border-box; }
  .nver { color: var(--muted); font-size: 0.8rem; }
  .fav { color: var(--accent); margin-right: 0.3em; }
  .ind { text-align: center; color: var(--muted); }
  .ind.yes, .ind.verified { color: var(--ok); }
  .ind.incomplete, .ind.candidate, .ind.duplicate { color: var(--warn); }
  .ind.unknown, .ind.wrong_system { color: var(--bad); }
  .ind.by_you, .ind.derivative, .ind.detected { color: var(--accent); }
</style>
