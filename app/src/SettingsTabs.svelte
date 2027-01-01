<script>
  import { tick } from "svelte";

  // The Settings dialog's tabs, and "Find a setting": what is typed is
  // looked for in every tab's settings (their headings and their text),
  // and a result opens its tab and scrolls to it. The settings are read
  // from the tabs themselves the first time something is typed (each is
  // shown for an instant, unseen), so a new setting is found without
  // being listed anywhere.
  let { tabs, stab = $bindable() } = $props();
  let root;
  let query = $state("");
  let index = $state(null);

  const body = () => root?.closest(".dialog")?.querySelector(".body");
  const heading = (s) => s.querySelector(".flabel")?.textContent.trim() ?? "";

  async function read() {
    const back = stab;
    const found = [];
    for (const [k, label] of tabs) {
      stab = k;
      await tick();
      for (const s of body()?.querySelectorAll(".setting") ?? []) {
        if (heading(s)) found.push({ tab: k, where: label, heading: heading(s), text: s.textContent.replace(/\s+/g, " ").toLowerCase() });
      }
    }
    stab = back;
    await tick();
    index = found;
  }
  $effect(() => void (query.trim() && !index && read()));

  // Every word typed must be there; a heading that holds them comes first.
  let results = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length || !index) return [];
    const hit = index.filter((s) => words.every((w) => s.text.includes(w)));
    const inHeading = (s) => words.every((w) => s.heading.toLowerCase().includes(w));
    return [...hit.filter(inHeading), ...hit.filter((s) => !inHeading(s))].slice(0, 8);
  });

  async function go(r) {
    query = "";
    stab = r.tab;
    await tick();
    const s = [...(body()?.querySelectorAll(".setting") ?? [])].find((x) => heading(x) === r.heading);
    if (!s) return;
    s.scrollIntoView({ block: "start", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
    s.classList.add("found");
    setTimeout(() => s.classList.remove("found"), 2000);
    s.querySelector("input, select, button, textarea")?.focus({ preventScroll: true });
  }
</script>

<div class="bar" bind:this={root}>
  <div class="tabs" role="tablist">
    {#each tabs as [k, label]}
      <button role="tab" aria-selected={stab === k} class:active={stab === k} onclick={() => (stab = k)}>{label}</button>
    {/each}
  </div>
  <input class="find" type="search" placeholder="Find a setting" aria-label="Find a setting" bind:value={query} onkeydown={(e) => e.key === "Enter" && results[0] && (e.preventDefault(), go(results[0]))} />
</div>
{#if query.trim()}
  <ul class="results">
    {#each results as r}
      <li><button onclick={() => go(r)}><strong>{r.heading}</strong> <span class="hint">· {r.where}</span></button></li>
    {:else}
      <li class="hint">{index ? `No setting mentions “${query.trim()}”.` : "Looking…"}</li>
    {/each}
  </ul>
{/if}

<style>
  .bar { display: flex; gap: 0.6rem; align-items: flex-end; }
  .bar .tabs { flex: 1; min-width: 0; }
  .find { flex: none; margin: 0 0 0.5rem; width: 11rem; max-width: 11rem; font-size: 0.85rem; padding: 0.25rem 0.45rem; }
  .results { list-style: none; margin: 0 0 0.5rem; padding: 0.3rem; border: 1px solid var(--line); border-radius: 6px; }
  .results button { display: block; width: 100%; text-align: left; border: 0; background: none; padding: 0.3rem 0.4rem; }
  .results button:hover, .results button:focus-visible { background: var(--hover, rgba(127, 127, 127, 0.15)); }
  :global(.dialog .setting.found) { outline: 2px solid var(--accent); outline-offset: 4px; border-radius: 4px; }
</style>
