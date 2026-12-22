<script>
  import { invoke } from "@tauri-apps/api/core";
  import { ask } from "@tauri-apps/plugin-dialog";
  import RaPic from "./RaPic.svelte";
  import CheevosSignIn from "./CheevosSignIn.svelte";
  import CheevosOptions from "./CheevosOptions.svelte";
  import CheevosGames from "./CheevosGames.svelte";
  import CheevosLibrary from "./CheevosLibrary.svelte";
  import CheevosGame from "./CheevosGame.svelte";
  import { awardLabel, badge, day, hours, percent } from "./cheevos.js";

  // The Achievements page (RetroAchievements, milestone 28): your profile
  // and standing, every game you played with its progress and play time,
  // recent unlocks, awards, and the games of your library with
  // achievements left to earn. Read from what the last sync kept; Sync
  // asks the site again. Drawn only while `active`; loads when it becomes so.
  let { active, busy, note = $bindable(""), error = $bindable(""), run, openGame } = $props();

  let o = $state(null); // the overview
  let tab = $state("games");
  let game = $state(null); // the set open
  let reading = $state(null); // the guide open in it, from the start
  const open = (g, guide = null) => ((reading = guide), (game = g));
  let showOptions = $state(false);
  let finishing = $state(false); // adding the missing credential
  let working = $state("");

  export async function load() {
    try {
      o = await invoke("cheevos_overview");
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => void (active && load()));

  async function sync() {
    const r = await run("Syncing your RetroAchievements progress…", "cheevos_sync", {}, { key: "cheevos" });
    if (r) note = `RetroAchievements: ${r.games} games, ${r.fetched} asked for again${r.consoles ? `, ${r.consoles} console lists for your library` : ""}.`;
    await load();
  }
  async function signedIn() {
    finishing = false;
    await load();
    if (o?.account?.web) await sync();
  }
  async function signOut() {
    const ok = await ask("Forget your RetroAchievements account here, and sign RetroArch and the other emulators out? Your progress stays on the site.", { title: "Sign out", kind: "warning" });
    if (!ok) return;
    try {
      await invoke("cheevos_sign_out");
      showOptions = false;
      note = "Signed out of RetroAchievements.";
    } catch (e) {
      error = String(e);
    }
    await load();
  }

  let p = $derived(o?.profile);
  let t = $derived(o?.totals);
  const TABS = [["games", "Games"], ["library", "In your library"], ["recent", "Recent unlocks"], ["awards", "Awards"]];
</script>

{#if active}
  <section class="wide">
    {#if !o}
      <p class="hint" role="status">Loading…</p>
    {:else if !o.account || finishing}
      <CheevosSignIn account={o.account} bind:busy={working} done={signedIn} oncancel={finishing ? () => (finishing = false) : null} />
    {:else}
      <div class="bar">
        <button class="primary" onclick={sync} disabled={!!busy || !o.account.web} title="Ask RetroAchievements for your latest progress">Sync</button>
        <button onclick={() => (showOptions = true)}>Options</button>
        <span class="hint">
          {#if o.synced_at}Synced {new Date(o.synced_at * 1000).toLocaleString()}{:else if o.account.web}Not synced yet{/if}
          {#if !o.options.track}{" · "}Your emulators aren't signed in (Options){/if}
        </span>
      </div>
      {#if !o.account.web || !o.account.emulators}
        <p class="notice">
          {#if !o.account.web}Add your Web API key to see your progress here.{:else}Give your password once so romforge can sign your emulators in; until then your games don't count.{/if}
          <button onclick={() => (finishing = true)}>{o.account.web ? "Sign emulators in" : "Add Web API key"}</button>
        </p>
      {/if}
      {#if p}
        <div class="profile">
          <RaPic path={p.pic} size={72} round />
          <div class="who">
            <h2>{p.user}</h2>
            {#if p.motto}<span class="hint">“{p.motto}”</span>{/if}
            <span class="hint">Member since {day(p.member_since)}{#if p.rank}{" · "}rank #{p.rank.toLocaleString()} of {p.ranked?.toLocaleString()}{/if}{#if p.status}{" · "}{p.status}{/if}</span>
            {#if p.rich_presence}<span class="hint presence">{p.rich_presence}</span>{/if}
          </div>
        </div>
        <div class="tiles">
          <div class="tile"><strong>{p.points.toLocaleString()}</strong><span>hardcore points</span></div>
          <div class="tile"><strong>{p.softcore_points.toLocaleString()}</strong><span>softcore points</span></div>
          <div class="tile"><strong>{p.true_points.toLocaleString()}</strong><span>true points (by rarity)</span></div>
          <div class="tile"><strong>{t.earned.toLocaleString()}</strong><span>of {t.possible.toLocaleString()} achievements ({percent(t.earned, t.possible)}%)</span></div>
          <div class="tile"><strong>{t.games}</strong><span>games · {t.beaten} beaten · {t.mastered} mastered</span></div>
          <div class="tile"><strong>{hours(t.playtime)}</strong><span>played (RetroAchievements){#if t.local_seconds}; {hours(t.local_seconds)} from romforge{/if}</span></div>
          <div class="tile"><strong>{t.library_left.toLocaleString()}</strong><span>to earn in {t.library_sets} games of your library</span></div>
        </div>
      {:else if o.account.web}
        <p class="hint">Sync to fetch your profile and games.</p>
      {/if}
      <div class="tabs" role="tablist">
        {#each TABS as [k, label]}<button role="tab" aria-selected={tab === k} class:active={tab === k} onclick={() => (tab = k)}>{label}</button>{/each}
      </div>
      {#if tab === "games"}
        <CheevosGames games={o.games} {open} />
      {:else if tab === "library"}
        <CheevosLibrary library={o.library} {open} {openGame} />
      {:else if tab === "recent"}
        {#if !o.unlocks.length}<p class="hint">No unlocks yet.</p>{/if}
        <ul class="list">
          {#each o.unlocks as u (u.id + u.at)}
            <li>
              <RaPic path={badge(u, true)} size={44} />
              <span class="what"><strong>{u.title}</strong> <span class="hint">· {u.game_title}</span><br /><span>{u.description}</span></span>
              <span class="hint">{u.points} points{#if u.hardcore}{" · "}hardcore{/if}<br />{day(u.at)}</span>
            </li>
          {/each}
        </ul>
      {:else}
        {#if !o.awards.length}<p class="hint">No awards yet: beat or master a game.</p>{/if}
        <ul class="list">
          {#each o.awards as a (a.at + a.game_id + a.kind)}
            <li>
              <RaPic path={a.icon} size={44} />
              <span class="what"><strong>{a.title}</strong> <span class="hint">· {a.console}</span><br /><span>{a.kind === "Mastery/Completion" ? (a.hardcore ? awardLabel("mastered") : awardLabel("completed")) : a.kind}{#if a.hardcore && a.kind === "Game Beaten"}{" (hardcore)"}{/if}</span></span>
              <span class="hint">{day(a.at)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  </section>
  {#if game}<CheevosGame {game} {reading} hideLocked={o.options.hide_locked} onclose={() => ((game = null), load())} />{/if}
  {#if showOptions}<CheevosOptions bind:options={o.options} tracking={o.tracking} onclose={() => (showOptions = false)} {signOut} />{/if}
{/if}

<style>
  .profile { display: flex; gap: 1rem; align-items: center; margin: 0.25rem 0 0.75rem; }
  .who { display: flex; flex-direction: column; gap: 0.1rem; }
  .who h2 { margin: 0; font-size: 1.3rem; }
  .presence { font-style: italic; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr)); gap: 0.5rem; margin-bottom: 0.5rem; }
  .tile { display: flex; flex-direction: column; padding: 0.55rem 0.75rem; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel); }
  .tile strong { font-size: 1.25rem; }
  .tile span { color: var(--muted); font-size: 0.8rem; }
  .notice { display: flex; gap: 0.75rem; align-items: center; padding: 0.5rem 0.75rem; border: 1px solid var(--line); border-left: 4px solid var(--accent); border-radius: var(--radius); }
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.3rem; }
  .list li { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 0.75rem; align-items: center; padding: 0.4rem 0.6rem; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel); }
  .list .hint { font-size: 0.8rem; }
  .list li > .hint { text-align: right; }
</style>
