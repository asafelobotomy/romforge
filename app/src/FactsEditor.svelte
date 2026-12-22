<script>
  import { invoke } from "@tauri-apps/api/core";
  import ErrorLine from "./ErrorLine.svelte";
  import { displayTitle } from "./labels.js";

  // A game's facts set by hand (Details → Edit facts…): the year, genre,
  // players, developer, publisher, series and overview. One you set is
  // marked "yours" and Enrich never replaces it; emptied (or with "Let
  // Enrich fill it"), it is Enrich's to fill again. `done`: after a save.
  let { row, detail, open = $bindable(false), done } = $props();
  const FIELDS = [
    ["releaseyear", "Released (year)"],
    ["genre", "Genre"],
    ["users", "Players"],
    ["developer", "Developer"],
    ["publisher", "Publisher"],
    ["franchise", "Series"],
    ["description", "Overview"],
  ];
  const yours = (f) => detail.field_sources?.[f] === "user";
  let draft = $state({});
  let error = $state("");
  let saving = $state(false);
  $effect(() => {
    if (open) {
      draft = Object.fromEntries(FIELDS.map(([f]) => [f, detail.fields?.[f] ?? ""]));
      error = "";
    }
  });
  const changed = (f) => (draft[f] ?? "").trim() !== (detail.fields?.[f] ?? "").trim();

  // Each changed fact is kept as yours; one emptied goes back to Enrich.
  async function save(clear = null) {
    error = "";
    saving = true;
    try {
      for (const [f] of FIELDS) {
        if (clear ? f !== clear : !changed(f)) continue;
        const value = clear ? null : draft[f].trim() || null;
        // Emptying a fact that isn't yours changes nothing: Enrich's stays.
        if (value || yours(f)) await invoke("set_fact", { system: row.system, title: row.title, field: f, value });
      }
      if (!clear) open = false;
      await done?.();
    } catch (e) {
      error = String(e).replace(/^(settings|launch): /, "");
    }
    saving = false;
  }
</script>

{#if open}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && (open = false)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="facts-title">
      <h2 id="facts-title">Facts of {displayTitle(row)}</h2>
      <p class="hint">What you set here is yours: Enrich fills and refreshes the rest and never replaces it. Empty one of yours, or use its button, and Enrich fills it again next time.</p>
      {#each FIELDS as [f, label], i}
        <label class="fact">
          <span class="flabel">{label}{#if yours(f)}<span class="yours"> · yours</span>{/if}</span>
          {#if f === "description"}
            <textarea rows="5" bind:value={draft[f]}></textarea>
          {:else}
            <!-- svelte-ignore a11y_autofocus -->
            <input bind:value={draft[f]} inputmode={f === "releaseyear" ? "numeric" : undefined} maxlength={f === "releaseyear" ? 4 : 200} autofocus={i === 0} />
          {/if}
        </label>
        {#if yours(f)}<button class="back" onclick={() => save(f)} disabled={saving} title="Take your {label.toLowerCase()} away; Enrich fills it again">Let Enrich fill it</button>{/if}
      {/each}
      {#if error}<ErrorLine text={error} />{/if}
      <div class="actions">
        <button onclick={() => (open = false)}>Cancel</button>
        <button class="primary" onclick={() => save()} disabled={saving || !FIELDS.some(([f]) => changed(f))}>Save</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .fact { display: block; margin: 0.5rem 0 0.15rem; }
  .fact input, .fact textarea { width: 100%; box-sizing: border-box; margin: 0.15rem 0 0; font: inherit; }
  .yours { color: var(--accent); font-weight: normal; }
  .back { font-size: 0.8rem; padding: 0.15rem 0.5rem; }
</style>
