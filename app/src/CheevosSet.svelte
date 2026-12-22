<script>
  import RaPic from "./RaPic.svelte";
  import { badge, day, earnedAt, percent } from "./cheevos.js";

  // A game's achievements: earned ones with when, locked ones greyed
  // (hidden when the options say so), and your leaderboard entries. In
  // the Achievements page's dialog and a game's Achievements tab.
  let { detail, boards = [], hideLocked = false, loading = false } = $props();

  let filter = $state("all"); // all | earned | locked
  let shown = $state(new Set()); // locked ones shown anyway, by id

  const isEarned = (a) => !!earnedAt(a);
  let all = $derived(detail?.achievements ?? []);
  let earned = $derived(all.filter(isEarned).length);
  let list = $derived(all.filter((a) => filter === "all" || (filter === "earned") === isEarned(a)));
  const kind = { progression: "Progression", win_condition: "Win condition", missable: "Missable" };
</script>

{#if detail && !all.length}
  <p class="hint">This game has no achievements yet.</p>
{:else if detail}
  <div class="bar" role="group" aria-label="Which achievements">
    {#each [["all", "All", all.length], ["earned", "Unlocked", earned], ["locked", "Locked", all.length - earned]] as [k, label, n]}
      <button aria-pressed={filter === k} class:active={filter === k} onclick={() => (filter = k)}>{label} ({n})</button>
    {/each}
  </div>
  {#if !list.length}<p class="hint">{filter === "earned" ? "None unlocked yet." : "None left: you have them all."}</p>{/if}
{/if}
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
          {#if got}{" · "}unlocked {day(earnedAt(a))}{#if a.earned_hardcore_at}{" (hardcore)"}{/if}{:else}{" · "}locked{/if}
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

<style>
  .bar { display: flex; flex-wrap: wrap; gap: 0.3rem; margin: 0.25rem 0 0.6rem; }
  .bar .active { background: var(--accent-bg); border-color: var(--accent); }
  .cheevos { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(min(22rem, 100%), 1fr)); gap: 0.4rem; text-align: left; }
  .cheevos li { display: flex; gap: 0.6rem; padding: 0.45rem; border: 1px solid var(--line); border-radius: var(--radius); }
  .cheevos li:not(.got) { opacity: 0.75; }
  .what { display: flex; flex-direction: column; gap: 0.1rem; min-width: 0; }
  .what .hint { font-size: 0.78rem; }
  .link { align-self: flex-start; border: none; background: none; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; font-size: 0.8rem; }
  h3 { font-size: 1rem; margin: 1rem 0 0.4rem; }
  table { width: 100%; border-collapse: collapse; font-size: 0.85rem; }
  th, td { text-align: left; padding: 0.3rem 0.5rem; border-bottom: 1px solid var(--line); vertical-align: top; }
</style>
