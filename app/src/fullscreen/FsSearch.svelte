<script module>
  // The search a result was opened from, for `resume` (its page's Back).
  let kept = null;
</script>

<script>
  import { untrack, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listLabel } from "../listLabel.js";
  import { LABELS, ROWS, keyAt, keyMove, search, typed } from "./fskeys.js";
  import { resultMove } from "./fsnav.js";
  import { uqPad, wantsUq } from "./fsosk.js";

  // Quick search in the fullscreen mode (stage 2, step 6): an on-screen
  // keyboard, results as you type, across every platform. A real keyboard
  // types straight in. With uQ, its own on-screen keyboard (fsosk.js)
  // types here as a real one does, and romforge's stands aside while it is
  // up. `open(row)` shows a game's page; `close()` goes back home; `input`
  // is how the search was opened ("pad", "key" or "pointer"); `keyboard`
  // and `on` say which keyboard is up and where the focus is (help bar):
  // "keys" (the on-screen keyboard's), "typed" (a real keyboard types, so
  // no key on screen is lit) or "results".
  // `resume`: back from a result's page, with the query and that result.
  let { all, open: openRow, close, input = "pad", resume = false, keyboard = $bindable("romforge"), on = $bindable("keys") } = $props();
  const back = resume ? kept : null;
  kept = null;
  let query = $state(back?.query ?? "");
  let pos = $state({ row: 0, col: 0 });
  let pick = $state(back?.pick ?? 0);
  function open(g) {
    kept = { query, from, pick: Math.max(0, found.indexOf(g)) };
    openRow(g);
  }
  let list = $state(null);
  // The focused result kept in view.
  $effect(() => {
    if (on !== "results") return;
    void pick;
    tick().then(() => list?.querySelector(".hit.on")?.scrollIntoView({ block: "nearest" }));
  });
  let found = $derived(search(all, query));

  // uQ's keyboard: what it last said, and whether this search showed it.
  let uq = $state(null);
  let shownByUs = false;
  let gone = false;
  // How uQ's keyboard last came up, to bring it back after the results.
  let uqHow = null;
  async function showUq(how) {
    const s = await invoke("uq_osk_state").catch(() => null);
    if (gone || !wantsUq(s, how) || on === "results") return;
    const now = await invoke("uq_osk_show", { show: true }).catch(() => undefined);
    if (now === undefined) return;
    shownByUs = true;
    uqHow = how;
    keyboard = "uq";
    uq = now ?? s;
    // Left while it was coming up.
    if (gone) hideUq();
  }
  function hideUq() {
    if (keyboard !== "uq") return;
    keyboard = "romforge";
    if (shownByUs) invoke("uq_osk_show", { show: false }).catch(() => {});
    shownByUs = false;
  }
  // Once, as the search opens (by how it was opened then).
  $effect(() => {
    untrack(() => ((on = back ? "results" : "keys"), (keyboard = "romforge"), back || showUq(input)));
    return () => ((gone = true), hideUq());
  });
  // Closed on uQ's side (its B, or its own close): on to the results, or
  // out of the search when nothing was found. Asked a few times a second
  // while it is up.
  $effect(() => {
    if (keyboard !== "uq") return;
    const t = setInterval(async () => {
      const s = await invoke("uq_osk_state").catch(() => null);
      if (keyboard !== "uq") return;
      uq = s;
      if (s?.open) return;
      shownByUs = false;
      keyboard = "romforge";
      found.length ? results() : close();
    }, 400);
    return () => clearInterval(t);
  });

  // How the query was typed before the results ("keys" or "typed").
  let from = back?.from ?? "keys";
  function results() {
    if (!found.length) return;
    hideUq();
    if (on !== "results") from = on;
    on = "results";
    pick = 0;
  }

  // Back to typing: uQ's keyboard again if it was up before.
  function keys() {
    on = from;
    if (uqHow) showUq(uqHow);
  }

  function press(key) {
    if (key === "done") return results();
    query = typed(query, key);
  }

  // One pad action.
  export function pad(action) {
    if (keyboard === "uq") {
      if (uqPad(uq) === "ignore") return;
      uqHow = null;
      hideUq();
    }
    if (on === "results") {
      if (action === "accept") return found[pick] && open(found[pick]);
      // Two columns, by rows: up from the first row is the keyboard's.
      if (action === "back" || (action === "up" && pick < 2)) return keys();
      pick = resultMove(pick, found.length, action);
      return;
    }
    on = "keys";
    if (action === "accept") press(keyAt(pos));
    else if (action === "back") query ? (query = typed(query, "delete")) : close();
    else if (action === "north") press("space");
    else if (action === "menu") press("done");
    else if (action === "down" && pos.row === ROWS.length - 1 && found.length) results();
    else pos = keyMove(pos, action);
  }

  // One key from a real keyboard (or uQ's): letters and digits type, the
  // rest steer. Once it types, Enter and down go to the results; until
  // then the arrows light the keys on screen and Enter presses them (a
  // remote has little else).
  export function key(e) {
    if (e.key.length === 1 && /[\p{L}\p{N} '&:-]/u.test(e.key)) {
      query = typed(query, e.key === " " ? "space" : e.key);
      on = "typed";
    } else if (e.key === "Backspace") (query = typed(query, "delete")), (on = "typed");
    // Escape: from the results back to typing, else out (the help bar's).
    else if (e.key === "Escape") on === "results" ? keys() : close();
    else if (e.key === "Enter") on === "typed" || (on === "keys" && keyboard === "uq") ? results() : pad("accept");
    // Tab is Start: the results (and the focus stays off the desktop's
    // buttons under the mode).
    else if (e.key === "Tab") on !== "results" && results();
    // uQ's keyboard moves its own cursor; romforge's isn't on screen.
    else if (keyboard === "uq" && on !== "results") return;
    else if (on === "typed" && query) e.key === "ArrowDown" && results();
    else {
      const a = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" }[e.key];
      if (!a) return;
      pad(a);
    }
    e.preventDefault();
  }
</script>

<section class="search" data-fs-search data-fs-keyboard-kind={keyboard}>
  <!-- A tap on the line brings uQ's keyboard up (a touch screen). -->
  <button class="line" aria-live="polite" onclick={() => keyboard !== "uq" && ((on = "keys"), showUq("pointer"))}>
    <span class="q">{query || "Type a title"}</span><span class="caret">▏</span>
    <span class="n">{query ? `${found.length}${found.length === 40 ? "+" : ""} found` : ""}</span>
  </button>
  {#if keyboard === "uq"}
    <p class="uq" data-fs-uq-keyboard>Type with uQ's keyboard{uq?.drives ? "" : " (tap its keys)"}</p>
  {:else}
    <div class="keyboard" data-fs-keyboard>
      {#each ROWS as row, r}
        <div class="row">
          {#each row as k, c}
            <button class="key" class:wide={k.length > 1} class:on={on === "keys" && pos.row === r && pos.col === c} data-fs-key={k} onclick={() => ((on = "keys"), (pos = { row: r, col: c }), press(k))}>{LABELS[k] ?? k}</button>
          {/each}
        </div>
      {/each}
    </div>
  {/if}
  {#if query.trim() && !found.length}<p class="none" data-fs-none>No game in your library has “{query.trim()}” in its title.</p>
  {:else}
  <ol class="results" bind:this={list}>
    {#each found as g, i (g.id)}
      <li>
        <button class="hit" class:on={on === "results" && pick === i} data-fs-row={g.id} onclick={() => open(g)}>
          <span data-fs-title>{listLabel(g)}</span><span class="sys">{g.system_name}</span>
        </button>
      </li>
    {/each}
  </ol>
  {/if}
</section>

<style>
  .search { display: grid; grid-template-rows: auto auto minmax(0, 1fr); gap: 2.4vh; min-height: 0; padding: 4vh 8vw 2vh; }
  .line { display: flex; align-items: baseline; gap: 1vw; padding: 1.4vh 1.6vw; border-radius: var(--fs-radius); background: var(--fs-panel); border: 1px solid var(--fs-line); color: var(--fs-text); font: inherit; font-size: calc(3.4vh * var(--fs-scale)); text-align: left; cursor: text; }
  .q { font-family: var(--fs-title-font); }
  .caret { color: var(--fs-accent); animation: blink 1s steps(1) infinite; }
  .n { margin-left: auto; color: var(--fs-muted); font-size: 0.6em; }
  .none { margin: 0; text-align: center; color: var(--fs-muted); font-size: calc(2.4vh * var(--fs-scale)); }
  .uq { margin: 0; text-align: center; color: var(--fs-muted); font-size: calc(2.2vh * var(--fs-scale)); }
  .keyboard { display: grid; gap: 1vh; justify-content: center; }
  .row { display: flex; gap: 0.8vw; justify-content: center; }
  .key { min-width: 6.2vh; height: 6.2vh; padding: 0 1vw; border: 1px solid var(--fs-line); border-radius: calc(var(--fs-radius) * 0.8); background: var(--fs-panel); color: var(--fs-text); font: inherit; font-size: calc(2.6vh * var(--fs-scale)); font-weight: 600; cursor: pointer; }
  .key.wide { min-width: 18vh; }
  @media (hover: hover) {
    .key:hover:not(.on) { border-color: var(--fs-focus); }
    .hit:hover:not(.on) { background: color-mix(in srgb, var(--fs-focus) 12%, transparent); }
  }
  .key.on, .hit.on { background: var(--fs-accent); color: var(--fs-accent-text); outline: 0.4vh solid var(--fs-focus); outline-offset: 0.2vh; }
  .results { list-style: none; margin: 0; padding: 0.4vh; overflow-y: auto; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); grid-auto-rows: max-content; gap: 0.6vh 2vw; }
  .hit { display: flex; gap: 1vw; align-items: baseline; width: 100%; padding: 0.8vh 1vw; border: 0; border-radius: calc(var(--fs-radius) * 0.6); background: none; color: var(--fs-text); font: inherit; font-size: calc(2.2vh * var(--fs-scale)); text-align: left; cursor: pointer; }
  .hit span[data-fs-title] { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sys { color: inherit; opacity: 0.7; font-size: 0.8em; white-space: nowrap; }
  @keyframes blink { 50% { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .caret { animation: none; } }
</style>
