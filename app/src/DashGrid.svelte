<script>
  import { moved, resized } from "./dashboard.js";

  // The Dashboard's cards in a grid of `columns` columns (fewer in a
  // narrow window: a wide card then takes them all) and rows of one
  // height, packed densely so they line up without holes. While `editing`,
  // each card can be dragged by its handle to another place, resized from
  // its corner in whole columns and rows (within its kind's least and
  // most), moved, sized or removed with its buttons; `save(layout)` keeps
  // each change. `body(id)` draws a card's contents.
  let { layout = $bindable(), kinds, columns = 4, editing = false, save, body } = $props();

  const MIN_COLUMN = 240; // px: a column narrower than this is dropped
  let grid = $state(null);
  let width = $state(0);
  let cols = $derived(Math.max(1, Math.min(columns, Math.floor((width + 12) / (MIN_COLUMN + 12)))));
  let kindOf = $derived(Object.fromEntries(kinds.map((k) => [k.id, k])));

  $effect(() => {
    if (!grid) return;
    const ro = new ResizeObserver(([e]) => (width = e.contentRect.width));
    ro.observe(grid);
    return () => ro.disconnect();
  });

  function change(cards, keep = true) {
    layout = { ...layout, cards };
    if (keep) save(layout);
  }
  const replace = (id, f) => layout.cards.map((c) => (c.id === id ? f(c) : c));
  const step = (id, by) => {
    const i = layout.cards.findIndex((c) => c.id === id);
    const j = i + by;
    if (j >= 0 && j < layout.cards.length) change(moved(layout.cards, id, layout.cards[j].id));
  };

  // Dragging a card by its handle: it takes the place of the card under
  // the pointer as it goes; kept when let go.
  let dragging = $state(null);
  function dragStart(e, id) {
    dragging = id;
    e.currentTarget.setPointerCapture(e.pointerId);
  }
  function dragMove(e) {
    if (!dragging) return;
    const over = document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-card]")?.dataset.card;
    if (over && over !== dragging) change(moved(layout.cards, dragging, over), false);
  }
  function dragEnd() {
    if (dragging) save(layout);
    dragging = null;
  }

  // Resizing from the corner, in whole columns and rows.
  let sizing = null;
  function sizeStart(e, card) {
    const g = getComputedStyle(grid);
    const gap = parseFloat(g.columnGap) || 0;
    const row = parseFloat(g.gridAutoRows) || 68;
    sizing = { id: card.id, x: e.clientX, y: e.clientY, from: card, colW: (width - gap * (cols - 1)) / cols + gap, rowH: row + (parseFloat(g.rowGap) || 0) };
    e.currentTarget.setPointerCapture(e.pointerId);
  }
  function sizeMove(e) {
    if (!sizing) return;
    const s = sizing;
    const dw = Math.round((e.clientX - s.x) / s.colW);
    const dh = Math.round((e.clientY - s.y) / s.rowH);
    change(replace(s.id, () => resized(s.from, kindOf[s.id], dw, dh)), false);
  }
  function sizeEnd() {
    if (sizing) save(layout);
    sizing = null;
  }
</script>

