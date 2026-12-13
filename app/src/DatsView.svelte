<script>
  import { invoke } from "@tauri-apps/api/core";
  import { ask, open as pickFolder } from "@tauri-apps/plugin-dialog";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { size } from "./lib.js";
  import SortButton from "./SortButton.svelte";
  import DatGames from "./DatGames.svelte";
  import DatsAdvanced from "./DatsAdvanced.svelte";
  import { sorted, remembered, remember } from "./sort.js";
  import { downloadable, downloadNote, systemList, unrecognisedLine, withoutDats } from "./recognised.js";

  // Always mounted, so the DAT picked and the filter last until the app
  // closes; drawn only while `active`. `call` and `run` are the app's invoke
  // wrappers (errors and progress on the status line); `load` reloads the
  // library.
  let { active, busy, note = $bindable(""), error = $bindable(""), call, run, load } = $props();

  let summary = $state({ files_by_status: [], dats: [] });
  let datId = $state(null);
  let datGames = $state.raw([]); // a whole DAT, replaced whole
  let gameFilter = $state("all");
  let extras = $state(false);

  // Third-party databases the user downloads (milestone 11).
  let extdbs = $state([]);
  let extBusy = $state("");

  const fileStatus = {
    Matched: "matched",
    matched: "matched",
    Candidate: "candidate",
    candidate: "candidate",
    Unknown: "unknown",
    unknown: "unknown",
    WrongSystem: "wrong system",
    wrong_system: "wrong system",
    Duplicate: "duplicate",
    duplicate: "duplicate",
    Manual: "identified by you",
    manual: "identified by you",
    Sheet: "sheet",
    sheet: "sheet",
  };

  async function loadExtdbs() {
    extdbs = (await call("extdb_list", undefined, true)) ?? [];
  }

  async function getExtdb(d) {
    extBusy = d.db;
    const r = await run(`Downloading ${d.name}…`, "extdb_download", { name: d.db }, { key: `extdb:${d.db}` });
    if (r) note = `${r.name}: ${r.entries?.toLocaleString()} entries. Enrich now uses it to fill what libretro and Wikidata leave empty.`;
    extBusy = "";
    await loadExtdbs();
  }

  async function dropExtdb(d) {
    const ok = await ask(`Remove the local copy of ${d.name}? What Enrich already filled from it stays until you enrich with refresh.`, { title: "Remove database", kind: "warning" });
    if (!ok) return;
    await call("extdb_remove", { name: d.db });
    note = `${d.name} removed. What Enrich already filled from it stays until you enrich with refresh.`;
    await loadExtdbs();
  }

  export async function loadDats() {
    loadExtdbs();
    summary = (await call("summary", undefined, true)) ?? { files_by_status: [], dats: [] };
    if (datId !== null) await openDat(datId);
  }

  async function openDat(id) {
    if (datId !== id) datGames = [];
    datId = id;
    const games = (await call("dat_games", { datId: id }, true)) ?? [];
    // Another DAT was picked while this one loaded: its games win.
    if (datId === id) datGames = games;
  }

  async function downloadDats() {
    const r = await run("Downloading DATs… (a few minutes the first time)", "download_dats", { extras });
    if (r) note = downloadNote(r);
    await loadDats();
    await load();
  }

  // Only the DATs of the systems your files are for: the scanned files'
  // (game and copier headers, extensions, folder names), or, before any
  // scan, a folder's you pick.
  async function downloadMine() {
    let seen = await call("recognised_systems", undefined, true);
    let where = "Your scanned files are";
    if (seen && !seen.files) {
      const dir = await pickFolder({ directory: true, multiple: false, title: "Your games' folder: romforge downloads the DATs of the systems in it" });
      if (typeof dir !== "string") return;
      seen = await run("Looking at what the folder holds…", "recognise_folder", { dir });
      where = "That folder's files are";
    }
    if (!seen) return;
    const keys = downloadable(seen);
    if (!keys.length) {
      note = seen.files
        ? [`romforge couldn't tell which systems your ${seen.files.toLocaleString()} files are for.`, withoutDats(seen), "Download DATs for all systems covers them."].filter(Boolean).join(" ")
        : "No game files found there. Download DATs for all systems gets every system's.";
      return;
    }
    const these = keys.length === 1 ? "this system" : `these ${keys.length} systems`;
    const extra = [unrecognisedLine(seen), withoutDats(seen)].filter(Boolean).join(" ");
    const ok = await ask(`${where} for ${systemList(seen)}. Download the DATs for ${these}?${extra ? `\n\n${extra}` : ""}`, {
      title: "Download DATs for your systems",
      kind: "info",
      okLabel: `Download DATs for ${these}`,
      cancelLabel: "Cancel",
    });
    if (!ok) return;
    const r = await run(`Downloading DATs for ${keys.length === 1 ? "1 system" : `${keys.length} systems`}…`, "download_dats", { extras, systems: keys });
    if (r) note = downloadNote(r);
    await loadDats();
    await load();
  }

  let statusLine = $derived(
    (summary.files_by_status ?? [])
      .filter(([, n]) => n > 0)
      .map(([st, n]) => `${n} ${fileStatus[st] ?? String(st).toLowerCase()}`)
      .join(", "),
  );

  // Arcade: the installed MAME's own list (SHA1 of every ROM and disk).
  async function mameDat() {
    const r = await run("Asking MAME for its list… (a minute or two)", "mame_dat", {});
    if (r) note = r.unchanged ? "MAME's list is already imported" : `Imported MAME's list: ${r.games} games, ${r.roms} ROMs and disks`;
    await loadDats();
    await load();
  }

  // Both tables sort by any column (kept for next time).
  let datSort = $state(remembered("dats", { key: "name", dir: 1 }));
  let gameSort = $state(remembered("dat-games", { key: "name", dir: 1 }));
  $effect(() => remember("dats", datSort));
  $effect(() => remember("dat-games", gameSort));
  const datGetters = { name: (d) => d.name, system: (d) => d.system, have: (d) => d.have, missing: (d) => d.missing };
  const gameGetters = { have: (g) => (g.have ? 0 : 1), name: (g) => g.name, roms: (g) => g.roms_total };
  let shownDats = $derived(sorted(summary.dats, datSort, datGetters));
  let visibleGames = $derived(
    sorted(
      datGames.filter((g) => gameFilter === "all" || (gameFilter === "have") === g.have),
      gameSort,
      gameGetters,
    ),
  );
  let currentDat = $derived(summary.dats.find((d) => d.dat_id === datId));
