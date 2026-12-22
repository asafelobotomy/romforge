<script>
  import { untrack } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { anchored, draw } from "./guideHtml.js";

  // A guide's text, whatever wrote it: plain text as typed (its maps and
  // tables need the fixed width), Markdown and HTML drawn from sanitized
  // elements. With its contents, a search and the text's size.
  // `place`/`onplace`: how far down (0 to 1), to come back to.
  // `picture(url)`: a picture's address in romforge, or null (then its
  // words and a link stand in). `follow(href)`: true when it took a link.
  let { text, kind, place = 0, onplace = () => {}, picture = null, follow = () => false, onpictures = () => {}, extra } = $props();

  let view = $state(null);
  let holder = $state(null);
  let contents = $state([]);
  let query = $state("");
  let found = $state(null); // { at, of } after a search
  let scale = $state(saved());

  function saved() {
    try {
      return Number(localStorage.getItem("romforge.guideSize")) || 1;
    } catch {
      return 1;
    }
  }
  function resize(by) {
    scale = Math.min(2, Math.max(0.7, Math.round((scale + by) * 10) / 10));
    try {
      localStorage.setItem("romforge.guideSize", String(scale));
    } catch {
      // Only a convenience.
    }
  }

  // A picture that can't be shown: its words, and where it is.
  function instead(img) {
    const src = img.dataset.src;
    const words = img.alt?.trim();
    if (img.closest("a") || !/^https?:/i.test(src)) return img.replaceWith(words ? `[${words}]` : "");
    const a = document.createElement("a");
    a.href = src;
    a.textContent = `[${words && words !== "image" ? words : "Picture"}: ${new URL(src).host}]`;
    img.replaceWith(a);
  }

  $effect(() => {
    const el = holder;
    if (!el || !view) return;
    hits = null;
    found = null;
    if (kind === "text") {
      const pre = document.createElement("pre");
      pre.textContent = text;
      el.replaceChildren(pre);
      contents = [];
      onpictures([]);
      return start();
    }
    const d = draw(text, kind);
    el.replaceChildren(d.root);
    contents = d.contents;
    onpictures(picture ? d.pictures : []);
    // Pictures are fetched as they come near the view.
    let live = true;
    const near = new IntersectionObserver(
      (seen) => {
        for (const { target, isIntersecting } of seen) {
          if (!isIntersecting) continue;
          near.unobserve(target);
          Promise.resolve(picture(target.dataset.src)).then((src) => {
            if (!live) return;
            if (!src) return instead(target);
            target.onerror = () => instead(target);
            target.src = src;
          });
        }
      },
      { root: view, rootMargin: "600px" },
    );
    for (const img of el.querySelectorAll("img[data-src]")) picture ? near.observe(img) : instead(img);
    start();
    return () => ((live = false), near.disconnect());
  });

  // Where reading stopped, once the text is there. Not tracked: `place`
  // changing as you read must not draw the guide again.
  let first = untrack(() => place);
  function start() {
    const v = view;
    requestAnimationFrame(() => {
      v.scrollTop = first * v.scrollHeight;
      first = 0;
    });
  }
  const scrolled = () => onplace(view.scrollHeight ? view.scrollTop / view.scrollHeight : 0);

  export function goTo(anchor) {
    const el = anchor ? anchored(holder, anchor) : null;
    if (el) show(el);
    else if (!anchor) view.scrollTop = 0;
    return !!el;
  }
  function show(el) {
    for (let d = el.closest("details"); d; d = d.parentElement?.closest("details")) d.open = true;
    el.scrollIntoView({ block: "start" });
  }

  function clicked(e) {
    const a = e.target.closest?.("a[href]");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href");
    if (href.startsWith("#")) goTo(decodeURIComponent(href.slice(1)));
    else if (!follow(href) && /^https?:\/\//i.test(href)) openUrl(href).catch(() => {});
  }

  // Search: every place the words are, one after another, each selected so
  // it stands out.
  let hits = null;
  function search(step) {
    const q = query.trim().toLowerCase();
    if (!q) return (found = null);
    if (hits?.q !== q) {
      hits = { q, list: [], at: -1 };
      const walk = document.createTreeWalker(holder, NodeFilter.SHOW_TEXT);
      while (walk.nextNode()) {
        const t = walk.currentNode.data.toLowerCase();
        for (let i = t.indexOf(q); i >= 0; i = t.indexOf(q, i + q.length)) hits.list.push([walk.currentNode, i]);
      }
    }
    const n = hits.list.length;
    if (!n) return (found = { at: 0, of: 0 });
    hits.at = (hits.at + step + n) % n;
    found = { at: hits.at + 1, of: n };
    const [node, i] = hits.list[hits.at];
    show(node.parentElement);
    const r = document.createRange();
    r.setStart(node, i);
    // Lower case can be longer than what was written (İ).
    r.setEnd(node, Math.min(i + q.length, node.length));
    const s = getSelection();
    s.removeAllRanges();
    s.addRange(r);
    const box = r.getBoundingClientRect();
    const v = view.getBoundingClientRect();
    view.scrollTop += box.top - v.top - v.height / 3;
  }
</script>

<div class="reader">
  <div class="rbar">
    {#if contents.length > 1}
      <select class="contents" aria-label="Contents" title="Go to a part of the guide" value="" onchange={(e) => (show(holder.querySelector(`[id="${CSS.escape(e.target.value)}"]`)), (e.target.value = ""))}>
        <option value="" disabled>Contents</option>
        {#each contents as c (c.id)}<option value={c.id}>{"\u2003".repeat(c.level - 1)}{c.text}</option>{/each}
      </select>
    {/if}
    <span class="grp find">
      <input type="search" bind:value={query} placeholder="Search the guide" aria-label="Search the guide" onkeydown={(e) => e.key === "Enter" && search(e.shiftKey ? -1 : 1)} />
      <button onclick={() => search(-1)} disabled={!query.trim()} title="Previous match (Shift+Enter)" aria-label="Previous match">↑</button>
      <button onclick={() => search(1)} disabled={!query.trim()} title="Next match (Enter)" aria-label="Next match">↓</button>
      <span class="of" role="status">{found ? (found.of ? `${found.at} of ${found.of}` : "Not found") : ""}</span>
    </span>
    <span class="grp">
      <button onclick={() => resize(-0.1)} disabled={scale <= 0.7} title="Smaller text" aria-label="Smaller text">A−</button>
      <button onclick={() => resize(0.1)} disabled={scale >= 2} title="Bigger text" aria-label="Bigger text">A+</button>
    </span>
    {@render extra?.()}
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
  <div class="view" bind:this={view} onscroll={scrolled} onclick={clicked} tabindex="0" role="document" aria-label="Guide" data-pad-kind="scroll">
    <div class="text" class:plain={kind === "text"} bind:this={holder} style:font-size="{scale}em"></div>
  </div>
</div>

<style>
  .reader { display: flex; flex-direction: column; min-height: 0; height: 100%; text-align: left; }
  .rbar { display: flex; align-items: center; gap: 0.35rem 0.6rem; flex-wrap: wrap; padding: 0.3rem 0; }
  .rbar button { padding: 0.15rem 0.55rem; }
  .grp { display: inline-flex; align-items: center; gap: 0.3rem; }
  .find { flex: 1 1 14rem; max-width: 26rem; }
  .find input { flex: 1; min-width: 0; }
  .of { font-size: 0.85rem; color: var(--muted); white-space: nowrap; }
  .contents { width: 11rem; }
  .view { flex: 1; min-height: 12rem; overflow: auto; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--panel); outline: none; }
  .view:focus-visible { box-shadow: 0 0 0 2px var(--accent); }
  .text { max-width: 60rem; margin: 0 auto; padding: 0.75rem 1.1rem 2rem; line-height: 1.5; overflow-wrap: break-word; user-select: text; }
  /* Plain text keeps its lines: a long one scrolls sideways. */
  .plain { max-width: none; width: max-content; }
  .text :global(pre) { font-family: ui-monospace, monospace; font-size: 0.9em; line-height: 1.35; margin: 0; }
  .text:not(.plain) :global(pre) { overflow-x: auto; margin: 0.6em 0; padding: 0.5em 0.75em; border-radius: var(--radius-control); background: var(--accent-bg); }
  .text :global(h1) { font-size: 1.5em; margin: 1.1em 0 0.5em; }
  .text :global(h2) { font-size: 1.3em; margin: 1.1em 0 0.5em; }
  .text :global(h3) { font-size: 1.12em; margin: 1em 0 0.4em; }
  .text :global(:is(h4, h5, h6)) { font-size: 1em; margin: 1em 0 0.4em; }
  .text :global(img) { max-width: 100%; height: auto; vertical-align: middle; }
  .text :global(table) { display: block; max-width: 100%; overflow-x: auto; border-collapse: collapse; margin: 0.6em 0; }
  .text :global(:is(td, th)) { border: 1px solid var(--line); padding: 0.3em 0.6em; vertical-align: top; }
  .text :global(blockquote) { margin: 0.6em 0; padding: 0.1em 0.9em; border-left: 4px solid var(--accent); }
  .text :global(a) { color: var(--accent); }
  .text :global(summary) { cursor: pointer; }
  .text :global(hr) { border: none; border-top: 1px solid var(--line); margin: 1em 0; }
  .text :global(::selection) { background: var(--accent); color: var(--accent-text, #fff); }
</style>
