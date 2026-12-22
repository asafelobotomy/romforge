<script>
  import { invoke } from "@tauri-apps/api/core";
  import { artSrc, thumbSrc } from "./lib.js";
  import { ui } from "./ui.svelte.js";

  // Details: the screenshots you took of the game (RetroArch's, kept in
  // Screenshots/<system>/), newest first; one opens at full size.
  let { row } = $props();
  let shots = $state([]);
  $effect(() => {
    const id = row.id;
    shots = [];
    if (!row.system) return;
    invoke("game_screenshots", { id }).then((s) => row.id === id && (shots = s)).catch(() => {});
  });
  const when = (path) => path.match(/-(\d\d)(\d\d)(\d\d)-(\d\d)(\d\d)\d\d\.\w+$/)?.slice(1).reduce((s, v, i) => s + ["20", "-", "-", " ", ":"][i] + v, "") ?? "";
</script>

{#if shots.length}
  <h3>Your screenshots <span class="hint">· {shots.length}</span></h3>
  <div class="yours">
    {#each shots as s (s)}
      <button class="shot" onclick={() => (ui.viewer = { kind: "shot", src: artSrc(s) })} title="{when(s) || 'Your screenshot'} — click for full size">
        <img src={thumbSrc(s, 120)} alt="Screenshot of {row.title}{when(s) ? `, ${when(s)}` : ''}" loading="lazy" />
      </button>
    {/each}
  </div>
{/if}

<style>
  .yours { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .yours .shot { padding: 0; border: 1px solid var(--line); border-radius: 4px; background: #0002; line-height: 0; overflow: hidden; }
  .yours img { height: 7.5rem; width: auto; display: block; }
</style>
