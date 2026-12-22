<script>
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { guideSearches } from "./guides.js";
  import { run } from "./jobs.svelte.js";
  import { displayTitle } from "./labels.js";

  // Where a game's guides may be had: Wikibooks' (free to copy, with
  // credit), downloaded here, and searches of other sites in the browser,
  // whose guides aren't theirs or ours to copy. `ondone(id)`: a guide was
  // downloaded for the game.
  let { row, note = $bindable(""), ondone } = $props();

  let offers = $state([]);
  let busy = $state("");

  $effect(() => {
    const id = row.id;
    offers = [];
    invoke("guide_offers", { rowId: id })
      .then((o) => id === row.id && (offers = o))
      .catch(() => {});
  });

  // A job in the queue: the game may have changed by the time it is done.
  async function take(o) {
    const [id, title] = [row.id, displayTitle(row)];
    busy = o.book;
    const got = await run(`Downloading a guide for ${title}…`, "download_guide", { rowId: id, book: o.book }, { key: `guide:${id}:${o.book}` });
    busy = "";
    if (!got) return;
    note = `${title}: guide downloaded from Wikibooks.`;
    if (row?.id === id) ondone(got.id);
  }
  const searches = $derived(guideSearches(displayTitle(row).split(" (")[0]));
</script>

<div class="finder">
  {#if offers.length}
    <p>Free on Wikibooks:</p>
    <ul class="offers">
      {#each offers as o (o.book)}
        <li>
          <button class="primary" onclick={() => take(o)} disabled={!!busy}>{busy === o.book ? "Downloading…" : "Download"}</button>
          <button class="linkish" onclick={() => openUrl(o.url)} title="Open it on the web">{o.book}</button>
          <span class="hint">{o.covers}</span>
        </li>
      {/each}
    </ul>
  {/if}
  <p class="hint">
    Search in your browser:
    {#each searches as [label, url], i}{i ? " · " : ""}<button class="linkish" onclick={() => openUrl(url)}>{label}</button>{/each}
  </p>
</div>

<style>
  .finder { display: grid; gap: 0.4rem; justify-items: center; padding: 0.3rem 0; }
  .finder p { margin: 0; }
  .offers { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: auto minmax(0, auto) auto; gap: 0.4rem 0.6rem; align-items: center; text-align: left; }
  .offers li { display: contents; }
  .offers .hint { margin: 0; }
  .linkish { border: none; background: none; padding: 0; color: var(--accent); cursor: pointer; font: inherit; text-align: left; }
</style>
