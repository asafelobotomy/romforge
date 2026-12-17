<script>
  import { BIOS_STATES, count, plain } from "./dashboard.js";

  // Which platforms can start their games as far as BIOS files go: a tile
  // per platform, like a row of cartridge slots, marked and coloured by
  // its state (worst first), and a key with each state's count.
  let { bios, open } = $props();

  const order = Object.fromEntries(BIOS_STATES.map(([s], i) => [s, i]));
  const info = Object.fromEntries(BIOS_STATES.map(([s, label, tone, mark]) => [s, { label, tone, mark }]));
  let tiles = $derived([...(bios ?? [])].sort((a, b) => order[a.state] - order[b.state] || a.name.localeCompare(b.name)));
  let counts = $derived(BIOS_STATES.map(([s, label, tone, mark]) => ({ s, label, tone, mark, n: tiles.filter((p) => p.state === s).length })).filter((c) => c.n));
</script>

<article class="card">
  <h3>BIOS check</h3>
  <div class="body">
    {#if !bios}
      <p class="muted">Not checked yet: the BIOS page fetches the list of the files each emulator needs.</p>
    {:else if !tiles.length}
      <p class="muted">No platforms yet.</p>
    {:else}
      <ul class="slots">
        {#each tiles as p (p.system)}
          {@const i = info[p.state]}
          <li class="slot {i.tone}" title="{plain(p.name)}: {i.label}{p.emulator ? ` (${p.emulator})` : ''}">
            <span class="mark" aria-hidden="true">{i.mark}</span><span class="short">{p.short}</span>
            <span class="sr">{plain(p.name)}: {i.label}</span>
          </li>
        {/each}
      </ul>
      <ul class="key">
        {#each counts as c (c.s)}
          <li class={c.tone}><span class="mark" aria-hidden="true">{c.mark}</span>{c.label} <b>{count(c.n)}</b></li>
        {/each}
      </ul>
    {/if}
    <button class="link" onclick={open}>Open BIOS ▸</button>
  </div>
</article>

<style>
  .muted { color: var(--muted); }
  .slots { list-style: none; margin: 0 0 0.6rem; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(4.6rem, 1fr)); gap: 0.35rem; }
  .slot { display: flex; align-items: center; gap: 0.3rem; padding: 0.25rem 0.35rem; border: 2px solid color-mix(in srgb, var(--text) 60%, transparent); border-radius: 2px; background: color-mix(in srgb, var(--muted) 14%, var(--panel)); font: 700 0.7rem ui-monospace, monospace; overflow: hidden; }
  .slot .short { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .slot.bad { background: var(--bad); border-color: color-mix(in srgb, var(--bad) 60%, #000); color: #fff; }
  .slot.ok { background: var(--ok); border-color: color-mix(in srgb, var(--ok) 60%, #000); color: #fff; }
  .slot.muted { color: var(--muted); }
  .mark { display: inline-block; width: 0.9rem; text-align: center; font-weight: 700; flex: none; }
  .key { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 0.2rem 0.9rem; font-size: 0.76rem; color: var(--muted); }
  .key .bad { color: var(--bad); }
  .key .ok { color: var(--ok); }
  .key b { color: var(--text); font-family: ui-monospace, monospace; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
</style>
