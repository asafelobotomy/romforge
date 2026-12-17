<script>
  import DiscExtras from "./DiscExtras.svelte";
  import ErrorLine from "./ErrorLine.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { ask, open as pickFiles } from "@tauri-apps/plugin-dialog";

  // Advanced, on the DATs screen: DAT files from disk, the DATs of one
  // platform, and which of No-Intro's you lack or have an old copy of
  // (the CLI's `dat import`, `dat download KEY` and `dat check`).
  // `run` queues a job; `reload` reads the DATs and the library again.
  let { busy, extras, note = $bindable(""), run, reload } = $props();

  let opened = $state(false);
  let systems = $state([]);
  let system = $state("");
  let status = $state(null);
  let checking = $state(false);
  let failure = $state("");

  $effect(() => {
    if (opened && !systems.length) invoke("all_systems").then((s) => (systems = s ?? [])).catch(() => {});
  });

  async function importFiles() {
    failure = "";
    const files = await pickFiles({
      multiple: true,
      directory: false,
      title: "DAT files (XML, or a zip of them)",
      filters: [{ name: "DATs", extensions: ["dat", "xml", "zip"] }],
    });
    if (!files?.length) return;
    const r = await run(`Importing ${files.length} DAT file${files.length === 1 ? "" : "s"}…`, "import_dat_files", { files, system: system || null });
    if (r) {
      const fresh = r.filter((d) => !d.unchanged);
      note = `${fresh.length} DAT${fresh.length === 1 ? "" : "s"} imported (${fresh.reduce((n, d) => n + d.games, 0)} games), ${r.length - fresh.length} unchanged already.`;
      await reload();
    }
  }

  async function downloadOne() {
    const key = system;
    const name = systems.find((s) => s.key === key)?.name ?? key;
    const r = await run(`Downloading the DATs of ${name}…`, "download_dats", { extras, systems: [key] });
    if (r) {
      note = `${name}: ${r.imported} imported, ${r.unchanged} unchanged` + (r.errors.length ? `; errors: ${r.errors.join("; ")}` : "");
      await reload();
    }
  }

  async function check() {
    failure = "";
    checking = true;
    try {
      status = await invoke("nointro_status");
    } catch (e) {
      status = null;
      failure = String(e);
    }
    checking = false;
  }

  // DATs of systems you have no games for: listed, then removed once asked.
  async function removeUnused() {
    failure = "";
    let unused;
    try {
      unused = await invoke("unused_dat_systems");
    } catch (e) {
      failure = String(e);
      return;
    }
    if (!unused.length) {
      note = "Every system with DATs here has games of yours.";
      return;
    }
    const roms = unused.reduce((n, u) => n + u.roms, 0);
    const names = unused.map((u) => u.name).join(", ");
    const ok = await ask(`Remove the DATs of ${unused.length} system${unused.length === 1 ? "" : "s"} you have no games for (${roms.toLocaleString()} ROMs)? ${names}.\n\nDownload DATs brings them back.`, {
      title: "Remove unused DATs",
      kind: "warning",
      okLabel: `Remove ${unused.length === 1 ? "1 system's" : `${unused.length} systems'`} DATs`,
      cancelLabel: "Keep them",
    });
    if (!ok) return;
    const gone = await run("Removing unused DATs…", "remove_dats_of", { systems: unused.map((u) => u.key) });
    if (gone !== null) {
      note = `Removed ${gone} DAT${gone === 1 ? "" : "s"} of ${names}.`;
      await reload();
    }
  }

  const labels = { missing: "not imported", outdated: "outdated", mirror: "from libretro's mirror", current: "current" };
  const shown = $derived((status ?? []).filter((s) => s.state !== "current"));
</script>

<details bind:open={opened} class="adv">
  <summary>Advanced: DAT files, one platform, unused DATs, No-Intro's list, disc files from Redump</summary>
  <section class="setting">
    <label class="flabel" for="da-system">Platform</label>
    <select id="da-system" bind:value={system}>
      <option value="">Not given</option>
      {#each systems as s}<option value={s.key}>{s.name}</option>{/each}
    </select>
    <p class="hint">For the two buttons below: the platform a DAT file is for, if it doesn't say; or whose DATs to download.</p>
    <div class="row">
      <button onclick={importFiles} disabled={!!busy}>Import DAT files…</button>
      <button onclick={downloadOne} disabled={!!busy || !system}>Download this platform's DATs</button>
    </div>
  </section>
  <section class="setting">
    <span class="flabel">Unused DATs</span>
    <p class="hint">The DATs of systems none of your games are for (by what romforge recognises in your scanned files). Removing them makes the library smaller; Download DATs brings them back.</p>
    <button onclick={removeUnused} disabled={!!busy}>Remove DATs for systems I have no games for…</button>
  </section>
  <DiscExtras {busy} {run} bind:note />
  <section class="setting">
    <span class="flabel">No-Intro's DATs</span>
    <p class="hint">Asks No-Intro which DATs exist for the platforms romforge knows, and compares them with yours. It downloads nothing: Download DATs refreshes the mirror's, the others come from No-Intro's download page.</p>
    <button onclick={check} disabled={!!busy || checking}>{checking ? "Asking…" : "Check for newer DATs"}</button>
    {#if failure}<ErrorLine text={failure} />{/if}
    {#if status}
      {#if shown.length}
        <ul>
          {#each shown as s}
            <li><span>{s.name}</span><span class="hint">{labels[s.state] ?? s.state}{s.imported ? ` · have ${s.imported}` : ""} · latest {s.latest}</span></li>
          {/each}
        </ul>
      {:else}
        <p class="hint">Every DAT you could have is current.</p>
      {/if}
    {/if}
  </section>
</details>

<style>
  .adv { margin: 0.8rem 0; }
  .row { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  ul { list-style: none; padding: 0; margin: 0.4rem 0 0; max-height: 14rem; overflow-y: auto; }
  li { display: flex; gap: 0.6rem; justify-content: space-between; padding: 0.2rem 0; border-bottom: 1px solid var(--line); font-size: 0.85rem; }
</style>