</script>

{#if active}
  <section class="wide">
    <div class="bar">
      <button onclick={downloadMine} disabled={!!busy} title="Only the systems romforge recognises your games as: by their headers, extensions and folder names">Download DATs for my systems</button>
      <button onclick={downloadDats} disabled={!!busy}>Download DATs for all systems</button>
      <label class="toggle" title="Also fetch libretro's ROM hack and homebrew DATs"><input type="checkbox" bind:checked={extras} /> Include hacks and homebrew</label>
      <button onclick={mameDat} disabled={!!busy} title="Arcade: import your installed MAME's own list (mame -listxml), the DAT that matches it">Read MAME's list</button>
    </div>
    <DatsAdvanced {busy} {extras} bind:note {run} reload={async () => { await loadDats(); await load(); }} />
    {#if statusLine}<p class="hint">Scanned files: {statusLine}</p>{/if}
    <section class="extdbs" aria-labelledby="extdb-title">
      <h3 id="extdb-title">Game databases <span class="hint">(optional, downloaded by you)</span></h3>
      <p class="hint">
        Free to download, but published without a licence, so romforge doesn't include them: you fetch them from their
        makers onto this computer. Enrich then uses them only to fill what libretro and Wikidata leave empty.
      </p>
      <ul>
        {#each extdbs as d}
          <li>
            <div class="ehead">
              <a href={d.homepage} onclick={(e) => { e.preventDefault(); openUrl(d.homepage).catch((err) => (error = String(err))); }}>{d.name}</a>
              <span class="hint">
                {d.downloaded_at
                  ? `downloaded ${d.downloaded_at.slice(0, 10)} · ${d.entries?.toLocaleString()} entries · ${size(d.bytes)}`
                  : "not downloaded"}
              </span>
              <span class="spacer"></span>
              {#if d.downloaded_at}<button onclick={() => dropExtdb(d)} disabled={!!extBusy}>Remove</button>{/if}
              <button onclick={() => getExtdb(d)} disabled={!!extBusy}>
                {extBusy === d.db ? "Downloading…" : d.downloaded_at ? "Update" : "Download"}
              </button>
            </div>
            <p class="hint">{d.about}</p>
          </li>
        {/each}
      </ul>
    </section>
    <div class="dats">
      <div class="datpane">
        <table>
          <thead><tr>
            <th><SortButton label="DAT" key="name" bind:sort={datSort} /></th>
            <th><SortButton label="System" key="system" bind:sort={datSort} /></th>
            <th class="num"><SortButton label="Have" key="have" bind:sort={datSort} /></th>
            <th class="num"><SortButton label="Missing" key="missing" bind:sort={datSort} /></th>
          </tr></thead>
          <tbody>
            {#each shownDats as d (d.dat_id)}
              <tr class:selected={d.dat_id === datId} tabindex="0" aria-selected={d.dat_id === datId} onclick={() => openDat(d.dat_id)} onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), openDat(d.dat_id))}>
                <td>{d.name}{d.version ? ` · v${d.version}` : ""}</td>
                <td>{d.system ?? "—"}</td>
                <td class="num">{d.have} / {d.games}</td>
                <td class="num">{d.missing}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if !summary.dats.length}
          <p class="empty">No DATs yet. Download DATs for my systems gets the ones your games need (for all systems, every one), and your games are identified against them.</p>
        {/if}
      </div>
      {#if currentDat}
        <div class="datpane">
          <h2>{currentDat.name}</h2>
          <p class="meta">From {currentDat.source_path}, imported {currentDat.imported_at}</p>
          <div class="bar">
            {#each ["all", "have", "missing"] as v}
              <label><input type="radio" bind:group={gameFilter} value={v} /> {v}</label>
            {/each}
          </div>
          <DatGames games={visibleGames} bind:sort={gameSort} />
        </div>
      {/if}
    </div>
  </section>
{/if}

<style>
  .extdbs { border: 1px solid var(--line); border-radius: var(--radius-control); padding: 0.5rem 0.75rem; margin-bottom: 0.75rem; }
  .extdbs h3 { font-size: 0.95rem; margin: 0 0 0.2rem; }
  .extdbs ul { list-style: none; padding: 0; margin: 0.4rem 0 0; }
  .extdbs li { padding: 0.4rem 0; border-top: 1px solid var(--line); }
  .extdbs .ehead { display: flex; gap: 0.6rem; align-items: baseline; flex-wrap: wrap; }
  .extdbs .ehead a { color: var(--accent); font-weight: 600; }
  .extdbs li .hint { margin: 0.15rem 0 0; }
  .dats { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.4fr); gap: 1rem; align-items: start; }
  .datpane { overflow-x: auto; min-width: 0; }
  tr.selected { background: var(--accent-bg); }
  .datpane tbody tr { cursor: pointer; }
</style>
