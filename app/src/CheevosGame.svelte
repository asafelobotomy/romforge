<script>
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import RaPic from "./RaPic.svelte";
  import CheevosSet from "./CheevosSet.svelte";
  import RaGuide from "./RaGuide.svelte";
  import { SITE, awardLabel, earnedAt, guideLabel, hours, percent } from "./cheevos.js";

  // One game's set: every achievement (earned ones with when, locked ones
  // greyed, hidden when the options say so), the play time the site
  // counted and romforge's own, your leaderboard entries, and
  // RetroAchievements' guides for it. `game` is the page's row for it.
  let { game, hideLocked = false, reading = null, onclose } = $props();
  // The guide being read, in place of the set (`reading`: from the start).
  let guide = $state(untrack(() => reading));

  let detail = $state(null);
  let boards = $state([]);
  let loading = $state(true);
  let error = $state("");

  async function load(fresh) {
    loading = true;
    error = "";
    try {
      [detail, boards] = await invoke("cheevos_game", { game: game.game_id, fresh });
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }
  $effect(() => void load(false));

  const isEarned = (a) => !!earnedAt(a);
  let points = $derived((detail?.achievements ?? []).reduce((n, a) => n + a.points, 0));
  let gotPoints = $derived((detail?.achievements ?? []).filter(isEarned).reduce((n, a) => n + a.points, 0));
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dialog tall" role="dialog" aria-modal="true" aria-labelledby="ra-game-title">
    <header>
      <RaPic path={game.icon} size={64} />
      <div class="head">
        <h2 id="ra-game-title">{game.title}</h2>
        <span class="hint">{game.console}{#if detail?.developer}{" · "}{detail.developer}{/if}{#if detail?.released}{" · "}{detail.released.slice(0, 4)}{/if}</span>
        <span>
          <strong>{game.earned}</strong> of {game.total} achievements ({percent(game.earned, game.total)}%){#if game.earned_hardcore}{" · "}{game.earned_hardcore} hardcore{/if}{#if detail}{" · "}{gotPoints} of {points} points{/if}
          {#if game.award}<span class="award">{awardLabel(game.award)}</span>{/if}
        </span>
        <span class="hint">Played {hours(detail?.playtime ?? game.playtime)} (RetroAchievements){#if game.local_seconds}{" · "}{hours(game.local_seconds)} from romforge{/if}{#if detail?.players}{" · "}{detail.players.toLocaleString()} players{/if}</span>
      </div>
    </header>
    {#if guide}
      <div class="body"><RaGuide {guide} onclose={() => (guide = null)} /></div>
    {:else}
      <div class="body">
        {#if loading && !detail}
          <p class="hint" role="status">Asking RetroAchievements…</p>
        {:else if error}
          <p class="error" role="alert">{error}</p>
        {/if}
        {#if detail}<CheevosSet {detail} {boards} {hideLocked} {loading} />{/if}
      </div>
    {/if}
    <div class="actions">
      {#if !guide}{#each game.guides ?? [] as x (x.page)}<button class="primary" onclick={() => (guide = x)} title="Read RetroAchievements' guide here">{guideLabel(x)}</button>{/each}{/if}
      <button onclick={() => openUrl(`${SITE}/game/${game.game_id}`)}>Open on RetroAchievements</button>
      {#if !guide}<button onclick={() => load(true)} disabled={loading}>{loading ? "Refreshing…" : "Refresh"}</button>{/if}
      <span class="spacer"></span>
      <button onclick={onclose}>Close</button>
    </div>
  </div>
</div>

<style>
  header { display: flex; gap: 0.9rem; align-items: flex-start; margin-bottom: 0.25rem; }
  .head { display: flex; flex-direction: column; gap: 0.15rem; min-width: 0; }
  .head h2 { margin: 0; }
  .award { margin-left: 0.4rem; padding: 0 0.45rem; border-radius: 999px; background: var(--accent); color: var(--accent-text, white); font-size: 0.75rem; font-weight: 700; }
  .error { color: var(--bad); }
  .actions { display: flex; gap: 0.5rem; }
  .spacer { flex: 1; }
</style>
