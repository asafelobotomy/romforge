<script>
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { artSrc } from "./lib.js";
  import { ago } from "./labels.js";

  // Retro news: the newest headlines of a few trusted retro gaming sites
  // (the core's `news::FEEDS`), read at most once an hour unless Refresh
  // asks. Each opens in the browser. Feeds turns sites on or off; with
  // none on, nothing is fetched.
  let feeds = $state([]);
  let news = $state.raw(null);
  let loading = $state(false);
  let problem = $state("");
  let picking = $state(false);
  let failedPics = $state(new Set());

  let names = $derived(Object.fromEntries(feeds.map((f) => [f.id, f.name])));
  let anyOn = $derived(feeds.some((f) => f.on));

  async function load(refresh = false) {
    loading = true;
    problem = "";
    try {
      news = await invoke("news", { refresh });
    } catch (e) {
      problem = String(e);
    }
    loading = false;
  }

  async function start() {
    try {
      feeds = await invoke("news_feeds");
    } catch (e) {
      problem = String(e);
      return;
    }
    if (feeds.some((f) => f.on)) await load();
  }
  start();

  async function toggle(id) {
    const ids = feeds.filter((f) => (f.id === id ? !f.on : f.on)).map((f) => f.id);
    try {
      feeds = await invoke("set_news_feeds", { ids });
    } catch (e) {
      problem = String(e);
      return;
    }
    if (ids.length) await load();
    else news = null;
  }

  const read = (url) => openUrl(url).catch((e) => (problem = String(e)));
</script>

<article class="card news">
  <div class="cardhead">
    <h3>Retro news</h3>
    <span class="spacer"></span>
    {#if anyOn}
      <button class="small" onclick={() => load(true)} disabled={loading}>{loading ? "Reading…" : "Refresh"}</button>
    {/if}
    <button class="small" aria-expanded={picking} onclick={() => (picking = !picking)}>Feeds…</button>
  </div>

  {#if picking}
    <fieldset class="feeds">
      <legend>Show headlines from</legend>
      {#each feeds as f (f.id)}
        <label><input type="checkbox" checked={f.on} onchange={() => toggle(f.id)} /> <b>{f.name}</b> <span class="muted">{f.about}</span></label>
      {/each}
      <p class="muted small">Read straight from each site's own feed, at most once an hour, only while the Dashboard is open. Turn them all off and romforge fetches no news.</p>
    </fieldset>
  {/if}

  {#if problem}<p class="error">{problem}</p>{/if}
  {#if !anyOn && feeds.length}
    <p class="muted">News is off. Pick a site under Feeds to see its headlines here.</p>
  {:else if !news && loading}
    <p class="muted">Reading the feeds…</p>
  {:else if news}
    {#if news.failed.length}
      <p class="muted small" title={news.failed.map(([n, e]) => `${n}: ${e}`).join("\n")}>Couldn't reach {news.failed.map(([n]) => n).join(", ")} just now; showing what was read before.</p>
    {/if}
    {#if news.items.length}
      <ul class="items">
        {#each news.items as it (it.link)}
          <li>
            <button class="item" onclick={() => read(it.link)} title={`Open on ${names[it.feed] ?? "the site"}: ${it.link}`}>
              {#if it.image && !failedPics.has(it.image)}
                <img src={artSrc(it.image)} alt="" loading="lazy" onerror={() => (failedPics = new Set(failedPics).add(it.image))} />
              {/if}
              <span class="text">
                <span class="title">{it.title}</span>
                {#if it.summary}<span class="summary">{it.summary}</span>{/if}
                <span class="meta">{names[it.feed] ?? it.feed}{#if it.published}{` · ${ago(it.published)}`}{/if}</span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
      <p class="muted small">Last read {ago(news.fetched_at)}.</p>
    {:else}
      <p class="muted">No headlines could be read.</p>
    {/if}
  {/if}
</article>

<style>
  .news { grid-column: 1 / -1; }
  .cardhead { display: flex; align-items: center; gap: 0.4rem; margin-bottom: 0.4rem; }
  .cardhead h3 { margin: 0 !important; }
  .spacer { flex: 1; }
  button.small { font-size: 0.78rem; padding: 0.15rem 0.55rem; }
  .muted { color: var(--muted); }
  .small { font-size: 0.75rem; }
  .error { color: var(--bad); font-size: 0.85rem; }
  .feeds { border: 1px solid var(--line); border-radius: var(--radius-control); margin: 0 0 0.6rem; padding: 0.4rem 0.6rem; display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; }
  .feeds legend { font-size: 0.8rem; color: var(--muted); padding: 0 0.2rem; }
  .feeds p { margin: 0.3rem 0 0; }
  .items { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(21rem, 1fr)); gap: 0.4rem 0.8rem; }
  .item { display: flex; gap: 0.6rem; width: 100%; padding: 0.35rem; border: none; border-radius: var(--radius-control); background: none; text-align: left; font: inherit; color: var(--text); align-items: flex-start; }
  .item:hover { background: var(--accent-bg); }
  .item img { flex: none; width: 6.5rem; aspect-ratio: 16 / 9; object-fit: cover; border-radius: var(--radius-small); background: var(--line); }
  .text { display: flex; flex-direction: column; gap: 0.1rem; min-width: 0; }
  .title { font-weight: 600; font-size: 0.85rem; line-height: 1.25; }
  .summary { font-size: 0.76rem; color: var(--muted); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .meta { font-size: 0.7rem; color: var(--muted); }
</style>
