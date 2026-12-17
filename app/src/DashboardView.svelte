<script>
  import { invoke } from "@tauri-apps/api/core";
  import { size } from "./lib.js";
  import { ago } from "./labels.js";
  import { count, plain, FORMAT_NAMES } from "./dashboard.js";
  import DashPlatforms from "./DashPlatforms.svelte";
  import DashBios from "./DashBios.svelte";
  import DashStorage from "./DashStorage.svelte";
  import NewsCard from "./NewsCard.svelte";

  // The Dashboard: the whole library at a glance. Tiles of headline
  // numbers, then cards for platforms, BIOS, storage, saves, what Convert
  // would still shrink, the newest games and retro news. The core gathers
  // it all (`dashboard`); this only draws it. Read again each time it is
  // opened, as the library may have changed meanwhile. `go(view, platform)`
  // opens another screen; `convert()` opens Convert's plan.
  let { active, go, convert } = $props();

  let d = $state.raw(null);
  let problem = $state("");
  let loading = $state(false);

  async function load() {
    loading = true;
    problem = "";
    try {
      d = await invoke("dashboard");
    } catch (e) {
      problem = String(e);
    }
    loading = false;
  }
  $effect(() => void (active && load()));

  let t = $derived(d?.overview.totals);
  let missingBios = $derived(d?.bios?.filter((p) => p.state === "missing").length ?? 0);
</script>

