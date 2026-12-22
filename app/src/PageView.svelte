<script>
  import { TextLayer } from "pdfjs-dist";
  import PadBox from "./pad/PadBox.svelte";
  import { holds } from "./pad/box.js";
  import { asTextContent, pageWords, smooth } from "./ocr.js";

  // One page of a manual (milestone 26): the page drawn by pdf.js, its
  // text layer over it (invisible, selectable: what highlights and search
  // work on), the saved marks, and search hits. In "select" mode a text
  // selection offers to save it as a highlight; in "area" mode a box
  // dragged over the page (a map, a picture) takes a note. Marks are kept
  // as fractions of the page, so they hold at any zoom. A scanned page
  // (no text in the PDF) gets its text layer from OCR when `ocrLang` is
  // set; `onscan` hears whether the page is a scan.
  let { doc, n, roomW, roomH, fit, zoom, marks = [], query = "", mode = "select", color = "yellow", rowId = null, ocrLang = null, onscan, onerror, onmark, onopen } = $props();

  const COLORS = ["yellow", "red", "green", "blue"];
  const MAX_PIXELS = 2 ** 25;
  let frame = $state(null);
  let canvas = $state(null);
  let textBox = $state(null);
  let size = $state({ w: 0, h: 0 });
  let pending = $state(null);
  let note = $state("");
  // The colour a new mark takes: the reader's, until one is picked here.
  let pick = $derived(color);
  let drag = $state(null);
  let reading = $state(false);
  let task = null;
  let layer = null;
  let drawn = 0;

  $effect(() => {
    if (canvas && textBox) draw(doc, n, roomW, roomH, fit, zoom, ocrLang);
  });

  async function draw(d, page, w, h, how, z, lang) {
    const me = ++drawn;
    task?.cancel();
    layer?.cancel();
    pending = null;
    const p = await d.getPage(page);
    // A newer draw started while the page loaded: it draws, not this one.
    if (me !== drawn) return;
    const base = p.getViewport({ scale: 1 });
    const scale = (how === "width" ? w / base.width : Math.min(w / base.width, h / base.height)) * z;
    const view = p.getViewport({ scale });
    // At the screen's density, but never past MAX_PIXELS (as pdf.js's own
    // viewer): zoomed far in, the canvas is stretched a little instead of
    // using hundreds of MB.
    const dpr = window.devicePixelRatio || 1;
    const room = Math.sqrt(MAX_PIXELS / (view.width * view.height));
    const sharp = p.getViewport({ scale: scale * Math.min(dpr, room) });
    canvas.width = Math.floor(sharp.width);
    canvas.height = Math.floor(sharp.height);
    size = { w: Math.floor(view.width), h: Math.floor(view.height) };
    task = p.render({ canvasContext: smooth(canvas), viewport: sharp });
    try {
      await task.promise;
    } catch {
      return; // A newer draw took over.
    }
    let content = await p.getTextContent();
    if (me !== drawn) return;
    const scan = !content.items.some((i) => i.str?.trim());
    onscan?.(page, scan);
    if (scan && rowId && lang) {
      reading = true;
      try {
        content = asTextContent(p, await pageWords(d, page, rowId, lang, true));
      } catch (e) {
        onerror?.(`OCR failed: ${e?.message ?? e}`);
      }
      reading = false;
    }
    if (me !== drawn) return;
    textBox.replaceChildren();
    textBox.style.setProperty("--total-scale-factor", String(scale));
    layer = new TextLayer({ textContentSource: content, container: textBox, viewport: view });
    try {
      await layer.render();
    } catch {
      return;
    }
    // As pdf.js's viewer does: an element past the text that, while
    // selecting, covers the page, so a drag that starts in blank space
    // still selects text.
    const end = document.createElement("div");
    end.className = "endOfContent";
    textBox.append(end);
    markHits(query);
  }

  // Search hits: the text spans holding the query.
  function markHits(q) {
    if (!textBox) return;
    const want = q.trim().toLowerCase();
    for (const s of textBox.querySelectorAll("span")) s.classList.toggle("hit", !!want && s.textContent.toLowerCase().includes(want));
  }
  $effect(() => markHits(query));

  // A rectangle on the screen as fractions of the page.
  // Clipped to the page: a selection's boxes can reach a little past it,
  // and the library refuses a mark outside its page.
  function frac(r, box) {
    const clip = (v) => Math.min(Math.max(v, 0), 1);
    const [x0, y0] = [clip((r.left - box.left) / box.width), clip((r.top - box.top) / box.height)];
    const [x1, y1] = [clip((r.right - box.left) / box.width), clip((r.bottom - box.top) / box.height)];
    return [x0, y0, x1 - x0, y1 - y0];
  }

  function selected() {
    textBox?.classList.remove("selecting");
    if (mode !== "select") return;
    const sel = window.getSelection();
    if (!sel || sel.isCollapsed || !sel.rangeCount) return;
    const range = sel.getRangeAt(0);
    if (!textBox.contains(range.commonAncestorContainer)) return;
    const box = frame.getBoundingClientRect();
    const rects = [...range.getClientRects()].filter((r) => r.width > 1 && r.height > 1).map((r) => frac(r, box)).filter(([, , w, h]) => w > 0 && h > 0);
    const end = range.getBoundingClientRect();
    if (!rects.length || !sel.toString().trim()) return;
    open({ kind: "highlight", text: sel.toString(), rects, x: end.right - box.left, y: end.bottom - box.top });
  }

  function open(p) {
    note = "";
    pick = color;
    pending = p;
  }

  function down(e) {
    if (mode === "select" && e.button === 0) textBox?.classList.add("selecting");
    // A pin is clicked, not drawn over (the capture would take its click).
    if (mode !== "area" || e.button !== 0 || pending || e.target.closest(".pin")) return;
    const b = frame.getBoundingClientRect();
    drag = { x0: e.clientX - b.left, y0: e.clientY - b.top, x1: e.clientX - b.left, y1: e.clientY - b.top };
    frame.setPointerCapture(e.pointerId);
  }
  function move(e) {
    if (!drag) return;
    const b = frame.getBoundingClientRect();
    drag = { ...drag, x1: Math.min(Math.max(0, e.clientX - b.left), b.width), y1: Math.min(Math.max(0, e.clientY - b.top), b.height) };
  }
  function up() {
    if (!drag) return;
    const [x, y] = [Math.min(drag.x0, drag.x1), Math.min(drag.y0, drag.y1)];
    const [w, h] = [Math.abs(drag.x1 - drag.x0), Math.abs(drag.y1 - drag.y0)];
    drag = null;
    if (w < 8 || h < 8) return;
    open({ kind: "area", text: "", rects: [[x / size.w, y / size.h, w / size.w, h / size.h]], x: x + w, y: y + h });
  }

  // A game pad marks with a box instead of a drag: in "area" mode the box
  // itself, in "select" mode the text in it.
  let padBox = $state(false);
  export const startBox = () => (padBox = !pending);
  function boxDone(box) {
    padBox = false;
    if (!box) return;
    const at = { x: (box[0] + box[2]) * size.w, y: (box[1] + box[3]) * size.h };
    if (mode === "area") return open({ kind: "area", text: "", rects: [box], ...at });
    const page = frame.getBoundingClientRect();
    const words = [...textBox.querySelectorAll("span")].filter((s) => s.textContent.trim() && !s.querySelector("span")).map((s) => ({ text: s.textContent, rect: frac(s.getBoundingClientRect(), page) })).filter((s) => holds(box, s.rect));
    if (!words.length) return onerror?.("No text in the box: move it over some, or switch to Area to mark a picture.");
    open({ kind: "highlight", text: words.map((s) => s.text).join(" "), rects: words.map((s) => s.rect), ...at });
  }

  function save() {
    onmark?.({ page: n, kind: pending.kind, text: pending.text, rects: pending.rects, color: pick, note });
    pending = null;
    window.getSelection()?.removeAllRanges();
  }
  function cancel() {
    pending = null;
    window.getSelection()?.removeAllRanges();
  }

  // The note box takes the keys as soon as it shows: Escape cancels, Ctrl
  // or ⌘ + Enter saves.
  // The box is brought into view first: a note at the foot of a page fitted
  // to the width would otherwise open below the view.
  function focus(el) {
    el.closest(".pop")?.scrollIntoView({ block: "nearest", inline: "nearest" });
    el.focus({ preventScroll: true });
  }
  function popKeys(e) {
    e.stopPropagation();
    if (e.key === "Escape") cancel();
    else if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && !(pending.kind === "area" && !note.trim())) save();
    else return;
    e.preventDefault();
  }

  const pct = (v) => `${(v * 100).toFixed(3)}%`;
