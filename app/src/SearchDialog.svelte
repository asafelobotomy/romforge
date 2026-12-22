<script>
  import { tick } from "svelte";
  import ErrorLine from "./ErrorLine.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { edit, run as runJob } from "./jobs.svelte.js";
  import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
  import { artSrc } from "./lib.js";
  import SearchOwn from "./SearchOwn.svelte";
  import SearchResults from "./SearchResults.svelte";
  import UiIcon from "./UiIcon.svelte";

  // `call` is the app's invoke that reports errors on the status line;
  // `load` reloads the library.
  let { open = $bindable(false), busy = $bindable(""), note = $bindable(""), selected, call, load } = $props();

  // Search dialog, after tinyMediaManager's: one queue item at a time, where
  // to search and the words on top, results | picture | details, then what
  // to fetch once a result is taken.
  let queue = $state.raw([]);
  let qi = $state(0);
  let qDetail = $state(null);
  let scraper = $state("dat");
  let sText = $state("");
  // A platform's key, "" (any that fits the file; on Wikidata, any) or "*"
  // (every one): the core's ANY_THAT_FITS and EVERY_PLATFORM.
  let sSystem = $state("");
  let results = $state.raw([]);
  let picked = $state(-1);
  let preview = $state(null);
  let searching = $state(false);
  let qError = $state("");
  // What the last answer did, shown over the next game.
  let done = $state("");
  let allSystems = $state([]);
  let noDats = $state(false);
  const fetchItems = [
    ["wikidata", "Wikidata details"],
    ["boxart", "Box art"],
    ["title", "Title screen"],
    ["snap", "Screenshot"],
    ["box3d", "3D box"],
    ["hero", "Hero"],
    ["logo", "Logo"],
    ["icon", "Icon"],
  ];
  let fetchOn = $state(["wikidata", "boxart", "title", "snap"]);
  let noOverwrite = $state(true);
  let searchSeq = 0;
  let dialog = $state(null);
  let box = $state(null);
  let table = $state(null);
  let pressed = null; // where the mouse went down

  const item = $derived(queue[qi]);
  const chosen = $derived(results[picked]);
  const last = $derived(qi >= queue.length - 1);
  // Naming a file, not settling an identified game on Wikidata.
  const naming = $derived(item?.need === "identify");
  // Files matched by hash can't be renamed: Wikidata is all there is to pick.
  const canName = $derived(naming || item?.status === "by_you");
  const platform = $derived(sSystem === "*" ? "" : sSystem);
  // Why the picked result can't be taken yet.
  const missing = $derived(naming && scraper === "wikidata" && !platform ? "Pick the file's platform above, then take the result." : "");

  // `only`: these rows (the selection); `null` with `unidentified`: every
  // row no hash or name identified (Search all unidentified), without the
  // Wikidata matches left to settle.
  export async function openSearch(only, unidentified = false) {
    qError = done = "";
    // Weighing a big library's unknown files takes a moment.
    busy = "Looking for what needs identifying…";
    let q;
    try {
      q = await call("search_queue", { only });
      if (!allSystems.length) allSystems = (await call("all_systems")) ?? [];
      noDats = (await call("has_dats", undefined, true)) === false;
    } finally {
      busy = "";
    }
    if (!q) return; // the status line says why
    queue = unidentified ? q.filter((x) => x.need === "identify") : q;
    if (!queue.length) {
      note = unidentified
        ? "Nothing in the library needs identifying: every game is matched by hash or named by you."
        : "Nothing selected needs Search: each is matched by hash or named by you, and Wikidata is settled. To name one again that you named, Forget its title in Details first.";
      return;
    }
    const fine = only ? only.length - queue.length : 0;
    if (fine > 0) done = `${fine} of the ${only.length} selected ${fine === 1 ? "needs" : "need"} nothing and ${fine === 1 ? "is" : "are"} left out.`;
    const start = queue.findIndex((x) => x.row_id === selected);
    qi = start >= 0 ? start : 0;
    open = true;
    const first = loadItem();
    await tick();
    box?.focus();
    box?.select();
    await first;
  }

  async function loadItem() {
    qError = "";
    searchSeq++; // an earlier search still running is for another game
    if (!item) return;
    const id = item.row_id;
    scraper = item.need === "wikidata" ? "wikidata" : "dat";
    sSystem = item.system ?? "";
    sText = item.text;
    results = [];
    picked = -1;
    preview = qDetail = null;
    searching = true;
    call("game_detail", { id }).then((d) => item?.row_id === id && (qDetail = d));
    await doSearch();
    // The button that brought us here may be off now: the focus stays in
    // the dialog.
    await tick();
    if (open && !dialog?.contains(document.activeElement)) box?.focus();
  }

  async function doSearch() {
    const seq = ++searchSeq;
    qError = "";
    searching = true;
    results = [];
    picked = -1;
    preview = null;
    if (!sText.trim()) sText = item.text; // cleared: the game's own words again
    const text = sText.trim() === item.text ? null : sText.trim();
    try {
      const r = await invoke("search_find", { rowId: item.row_id, scraper, text, system: sSystem });
      if (seq !== searchSeq) return;
      results = r;
      if (r.length) pick(0);
    } catch (e) {
      if (seq === searchSeq) qError = String(e);
    }
    if (seq === searchSeq) searching = false;
  }

  function setScraper() {
    if (scraper === "wikidata" && sSystem === "*") sSystem = "";
    doSearch();
  }

  function everyPlatform() {
    sSystem = scraper === "dat" ? "*" : "";
    doSearch();
  }

  async function pick(i) {
    picked = i;
    preview = null;
    const found = results[i];
    const p = await call("search_preview", { rowId: item.row_id, found });
    if (results[picked] === found) preview = p;
  }

  async function step(d) {
    done = "";
    qi = Math.max(0, Math.min(queue.length - 1, qi + d));
    await loadItem();
  }

  const close = () => (open = false);

  // Leave this one; after the last there is nothing to go on to.
  function skip() {
    if (!last) return step(1);
    close();
    note = `${queue.length} left as ${queue.length === 1 ? "it was" : "they were"}: Search takes you back to ${queue.length === 1 ? "it" : "them"}.`;
  }

  // After an answer: drop the item and go on with the next one, or after
  // the last with the ones skipped.
  async function answered(msg) {
    note = msg;
    // Nothing of the game just named may be taken for the next one.
    searchSeq++;
    results = [];
    picked = -1;
    queue = queue.filter((_, i) => i !== qi);
    if (qi >= queue.length) qi = 0;
    if (!queue.length) {
      close();
      note = msg + " That was the last one.";
    }
    const next = open && loadItem();
    if (open) done = msg;
    await load();
    await next;
  }

  // Name/settle now; the chips' fetch runs in the background on its own
  // connection (search_fetch), so the next pick doesn't wait on downloads.
  async function take(found) {
    if (busy || !found) return;
    if (missing && found.scraper === "wikidata") return void (qError = missing);
    qError = "";
    busy = `Taking ${found.title}…`;
    try {
      const art = fetchOn.filter((k) => k !== "wikidata");
      const wantWd = fetchOn.includes("wikidata") && found.scraper !== "wikidata";
      const overwrite = !noOverwrite;
      const onWait = (why) => (busy = `Taking ${found.title} ${why}`);
      const args = { rowId: item.row_id, found, system: platform || null };
      const r = await edit(busy, "search_apply", args, { onWait });
      busy = "";
      const what = found.scraper === "wikidata" ? `matched to ${found.id} on Wikidata` : "identified by you";
      if (art.length || wantWd) {
        const rowId = r.row_id;
        const title = found.title;
        // A job in the queue (footer); its errors go to the status line.
        runJob(`Fetching art for ${title}…`, "search_fetch", { rowId, art, wikidata: wantWd, overwrite }).then((e) => {
          if (!e) return;
          if (e.errors?.length) note = `${title}: ${e.errors.join("; ")}`;
          else if (e.art_saved) note = `${title}: ${e.art_saved} images saved`;
          return load();
        });
      }
      await answered(`${found.title}: ${what}.`);
    } catch (e) {
      busy = "";
      qError = String(e);
      if (!open) note = qError; // closed while it waited
    }
  }

  function toggleFetch(k) {
    fetchOn = fetchOn.includes(k) ? fetchOn.filter((x) => x !== k) : [...fetchOn, k];
  }

  const fail = (e) => (qError = String(e));
  function reveal() {
    const f = qDetail?.files?.[0]?.path;
    if (f) revealItemInDir(f.split("#")[0]).catch(fail);
  }
