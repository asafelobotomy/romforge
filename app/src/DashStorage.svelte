<script>
  import { size } from "./lib.js";
  import { FOLDER_NAMES, count, share } from "./dashboard.js";

  // What the RomForge folder's folders and the cache take, largest first,
  // and how full their drive is.
  let { storage } = $props();

  let folders = $derived(storage.folders.filter((f) => f.bytes > 0));
  let top = $derived(Math.max(1, ...folders.map((f) => f.bytes)));
  let used = $derived(storage.drive_size && storage.drive_free != null ? storage.drive_size - storage.drive_free : null);
</script>

<article class="card">
  <h3>Storage</h3>
  {#if used != null}
    <div class="drive">
      <div class="meter" role="meter" aria-valuemin="0" aria-valuemax={storage.drive_size} aria-valuenow={used} aria-label="Drive used">
        <span class="used" style:width={share(used, storage.drive_size)}></span>
      </div>
      <p class="small"><b>{size(storage.drive_free)}</b> free of {size(storage.drive_size)} on the RomForge folder's drive</p>
    </div>
  {/if}
  {#if folders.length}
    <ul class="bars">
      {#each folders as f (f.key)}
        <li title="{f.path}: {count(f.files)} files">
          <span class="name">{FOLDER_NAMES[f.key] ?? f.key}</span>
          <span class="track"><span class="fill" style:width={share(f.bytes, top)}></span></span>
          <span class="val">{size(f.bytes)}</span>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted">Nothing in the RomForge folder yet.</p>
  {/if}
</article>

<style>
  .muted { color: var(--muted); }
  .small { font-size: 0.78rem; margin: 0.25rem 0 0.6rem; color: var(--muted); }
  .small b { color: var(--text); }
  .meter { height: 0.6rem; border-radius: 4px; background: color-mix(in srgb, var(--muted) 25%, var(--panel)); overflow: hidden; }
  .used { display: block; height: 100%; background: var(--accent); border-radius: 0 4px 4px 0; }
  .bars { list-style: none; margin: 0; padding: 0; }
  .bars li { display: grid; grid-template-columns: 7.5rem 1fr auto; align-items: center; gap: 0.5rem; padding: 0.18rem 0; font-size: 0.8rem; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track { height: 0.6rem; }
  .fill { display: block; height: 100%; background: var(--accent); border-radius: 0 4px 4px 0; }
  .val { font-variant-numeric: tabular-nums; color: var(--muted); min-width: 4.5rem; text-align: right; }
</style>
