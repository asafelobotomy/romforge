<script>
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import RaPic from "./RaPic.svelte";
  import { SITE, awardLabel, badge, day, earnedAt, hours, percent } from "./cheevos.js";

  // One game's set: every achievement (earned ones with when, locked ones
  // greyed, hidden when the options say so), the play time the site
  // counted and romforge's own, and your leaderboard entries. `game` is
  // the page's row for it.
  let { game, hideLocked = false, onclose } = $props();

  let detail = $state(null);
  let boards = $state([]);
  let loading = $state(true);
  let error = $state("");
  let filter = $state("all"); // all | earned | locked
  let shown = $state(new Set()); // locked ones shown anyway, by id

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
  let list = $derived((detail?.achievements ?? []).filter((a) => filter === "all" || (filter === "earned") === isEarned(a)));
  let points = $derived((detail?.achievements ?? []).reduce((n, a) => n + a.points, 0));
  let gotPoints = $derived((detail?.achievements ?? []).filter(isEarned).reduce((n, a) => n + a.points, 0));
  const kind = { progression: "Progression", win_condition: "Win condition", missable: "Missable" };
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
    <div class="bar">
      <div class="tabs" role="tablist">
        {#each [["all", "All"], ["earned", "Earned"], ["locked", "Not earned"]] as [k, label]}
          <button role="tab" aria-selected={filter === k} class:active={filter === k} onclick={() => (filter = k)}>{label}</button>
        {/each}
      </div>
    </div>
    <div class="body">
      {#if loading && !detail}
        <p class="hint" role="status">Asking RetroAchievements…</p>
      {:else if error}
        <p class="error" role="alert">{error}</p>
      {/if}
      {#if detail && !detail.achievements.length}<p class="hint">This game has no achievements yet.</p>{/if}
      <ul class="cheevos">
        {#each list as a (a.id)}
          {@const got = isEarned(a)}
          {@const hidden = hideLocked && !got && !shown.has(a.id)}
          <li class:got>
            <RaPic path={badge(a, got)} size={48} />
            <div class="what">
              {#if hidden}
                <strong>Hidden achievement</strong>
                <button class="link" onclick={() => (shown = new Set(shown).add(a.id))}>Show</button>
              {:else}
                <strong>{a.title}</strong>
                <span>{a.description}</span>
              {/if}
              <span class="hint">
                {a.points} points{#if a.kind && kind[a.kind]}{" · "}{kind[a.kind]}{/if}{#if detail.players}{" · "}{percent(a.unlocked_by, detail.players)}% of players{/if}
                {#if got}{" · "}earned {day(earnedAt(a))}{#if a.earned_hardcore_at}{" (hardcore)"}{/if}{/if}
              </span>
            </div>
          </li>
        {/each}
      </ul>
      {#if boards.length}
        <h3>Your leaderboard entries</h3>
        <table>
          <thead><tr><th>Leaderboard</th><th>Your best</th><th>Rank</th><th>When</th></tr></thead>
          <tbody>
            {#each boards as b (b.id)}
              <tr><td><strong>{b.title}</strong><br /><span class="hint">{b.description}</span></td><td>{b.score}</td><td>#{b.rank}</td><td>{day(b.at)}</td></tr>
            {/each}
          </tbody>
        </table>
      {:else if detail && !loading}
        <p class="hint">No leaderboard entries of yours in this game.</p>
      {/if}
    </div>
    <div class="actions">
      <button onclick={() => openUrl(`${SITE}/game/${game.game_id}`)}>Open on RetroAchievements</button>
      <button onclick={() => load(true)} disabled={loading}>{loading ? "Refreshing…" : "Refresh"}</button>
      <span class="spacer"></span>
      <button class="primary" onclick={onclose}>Close</button>
    </div>
  </div>
</div>

<style>
  header { display: flex; gap: 0.9rem; align-items: flex-start; margin-bottom: 0.25rem; }
  .head { display: flex; flex-direction: column; gap: 0.15rem; min-width: 0; }
  .head h2 { margin: 0; }
  .award { margin-left: 0.4rem; padding: 0 0.45rem; border-radius: 999px; background: var(--accent); color: var(--accent-text, white); font-size: 0.75rem; font-weight: 700; }
  .cheevos { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(22rem, 1fr)); gap: 0.4rem; }
  .cheevos li { display: flex; gap: 0.6rem; padding: 0.45rem; border: 1px solid var(--line); border-radius: var(--radius); }
  .cheevos li:not(.got) { opacity: 0.75; }
  .what { display: flex; flex-direction: column; gap: 0.1rem; min-width: 0; }
  .what .hint { font-size: 0.78rem; }
  .link { align-self: flex-start; border: none; background: none; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; font-size: 0.8rem; }
  h3 { font-size: 1rem; margin: 1rem 0 0.4rem; }
  table { width: 100%; border-collapse: collapse; font-size: 0.85rem; }
  th, td { text-align: left; padding: 0.3rem 0.5rem; border-bottom: 1px solid var(--line); vertical-align: top; }
  .error { color: var(--bad); }
  .actions { display: flex; gap: 0.5rem; }
  .spacer { flex: 1; }
</style>
