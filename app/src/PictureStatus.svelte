<script>
  import { invoke } from "@tauri-apps/api/core";
  import { run } from "./jobs.svelte.js";
  import { picture } from "./fullscreen/fsframegen.js";

  // What frame generation (lsfg-vk, Lossless Scaling) or the screen filters
  // (vkBasalt) still need on this computer, under the setting in Emulator
  // Settings; their layer for Flatpaks can be installed from here.
  // `of`: "framegen" or "filter".
  let { of } = $props();
  const what = $derived(picture[of]);
  let status = $state(null);
  let busy = $state(false);
  const load = () => invoke(what.view, { game: null }).then((v) => (status = v.status)).catch(() => {});
  load();

  async function install() {
    busy = true;
    await run(`Installing ${what.layer} for Flatpak emulators…`, what.install);
    await load();
    busy = false;
  }
</script>

{#if status?.ready}
  <p class="hint">Ready: {status.gamescope ? "Steam's Game Mode draws it itself" : what.ready}.</p>
{:else if status}
  <p class="hint">Still needed:</p>
  <ul class="hint">
    {#each status.missing as m}<li>{m}</li>{/each}
  </ul>
  {#if status.can_install}<button onclick={install} disabled={busy}>Install {what.layer} for Flatpak emulators</button>{/if}
{/if}

<style>
  ul { margin: 0 0 0.4rem; padding-left: 1.2rem; }
</style>
