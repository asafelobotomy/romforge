<script>
  import RaPic from "./RaPic.svelte";
  import { awardLabel, day, hours, percent } from "./cheevos.js";

  // Every game you have played on RetroAchievements: progress, award,
  // play time (the site's and romforge's) and when you last played it.
  // `open(game)`: its set.
  let { games, open } = $props();

  let filter = $state("");
  let sort = $state("recent"); // recent | progress | title | time
  let only = $state("all"); // all | started | mastered | beaten | unfinished

  const KEEP = {
    all: () => true,
    unfinished: (g) => g.total > 0 && g.earned < g.total,
    mastered: (g) => g.award === "mastered" || g.award === "completed",
    beaten: (g) => g.award?.startsWith("beaten"),
  };
  const ORDER = {
    recent: () => 0,
    progress: (a, b) => percent(b.earned, b.total) - percent(a.earned, a.total),
    title: (a, b) => a.title.localeCompare(b.title),
    time: (a, b) => (b.playtime ?? 0) + b.local_seconds - ((a.playtime ?? 0) + a.local_seconds),
  };
  let rows = $derived(
    games
      .filter((g) => KEEP[only](g) && (!filter || `${g.title} ${g.console}`.toLowerCase().includes(filter.toLowerCase())))
      .toSorted(ORDER[sort]),
  );
</script>

<div class="bar">
  <input type="search" placeholder="Filter by title or console" aria-label="Filter games" bind:value={filter} />
  <select aria-label="Show" bind:value={only}>
    <option value="all">All games</option>
    <option value="unfinished">Not finished</option>
    <option value="beaten">Beaten</option>
    <option value="mastered">Mastered</option>
  </select>
  <select aria-label="Sort by" bind:value={sort}>
    <option value="recent">Last played</option>
    <option value="progress">Progress</option>
    <option value="time">Play time</option>
    <option value="title">Title</option>
  </select>
</div>
{#if !rows.length}
  <p class="hint">{games.length ? "No game fits the filter." : "No games yet: play one from romforge with your emulators signed in, then sync."}</p>
{/if}
<ul class="games">
  {#each rows as g (g.game_id)}
    <li>
      <button onclick={() => open(g)} title="Every achievement of {g.title}, and your leaderboard entries">
        <RaPic path={g.icon} size={44} />
        <span class="name"><strong>{g.title}</strong><span class="hint">{g.console}{#if g.row_id}{" · "}in your library{/if}</span></span>
        <span class="progress" title="{g.earned} of {g.total} achievements">
          <span class="meter"><span style:width="{percent(g.earned, g.total)}%"></span></span>
          <span class="hint">{g.earned} / {g.total}{#if g.award}{" · "}<strong>{awardLabel(g.award)}</strong>{/if}</span>
        </span>
        <span class="time hint">
          {hours((g.playtime ?? 0) || g.local_seconds)}
          <br />{day(g.last_played ?? g.last_unlock)}
        </span>
      </button>
    </li>
  {/each}
</ul>

<style>
  .games { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.3rem; }
  .games button { width: 100%; display: grid; grid-template-columns: auto minmax(0, 1fr) minmax(8rem, 14rem) 6.5rem; gap: 0.75rem; align-items: center; text-align: left; padding: 0.4rem 0.6rem; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel); font: inherit; color: inherit; cursor: pointer; }
  .games button:hover, .games button:focus-visible { background: var(--accent-bg); }
  .name { display: flex; flex-direction: column; min-width: 0; }
  .name strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .progress { display: flex; flex-direction: column; gap: 0.2rem; }
  .meter { height: 0.45rem; border-radius: 999px; background: var(--accent-bg); overflow: hidden; }
  .meter > span { display: block; height: 100%; background: var(--accent); }
  .time { text-align: right; font-size: 0.8rem; }
  .hint { font-size: 0.8rem; }
  @media (max-width: 720px) {
    .games button { grid-template-columns: auto minmax(0, 1fr); }
    .progress, .time { grid-column: 2; text-align: left; }
  }
</style>
