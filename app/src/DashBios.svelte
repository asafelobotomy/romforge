<script>
  import { BIOS_STATES, count, plain, share } from "./dashboard.js";

  // Which platforms can start their games as far as BIOS files go: one bar
  // split by state (worst first), then the platforms of each state.
  let { bios, open } = $props();

  let groups = $derived(
    BIOS_STATES.map(([state, label, tone]) => ({ state, label, tone, items: (bios ?? []).filter((p) => p.state === state) })).filter((g) => g.items.length),
  );
  let total = $derived(bios?.length ?? 0);
</script>

<article class="card">
  <h3>BIOS by platform</h3>
  {#if !bios}
    <p class="muted">Not checked yet: the BIOS page fetches the list of the files each emulator needs.</p>
  {:else if !total}
    <p class="muted">No platforms yet.</p>
  {:else}
    <div class="stack" role="img" aria-label={groups.map((g) => `${g.items.length} ${g.label}`).join(", ")}>
      {#each groups as g (g.state)}
        <span class="seg {g.tone}" style:width={share(g.items.length, total)} title="{g.label}: {g.items.length}"></span>
      {/each}
    </div>
    {#each groups as g (g.state)}
      <div class="group">
        <p class="label"><span class="dot {g.tone}" aria-hidden="true">{g.tone === "bad" ? "✕" : g.tone === "ok" ? "✓" : "–"}</span>{g.label} <span class="muted">{count(g.items.length)}</span></p>
        <p class="names">
          {#each g.items as p, i (p.system)}<span title={p.emulator ? `${p.name}: ${p.emulator}` : p.name}>{plain(p.name)}</span>{#if i < g.items.length - 1}{", "}{/if}{/each}
        </p>
      </div>
    {/each}
  {/if}
  <button class="link" onclick={open}>Open BIOS</button>
</article>

<style>
  .muted { color: var(--muted); }
  .stack { display: flex; gap: 2px; height: 0.8rem; margin-bottom: 0.5rem; }
  .seg { display: block; height: 100%; }
  .seg:first-child { border-radius: 4px 0 0 4px; }
  .seg:last-child { border-radius: 0 4px 4px 0; }
  .seg:only-child { border-radius: 4px; }
  .seg.bad { background: var(--bad); }
  .seg.ok { background: var(--ok); }
  .seg.muted { background: color-mix(in srgb, var(--muted) 45%, var(--panel)); }
  .group { margin-bottom: 0.35rem; font-size: 0.8rem; }
  .label { margin: 0; font-weight: 600; display: flex; align-items: center; gap: 0.35rem; }
  .label .muted { font-weight: 400; }
  .dot { display: inline-grid; place-items: center; width: 1rem; height: 1rem; border-radius: 50%; font-size: 0.65rem; color: #fff; background: color-mix(in srgb, var(--muted) 70%, var(--panel)); }
  .dot.bad { background: var(--bad); }
  .dot.ok { background: var(--ok); }
  .names { margin: 0.1rem 0 0 1.35rem; color: var(--muted); line-height: 1.35; }
</style>
