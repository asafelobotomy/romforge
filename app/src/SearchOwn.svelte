<script>
  // Search's way out when no result is the game: a title of your own, or a
  // translation or hack of the DAT game picked in the results, what you type
  // then being its tag. `platform`: one is picked (a title needs one).
  let { chosen, platform, busy, take } = $props();
  let as = $state("own");
  let text = $state("");
  const base = $derived(chosen?.scraper === "dat" ? chosen : null);
  const own = $derived(as === "own" || !base);

  function use() {
    const title = text.trim();
    if (!own) return take({ ...base, derived: { relation: as, base: base.title, tag: title || null } });
    if (title && platform) take({ scraper: "dat", id: title, title, system: platform, year: null, score: 1, description: null });
  }
</script>

<div class="own">
  <label for="own">Not listed?</label>
  <select value={own ? "own" : as} onchange={(e) => (as = e.currentTarget.value)} aria-label="Name it as">
    <option value="own">My own title</option>
    <option value="translation" disabled={!base}>A translation of the picked game</option>
    <option value="hack" disabled={!base}>A hack of the picked game</option>
  </select>
  <input id="own" bind:value={text} placeholder={own ? "Type its title" : "What it says (e.g. English v1.1), optional"} onkeydown={(e) => e.key === "Enter" && !busy && use()} />
  <button onclick={use} disabled={!!busy || (own && (!text.trim() || !platform))}>{own ? "Use my title" : `Use as a ${as}`}</button>
  {#if own && text.trim() && !platform}<span class="hint need">Pick its platform above first.</span>{/if}
</div>

<style>
  .own { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; padding: 0.6rem 0; }
  .own label { font-size: 0.9rem; font-weight: 600; }
  .own input { flex: 1; min-width: 12rem; }
  .need { flex-basis: 100%; }
</style>
