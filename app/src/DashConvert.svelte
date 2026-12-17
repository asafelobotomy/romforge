<script>
  import { size } from "./lib.js";
  import { count, FORMAT_NAMES } from "./dashboard.js";

  // Convert's own plan counted by format, and what it would skip; `plan()`
  // opens that plan. `convert` is null when there is no folder to look in.
  let { convert, plan } = $props();
</script>

{#if !convert}
  <p class="muted">Set a Library or Source folder in Settings to see which disc games could be made smaller.</p>
{:else if !convert.games}
  <p class="cleared">★ All clear ★</p>
  <p class="muted">Every disc game is in its compact format.{#if convert.skipped}{` ${convert.skipped} can't be converted.`}{/if}</p>
{:else}
  <p class="tally"><span class="big">{count(convert.games)}</span>{convert.games === 1 ? "disc" : "discs"} to shrink · {size(convert.bytes)} now</p>
  <ul class="list">
    {#each convert.kinds as k (k.format)}
      <li><span>{FORMAT_NAMES[k.format] ?? k.format}</span><span class="muted">{count(k.games)} · {size(k.bytes)}</span></li>
    {/each}
  </ul>
  {#if convert.skipped}<p class="muted small" title={convert.skipped_why.map(([g, w]) => `${g}: ${w}`).join("\n")}>{convert.skipped} more can't be converted yet.</p>{/if}
  <button class="link" onclick={plan}>Plan Convert ▸</button>
{/if}

<style>
  .muted { color: var(--muted); }
  .small { font-size: 0.78rem; }
  .tally { margin: 0 0 0.3rem; font-size: 0.82rem; color: var(--muted); }
  .big { display: block; font: 700 1.6rem/1.1 var(--dash-title-font, ui-monospace, monospace); color: var(--text); }
  .cleared { margin: 0.2rem 0 0.3rem; font: 700 1rem ui-monospace, monospace; letter-spacing: 0.1em; text-transform: uppercase; color: var(--ok); }
  .list { list-style: none; margin: 0.3rem 0 0; padding: 0; font-size: 0.84rem; }
  .list li { display: flex; justify-content: space-between; gap: 0.5rem; padding: 0.22rem 0; border-bottom: 2px dotted var(--line); }
  .list li:last-child { border-bottom: none; }
</style>
