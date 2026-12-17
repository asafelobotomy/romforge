<script>
  import { invoke } from "@tauri-apps/api/core";
  import { size } from "./lib.js";
  import { ago } from "./labels.js";
  import { count, plain, score, FORMAT_NAMES } from "./dashboard.js";
  import DashPlatforms from "./DashPlatforms.svelte";
  import DashBios from "./DashBios.svelte";
  import DashStorage from "./DashStorage.svelte";
  import NewsCard from "./NewsCard.svelte";
  import PlatformMark from "./PlatformMark.svelte";

  // The Dashboard: the whole library at a glance, drawn like a game's
  // status screen. An arcade scoreboard of the headline numbers, then
  // windows for platforms, BIOS, disk space, saves, what Convert would
  // still shrink, the newest games and retro news. The core gathers it all
  // (`dashboard`); this only draws it. Read again each time it is opened,
  // as the library may have changed meanwhile. `go(view, platform)` opens
  // another screen; `convert()` opens Convert's plan.
  let { active, go, convert, icons = {}, iconStyle = "" } = $props();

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
  let systemOf = $derived(new Map((d?.overview.platforms ?? []).map((p) => [p.system, p])));
</script>

{#if active}
  <section class="wide dash" aria-busy={loading}>
    {#if problem}<p class="error">Couldn't count the library: {problem}</p>{/if}
    {#if !d && loading}<p class="muted loading">Loading…</p>{/if}
    {#if d}
      <div class="board">
        <div class="boardhead">
          <span class="player">▶ Player 1 · Your collection</span>
          <button class="pixel" onclick={load} disabled={loading}>{loading ? "Counting…" : "↻ Count again"}</button>
        </div>
        <div class="scores">
          <button class="score" onclick={() => go("library", "*")} title="{count(t.verified)} verified, {count(t.incomplete)} incomplete">
            <span class="label">Games</span><span class="num">{score(t.games)}</span><span class="sub">{count(t.verified)} verified</span>
          </button>
          <div class="score">
            <span class="label">Platforms</span><span class="num">{score(d.overview.platforms.length, 2)}</span><span class="sub">{count(d.overview.lists.dats)} DATs</span>
          </div>
          <button class="score" onclick={() => go("library", "")} disabled={!t.unidentified}>
            <span class="label">Unknown</span><span class="num">{score(t.unidentified, 2)}</span><span class="sub">files no DAT matched</span>
          </button>
          <button class="score" onclick={() => go("saves")}>
            <span class="label">Saves</span><span class="num">{score(d.saves.saves + d.saves.states)}</span><span class="sub">{d.saves.latest ? `last ${ago(d.saves.latest)}` : "none yet"}</span>
          </button>
          <button class="score" class:bad={missingBios} onclick={() => go("bios")}>
            <span class="label">BIOS missing</span><span class="num">{d.bios ? score(missingBios, 2) : "--"}</span><span class="sub">{d.bios ? (missingBios ? "platforms can't start" : "all clear") : "not checked yet"}</span>
          </button>
          <div class="score">
            <span class="label">Size</span><span class="num small">{size(d.storage.scanned_bytes)}</span><span class="sub">{count(d.storage.scanned_files)} files</span>
          </div>
        </div>
      </div>

      <div class="cards">
        <DashPlatforms platforms={d.overview.platforms} bytes={d.platform_bytes} {icons} {iconStyle} open={(key) => go("library", key)} />
        <DashBios bios={d.bios} open={() => go("bios")} />
        <DashStorage storage={d.storage} />

        <article class="card">
          <h3>Save files</h3>
          <div class="body">
            {#if d.saves.saves + d.saves.states}
              <div class="pair">
                <p class="tally"><span class="big">×{count(d.saves.saves)}</span>in-game saves</p>
                <p class="tally"><span class="big">×{count(d.saves.states)}</span>save states</p>
              </div>
              <p class="line">{count(d.saves.games)} games on {count(d.saves.systems)} {d.saves.systems === 1 ? "platform" : "platforms"} · {size(d.saves.bytes)}</p>
              <p class="line muted">Last saved {ago(d.saves.latest)}</p>
            {:else}
              <p class="muted">No saves yet. Games started from romforge keep theirs in the RomForge folder.</p>
            {/if}
            <button class="link" onclick={() => go("saves")}>Open Saves ▸</button>
          </div>
        </article>

        <article class="card">
          <h3>Left to convert</h3>
          <div class="body">
            {#if !d.convert}
              <p class="muted">Set a Library or Source folder in Settings to see which disc games could be made smaller.</p>
            {:else if !d.convert.games}
              <p class="cleared">★ All clear ★</p>
              <p class="muted">Every disc game is in its compact format.{#if d.convert.skipped}{` ${d.convert.skipped} can't be converted.`}{/if}</p>
            {:else}
              <p class="tally"><span class="big">{count(d.convert.games)}</span>{d.convert.games === 1 ? "disc" : "discs"} to shrink · {size(d.convert.bytes)} now</p>
              <ul class="list">
                {#each d.convert.kinds as k (k.format)}
                  <li><span>{FORMAT_NAMES[k.format] ?? k.format}</span><span class="muted">{count(k.games)} · {size(k.bytes)}</span></li>
                {/each}
              </ul>
              {#if d.convert.skipped}<p class="muted small" title={d.convert.skipped_why.map(([g, w]) => `${g}: ${w}`).join("\n")}>{d.convert.skipped} more can't be converted yet.</p>{/if}
              <button class="link" onclick={convert}>Plan Convert ▸</button>
            {/if}
          </div>
        </article>

        <article class="card">
          <h3>New arrivals</h3>
          <div class="body">
            {#if d.overview.recent.length}
              <ul class="list recent">
                {#each d.overview.recent.slice(0, 7) as r (r.id)}
                  {@const p = systemOf.get(r.system)}
                  <li>
                    {#if p}<PlatformMark system={p.system} short={p.short} {icons} {iconStyle} size={1.15} />{/if}
                    <span class="title" title="{r.title} · {plain(r.system_name)}">{r.title}</span>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="muted">Nothing scanned yet.</p>
            {/if}
          </div>
        </article>

        <NewsCard />
      </div>
    {/if}
  </section>
{/if}

<style>
  .dash { padding-top: 0.6rem; --pixel: ui-monospace, "DejaVu Sans Mono", "Cascadia Mono", monospace; }
  .error { color: var(--bad); }
  .muted { color: var(--muted); }
  .small { font-size: 0.78rem; }
  .loading { font-family: var(--pixel); text-transform: uppercase; letter-spacing: 0.1em; }

  /* The scoreboard: an arcade marquee, dark in every theme, with faint
     scanlines and score digits that cast a hard offset shadow. */
  .board { margin-bottom: 0.8rem; padding: 0.6rem 0.8rem 0.8rem; color: #f4f1ff; background: repeating-linear-gradient(0deg, #ffffff08 0 1px, transparent 1px 3px), linear-gradient(180deg, #1d1a2e, #121019); border: 3px solid #08070c; border-radius: 4px; box-shadow: inset 0 0 0 2px #3b3560, 4px 4px 0 #00000033; }
  .boardhead { display: flex; align-items: center; justify-content: space-between; gap: 0.6rem; margin-bottom: 0.5rem; }
  .player { font: 700 0.8rem var(--pixel); letter-spacing: 0.12em; text-transform: uppercase; color: #ffd23f; }
  .pixel { font: 700 0.72rem var(--pixel); letter-spacing: 0.08em; text-transform: uppercase; padding: 0.25rem 0.6rem; color: #f4f1ff; background: #2d2848; border: 2px solid #08070c; border-radius: 2px; box-shadow: inset -2px -2px 0 #00000055, inset 2px 2px 0 #ffffff22; }
  .pixel:hover:not(:disabled) { background: #3d3762; }
  .scores { display: grid; grid-template-columns: repeat(auto-fill, minmax(8.5rem, 1fr)); gap: 0.4rem; }
  .score { display: flex; flex-direction: column; align-items: flex-start; gap: 0.1rem; padding: 0.35rem 0.5rem; text-align: left; color: inherit; background: #ffffff0a; border: 2px solid transparent; border-radius: 2px; font: inherit; }
  button.score:not(:disabled):hover { border-color: #ffd23f; background: #ffd23f14; }
  button.score:disabled { opacity: 1; cursor: default; }
  .score .label { font: 700 0.66rem var(--pixel); letter-spacing: 0.14em; text-transform: uppercase; color: #ffd23f; }
  .score .num { font: 700 1.9rem/1.05 var(--pixel); letter-spacing: 0.04em; font-variant-numeric: tabular-nums; text-shadow: 2px 2px 0 #e0457b; }
  .score .num.small { font-size: 1.35rem; padding: 0.25rem 0 0.1rem; }
  .score .sub { font-size: 0.7rem; color: #b9b3d6; }
  .score.bad .num { color: #ff5d5d; text-shadow: 2px 2px 0 #5a0d16; }
  .score.bad .label { color: #ff8a8a; }

  /* Windows: a hard pixel border and drop shadow, the title in a striped
     title bar, as in an old game's menus. Shared with the cards' own
     components. */
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(19rem, 1fr)); gap: 0.8rem; align-items: start; }
  .cards :global(.card) { min-width: 0; background: var(--panel); border: 2px solid color-mix(in srgb, var(--text) 75%, transparent); border-radius: 3px; box-shadow: 4px 4px 0 color-mix(in srgb, var(--text) 16%, transparent); overflow: hidden; }
  .cards :global(.card > h3), .cards :global(.card > .cardhead) { display: flex; align-items: center; gap: 0.5rem; margin: 0; padding: 0.3rem 0.6rem; font: 700 0.78rem var(--pixel); letter-spacing: 0.12em; text-transform: uppercase; color: var(--accent-text, #fff); background: var(--accent); border-bottom: 2px solid color-mix(in srgb, var(--text) 75%, transparent); }
  .cards :global(.card > h3::after), .cards :global(.card > .cardhead h3::after) { content: ""; flex: 1; height: 0.55rem; min-width: 1rem; background: repeating-linear-gradient(180deg, currentColor 0 1px, transparent 1px 3px); opacity: 0.45; }
  .cards :global(.card > .cardhead h3) { display: flex; flex: 1; align-items: center; gap: 0.5rem; margin: 0; font: inherit; color: inherit; }
  .cards :global(.card .body) { padding: 0.6rem 0.7rem 0.7rem; }
  .cards :global(.card .link) { margin-top: 0.5rem; padding: 0; border: none; background: none; color: var(--accent); font: 700 0.75rem var(--pixel); letter-spacing: 0.08em; text-transform: uppercase; cursor: pointer; }
  .cards :global(.card .link:hover) { text-decoration: underline; }
  .cards :global(.blocks) { display: block; height: 100%; background: repeating-linear-gradient(90deg, color-mix(in srgb, var(--fill, var(--accent)) 78%, var(--text)) 0 6px, transparent 6px 8px); }

  .pair { display: flex; gap: 1.2rem; }
  .tally { margin: 0 0 0.3rem; font-size: 0.82rem; color: var(--muted); }
  .tally .big { display: block; font: 700 1.6rem/1.1 var(--pixel); color: var(--text); }
  .line { margin: 0.15rem 0 0; font-size: 0.82rem; }
  .cleared { margin: 0.2rem 0 0.3rem; font: 700 1rem var(--pixel); letter-spacing: 0.1em; text-transform: uppercase; color: var(--ok); }
  .list { list-style: none; margin: 0.3rem 0 0; padding: 0; font-size: 0.84rem; }
  .list li { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; padding: 0.22rem 0; border-bottom: 2px dotted var(--line); }
  .list li:last-child { border-bottom: none; }
  .recent li { justify-content: flex-start; }
  .recent .title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
</style>
