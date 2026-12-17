<script>
  import { size } from "./lib.js";
  import { FOLDER_NAMES, count, share } from "./dashboard.js";

  // What the RomForge folder's folders and the cache take, largest first,
  // as block bars, and the drive as a memory meter: blocks used, blocks
  // free.
  let { storage } = $props();

  let folders = $derived(storage.folders.filter((f) => f.bytes > 0));
  let top = $derived(Math.max(1, ...folders.map((f) => f.bytes)));
  let used = $derived(storage.drive_size && storage.drive_free != null ? storage.drive_size - storage.drive_free : null);
  // The meter's 20 blocks, each lit when that much of the drive is used.
  let lit = $derived(used == null ? 0 : Math.round((20 * used) / storage.drive_size));
</script>

<article class="card">
  <h3>Disk space</h3>
  <div class="body">
    {#if used != null}
      <div class="meter" role="meter" aria-valuemin="0" aria-valuemax={storage.drive_size} aria-valuenow={used} aria-label="Drive used">
        {#each { length: 20 } as _, i}<span class:on={i < lit} class:full={lit >= 18}></span>{/each}
      </div>
      <p class="free"><b>{size(storage.drive_free)}</b> free of {size(storage.drive_size)}</p>
    {/if}
    {#if folders.length}
      <ul class="bars">
        {#each folders as f (f.key)}
          <li title="{f.path}: {count(f.files)} files">
            <span class="name">{FOLDER_NAMES[f.key] ?? f.key}</span>
            <span class="track"><span class="blocks" style:width={share(f.bytes, top)}></span></span>
            <span class="val">{size(f.bytes)}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="muted">Nothing in the RomForge folder yet.</p>
    {/if}
  </div>
</article>

<style>
  .muted { color: var(--muted); }
  .meter { display: grid; grid-template-columns: repeat(20, 1fr); gap: 2px; height: 0.9rem; padding: 2px; border: 2px solid color-mix(in srgb, var(--text) 60%, transparent); border-radius: 2px; }
  .meter span { background: color-mix(in srgb, var(--muted) 18%, var(--panel)); }
  .meter span.on { background: var(--accent); }
  .meter span.on.full { background: var(--bad); }
  .free { font-size: 0.78rem; margin: 0.3rem 0 0.6rem; color: var(--muted); }
  .free b { color: var(--text); font-family: ui-monospace, monospace; }
  .bars { list-style: none; margin: 0; padding: 0; }
  .bars li { display: grid; grid-template-columns: 7.5rem 1fr auto; align-items: center; gap: 0.5rem; padding: 0.16rem 0; font-size: 0.8rem; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track { height: 0.7rem; }
  .val { font: 700 0.76rem ui-monospace, monospace; min-width: 4.5rem; text-align: right; }
</style>
