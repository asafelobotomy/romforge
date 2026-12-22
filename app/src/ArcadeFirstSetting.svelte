<script>
  import Changed from "./Changed.svelte";
  // Settings, Rename & Cleanup tab: which arcade system Import puts a set
  // in when several arcade systems' DATs verify it.
  let { draft = $bindable(), systems = [] } = $props();
</script>

<section class="setting">
  <Changed bind:draft keys={["arcade_first"]} text={systems[0]?.[1] ?? "Arcade"} />
  <label for="arcade-first">Arcade sets that fit several systems</label>
  <select id="arcade-first" bind:value={draft.arcade_first}>
    <option value="">{systems[0]?.[1] ?? "Arcade"} (the default)</option>
    {#each systems.slice(1) as [key, name]}<option value={key}>{name}</option>{/each}
  </select>
  <p class="hint">A set your MAME and MAME 2003-Plus (or FBNeo) DATs both verify is imported once, into this system's folder; the other lists it from there. Pick a game's row in the other system to import it there instead.</p>
</section>
