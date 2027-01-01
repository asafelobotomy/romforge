<script>
  import { onDestroy, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { artSrc } from "./lib.js";
  import { forgetGone } from "./gone.js";
  import SettingsDialog from "./SettingsDialog.svelte";
  import EmulatorSettingsDialog from "./EmulatorSettingsDialog.svelte";
  import NowPlaying from "./NowPlaying.svelte";
  import CleanupDialog from "./CleanupDialog.svelte";
  import SearchDialog from "./SearchDialog.svelte";
  import NameDialog from "./NameDialog.svelte";
  import PlayPicker from "./PlayPicker.svelte";
  import UnpackPicker from "./UnpackPicker.svelte";
  import PatchDialog from "./PatchDialog.svelte";
  import ArtPicker from "./ArtPicker.svelte";
  import ScanPreview from "./ScanPreview.svelte";
  import RunOptions from "./RunOptions.svelte";
  import { open as pickFolder } from "./dialogs.js";
  import DatsView from "./DatsView.svelte";
  import BiosView from "./BiosView.svelte";
  import AchievementsView from "./AchievementsView.svelte";
  import SavesView from "./SavesView.svelte";
  import OrganizeView from "./OrganizeView.svelte";
  import DashboardView from "./DashboardView.svelte";
  import HomeDialog from "./HomeDialog.svelte";
  import Toolbar from "./Toolbar.svelte";
  import Sidebar from "./Sidebar.svelte";
  import LibraryPane from "./LibraryPane.svelte";
  import DetailPane from "./DetailPane.svelte";
  import ImageViewer from "./ImageViewer.svelte";
  import JobsBar from "./JobsBar.svelte";
  import JobsDialog from "./JobsDialog.svelte";
  import ThreatsDialog from "./ThreatsDialog.svelte";
  import Fullscreen from "./fullscreen/Fullscreen.svelte";
  import { fs, enter as enterFs, leave as leaveFs, toggle as toggleFs } from "./fullscreen/fs.svelte.js";
  import { desktopPad, libraryKey, rowPad } from "./desktopKeys.js";
  import { playChoice, startGame, steamPlay } from "./play.js";
  import { canStart, readyToPlay, unpacker } from "./unpack.js";
  import { edit, run as queue, reportTo } from "./jobs.svelte.js";
  import { remembered, remember } from "./sort.js";
  import { statusLabel } from "./labels.js";
  import { storedView, storeView, grouped, libraryRows, onPlatform, isGame } from "./listing.js";
  import { refreshNote, scanNote, cleanupNote, enrichNote } from "./notes.js";
  import { datsFirst } from "./datsFirst.js";
  import { ui } from "./ui.svelte.js";
  import { listen } from "@tauri-apps/api/event";
  import { hearPad } from "./padnav.js";
  import PadLayer from "./pad/PadLayer.svelte";
  import { click, key as selectKey, targets, enrichJob } from "./selection.js";
  import { started } from "./starting.js";
  import { marks, loadMarks } from "./fullscreen/marks.svelte.js";
  import { hiddenRow, shownPlatforms } from "./lists.js";

  // Which screen: the library (default), the Dashboard, Saves, Achievements, DATs, BIOS, or organize.
  let view = $state("library");
  let error = $state("");
  // A quick action a dialog is waiting on (long jobs are in the queue).
  let busy = $state("");
  let note = $state("");
  // Which dialogs are open (Escape closes the top one; the list keys stay out of their way).
  let shown = $state({ jobs: false, preview: false, runopts: false, home: false, settings: false, emu: false, clean: false, search: false, naming: false, patch: false, picker: false, play: false });
  reportTo((e) => (error = e), (n) => (note = n));

  let lib = $state.raw({ platforms: [], rows: [] }); // replaced whole, never changed: no proxy per row
  let platform = $state("*"); // "*" all, "" unidentified, else system key
  let filter = $state("");
  let list = $state("all"); // which of lists.js': all, favourites, by play, hidden
  let selected = $state(null); // row id: the one Details shows
  // The rows picked for the toolbar's jobs, and where a Shift run starts.
  let picked = $state.raw(new Set());
  let anchor = null;
  let detail = $state(null);
  // Refresh needs a folder from Settings (or the RomForge folder).
  let canRefresh = $state(false);
  let previewer = $state(null);
  let runOpts = $state(null);
  // Settings may set or clear the Source, or change the icon theme: look
  // again when it closes (at start, load() and readSettings() below do).
  let settingsWasOpen = false;
  $effect(() => {
    if (shown.settings) settingsWasOpen = true;
    else if (settingsWasOpen) {
      settingsWasOpen = false;
      call("can_refresh", undefined, true).then((v) => (canRefresh = v ?? false));
      loadIcons();
      readSettings();
    }
  });
  // The sidebar's platform icons (system key -> file), fetched once from
  // libretro's RetroArch assets; a platform without one keeps its badge.
  let icons = $state({}), iconStyle = $state("");
  function loadIcons() {
    call("platform_icons", undefined, true).then((m) => {
      icons = m?.icons ?? {};
      iconStyle = m?.theme ?? "";
    });
  }
  // The RomForge folder (milestone 13); null until it exists. With it,
  // Rename & Cleanup (Import into the RomForge folder when there is one).
  let homeRoot = $state(null);
  let home;
  $effect(() => {
    home?.check();
  });

  // The dialogs and the DATs and organize screens keep their own state;
  // these are their instances (for openSettings() and the like) and what
  // the app needs to know of them: which dialog is open (Escape, arrow
  // keys) and the organize screen's undo prompt (reset on every screen
  // change).
  let settings = $state(null);
  let emulators = $state(null);
  let nowPlaying = $state(null), playing = $state(null);
  let cleanup = $state(null);
  let search = $state(null);
  let patcher = $state(null);
  let artPicker = $state(null);
  let dats = $state(null), bios = $state(null), saves = $state(null);
  // Systems whose emulator lacks a required BIOS file (the sidebar's badge).
  let biosNeeds = $state([]);
  let naming = $state(null);
  let playPicker = $state(null);
  let unpackPicker = $state(null);
  let confirmUndo = $state(false);

  // `quiet`: a reload after an action, which keeps the action's error on
  // the status line (it still shows its own).
  async function call(cmd, args, quiet = false) {
    try {
      if (!quiet) error = "";
      return await invoke(cmd, args);
    } catch (e) {
      error = String(e);
      return null;
    }
  }

  // A long job: queued behind the one running (footer, Jobs dialog);
  // resolves to its result, or null (failed, stopped or removed).
  const run = (label, cmd, args, opts) => queue(label, cmd, args, opts);

  // The library's generation the page has: the list comes again only when
  // it changed.
  let libGeneration = null;
  let loadSeq = 0; // a load overtaken by a newer one keeps nothing
  // Asked once (it reads every BIOS file); the BIOS page keeps it current.
  let biosAsked = false;
  async function load() {
    const mine = ++loadSeq;
    const got = await call("library_view", { known: libGeneration }, true);
    if (mine !== loadSeq) return;
    if (got?.view) {
      lib = got.view;
      libGeneration = got.generation;
    }
    canRefresh = (await call("can_refresh", undefined, true)) ?? false;
    if (!biosAsked) {
      biosAsked = true;
      call("firmware_needs", undefined, true).then((n) => (biosNeeds = n ?? []));
    }
    loadIcons(), loadMarks();
    if (selected && !lib.rows.some((r) => r.id === selected)) selected = null;
    const ids = new Set(lib.rows.map((r) => r.id));
    if ([...picked].some((id) => !ids.has(id))) picked = new Set([...picked].filter((id) => ids.has(id)));
    if (selected) await open(selected, true);
  }

  // A patch row's Apply: the patch dialog for the game it is for, with
  // this patch picked.
  async function applyPatchRow() {
    if (detail?.row?.id !== row?.id) return; // another game's details, still loading
    const p = detail.patches[0];
    const base = lib.rows.find((r) => r.id === row.base_id);
    const d = base && (await call("game_detail", { id: base.id }));
    if (d) await patcher.openPatch(base, d, { path: p.path, relation: p.relation });
  }

  async function open(id, quiet = false) {
    selected = id;
    const d = await call("game_detail", { id }, quiet);
    // Pictures come as file paths; the page loads them itself, as shown.
    if (d) {
      d.art = Object.fromEntries(Object.entries(d.art ?? {}).map(([k, p]) => [k, artSrc(p)]));
      for (const c of d.credits ?? []) c.picture = artSrc(c.picture);
    }
    // Another row was picked while this one loaded: its details win.
    if (selected !== id) return;
    if (d?.row?.id !== detail?.row?.id) ui.dims = {};
    detail = d;
    if (d?.gone) forgetGone(load);
  }

  $effect(() => void (ui.biosPaths && untrack(() => show("bios")))); // "Import to BIOS…": its plan on the BIOS page
  $effect(() => void (ui.showAchievements && untrack(() => ((ui.showAchievements = false), show("achievements")))));
  $effect(() => void (ui.savesSystem && untrack(() => show("saves")))); // a game's saves: its system's tab
  $effect(() => void (platform, untrack(() => selected && !onPlatform(sortedLib, platform, selected) && (selected = null)))); // another platform: Details empties unless its game is there too

  function show(v) {
    [view, error, note, confirmUndo] = [v, "", "", false];
    if (v === "dats") dats.loadDats();
    if (v === "bios") bios.loadBios();
    if (v === "saves") saves.loadSaves();
  }

  // Refresh; `advanced` asks what the CLI's flags set first.
  async function refresh(advanced) {
    const go = advanced ? await runOpts.ask("refresh") : {};
    if (!go) return;
    const r = await run("Rescanning your folders…", "refresh", { options: go.options }, { key: "refresh" });
    if (r) note = refreshNote(r);
    await load();
  }

  // Scan folder: any folder; the first while no Source is set becomes it.
  async function chooseFolder(title) {
    const f = await pickFolder({ directory: true, multiple: false, title });
    return typeof f === "string" ? f : null;
  }

  const scanned = (r) => ((note = scanNote(r)), load());

  // Scan folder: "scan", "dry" (see what it holds first) or "advanced".
  async function scanWith(mode) {
    const dir = await chooseFolder(mode === "dry" ? "A folder to scan (dry run: nothing is kept until you say so)" : "A folder to scan");
    const go = dir && (mode === "advanced" ? await runOpts.ask("scan", dir) : { action: mode === "dry" ? "preview" : "scan" });
    if (!go) return;
    await datsFirst(run, dir); // no DAT yet: offer to download them (its systems') first
    if (go.action === "preview") return previewer.show(dir, go.options);
    const r = await run(`Scanning ${dir}…`, "scan_folder", { dir, options: go.options });
    if (r) await scanned(r);
  }

  // Rename & Cleanup [apply now]: the whole job without showing the plan.
  // The primary toolbar button opens the dry-run dialog instead.
  async function renameCleanup() {
    const r = await run(`Renaming and cleaning up ${chosen.length} games…`, "cleanup_apply", { only: chosen, from: null });
    if (r) note = cleanupNote(r);
    await load();
  }

  async function enrich(how = "chosen") {
    const job = enrichJob(how, chosen, lib.rows); // the selection, "all" or "full"
    const r = job.args ? await run(job.label, "enrich", job.args) : ((note = job.note), null);
    if (r) note = enrichNote(r);
    await load();
  }

  // Undo a title picked in Search for the selected row.
  async function forget() {
    error = "";
    const onWait = (why) => (note = `Forget ${why}`);
    await edit("Forgetting the title…", "forget_identity", { rowId: selected }, { onWait }).then(() => (note = "Forgotten: the files show as unknown again"), (e) => (error = String(e)));
    await load();
  }

  const { unpack, ask: askUnpack } = unpacker({ run, load, rows: () => lib.rows, say: (n) => (note = n) }, () => unpackPicker);
  const playRow = async (r, art, ask = askUnpack) => startGame(await readyToPlay(r, call, ask), art, { call, nowPlaying, setNote: (n) => (note = n) });
  // Play: the selected game, or the version picked (PlayPicker).
  async function play() {
    const r = lib.rows.find((x) => x.id === selected);
    const mine = detail?.row?.id === r?.id ? detail.art : {};
    const art = { box3d: mine.box3d, boxart: mine.boxart };
    playRow(await playChoice(r, call, lib.rows, (vs) => playPicker.ask(r, vs, (v) => playRow(v, art))), art);
  }

  // Details: empty media boxes only when Settings says so.
  let showEmpty = $state(false);
  let regionFlags = $state(true);

  // The Series tab's sort and the Versions tab's view, kept for next time.
  $effect(() => remember("series", ui.seriesSort));
  $effect(() => storeView("versions", ui.versionsMode));

  // Which groups and headings of the list are open.
  let expanded = $state({});
  let listSort = $state(remembered("games", { key: "title", dir: 1 }));
  let listMode = $state(storedView("library"));
  $effect(() => storeView("library", listMode));
  $effect(() => remember("games", listSort));
  // Headings start open; groups start closed.
  const isOpen = (key) => expanded[key] ?? key.includes("|");
  const toggle = (key) => (expanded[key] = !isOpen(key));
  let games = $derived(lib.rows.filter((r) => isGame(r) && !hiddenRow(r, marks)).length);
  let platforms = $derived(shownPlatforms(lib.platforms, lib.rows, marks));
  // Sorted once per library or sort; the filter and the folds only cut
  // from it.
  let sortedLib = $derived(grouped(lib.rows, listSort));
  let rows = $derived(libraryRows(sortedLib, platform, filter, isOpen, list, marks));
  let row = $derived(lib.rows.find((r) => r.id === selected) ?? null);
  // What the toolbar's jobs act on.
  let chosen = $derived(targets(picked, rows, sortedLib.members, isOpen));

  // A new selection (from a click or a key): Details follows its focus.
  function select(s) {
    picked = s.picked;
    anchor = s.anchor;
    if (s.focus != null && s.focus !== selected) open(s.focus);
    const j = rows.findIndex((r) => r.id === s.focus);
    if (j >= 0) table?.reveal(j);
  }
  // A version picked from Details unfolds its game, so the list shows it.
  function pick(id, e) {
    const r = lib.rows.find((x) => x.id === id);
    if (r?.group && !r.main && !isOpen(r.group)) expanded[r.group] = true;
    select(click({ picked, anchor, focus: selected }, rows, id, e));
  }

  const showGame = (id) => ((view = "library"), (platform = "*"), (filter = ""), (list = "all"), pick(id)); // from another page or the fullscreen mode: nothing left hiding it
  let table = $state(null);

  // The selection keys (selection.js), Enter and Ctrl+F: not a key something else took, nor one for a field, a page being read or a question.
  function listKeys(e) {
    const dialog = Object.values(shown).some(Boolean) || ui.viewer;
    if (view !== "library" || dialog) return;
    const at = document.activeElement;
    const free = !(e.defaultPrevented || ["INPUT", "TEXTAREA", "SELECT"].includes(at?.tagName) || at?.closest?.('[role="document"], [role="dialog"], .scrim'));
    const s = free && selectKey({ picked, anchor, focus: selected }, rows, e, table?.step);
    if (s) return void (e.preventDefault(), select(s));
    const k = libraryKey(e, at, free, rows);
    if (k === "play" && canStart(row) && !playing) play();
    else if (k?.game) pick(k.game);
  }

  // The open dialog Escape closes first (the art picker not while busy).
  const escapable = () => ["jobs", "settings", "emu", "clean", "search", "naming", "patch", "picker", "play", "preview", "runopts", "home"].find((d) => shown[d] && !(d === "picker" && busy));

  // Game pads: the fullscreen mode's when it is on, else the library's (not while `away`).
  const reveal = () => (rows.some((r) => r.id === selected) ? (select({ picked, anchor, focus: selected }), selected) : null);
  const padApp = () => ({ library: view === "library", reveal, press: (a) => desktopPad(a, { rows, platforms, platform, focus: selected, sort: ["recent", "most"].includes(list) ? null : listSort.key, setPlatform: (p) => (platform = p), reveal: pick, settings, emulators, busy }) });
  const padRow = (a, id) => rowPad(a, id, { rows, sel: { picked, anchor, focus: selected }, select, count: () => picked.size, isOpen, toggle, play, playing });
  const unPad = listen("pad", (e) => hearPad(e.payload, { playing, say: (n) => (note = n), app: padApp }));
  const unStart = listen("start-fullscreen", (e) => (fs.on || enterFs(), steamPlay(e.payload, false, call, () => lib.rows, playRow))); // started again with --fullscreen (Steam's shortcut)
  onDestroy(() => Promise.all([unPad, unStart]).then((fs) => fs.forEach((f) => f())));

  load().finally(started).then(() => forgetGone(load)); // the start screen (index.html) goes once the library is there
  // Details' empty boxes: read at start and whenever Settings closes (above).
  function readSettings() {
    call("get_settings", undefined, true).then((s) => {
      if (!s) return;
      showEmpty = s.show_empty_media;
      regionFlags = s.region_flags !== false;
    });
  }
  readSettings();
  // Straight into the fullscreen mode: `--fullscreen`, or Settings says so.
  Promise.all([call("start_options_now", undefined, true), call("get_settings", undefined, true)]).then(([o, s]) => ((o?.fullscreen || s?.start_fullscreen) && enterFs(), steamPlay(o?.play, true, call, () => lib.rows, playRow)));
</script>

<svelte:window
  onkeydown={(e) => (e.key === "F11" ? (e.preventDefault(), toggleFs()) : fs.on ? null : e.key !== "Escape" ? listKeys(e) : ui.viewer ? (ui.viewer = null) : escapable() === "settings" ? settings.close() : escapable() && (shown[escapable()] = false))}
/>

<div class="app">
  <Toolbar {busy} {playing} {canRefresh} {homeRoot} {row} {chosen} {settings} {emulators} {cleanup} {search} {naming} refresh={() => refresh(false)} refreshAdvanced={() => refresh(true)} scanFolder={() => scanWith("scan")} scanDryRun={() => scanWith("dry")} scanAdvanced={() => scanWith("advanced")} enrich={() => enrich()} enrichAll={() => enrich("all")} enrichFull={() => enrich("full")} {renameCleanup} {play} fullscreen={enterFs} />

  <SettingsDialog bind:this={settings} bind:open={shown.settings} bind:note bind:showEmpty bind:regionFlags bind:homeRoot {call} {load} />
  <EmulatorSettingsDialog bind:this={emulators} bind:open={shown.emu} bind:note {call} />
  <CleanupDialog bind:this={cleanup} bind:open={shown.clean} bind:note {homeRoot} {call} {load} />
  <HomeDialog bind:this={home} bind:open={shown.home} bind:root={homeRoot} bind:note {load} />
  <NameDialog bind:this={naming} bind:open={shown.naming} bind:note {call} {load} searchFor={(ids) => search.openSearch(ids)} />
  <SearchDialog bind:this={search} bind:open={shown.search} bind:busy bind:note {selected} {call} {load} />
  <ThreatsDialog />
  <PatchDialog bind:this={patcher} bind:open={shown.patch} bind:note {call} {load} />
  <RunOptions bind:this={runOpts} bind:open={shown.runopts} />
  <ScanPreview bind:this={previewer} bind:open={shown.preview} {statusLabel} {scanned} />
  <ArtPicker bind:this={artPicker} bind:open={shown.picker} bind:busy bind:note view={(kind, src) => (ui.viewer = { kind, src })} reload={(id) => open(id)} />

  <ImageViewer {detail} {row} />
  <PlayPicker bind:this={playPicker} bind:open={shown.play} {call} />
  <UnpackPicker bind:this={unpackPicker} />
  <NowPlaying bind:this={nowPlaying} bind:playing bind:note bind:error stayFullscreen={fs.on} ended={() => (loadMarks(), selected && open(selected, true))} />
  <!-- Not drawn under the fullscreen mode, which covers it (no repaints behind it). -->
  <div class="body" style:visibility={fs.on ? "hidden" : null}>
    <Sidebar {platforms} {games} {view} bind:platform {icons} {iconStyle} {show} needs={biosNeeds} />

    {#if view === "library"}
      <LibraryPane {lib} {rows} {games} {platform} {selected} {picked} chosen={chosen.length} {isOpen} {toggle} open={pick} {padRow} {regionFlags} {icons} {iconStyle} autoIdentify={() => naming.openNaming(null, true)} searchAll={() => search.openSearch(null, true)} bind:filter bind:list bind:listMode bind:listSort bind:table menuFor={{ play: (id) => (pick(id), play()), playing, say: (n) => (note = n), fail: (x) => (error = x) }} />

      <DetailPane {row} {detail} {lib} {busy} {listSort} {showEmpty} {regionFlags} open={pick} {forget} {applyPatchRow} {patcher} {artPicker} bind:note bind:error />
    {/if}
    <DatsView bind:this={dats} active={view === "dats"} {busy} bind:note bind:error {call} {run} {load} />
    <SavesView bind:this={saves} active={view === "saves"} bind:note bind:error openGame={showGame} />
    <AchievementsView active={view === "achievements"} {busy} bind:note bind:error {run} openGame={showGame} />
    <BiosView bind:this={bios} active={view === "bios"} {busy} bind:note bind:error {run} bind:needs={biosNeeds} {icons} {iconStyle} />
    <DashboardView active={view === "dashboard"} {icons} {iconStyle} go={(v, p) => (show(v), p !== undefined && (platform = p))} convert={() => cleanup.openCleanup(null, "convert")} />
    <OrganizeView active={view === "organize"} {busy} bind:note bind:confirmUndo {homeRoot} openImport={() => cleanup.openCleanup()} {run} {load} />
  </div>

  <JobsBar note={busy || note} error={busy ? "" : error} openJobs={() => (shown.jobs = true)} />
  <JobsDialog bind:open={shown.jobs} />
  <PadLayer />
</div>
<!-- Outside .app: none of the desktop's shared styles reach it. -->
{#if fs.on}<Fullscreen {lib} {icons} {iconStyle} {playing} {note} {error} play={playRow} {unpack} desktop={(id) => (leaveFs(), showGame(id))} />{/if}

<style>
  .app { display: flex; flex-direction: column; height: 100vh; }

  .body { flex: 1; display: grid; grid-template-columns: 6.5rem minmax(0, 1.2fr) minmax(0, 1fr); min-height: 0; }
</style>
