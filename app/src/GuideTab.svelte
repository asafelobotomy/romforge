<script>
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { ask, open as pick } from "@tauri-apps/plugin-dialog";
  import GuideFinder from "./GuideFinder.svelte";
  import GuideText from "./GuideText.svelte";
  import { EXTENSIONS, decode, isGuide } from "./guides.js";
  import { edit } from "./jobs.svelte.js";
  import { artSrc } from "./lib.js";
  // pdf.js is big: it loads the first time a PDF is opened.
  const pdfReader = () => import("./ManualReader.svelte");

  // Details' Guide tab: guides of your own for the game (a PDF, text,
  // Markdown or a saved web page), added here or dropped on the tab, and
  // Wikibooks' downloaded, read in romforge from where you stopped. RetroAchievements' guides are on
  // the Achievements tab.
  let { row, note = $bindable(""), error = $bindable("") } = $props();

  let guides = $state(null);
  let open = $state(null); // the guide being read
  let text = $state(null); // its words, unless a PDF
  let busy = $state(false);
  let over = $state(false);
  let finding = $state(false); // more guides, asked for beside those there
  const fail = (e) => (error = String(e).replace(/^(launch|settings): /, ""));

  $effect(() => {
    load(row.id);
  });
  async function load(id, show = null) {
    if (!show) guides = open = null;
    finding = false;
    try {
      const got = await invoke("guides", { rowId: id });
      if (id !== row.id) return;
      guides = got;
      // From `guides`, not `got`: its place is changed there as you read.
      read(guides.find((g) => g.id === show) ?? guides[0] ?? null);
    } catch (e) {
      fail(e);
    }
  }

  async function read(g) {
    keep();
    open = g;
    text = null;
    if (!g || g.kind === "pdf") return;
    try {
      const res = await fetch(artSrc(g.path));
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const words = decode(await res.arrayBuffer());
      if (open?.id === g.id) text = words;
    } catch (e) {
      fail(`${g.name} couldn't be opened (${e?.message ?? e}).`);
    }
  }

  async function add(paths) {
    const id = row.id;
    busy = true;
    try {
      let last = null;
      for (const path of paths) last = await edit("Adding a guide…", "add_guide", { rowId: id, path }, { onWait: (why) => (note = `Adding the guide ${why}`) });
      note = paths.length > 1 ? `${paths.length} guides added.` : "Guide added.";
      if (row.id === id) await load(id, last?.id);
    } catch (e) {
      fail(e);
      if (row.id === id) await load(id, open?.id);
    }
    busy = false;
  }
  async function choose() {
    const paths = await pick({ multiple: true, title: "A guide for this game", filters: [{ name: "PDF, text, Markdown or HTML", extensions: EXTENSIONS }] });
    if (paths?.length) add([paths].flat());
  }
  async function remove(g) {
    const ok = await ask(`Forget “${g.name}” and delete romforge's copy? The file you added stays.`, { title: "Remove guide", kind: "warning" });
    if (!ok) return;
    try {
      clearTimeout(timer);
      pending = null;
      await edit("Removing a guide…", "remove_guide", { id: g.id }, { onWait: (why) => (note = `Removing the guide ${why}`) });
      note = "Guide removed.";
      await load(row.id);
    } catch (e) {
      fail(e);
    }
  }

  // Where reading is, kept a moment after it stops moving, and when
  // another guide or tab is opened before that.
  let timer = null;
  let pending = null;
  function moved(g, place) {
    g.place = place;
    pending = { id: g.id, place };
    clearTimeout(timer);
    timer = setTimeout(keep, 800);
  }
  function keep() {
    clearTimeout(timer);
    if (pending) edit("Keeping your place…", "set_guide_place", pending).catch(() => {});
    pending = null;
  }
  $effect(() => keep);

  $effect(() => {
    let off = null;
    let gone = false;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const t = e.payload.type;
        over = t === "enter" || t === "over";
        if (t !== "drop") return;
        const files = e.payload.paths?.filter(isGuide) ?? [];
        if (files.length) add(files);
        else error = "A guide can be a PDF, text, Markdown or HTML file.";
      })
      .then((f) => (gone ? f() : (off = f)));
    return () => {
      gone = true;
      off?.();
    };
  });
</script>

<section class="guide" class:over>
  {#if !guides}
    <p class="hint">Looking…</p>
  {:else if !guides.length}
    <div class="empty">
      <p><strong>No guides yet.</strong> Drop one here, or add one: a PDF, text, Markdown or HTML file.</p>
      <button onclick={choose} disabled={busy}>Add a guide…</button>
      <p class="hint">romforge keeps a copy with the game's media and remembers where you stopped reading.</p>
      <GuideFinder {row} bind:note ondone={(id) => load(row.id, id)} />
    </div>
  {:else}
    <div class="bar">
      {#if guides.length > 1}
        <select aria-label="Guide" value={open?.id} onchange={(e) => read(guides.find((g) => g.id === Number(e.target.value)))}>
          {#each guides as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
        </select>
      {:else}<strong class="name">{open?.name}</strong>{/if}
      <button onclick={choose} disabled={busy}>Add another…</button>
      <button onclick={() => (finding = !finding)} aria-expanded={finding}>Find more</button>
      <button onclick={() => remove(open)} disabled={busy || !open}>Remove…</button>
    </div>
    {#if finding}<GuideFinder {row} bind:note ondone={(id) => load(row.id, id)} />{/if}
    <div class="read">
      {#if open?.kind === "pdf"}
        {#await pdfReader() then { default: ManualReader }}
          {#key open.id}<ManualReader src={artSrc(open.path)} start={open.place || 1} what="guide" onpage={(p) => moved(open, p)} bind:error />{/key}
        {/await}
      {:else if open && text !== null}
        {#key open.id}<GuideText {text} kind={open.kind} place={open.place} onplace={(p) => moved(open, p)} />{/key}
      {/if}
    </div>
  {/if}
</section>

<style>
  .guide { display: flex; flex-direction: column; min-height: 26rem; height: calc(100vh - 16rem); border: 2px dashed transparent; border-radius: var(--radius); }
  .guide.over { border-color: var(--accent); background: var(--accent-bg); }
  .empty { padding: 1rem 0.5rem; display: grid; gap: 0.6rem; justify-items: center; }
  .empty p { margin: 0; max-width: 34rem; }
  .bar { display: flex; align-items: center; justify-content: center; flex-wrap: wrap; gap: 0.5rem; }
  .bar select, .name { max-width: 24rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .read { flex: 1; min-height: 0; }
</style>
