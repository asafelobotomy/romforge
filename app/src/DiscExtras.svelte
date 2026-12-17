<script>
  import { ask } from "@tauri-apps/plugin-dialog";

  // Redump's extras for verified discs (the CLI's `dat extras`): cue and
  // GDI sheets, LibCrypt SBI files and PS3 disc keys, listed first, then
  // written beside the games as one batch Undo takes away.
  let { busy, run, note = $bindable("") } = $props();

  let found = $state(null);
  const kinds = { cue: "cue sheet", gdi: "GDI sheet", sbi: "LibCrypt SBI", disc_key: "PS3 disc key" };

  async function look(refresh) {
    const r = await run("Getting Redump's disc files…", "disc_extras", { refresh });
    if (r) found = r;
  }

  async function write() {
    const n = found.fixes.length;
    const ok = await ask(`Write ${n} file${n === 1 ? "" : "s"} beside your games? Nothing is replaced; Undo in Rename & Cleanup's history takes them away.`, {
      title: "Disc files from Redump",
      okLabel: `Write ${n} file${n === 1 ? "" : "s"}`,
      cancelLabel: "Not now",
    });
    if (!ok) return;
    const r = await run("Writing Redump's disc files…", "apply_disc_extras", {});
    if (r) {
      note = `Wrote ${r.written.length} file${r.written.length === 1 ? "" : "s"}` + (r.skipped.length ? `; skipped ${r.skipped.map(([g, why]) => `${g} (${why})`).join(", ")}` : ".");
      found = null;
    }
  }
</script>

<section class="setting">
  <span class="flabel">Disc files from Redump</span>
  <p class="hint">For your verified discs: cue sheets for tracks that came without one (Convert needs them), GDI sheets for Dreamcast and Naomi, the SBI file a LibCrypt-protected PlayStation game needs to get past its check, and PS3 disc keys. Downloads Redump's lists (a few MB), then shows what's missing; nothing is written until you say.</p>
  <div class="row">
    <button onclick={() => look(false)} disabled={!!busy}>Find missing disc files</button>
    {#if found?.fixes.length}<button onclick={write} disabled={!!busy}>Write them…</button>{/if}
  </div>
  {#if found}
    {#each found.errors as e}<p class="hint">{e}</p>{/each}
    {#if found.fixes.length}
      <ul>
        {#each found.fixes as f}
          <li><span>{f.game}</span><span class="hint">{kinds[f.extra] ?? f.extra}</span></li>
        {/each}
      </ul>
    {:else}
      <p class="hint">Every verified disc has what it needs.</p>
    {/if}
  {/if}
</section>

<style>
  .row { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  ul { list-style: none; padding: 0; margin: 0.4rem 0 0; max-height: 14rem; overflow-y: auto; }
  li { display: flex; gap: 0.6rem; justify-content: space-between; padding: 0.2rem 0; border-bottom: 1px solid var(--line); font-size: 0.85rem; }
</style>