</script>

<!-- A drag that selected text and ended off the page still ends selecting. -->
<svelte:window onpointerup={() => textBox?.classList.remove("selecting")} />

<div
  class="frame"
  class:area={mode === "area"}
  bind:this={frame}
  style:width="{size.w}px"
  style:height="{size.h}px"
  role="presentation"
  onmouseup={selected}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
>
  <canvas bind:this={canvas} aria-label="Page {n}"></canvas>
  <div class="marks" aria-hidden="true">
    {#each marks as m (m.id)}
      {#each m.rects as [x, y, w, h]}
        <div class="mark {m.kind} {m.color}" style:left={pct(x)} style:top={pct(y)} style:width={pct(w)} style:height={pct(h)}></div>
      {/each}
    {/each}
    {#if pending}
      {#each pending.rects as [x, y, w, h]}
        <div class="mark {pending.kind} {pick}" style:left={pct(x)} style:top={pct(y)} style:width={pct(w)} style:height={pct(h)}></div>
      {/each}
    {/if}
  </div>
  <div class="textLayer" bind:this={textBox}></div>
  {#if reading}<span class="reading">Reading the scan…</span>{/if}
  {#each marks as m (m.id)}
    {@const [x, y] = m.rects[0]}
    <button class="pin {m.color}" style:left={pct(x)} style:top={pct(y)} title={m.note || (m.kind === "area" ? "Area note" : m.text)} onclick={() => onopen?.(m)}>{m.note ? "✎" : "•"}</button>
  {/each}
  {#if padBox}<PadBox done={boxDone} />{/if}
  {#if drag}
    <div class="drag" style:left="{Math.min(drag.x0, drag.x1)}px" style:top="{Math.min(drag.y0, drag.y1)}px" style:width="{Math.abs(drag.x1 - drag.x0)}px" style:height="{Math.abs(drag.y1 - drag.y0)}px"></div>
  {/if}
  {#if pending}
    <div class="pop" style:left="{Math.max(0, Math.min(pending.x, size.w - 250))}px" style:top="{Math.max(0, Math.min(pending.y + 6, size.h - 150))}px" role="dialog" aria-label="Save a mark" tabindex="-1" onpointerdown={(e) => e.stopPropagation()} onmouseup={(e) => e.stopPropagation()} onkeydown={popKeys}>
      <div class="dots">
        {#each COLORS as c}<button class="dot {c}" class:on={pick === c} aria-label={c} aria-pressed={pick === c} title={c[0].toUpperCase() + c.slice(1)} onclick={() => (pick = c)}></button>{/each}
      </div>
      <textarea data-pad-first use:focus bind:value={note} rows="2" aria-label="Note" placeholder={pending.kind === "area" ? "Your note on this part of the page" : "A note (optional)"}></textarea>
      <div class="acts">
        <button onclick={cancel}>Cancel</button>
        <button class="primary" onclick={save} disabled={pending.kind === "area" && !note.trim()}>{pending.kind === "area" ? "Save note" : "Highlight"}</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .frame { position: relative; flex: none; background: #fff; box-shadow: 0 2px 10px #0005; }
  .frame.area { cursor: crosshair; }
  .frame.area .textLayer { pointer-events: none; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
  .marks { position: absolute; inset: 0; pointer-events: none; }
  .mark { position: absolute; }
  .mark.highlight { mix-blend-mode: multiply; border-radius: var(--radius-tiny); }
  .mark.area { border: 2px dashed; border-radius: var(--radius-badge); }
  .mark.highlight.yellow { background: #f0b81d80; }
  .mark.highlight.red { background: #d8312f55; }
  .mark.highlight.green { background: #1f9b4f55; }
  .mark.highlight.blue { background: #3b5ab055; }
  .mark.area.yellow { border-color: #c48f0f; background: #f0b81d22; }
  .mark.area.red { border-color: #d8312f; background: #d8312f1a; }
  .mark.area.green { border-color: #1f9b4f; background: #1f9b4f1a; }
  .mark.area.blue { border-color: #3b5ab0; background: #3b5ab01a; }
  .pin { position: absolute; z-index: 3; transform: translate(-60%, -60%); width: 1.3rem; height: 1.3rem; padding: 0; border-radius: 50%; border: 2px solid #fff; color: #fff; font-size: 0.7rem; line-height: 1; box-shadow: 0 1px 4px #0006; }
  .yellow { --c: #c48f0f; }
  .red { --c: #d8312f; }
  .green { --c: #1f9b4f; }
  .blue { --c: #3b5ab0; }
  .pin, .dot { background: var(--c); }
  .drag { position: absolute; z-index: 3; border: 2px dashed var(--accent); background: #3b5ab022; pointer-events: none; }
  .pop { position: absolute; z-index: 4; width: 240px; display: grid; gap: 0.4rem; padding: 0.5rem; border-radius: var(--radius); background: var(--panel); color: var(--text); border: 1px solid var(--line); box-shadow: 0 6px 20px #0006; }
  .pop textarea { width: 100%; box-sizing: border-box; resize: vertical; font: inherit; }
  .dots { display: flex; gap: 0.35rem; }
  .dot { width: 1.3rem; height: 1.3rem; padding: 0; border-radius: 50%; border: 2px solid transparent; }
  .dot.on { border-color: var(--text); }
  .acts { display: flex; justify-content: flex-end; gap: 0.4rem; }
  .reading { position: absolute; z-index: 3; top: 0.5rem; right: 0.5rem; padding: 0.15rem 0.5rem; border-radius: var(--radius-small); background: #000a; color: #fff; font-size: 0.8rem; }

  /* pdf.js's text layer: invisible text placed over the drawn page (its
     own rules, the part romforge needs). */
  .textLayer { position: absolute; inset: 0; overflow: clip; line-height: 1; z-index: 2; transform-origin: 0 0; --min-font-size: 1; --text-scale-factor: calc(var(--total-scale-factor) * var(--min-font-size)); --min-font-size-inv: calc(1 / var(--min-font-size)); }
  .textLayer :global(span), .textLayer :global(br) { color: transparent; position: absolute; white-space: pre; cursor: text; transform-origin: 0% 0%; user-select: text; }
  .textLayer > :global(:not(.markedContent)), .textLayer :global(.markedContent span:not(.markedContent)) { z-index: 1; --font-height: 0; font-size: calc(var(--text-scale-factor) * var(--font-height)); --scale-x: 1; --rotate: 0deg; transform: rotate(var(--rotate)) scaleX(var(--scale-x)) scale(var(--min-font-size-inv)); }
  .textLayer :global(.markedContent) { display: contents; }
  .textLayer :global(span.hit) { background: #3b5ab055; border-radius: var(--radius-tiny); }
  .textLayer :global(::selection) { background: #3b5ab055; color: transparent; }
  /* Under the text (pdf.js's z-index 0 against the spans' 1): while
     selecting it covers the page, and a drag must still start on the text. */
  .textLayer :global(.endOfContent) { display: block; position: absolute; inset: 100% 0 0; z-index: 0; user-select: none; cursor: default; }
  .textLayer:global(.selecting) :global(.endOfContent) { top: 0; }
</style>
