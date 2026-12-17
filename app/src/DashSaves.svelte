<script>
  import { size } from "./lib.js";
  import { ago } from "./labels.js";
  import { count } from "./dashboard.js";

  // The Saves page's tabs added up, as a game's tallies.
  let { saves, open } = $props();
</script>

{#if saves.saves + saves.states}
  <div class="pair">
    <p class="tally"><span class="big">×{count(saves.saves)}</span>in-game saves</p>
    <p class="tally"><span class="big">×{count(saves.states)}</span>save states</p>
  </div>
  <p class="line">{count(saves.games)} games on {count(saves.systems)} {saves.systems === 1 ? "platform" : "platforms"} · {size(saves.bytes)}</p>
  <p class="line muted">Last saved {ago(saves.latest)}</p>
{:else}
  <p class="muted">No saves yet. Games started from romforge keep theirs in the RomForge folder.</p>
{/if}
<button class="link" onclick={open}>Open Saves ▸</button>

<style>
  .muted { color: var(--muted); }
  .pair { display: flex; gap: 1.2rem; }
  .tally { margin: 0 0 0.3rem; font-size: 0.82rem; color: var(--muted); }
  .big { display: block; font: 700 1.6rem/1.1 var(--dash-title-font, ui-monospace, monospace); color: var(--text); }
  .line { margin: 0.15rem 0 0; font-size: 0.82rem; }
</style>
