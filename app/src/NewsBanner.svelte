<script>
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { artSrc } from "./lib.js";
  import { ago } from "./labels.js";

  // Retro news as a thick banner under the scoreboard: the newest
  // headlines of a few trusted retro gaming sites (the core's
  // `news::FEEDS`) scrolling past like a ticker, read at most once an hour
  // unless Refresh asks. It stops while the pointer or focus is on it, and
  // doesn't move at all for reduced motion (it scrolls by hand instead).
  // Each headline opens in the browser. Feeds turns sites on or off; with
  // none on, nothing is fetched.
  let feeds = $state([]);
  let news = $state.raw(null);
  let loading = $state(false);
  let problem = $state("");
  let picking = $state(false);
  let failedPics = $state(new Set());

  let names = $derived(Object.fromEntries(feeds.map((f) => [f.id, f.name])));
  let anyOn = $derived(feeds.some((f) => f.on));
  let items = $derived(news?.items ?? []);
  // About seven seconds a headline, so a long list doesn't race.
  let seconds = $derived(Math.max(30, items.length * 7));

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

<section class="banner" aria-label="Retro news">
  <div class="tag">
    <span class="live">● News</span>
    <span class="tools">
      {#if anyOn}<button onclick={() => load(true)} disabled={loading} title="Read the feeds again">{loading ? "…" : "↻"}</button>{/if}
      <button aria-expanded={picking} onclick={() => (picking = !picking)} title="Pick the sites">Feeds</button>
    </span>
  </div>
  <div class="window">
    {#if problem}
      <p class="note">{problem}</p>
    {:else if !anyOn && feeds.length}
      <p class="note">News is off. Pick a site under Feeds to see its headlines here.</p>
    {:else if !news}
      <p class="note">{loading ? "Reading the feeds…" : ""}</p>
    {:else if !items.length}
      <p class="note">No headlines could be read{news.failed.length ? `: couldn't reach ${news.failed.map(([n]) => n).join(", ")}` : ""}.</p>
    {:else}
      <div class="track" style:--secs="{seconds}s">
        {#each [0, 1] as copy}
          <ul class="run" aria-hidden={copy === 1}>
            {#each items as it (it.link)}
              <li>
                <button class="item" tabindex={copy ? -1 : 0} onclick={() => read(it.link)} title="{it.title}{it.summary ? `\n\n${it.summary}` : ''}">
                  {#if it.image && !failedPics.has(it.image)}
                    <img src={artSrc(it.image)} alt="" loading="lazy" onerror={() => (failedPics = new Set(failedPics).add(it.image))} />
                  {/if}
                  <span class="text">
                    <span class="meta"><span class="source">{names[it.feed] ?? it.feed}</span>{#if it.published}{ago(it.published)}{/if}</span>
                    <span class="title">{it.title}</span>
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        {/each}
      </div>
    {/if}
  </div>
</section>
{#if picking}
  <fieldset class="feeds">
    <legend>Show headlines from</legend>
    {#each feeds as f (f.id)}
      <label><input type="checkbox" checked={f.on} onchange={() => toggle(f.id)} /> <b>{f.name}</b> <span class="muted">{f.about}</span></label>
    {/each}
    <p class="muted">Read straight from each site's own feed, at most once an hour, only while the Dashboard is open. With all of them off, romforge fetches no news.{#if news?.fetched_at}{` Last read ${ago(news.fetched_at)}.`}{/if}</p>
  </fieldset>
{/if}

<style>
  .banner { display: flex; height: 5.4rem; margin-bottom: 0.8rem; overflow: hidden; color: var(--board-text, #f4f1ff); background: repeating-linear-gradient(0deg, #ffffff06 0 1px, transparent 1px 3px), var(--board-bg, #17142a); border: 3px solid #08070c; border-radius: 4px; box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--board-label, #ffd23f) 35%, transparent), 4px 4px 0 #00000033; }
  .tag { flex: none; display: flex; flex-direction: column; justify-content: center; gap: 0.35rem; padding: 0 0.7rem; background: var(--board-label, #ffd23f); color: #120f1c; }
  .live { font: 700 0.82rem var(--dash-title-font, var(--pixel)); letter-spacing: 0.12em; text-transform: uppercase; }
  .tools { display: flex; gap: 0.25rem; }
  .tools button:hover:not(:disabled) { background: #ffffff99; }
  .tools button { padding: 0 0.4rem; font: 700 0.66rem ui-monospace, monospace; letter-spacing: 0.06em; text-transform: uppercase; color: inherit; background: #ffffff55; border: 2px solid currentColor; border-radius: 2px; }
  .window { flex: 1; min-width: 0; display: flex; align-items: center; overflow: hidden; mask-image: linear-gradient(90deg, transparent, #000 2rem, #000 calc(100% - 2rem), transparent); }
  .note { margin: 0 1rem; font-size: 0.85rem; color: color-mix(in srgb, currentColor 75%, transparent); }
  .track { display: flex; width: max-content; }
  .run { display: flex; list-style: none; margin: 0; padding: 0; }
  .run li { flex: none; padding-right: 1.2rem; border-right: 2px dotted color-mix(in srgb, currentColor 25%, transparent); margin-right: 1.2rem; }
  .item { display: flex; align-items: center; gap: 0.6rem; width: 24rem; margin-right: 1.2rem; padding: 0.3rem 0.4rem; border: none; border-radius: 2px; background: none; color: inherit; font: inherit; text-align: left; }
  .item:hover, .item:focus-visible { background: #ffffff14; }
  .item img { flex: none; width: 6rem; height: 3.6rem; object-fit: cover; border: 2px solid #08070c; border-radius: 2px; }
  .text { display: flex; flex-direction: column; gap: 0.15rem; min-width: 0; }
  .title { font-weight: 600; font-size: 0.9rem; line-height: 1.25; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .meta { display: flex; align-items: center; gap: 0.4rem; white-space: nowrap; font-size: 0.7rem; color: color-mix(in srgb, currentColor 70%, transparent); }
  .source { font: 700 0.64rem ui-monospace, monospace; letter-spacing: 0.08em; text-transform: uppercase; color: var(--board-label, #ffd23f); }
  @media (prefers-reduced-motion: no-preference) {
    .track { animation: ticker var(--secs) linear infinite; }
    .window:hover .track, .window:focus-within .track { animation-play-state: paused; }
  }
  @media (prefers-reduced-motion: reduce) {
    .window { overflow-x: auto; mask-image: none; }
    .run[aria-hidden="true"] { display: none; }
  }
  @keyframes ticker { from { transform: translateX(0); } to { transform: translateX(-50%); } }
  .feeds { margin: -0.4rem 0 0.8rem; padding: 0.5rem 0.7rem; display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; background: var(--panel); border: 2px solid color-mix(in srgb, var(--text) 60%, transparent); border-radius: 3px; }
  .feeds legend { padding: 0 0.3rem; font: 700 0.72rem ui-monospace, monospace; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted); }
  .feeds p { margin: 0.3rem 0 0; font-size: 0.75rem; }
  .muted { color: var(--muted); }
</style>
