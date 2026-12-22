<script>
  import RaPic from "./RaPic.svelte";
  import { hours, percent } from "./cheevos.js";

  // The games of your library that have achievements, and what is left
  // to earn in each: found by RetroAchievements' own hashes for
  // cartridges, by Wikidata for the rest. `open(game)`: its set,
  // `open(game, guide)`: a guide for it;
  // `openGame(rowId)`: the game in the library.
  let { library, open, openGame } = $props();

  let only = $state("all"); // all | new | started | done
  let filter = $state("");
  const KEEP = {
    all: () => true,
    new: (g) => g.earned === 0,
    started: (g) => g.earned > 0 && g.earned < g.set.achievements,
    guide: (g) => g.guides?.length,
    done: (g) => g.set.achievements > 0 && g.earned >= g.set.achievements,
  };
  let rows = $derived(
    library
      .filter((g) => KEEP[only](g) && (!filter || g.title.toLowerCase().includes(filter.toLowerCase())))
      .toSorted((a, b) => b.set.achievements - b.earned - (a.set.achievements - a.earned) || a.title.localeCompare(b.title)),
  );
  // The page's game row for a library game.
  const asGame = (g) => ({ game_id: g.set.game_id, title: g.set.title || g.title, icon: g.set.icon, console: g.system, total: g.set.achievements, earned: g.earned, earned_hardcore: 0, local_seconds: g.local_seconds, guides: g.guides });
</script>

<div class="bar">
  <input type="search" placeholder="Filter by title" aria-label="Filter library games" bind:value={filter} />
  <select aria-label="Show" bind:value={only}>
    <option value="all">All with achievements</option>
    <option value="new">Not started</option>
    <option value="started">Started</option>
    <option value="done">Every achievement earned</option>
    <option value="guide">With a guide</option>
  </select>
</div>
{#if !library.length}
  <p class="hint">
    None found yet. Sync looks your cartridge games up by RetroAchievements' own hashes; disc games are found once Enrich has
    matched them on Wikidata.
  </p>
{/if}
<ul class="games">
  {#each rows as g (g.row_id)}
    {@const left = Math.max(0, g.set.achievements - g.earned)}
    <li>
      <RaPic path={g.set.icon} size={40} />
      <span class="name">
        <strong>{g.title}</strong>
        <span class="hint">{g.system} · {g.via === "hash" ? "your file is one RetroAchievements knows" : "matched on Wikidata"}{#if g.local_seconds}{" · "}played {hours(g.local_seconds)}{/if}</span>
      </span>
      <span class="hint count">
        {#if g.set.achievements}
          {#if left}<strong>{left}</strong> to earn of {g.set.achievements}{:else}All {g.set.achievements} earned{/if}
          · {percent(g.earned, g.set.achievements)}%{#if g.set.points}{" · "}{g.set.points} points{/if}
        {:else}Set size unknown until synced{/if}
      </span>
      <span class="acts">
        {#if g.guides?.length}<button onclick={() => open(asGame(g), g.guides[0])} title="Read RetroAchievements' guide: {g.guides[0].label}" aria-label="Guide for {g.title}">Guide</button>{/if}
        <button onclick={() => open(asGame(g))}>Achievements</button>
        <button onclick={() => openGame(g.row_id)} title="Show it in the library">Library</button>
      </span>
    </li>
  {/each}
</ul>

<style>
  .games { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.3rem; }
  .games li { display: grid; grid-template-columns: auto minmax(0, 1fr) minmax(10rem, 16rem) auto; gap: 0.75rem; align-items: center; padding: 0.4rem 0.6rem; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel); }
  .name { display: flex; flex-direction: column; min-width: 0; }
  .name strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count { font-size: 0.82rem; }
  .acts { display: flex; gap: 0.3rem; }
  .hint { font-size: 0.8rem; }
  @media (max-width: 720px) {
    .games li { grid-template-columns: auto minmax(0, 1fr); }
    .count, .acts { grid-column: 2; }
  }
</style>
