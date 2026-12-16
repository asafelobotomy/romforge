<script>
  import { openUrl } from "@tauri-apps/plugin-opener";

  // Details' Links tab: the game's own pages where Wikidata has their IDs,
  // searches where not.
  let { detail, error = $bindable() } = $props();

  const STORE = { steam: "Steam", gog: "GOG" };
  const KIND = { original: "", remake: "remake", remaster: "remaster", edition: "edition", version: "new version" };
  // "Resident Evil 2 (remake, 2019)"; the game itself by its title alone.
  function storeLabel(l) {
    const what = [KIND[l.kind] ?? l.kind, l.kind === "original" ? null : l.year].filter(Boolean).join(", ");
    return what ? `${l.title} (${what})` : l.title;
  }
  function go(e, url) {
    e.preventDefault();
    openUrl(url).catch((err) => (error = String(err)));
  }
</script>

{#if detail.stores?.length}
  <section class="group">
    <h3>On PC</h3>
    <p class="hint">Where this game, or a remake, remaster or edition of it, is sold today (from Wikidata).</p>
    <ul class="links">
      {#each detail.stores as l}
        <li>
          <a href={l.url} onclick={(e) => go(e, l.url)}>{storeLabel(l)}</a>
          <span class="hint host">{STORE[l.store] ?? l.store}</span>
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if detail.links.length}
  {#each [[true, "Game pages", "This game's own page, from the IDs Wikidata keeps."], [false, "Searches", "No ID known yet: these search the site for the title."]] as [direct, heading, hint]}
    {@const ls = detail.links.filter((l) => l.direct === direct)}
    {#if ls.length}
      <section class="group">
        <h3>{heading}</h3>
        <p class="hint">{hint}</p>
        <ul class="links">
          {#each ls as l}
            <li>
              <a href={l.url} onclick={(e) => go(e, l.url)}>{l.label}</a>
              <span class="hint host">{new URL(l.url).host}</span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/each}
{:else}
  <p class="hint">Identify this file first to get links.</p>
{/if}

<style>
  .links { list-style: none; padding: 0; margin: 0; }
  .links li { display: flex; gap: 0.6rem; align-items: baseline; justify-content: center; padding: 0.25rem 0; }
  .links a { color: var(--accent); min-width: 9rem; }
  .links .host { font-size: 0.8rem; }
</style>
