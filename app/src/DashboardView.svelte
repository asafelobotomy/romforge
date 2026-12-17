<script>
  import { invoke } from "@tauri-apps/api/core";
  import { size } from "./lib.js";
  import { ago } from "./labels.js";
  import { count, score, themeStyle } from "./dashboard.js";
  import { theme, loadThemes, themeVars } from "./fullscreen/theme.svelte.js";
  import DashGrid from "./DashGrid.svelte";
  import DashPlatforms from "./DashPlatforms.svelte";
  import DashBios from "./DashBios.svelte";
  import DashStorage from "./DashStorage.svelte";
  import DashSaves from "./DashSaves.svelte";
  import DashConvert from "./DashConvert.svelte";
  import DashRecent from "./DashRecent.svelte";
  import NewsBanner from "./NewsBanner.svelte";

  // The Dashboard: the whole library at a glance, drawn like a game's
  // status screen in the colours of the theme picked for romforge. An
  // arcade scoreboard of the headline numbers, the retro news ticker, then
  // a grid of cards you can add, remove, move and resize (Edit layout;
  // kept as `dashboard_layout`). The core gathers it all (`dashboard`);
  // this only draws it. Read again each time it is opened, as the library
  // may have changed meanwhile. `go(view, platform)` opens another screen;
  // `convert()` opens Convert's plan.
  let { active, go, convert, icons = {}, iconStyle = "" } = $props();

  let d = $state.raw(null);
  let problem = $state("");
  let loading = $state(false);
  let view = $state(null); // dashboard_layout: { layout, cards, columns }
  let editing = $state(false);

  async function load() {
    loading = true;
    problem = "";
    try {
      [d, view] = await Promise.all([invoke("dashboard"), view ?? invoke("dashboard_layout")]);
    } catch (e) {
      problem = String(e);
    }
    loading = false;
  }
  $effect(() => void (active && (load(), loadThemes())));

  async function save(layout) {
    try {
      view = await invoke("set_dashboard_layout", { layout });
    } catch (e) {
      problem = String(e);
    }
  }
  const defaults = () => ({ cards: view.cards.map((k) => ({ id: k.id, w: k.w[2], h: k.h[2] })), news: true });
  let hidden = $derived(view ? view.cards.filter((k) => !view.layout.cards.some((c) => c.id === k.id)) : []);

  // The theme's colours, unless it is the default following the system.
  const dark = window.matchMedia?.("(prefers-color-scheme: dark)");
  let isDark = $state(dark?.matches ?? false);
  dark?.addEventListener?.("change", (e) => (isDark = e.matches));
  let style = $derived(theme.applied && !theme.applied.desktop ? themeStyle(themeVars(theme.applied, isDark).vars) : "");

  let t = $derived(d?.overview.totals);
  let missingBios = $derived(d?.bios?.filter((p) => p.state === "missing").length ?? 0);
</script>