{#if active}
  <section class="wide dash" aria-busy={loading}>
    <header class="head">
      <h2>Dashboard</h2>
      <span class="spacer"></span>
      <button onclick={load} disabled={loading}>{loading ? "Counting…" : "Count again"}</button>
    </header>
    {#if problem}<p class="error">Couldn't count the library: {problem}</p>{/if}
    {#if !d && loading}<p class="muted">Counting games, saves and folders…</p>{/if}
    {#if d}
      <div class="tiles">
        <button class="tile" onclick={() => go("library", "*")}>
          <span class="num">{count(t.games)}</span><span class="what">games</span>
          <span class="sub">{count(t.verified)} verified{#if t.incomplete}{` · ${count(t.incomplete)} incomplete`}{/if}</span>
        </button>
        <div class="tile">
          <span class="num">{count(d.overview.platforms.length)}</span><span class="what">platforms</span>
          <span class="sub">{count(d.overview.lists.dats)} DATs{#if d.overview.lists.missing.length}{` · ${d.overview.lists.missing.length} without one`}{/if}</span>
        </div>
        <button class="tile" onclick={() => go("library", "")} disabled={!t.unidentified}>
          <span class="num">{count(t.unidentified)}</span><span class="what">unidentified</span>
          <span class="sub">files no DAT matched</span>
        </button>
        <div class="tile">
          <span class="num">{size(d.storage.scanned_bytes)}</span><span class="what">scanned</span>
          <span class="sub">{count(d.storage.scanned_files)} files</span>
        </div>
        <button class="tile" onclick={() => go("saves")}>
          <span class="num">{count(d.saves.saves + d.saves.states)}</span><span class="what">saves</span>
          <span class="sub">{#if d.saves.latest}last {ago(d.saves.latest)}{:else}none yet{/if}</span>
        </button>
        <button class="tile" class:warn={missingBios} onclick={() => go("bios")}>
          <span class="num">{d.bios ? count(missingBios) : "–"}</span><span class="what">missing BIOS</span>
          <span class="sub">{d.bios ? (missingBios ? "platforms that can't start games" : "every platform can start") : "not checked yet"}</span>
        </button>
      </div>

      <div class="cards">
        <DashPlatforms platforms={d.overview.platforms} bytes={d.platform_bytes} open={(key) => go("library", key)} />
        <DashBios bios={d.bios} open={() => go("bios")} />
        <DashStorage storage={d.storage} />

        <article class="card">
          <h3>Saves</h3>
          {#if d.saves.saves + d.saves.states}
            <dl class="facts">
              <dt>In-game saves</dt><dd>{count(d.saves.saves)}</dd>
              <dt>Save states</dt><dd>{count(d.saves.states)}</dd>
              <dt>Games with saves</dt><dd>{count(d.saves.games)} on {count(d.saves.systems)} {d.saves.systems === 1 ? "platform" : "platforms"}</dd>
              <dt>Space</dt><dd>{size(d.saves.bytes)}</dd>
              <dt>Newest</dt><dd>{ago(d.saves.latest)}</dd>
            </dl>
          {:else}
            <p class="muted">No saves in the RomForge folder yet. Games started from romforge keep theirs there.</p>
          {/if}
          <button class="link" onclick={() => go("saves")}>Open Saves</button>
        </article>

        <article class="card">
          <h3>Left to convert</h3>
          {#if !d.convert}
            <p class="muted">Set a Library or Source folder (Settings) to see which disc games could be made smaller.</p>
          {:else if !d.convert.games}
            <p class="muted">Every disc game is in its compact format already.{#if d.convert.skipped}{` ${d.convert.skipped} can't be converted.`}{/if}</p>
          {:else}
            <p class="big">{count(d.convert.games)} <span class="muted">{d.convert.games === 1 ? "game" : "games"}, {size(d.convert.bytes)} now</span></p>
            <ul class="kinds">
              {#each d.convert.kinds as k (k.format)}
                <li><span>{FORMAT_NAMES[k.format] ?? k.format}</span><span class="muted">{count(k.games)} · {size(k.bytes)}</span></li>
              {/each}
            </ul>
            {#if d.convert.skipped}<p class="muted small" title={d.convert.skipped_why.map(([g, w]) => `${g}: ${w}`).join("\n")}>{d.convert.skipped} more can't be converted yet.</p>{/if}
            <button class="link" onclick={convert}>Plan Convert…</button>
          {/if}
        </article>

        <article class="card">
          <h3>Recently added</h3>
          {#if d.overview.recent.length}
            <ul class="recent">
              {#each d.overview.recent.slice(0, 8) as r (r.id)}
                <li><span class="title" title={r.title}>{r.title}</span><span class="muted" title={r.system_name}>{plain(r.system_name)}</span></li>
              {/each}
            </ul>
          {:else}
            <p class="muted">Nothing scanned yet.</p>
          {/if}
        </article>

        <NewsCard />
      </div>
    {/if}
  </section>
{/if}

<style>
  .dash { padding-top: 0.6rem; }
  .head { display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.6rem; }
  .head h2 { margin: 0; font-size: 1.15rem; }
  .spacer { flex: 1; }
  .error { color: var(--bad); }
  .muted { color: var(--muted); }
  .small { font-size: 0.8rem; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr)); gap: 0.5rem; margin-bottom: 0.6rem; }
  .tile { display: flex; flex-direction: column; align-items: flex-start; gap: 0.05rem; padding: 0.6rem 0.75rem; text-align: left; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); color: var(--text); font: inherit; }
  button.tile:not(:disabled):hover { border-color: var(--accent); }
  button.tile:disabled { opacity: 1; cursor: default; }
  .tile .num { font-size: 1.45rem; font-weight: 700; line-height: 1.1; font-variant-numeric: tabular-nums; }
  .tile .what { font-size: 0.8rem; font-weight: 600; }
  .tile .sub { font-size: 0.72rem; color: var(--muted); }
  .tile.warn { border-color: var(--bad); }
  .tile.warn .num { color: var(--bad); }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(19rem, 1fr)); gap: 0.6rem; align-items: start; }
  .cards :global(.card) { background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); padding: 0.7rem 0.8rem; min-width: 0; }
  .cards :global(.card h3) { margin: 0 0 0.5rem; font-size: 0.95rem; }
  .cards :global(.card .link) { margin-top: 0.5rem; padding: 0; border: none; background: none; color: var(--accent); font: inherit; font-size: 0.85rem; cursor: pointer; }
  .cards :global(.card .link:hover) { text-decoration: underline; }
  .facts { display: grid; grid-template-columns: auto 1fr; gap: 0.2rem 0.8rem; margin: 0; font-size: 0.85rem; }
  .facts dt { color: var(--muted); }
  .facts dd { margin: 0; font-variant-numeric: tabular-nums; }
  .big { margin: 0 0 0.4rem; font-size: 1.3rem; font-weight: 700; }
  .big .muted { font-size: 0.85rem; font-weight: 400; }
  .kinds, .recent { list-style: none; margin: 0; padding: 0; font-size: 0.85rem; }
  .kinds li, .recent li { display: flex; justify-content: space-between; gap: 0.6rem; padding: 0.15rem 0; border-bottom: 1px solid var(--line); }
  .kinds li:last-child, .recent li:last-child { border-bottom: none; }
  .recent .title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .recent .title { flex: 1 1 auto; min-width: 0; }
  .recent .muted { flex: 0 1 auto; max-width: 45%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 0.75rem; }
</style>
