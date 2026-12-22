<script>
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import CheevosSet from "./CheevosSet.svelte";
  import RaGuide from "./RaGuide.svelte";
  import RaPic from "./RaPic.svelte";
  import { SITE, awardLabel, guideLabel, hours, percent } from "./cheevos.js";
  import { ui } from "./ui.svelte.js";

  // Details' Achievements tab (RetroAchievements, milestone 28): every
  // achievement of the game, unlocked and locked, your leaderboard
  // entries, and RetroAchievements' guides for it, read here.
  let { row } = $props();

  let g = $state(null); // what is kept about the game
  let detail = $state(null);
  let boards = $state([]);
  let loading = $state(false);
  let error = $state("");
  let guide = $state(null); // the guide being read
  let guidesError = $state("");

  $effect(() => {
    load(row.id);
  });
  async function load(id) {
    g = detail = guide = null;
    boards = [];
    error = guidesError = "";
    try {
      const got = await invoke("cheevos_for_game", { rowId: id });
      if (id !== row.id) return;
      g = got;
    } catch (e) {
      if (id === row.id) error = String(e);
      return;
    }
    if (g.linked && g.account?.web) set(id, g.stale);
    if (g.linked) guides(id);
  }
  async function set(id, fresh) {
    loading = true;
    error = "";
    try {
      const got = await invoke("cheevos_game", { game: g.linked.set.game_id, fresh });
      if (id === row.id) [detail, boards] = got;
    } catch (e) {
      if (id === row.id) error = String(e);
    }
    if (id === row.id) loading = false;
  }
  // The wiki's list, asked for once a week.
  async function guides(id) {
    try {
      if (!(await invoke("cheevos_refresh_guides"))) return;
      const got = await invoke("cheevos_for_game", { rowId: id });
      if (id === row.id && g) (g.guides = got.guides), (g.guides_known = got.guides_known);
    } catch (e) {
      if (id === row.id && !g?.guides_known) guidesError = String(e);
    }
  }

  let got = $derived((detail?.achievements ?? []).filter((a) => a.earned_at || a.earned_hardcore_at));
  let points = $derived((detail?.achievements ?? []).reduce((n, a) => n + a.points, 0));
  let gotPoints = $derived(got.reduce((n, a) => n + a.points, 0));
  const toPage = () => (ui.showAchievements = true);
</script>

{#if !g}
  {#if error}<p class="error" role="alert">{error}</p>{:else}<p class="hint" role="status">Looking…</p>{/if}
{:else if guide}
  <div class="reading"><RaGuide {guide} onclose={() => (guide = null)} /></div>
{:else if !g.linked}
  {#if !g.supported}
    <p class="hint">RetroAchievements doesn't cover {row.system_name ?? "this platform"}.</p>
  {:else if g.looked_up}
    <p>No achievements found for this game.</p>
    <p class="hint">RetroAchievements has no set for this exact file. Another version may have one; disc games are found once Enrich has matched them on Wikidata.</p>
  {:else}
    <p>This game hasn't been looked up on RetroAchievements yet.</p>
    <p class="hint">{g.account?.web ? "Sync on the Achievements page finds the games of your library that have achievements." : "Sign in on the Achievements page, with your Web API key, then sync."}</p>
    <button onclick={toPage}>Open Achievements</button>
  {/if}
{:else}
  <header>
    <RaPic path={detail?.icon || g.linked.set.icon} size={56} />
    <div class="head">
      <strong>{detail?.title || g.linked.set.title || row.title}</strong>
      {#if detail}
        <span>
          <strong>{got.length}</strong> of {detail.achievements.length} unlocked ({percent(got.length, detail.achievements.length)}%){" · "}{gotPoints} of {points} points
          {#if detail.award}<span class="award">{awardLabel(detail.award)}</span>{/if}
        </span>
        <span class="meter"><span style:width="{percent(got.length, detail.achievements.length)}%"></span></span>
      {/if}
      <span class="hint">{#if detail}Played {hours(detail.playtime)} (RetroAchievements){/if}{#if g.local_seconds}{detail ? " · " : ""}{hours(g.local_seconds)} from romforge{/if}</span>
    </div>
  </header>
  <div class="acts">
    {#each g.guides as x (x.page)}<button class="primary" onclick={() => (guide = x)} title="Read RetroAchievements' guide here">{guideLabel(x)}</button>{/each}
    {#if g.account?.web}<button onclick={() => set(row.id, true)} disabled={loading}>{loading ? "Refreshing…" : "Refresh"}</button>{/if}
    <button onclick={() => openUrl(`${SITE}/game/${g.linked.set.game_id}`)}>Open on RetroAchievements</button>
  </div>
  {#if guidesError}<p class="hint">Guides couldn't be looked up: {guidesError}</p>{:else if g.guides_known && !g.guides.length}<p class="hint">RetroAchievements has no guide for this game yet.</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if !g.account?.web}
    <p>This game has achievements. To list them, and see which you have unlocked, add your Web API key on the Achievements page.</p>
    <button onclick={toPage}>Open Achievements</button>
  {:else if loading && !detail}
    <p class="hint" role="status">Asking RetroAchievements…</p>
  {:else if detail}
    <CheevosSet {detail} {boards} hideLocked={g.hide_locked} {loading} />
  {/if}
{/if}

<style>
  .reading { height: calc(100vh - 16rem); min-height: 26rem; }
  header { display: flex; gap: 0.9rem; align-items: center; justify-content: center; text-align: left; }
  .head { display: flex; flex-direction: column; gap: 0.2rem; min-width: 0; }
  .meter { height: 0.45rem; border-radius: 999px; background: var(--accent-bg); overflow: hidden; }
  .meter > span { display: block; height: 100%; background: var(--accent); }
  .award { margin-left: 0.4rem; padding: 0 0.45rem; border-radius: 999px; background: var(--accent); color: var(--accent-text, white); font-size: 0.75rem; font-weight: 700; }
  .acts { display: flex; flex-wrap: wrap; justify-content: center; gap: 0.5rem; margin: 0.75rem 0 0.5rem; }
  .error { color: var(--bad); }
</style>