{#if active}
  <section class="wide dash" aria-busy={loading} {style}>
    {#if problem}<p class="error">Couldn't count the library: {problem}</p>{/if}
    {#if !d && loading}<p class="muted loading">Loading…</p>{/if}
    {#if d && view}
      <div class="board">
        <div class="boardhead">
          <span class="player">▶ Player 1 · Your collection</span>
          <span class="actions">
            <button class="pixel" class:on={editing} aria-pressed={editing} onclick={() => (editing = !editing)}>{editing ? "✓ Done" : "✎ Edit layout"}</button>
            <button class="pixel" onclick={load} disabled={loading}>{loading ? "Counting…" : "↻ Count again"}</button>
          </span>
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

      {#if view.layout.news}<NewsBanner />{/if}

      {#if editing}
        <div class="editbar" role="toolbar" aria-label="Dashboard layout">
          <span class="hint">Drag a card by its title bar, resize it from its corner, or use its buttons.</span>
          {#each hidden as k (k.id)}
            <button onclick={() => save({ ...view.layout, cards: [...view.layout.cards, { id: k.id, w: k.w[2], h: k.h[2] }] })}>+ {k.name}</button>
          {/each}
          <button onclick={() => save({ ...view.layout, news: !view.layout.news })}>{view.layout.news ? "− News banner" : "+ News banner"}</button>
          <button onclick={() => save(defaults())}>Reset layout</button>
        </div>
      {/if}

      {#snippet body(id)}
        {#if id === "platforms"}
          <DashPlatforms platforms={d.overview.platforms} bytes={d.platform_bytes} {icons} {iconStyle} open={(key) => go("library", key)} />
        {:else if id === "bios"}
          <DashBios bios={d.bios} open={() => go("bios")} />
        {:else if id === "storage"}
          <DashStorage storage={d.storage} />
        {:else if id === "saves"}
          <DashSaves saves={d.saves} open={() => go("saves")} />
        {:else if id === "convert"}
          <DashConvert convert={d.convert} plan={convert} />
        {:else if id === "recent"}
          <DashRecent recent={d.overview.recent} platforms={d.overview.platforms} {icons} {iconStyle} open={(key) => go("library", key)} />
        {/if}
      {/snippet}
      {#if view.layout.cards.length}
        <DashGrid bind:layout={view.layout} kinds={view.cards} columns={view.columns} {editing} {save} {body} />
      {:else}
        <p class="muted empty">No cards on the Dashboard. Edit layout adds them back.</p>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .dash { padding-top: 0.6rem; background: var(--bg); --pixel: ui-monospace, "DejaVu Sans Mono", "Cascadia Mono", monospace; }
  .error { color: var(--bad); }
  .muted { color: var(--muted); }
  .loading { font-family: var(--pixel); text-transform: uppercase; letter-spacing: 0.1em; }
  .empty { text-align: center; padding: 2rem; }

  /* The scoreboard: an arcade marquee in the theme's darkest colour, with
     faint scanlines and score digits that cast a hard offset shadow. */
  .board { margin-bottom: 0.8rem; padding: 0.6rem 0.8rem 0.8rem; color: var(--board-text, #f4f1ff); background: repeating-linear-gradient(0deg, #ffffff08 0 1px, transparent 1px 3px), var(--board-bg, linear-gradient(180deg, #1d1a2e, #121019)); border: 3px solid #08070c; border-radius: 4px; box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--board-label, #ffd23f) 35%, transparent), 4px 4px 0 #00000033; }
  .boardhead { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.6rem; margin-bottom: 0.5rem; }
  .player { font: 700 0.8rem var(--dash-title-font, var(--pixel)); letter-spacing: 0.12em; text-transform: uppercase; color: var(--board-label, #ffd23f); }
  .actions { display: flex; gap: 0.4rem; }
  .pixel { font: 700 0.72rem var(--pixel); letter-spacing: 0.08em; text-transform: uppercase; padding: 0.25rem 0.6rem; color: inherit; background: #ffffff18; border: 2px solid #08070c; border-radius: 2px; box-shadow: inset -2px -2px 0 #00000055, inset 2px 2px 0 #ffffff22; }
  .pixel:hover:not(:disabled) { background: #ffffff2a; }
  .pixel.on { background: var(--board-label, #ffd23f); color: #120f1c; }
  /* The scores in the middle, wrapping onto more lines as the window narrows. */
  .scores { display: flex; flex-wrap: wrap; justify-content: center; gap: 0.4rem; }
  .score { flex: 0 1 10rem; display: flex; flex-direction: column; align-items: center; gap: 0.1rem; padding: 0.35rem 0.5rem; text-align: center; color: inherit; background: #ffffff0d; border: 2px solid transparent; border-radius: 2px; font: inherit; }
  button.score:not(:disabled):hover { border-color: var(--board-label, #ffd23f); }
  button.score:disabled { opacity: 1; cursor: default; }
  .score .label { font: 700 0.66rem var(--pixel); letter-spacing: 0.14em; text-transform: uppercase; color: var(--board-label, #ffd23f); }
  .score .num { font: 700 1.9rem/1.05 var(--pixel); letter-spacing: 0.04em; font-variant-numeric: tabular-nums; text-shadow: 2px 2px 0 var(--board-shadow, #e0457b); }
  .score .num.small { font-size: 1.35rem; padding: 0.25rem 0 0.1rem; }
  .score .sub { font-size: 0.7rem; opacity: 0.75; }
  .score.bad .num { color: #ff6b6b; text-shadow: 2px 2px 0 #5a0d16; }

  .editbar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem; margin-bottom: 0.8rem; padding: 0.45rem 0.6rem; background: var(--panel); border: 2px dashed var(--accent); border-radius: 3px; font-size: 0.8rem; }
  .editbar .hint { flex: 1 1 16rem; color: var(--muted); }
  .editbar button { font: 700 0.7rem var(--pixel); letter-spacing: 0.06em; text-transform: uppercase; padding: 0.2rem 0.5rem; border: 2px solid color-mix(in srgb, var(--text) 60%, transparent); border-radius: 2px; background: none; color: var(--text); }
  .editbar button:hover { background: var(--accent-bg); }
</style>
