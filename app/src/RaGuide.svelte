<script>
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { tick } from "svelte";
  import GuideText from "./GuideText.svelte";
  import { guidePicture } from "./cheevos.js";
  import { pageTitle, wikiLink } from "./guides.js";
  import { run } from "./jobs.svelte.js";

  // A guide of RetroAchievements' wiki, read in romforge: fetched when
  // opened, its links to other pages of the wiki followed here (Back
  // returns), its authors' credits as they wrote them. Save offline keeps
  // every picture too. `onclose`: back to where it was opened from.
  let { guide, onclose, closeLabel = "Back to achievements" } = $props();

  let trail = $state([]); // the pages before this one: { page, place }
  let shown = $state(null); // the page as the core gives it
  let error = $state("");
  let loading = $state(false);
  let saving = $state(false);
  let saved = $state("");
  let pictures = [];
  let place = 0;
  let from = $state(0); // where the page shown starts
  let reader = $state(null);
  let asked = 0;

  async function load(page, { fresh = false, at = 0, anchor = "" } = {}) {
    const mine = ++asked;
    loading = true;
    error = saved = "";
    try {
      const p = await invoke("cheevos_guide_page", { page, fresh });
      if (mine !== asked) return false;
      from = place = at;
      shown = p;
      await tick();
      if (anchor) requestAnimationFrame(() => reader?.goTo(anchor));
      return true;
    } catch (e) {
      if (mine === asked) error = String(e);
      return false;
    } finally {
      if (mine === asked) loading = false;
    }
  }
  $effect(() => {
    trail = [];
    shown = null;
    load(guide.page);
  });

  function follow(href) {
    const to = wikiLink(href);
    if (!to) return false;
    if (to.page === shown.page) return reader.goTo(to.anchor), true;
    const here = { page: shown.page, place };
    load(to.page, { anchor: to.anchor }).then((ok) => ok && trail.push(here));
    return true;
  }
  function back() {
    const last = trail.at(-1);
    if (!last) return onclose();
    load(last.page, { at: last.place }).then((ok) => ok && trail.pop());
  }
  async function save() {
    const page = shown.page;
    saving = true;
    const r = await run(`Saving ${pageTitle(page)}…`, "cheevos_save_guide", { page, pictures }, { key: `guide:${page}` });
    saving = false;
    if (!r || shown?.page !== page) return;
    shown.saved = true;
    saved = r.missing ? `Saved, without ${r.missing} picture${r.missing > 1 ? "s" : ""} that couldn't be had.` : "Saved: it opens without the internet.";
  }
</script>

<section class="guide">
  <div class="bar">
    <button onclick={back} data-pad-back>← {trail.length ? "Back" : closeLabel}</button>
    <strong class="name">{pageTitle(shown?.page ?? guide.page)}</strong>
    {#if shown}
      <button onclick={save} disabled={saving || loading} title="Keep the guide and its pictures to read without the internet">{saving ? "Saving…" : shown.saved ? "Saved offline ✓" : "Save offline"}</button>
      <button onclick={() => load(shown.page, { fresh: true, at: place })} disabled={loading || saving} title="Fetch the guide as it is now">Refresh</button>
      <button onclick={() => openUrl(shown.url)}>Open on the web</button>
    {/if}
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if shown}
    <div class="read">
      {#key shown}<GuideText bind:this={reader} text={shown.text} kind="markdown" place={from} onplace={(p) => (place = p)} picture={guidePicture} {follow} onpictures={(p) => (pictures = p)} />{/key}
    </div>
    <p class="hint" role="status">
      {saved}{#if shown.offline}The wiki couldn't be reached: this is the copy kept earlier.{/if}
      From RetroAchievements' guides wiki, written by its members; the guide names its authors.
    </p>
  {:else if loading}
    <p class="hint" role="status">Fetching the guide…</p>
  {/if}
</section>

<style>
  .guide { display: flex; flex-direction: column; min-height: 0; height: 100%; }
  .bar { display: flex; align-items: center; flex-wrap: wrap; gap: 0.5rem; }
  .name { flex: 1 1 10rem; min-width: 0; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .read { flex: 1; min-height: 0; }
  .hint { margin: 0.3rem 0 0; }
  .error { color: var(--bad); }
</style>