<div class="grid" class:editing bind:this={grid} style:--cols={cols}>
  {#each layout.cards as c (c.id)}
    {@const k = kindOf[c.id]}
    <article class="card" class:dragging={dragging === c.id} data-card={c.id} style:--w={Math.min(c.w, cols)} style:--h={c.h} aria-label={k.name}>
      <header class="cardhead">
        {#if editing}
          <button class="grip" aria-label="Drag {k.name} to another place" title="Drag to move" onpointerdown={(e) => dragStart(e, c.id)} onpointermove={dragMove} onpointerup={dragEnd} onpointercancel={dragEnd}>⠿</button>
        {/if}
        <h3>{k.name}</h3>
      </header>
        {#if editing}
          <div class="tools" role="toolbar" aria-label="{k.name}: place and size">
            <button aria-label="Move {k.name} earlier" title="Earlier" onclick={() => step(c.id, -1)}>◀</button>
            <button aria-label="Move {k.name} later" title="Later" onclick={() => step(c.id, 1)}>▶</button>
            <button aria-label="Narrower" title="Narrower" disabled={c.w <= k.w[0]} onclick={() => change(replace(c.id, (x) => resized(x, k, -1, 0)))}>⇤</button>
            <button aria-label="Wider" title="Wider" disabled={c.w >= k.w[1]} onclick={() => change(replace(c.id, (x) => resized(x, k, 1, 0)))}>⇥</button>
            <button aria-label="Shorter" title="Shorter" disabled={c.h <= k.h[0]} onclick={() => change(replace(c.id, (x) => resized(x, k, 0, -1)))}>⤒</button>
            <button aria-label="Taller" title="Taller" disabled={c.h >= k.h[1]} onclick={() => change(replace(c.id, (x) => resized(x, k, 0, 1)))}>⤓</button>
            <button class="remove" aria-label="Remove {k.name}" title="Remove" onclick={() => change(layout.cards.filter((x) => x.id !== c.id))}>✕</button>
          </div>
        {/if}
      <div class="body">{@render body(c.id)}</div>
      {#if editing}
        <span class="size" aria-hidden="true">{c.w}×{c.h}</span>
        <button class="corner" aria-label="Resize {k.name}" title="Drag to resize" onpointerdown={(e) => sizeStart(e, c)} onpointermove={sizeMove} onpointerup={sizeEnd} onpointercancel={sizeEnd}></button>
      {/if}
    </article>
  {/each}
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(var(--cols), minmax(0, 1fr)); grid-auto-rows: 4.25rem; grid-auto-flow: row dense; gap: 0.8rem; }
  .card { position: relative; display: flex; flex-direction: column; grid-column: span var(--w); grid-row: span var(--h); min-width: 0; min-height: 0; background: var(--panel); border: 2px solid color-mix(in srgb, var(--text) 75%, transparent); border-radius: 3px; box-shadow: 4px 4px 0 color-mix(in srgb, var(--text) 16%, transparent); overflow: hidden; }
  .card.dragging { outline: 3px dashed var(--accent); outline-offset: 2px; opacity: 0.85; }
  .editing .card { border-style: dashed; }
  .cardhead { flex: none; display: flex; align-items: center; gap: 0.5rem; padding: 0.3rem 0.6rem; font: 700 0.78rem var(--dash-title-font, var(--pixel)); letter-spacing: 0.12em; text-transform: uppercase; color: var(--accent-text, #fff); background: var(--accent); border-bottom: 2px solid color-mix(in srgb, var(--text) 75%, transparent); }
  .cardhead h3 { display: flex; flex: 1; align-items: center; gap: 0.5rem; margin: 0; font: inherit; color: inherit; white-space: nowrap; overflow: hidden; }
  .cardhead h3::after { content: ""; flex: 1; height: 0.55rem; min-width: 1rem; background: repeating-linear-gradient(180deg, currentColor 0 1px, transparent 1px 3px); opacity: 0.45; }
  .tools { flex: none; display: flex; flex-wrap: wrap; gap: 3px; padding: 0.3rem 0.5rem; color: var(--text); background: var(--accent-bg); border-bottom: 2px dashed color-mix(in srgb, var(--text) 40%, transparent); }
  .tools button, .grip { padding: 0 0.3rem; min-width: 1.5rem; height: 1.4rem; font: 700 0.75rem ui-monospace, monospace; color: inherit; background: color-mix(in srgb, currentColor 14%, transparent); border: 1px solid currentColor; border-radius: 2px; }
  .tools button:disabled { opacity: 0.35; }
  .tools .remove:hover { background: var(--bad); border-color: var(--bad); color: #fff; }
  .grip { cursor: grab; touch-action: none; }
  .body { flex: 1; min-height: 0; overflow: auto; padding: 0.6rem 0.7rem 0.7rem; }
  .size { position: absolute; left: 0.5rem; bottom: 0.3rem; padding: 0 0.3rem; font: 700 0.65rem ui-monospace, monospace; color: var(--accent-text, #fff); background: var(--accent); border-radius: 2px; }
  .corner { position: absolute; right: 0; bottom: 0; width: 1.3rem; height: 1.3rem; padding: 0; border: none; border-radius: 0; cursor: nwse-resize; touch-action: none; background: linear-gradient(135deg, transparent 50%, var(--accent) 50%); }
  .body :global(.link) { margin-top: 0.5rem; padding: 0; border: none; background: none; color: var(--accent); font: 700 0.75rem ui-monospace, monospace; letter-spacing: 0.08em; text-transform: uppercase; cursor: pointer; }
  .body :global(.link:hover) { text-decoration: underline; }
  .body :global(.blocks) { display: block; height: 100%; background: repeating-linear-gradient(90deg, color-mix(in srgb, var(--fill, var(--accent)) 78%, var(--text)) 0 6px, transparent 6px 8px); }
  @media (prefers-reduced-motion: no-preference) {
    .card { transition: box-shadow 0.12s; }
  }
</style>
