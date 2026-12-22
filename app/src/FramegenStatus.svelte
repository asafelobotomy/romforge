<script>
  import { invoke } from "@tauri-apps/api/core";
  import { run } from "./jobs.svelte.js";

  // What frame generation still needs on this computer (lsfg-vk, its layer
  // for Flatpak emulators, Lossless Scaling), under its setting in Emulator
  // Settings; the layer for Flatpaks can be installed from here.
  let status = $state(null);
  let busy = $state(false);
  const load = () => invoke("framegen_view", { game: null }).then((v) => (status = v.status)).catch(() => {});
  load();

  async function install() {
    busy = true;
    await run("Installing lsfg-vk for Flatpak emulators…", "install_framegen");
    await load();
    busy = false;
  }
</script>

{#if status?.ready}
  <p class="hint">Ready: lsfg-vk and Lossless Scaling are installed.</p>
{:else if status}
  <p class="hint">Still needed:</p>
  <ul class="hint">
    {#each status.missing as m}<li>{m}</li>{/each}
  </ul>
  {#if status.can_install}<button onclick={install} disabled={busy}>Install lsfg-vk for Flatpak emulators</button>{/if}
{/if}

<style>
  ul { margin: 0 0 0.4rem; padding-left: 1.2rem; }
</style>