</script>

{#snippet empty()}
  {#if searching}
    Searching…
  {:else if qError}
    The search didn't work: see below.
  {:else if scraper === "dat" && noDats}
    There are no DATs yet, and their titles are what this searches: download them on the DATs screen, or search Wikidata.
  {:else}
    {#if scraper === "dat"}
      No DAT game {sSystem === "*" ? "" : sSystem ? "on this platform " : "on the platforms this file could be for "}fits “{sText}”, nor the file's header, serial or CRC.
    {:else}
      Wikidata has no video game {sSystem ? "on this platform " : ""}by the name “{sText}”.
    {/if}
    Try fewer words{sSystem === "*" || (scraper === "wikidata" && !sSystem) ? "." : ", or"}
    {#if sSystem !== "*" && (scraper === "dat" || sSystem)}<button class="mini" onclick={everyPlatform}>Search every platform</button>{/if}
  {/if}
{/snippet}

{#if open && item}
  <!-- A click beside the dialog closes it, not a drag that began in it (selecting the text). -->
  <div class="scrim" role="presentation" onpointerdown={(e) => (pressed = e.target)} onclick={(e) => e.target === e.currentTarget && pressed !== dialog && !dialog?.contains(pressed) && close()}>
    <div class="dialog search-dialog" role="dialog" aria-modal="true" aria-labelledby="search-title" bind:this={dialog}>
      <div class="qhead">
        <h2 id="search-title">Search: {naming ? "which game is this file?" : "which Wikidata entry is this game?"}</h2>
        <span class="qnav">
          <button class="mini" onclick={() => step(-1)} disabled={qi === 0 || !!busy} aria-label="Previous">‹</button>
          <span class="hint">{qi + 1} of {queue.length}</span>
          <button class="mini" onclick={() => step(1)} disabled={last || !!busy} aria-label="Next">›</button>
        </span>
      </div>
      {#if done}<p class="hint done" role="status">{done}</p>{/if}
      <div class="spath">
        <span class="fpath" title={qDetail?.files?.map((f) => f.path).join("\n")}><bdi>{qDetail?.files?.[0]?.path ?? item.title}</bdi></span>
        {#if qDetail?.files?.length > 1}<span class="hint">+{qDetail.files.length - 1} more</span>{/if}
        <span class="badge {item.status}">{item.need === "wikidata" ? (item.wikidata === "ambiguous" ? "Wikidata: several match" : "Wikidata: no match") : item.status.replace("_", " ")}</span>
        <button class="mini" onclick={reveal} title="Show in the file manager" aria-label="Show in the file manager"><UiIcon name="folder" size={16} /></button>
      </div>

      <div class="sform">
        <label for="stext">Title</label>
        <div class="pick">
          <input id="stext" bind:this={box} bind:value={sText} placeholder={item.text} onkeydown={(e) => (e.key === "Enter" ? doSearch() : e.key === "ArrowDown" && results.length && (e.preventDefault(), table?.focus()))} />
          <button onclick={doSearch} disabled={searching}><UiIcon name="search" size={16} /> Search</button>
        </div>
        <label for="scraper">Search in</label>
        <div class="pick">
          <select id="scraper" bind:value={scraper} onchange={setScraper}>
            {#if canName}<option value="dat">DAT titles (offline)</option>{/if}
            <option value="wikidata">Wikidata (online)</option>
          </select>
          <label for="splat">Platform</label>
          <select id="splat" bind:value={sSystem} onchange={doSearch}>
            {#if scraper === "dat"}<option value="">Any that fits the file</option><option value="*">Every platform</option>
            {:else}<option value="">Any platform</option>{/if}
            {#each allSystems as s}<option value={s.key}>{s.name}</option>{/each}
          </select>
        </div>
      </div>

      <div class="sgrid">
        <SearchResults bind:this={table} {results} {picked} {scraper} {pick} {take} {empty} />
        <figure>
          <div class="sposter">
            {#if preview?.image}<img src={artSrc(preview.image)} alt="Box art of {scraper === 'wikidata' ? item.title : preview.title}" />{:else}<span class="hint">{chosen ? (preview ? "No box art" : "…") : ""}</span>{/if}
          </div>
          {#if preview?.image && scraper === "wikidata"}<figcaption>Your game's box art</figcaption>{/if}
        </figure>
        <div class="sinfo">
          {#if chosen}
            <h3 class="sub">{chosen.title}{chosen.year ? ` (${chosen.year})` : ""}</h3>
            {#if preview?.system_name}<p class="meta">{preview.system_name}</p>{/if}
            {#if chosen.evidence?.length}
              <p class="verdict">{chosen.description}</p>
              <p class="meta">A suggestion, never counted as verified</p>
              <ul class="evidence">
                {#each chosen.evidence as e}<li class:agrees={e.agrees}><span aria-hidden="true">{e.agrees ? "+" : "−"}</span> {e.text}</li>{/each}
              </ul>
            {/if}
            {#if preview?.description && preview.description !== chosen.description}<p class="desc">{preview.description}</p>{:else if scraper === "wikidata" && chosen.description}<p class="desc">{chosen.description}</p>{/if}
            {#if scraper === "wikidata"}
              <button class="mini" onclick={() => openUrl(`https://www.wikidata.org/wiki/${chosen.id}`).catch(fail)}>See {chosen.id} on Wikidata</button>
            {:else if preview?.facts?.length}
              <dl class="facts">
                {#each preview.facts as [k, v]}<dt>{k}</dt><dd>{v}</dd>{/each}
              </dl>
            {/if}
          {/if}
        </div>
      </div>

      {#if canName}{#key item.row_id}<SearchOwn {chosen} {platform} {busy} {take} />{/key}{/if}

      <section class="setting">
        <span class="flabel">Then fetch, in the background</span>
        <div class="chips">
          {#each fetchItems as [k, label]}
            <button class="chip" class:on={fetchOn.includes(k)} aria-pressed={fetchOn.includes(k)} onclick={() => toggleFetch(k)}>
              {#if fetchOn.includes(k)}<span aria-hidden="true">✓</span>{/if} {label}
            </button>
          {/each}
        </div>
        <label class="toggle"><input type="checkbox" bind:checked={noOverwrite} /> Keep what the game already has</label>
      </section>

      {#if qError}<ErrorLine text={qError} />{/if}
      <div class="actions">
        <button onclick={skip} disabled={!!busy} title={last ? "Leave this one as it is and close" : "Leave this one as it is and go on"}>{last ? "Skip and close" : "Skip"}</button>
        <span class="spacer"></span>
        {#if chosen && missing}<span class="hint">{missing}</span>{/if}
        <button onclick={close}>Close</button>
        <button class="primary" onclick={() => take(chosen)} disabled={!chosen || !!busy || !!missing}>{busy || (naming || scraper === "dat" ? "Name it this" : "Match it to this")}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .qnav { display: flex; gap: 0.4rem; align-items: center; flex: none; }
  .mini { padding: 0.1rem 0.45rem; }
  .mini :global(.uiicon), .pick :global(.uiicon) { display: inline-block; vertical-align: -0.2em; }
  .done { margin: 0 0 0.4rem; color: var(--text); }
  .spath { display: flex; gap: 0.5rem; align-items: center; margin-bottom: 0.6rem; }
  .spath .fpath { flex: 1; font-size: 0.85rem; text-align: left; }
  .sform { display: grid; grid-template-columns: auto 1fr; gap: 0.4rem 0.6rem; align-items: center; margin-bottom: 0.6rem; }
  .sform label { font-weight: 600; font-size: 0.9rem; }
  .sform .pick { align-items: center; }
  .sform .pick select { max-width: 20rem; min-width: 0; }
  .sform .pick label { margin-left: 0.6rem; }
  .sgrid { display: grid; grid-template-columns: minmax(0, 2fr) 8.5rem minmax(0, 1.1fr); gap: 0.75rem; border-top: 1px solid var(--line); padding-top: 0.6rem; }
  figure { margin: 0; }
  .sposter { height: 13rem; display: grid; place-items: center; border: 1px solid var(--line); border-radius: var(--radius-small); overflow: hidden; }
  .sposter img { max-width: 100%; max-height: 100%; object-fit: contain; }
  .sinfo { display: flex; flex-direction: column; align-items: flex-start; gap: 0.35rem; min-width: 0; max-height: 17rem; overflow-y: auto; }
  .sinfo p { margin: 0; }
  .sinfo .desc { font-size: 0.85rem; color: var(--muted); }
  .sinfo .facts { gap: 0.15rem 0.6rem; font-size: 0.8rem; }
  .sinfo .facts dd { overflow-wrap: anywhere; }
  .flabel { font-weight: 600; font-size: 0.9rem; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.3rem; margin: 0.4rem 0; }
  .chip { padding: 0.1rem 0.5rem; border-radius: var(--radius-badge); font-size: 0.8rem; opacity: 0.6; }
  .chip.on { opacity: 1; background: var(--accent-bg); }
  @media (max-width: 52rem) {
    .sgrid { grid-template-columns: 1fr; }
    .sposter { height: 10rem; }
  }
  .qhead { display: flex; justify-content: space-between; align-items: baseline; gap: 1rem; }
  .actions { align-items: center; }
  .verdict { font-size: 0.85rem; font-weight: 600; }
  .evidence { list-style: none; padding: 0; margin: 0.15rem 0 0.5rem; font-size: 0.8rem; color: var(--muted); display: flex; flex-direction: column; gap: 0.12rem; }
  .evidence li.agrees { color: inherit; }
  .evidence span { display: inline-block; width: 1em; font-variant-numeric: tabular-nums; }
</style>
