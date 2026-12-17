<script>
  import { canStart } from "./unpack.js";
  import SplitButton from "./SplitButton.svelte";
  import Wordmark from "./Wordmark.svelte";
  import UiIcon from "./UiIcon.svelte";

  // The buttons along the top; the jobs themselves are App's, and the
  // dialogs' instances open theirs. Search, Enrich, Rename & Cleanup and
  // Convert take the games selected in the list (`chosen`, row ids), and
  // the menus of the first three offer the whole library too (no selection
  // needed); Refresh and Scan folder work on folders.
  let { busy, playing, canRefresh, homeRoot, row, chosen, settings, emulators, cleanup, search, naming, refresh, refreshAdvanced, scanFolder, scanDryRun, scanAdvanced, enrich, enrichAll, enrichFull, renameCleanup, play, fullscreen } = $props();
  const n = $derived(chosen.length);
  const games = $derived(n === 1 ? "the selected game" : `the ${n} selected games`);
  const pickFirst = "Select games in the list first (Ctrl+A selects everything listed)";
</script>

<header class="toolbar">
  <span class="brand"><Wordmark height="1.75rem" /></span>
  <SplitButton
    icon="refresh"
    label="Refresh"
    title={canRefresh ? "Rescan the Source and Library folders from Settings (and the RomForge folder)" : "Set a Source folder first: Scan folder makes the first folder you scan your Source"}
    disabled={!!busy || !canRefresh}
    onclick={refresh}
    items={[{ label: "Refresh [advanced…]", title: "Skip the online lists, rescan every folder ever scanned, read every file again, or choose the threads", onclick: refreshAdvanced }]}
  />
  <SplitButton
    icon="scan"
    label="Scan folder"
    title="Scan any folder (it doesn't become a setting; the very first one becomes your Source)"
    disabled={!!busy}
    onclick={scanFolder}
    items={[
      { label: "Scan folder [dry run]", title: "See what a folder holds first, then scan it or not", onclick: scanDryRun },
      { label: "Scan folder [advanced…]", title: "Identify against one platform or DAT, read every file or read them again, or choose the threads", onclick: scanAdvanced },
    ]}
  />
  <SplitButton
    icon="search"
    label="Search"
    title={n ? `Identify ${games} one by one: DAT title suggestions or your own title, and settle Wikidata matches` : pickFirst}
    disabled={!!busy}
    mainDisabled={!n}
    onclick={() => search.openSearch(chosen)}
    items={[
      { label: "Search all unidentified", title: "Identify every file in the library that no hash or name identified, one by one (no selection needed)", onclick: () => search.openSearch(null, true) },
      { label: "Name as suggested…", title: n ? "Name the selected files by their suggestions at once (translations as translations); you see the list first" : pickFirst, disabled: !n, onclick: () => naming.openNaming(chosen) },
      { label: "Auto-identify…", title: n ? "Name the selected files only where several facts agree and nothing contradicts (never verified); you see the list first" : pickFirst, disabled: !n, onclick: () => naming.openNaming(chosen, true) },
    ]}
  />
  <SplitButton
    icon="enrich"
    label="Enrich"
    title={n ? `Fetch metadata and art for ${games}` : pickFirst}
    disabled={!!busy}
    mainDisabled={!n}
    onclick={enrich}
    items={[
      { label: "Enrich all", title: "Fetch metadata and art for every identified game that has neither yet (no selection needed)", onclick: enrichAll },
      { label: "Enrich all (Full)", title: "Fetch metadata and art again for every game in the library, enriched or not, replacing what is there", onclick: enrichFull },
    ]}
  />
  <SplitButton
    icon="rename"
    label="Rename & Cleanup"
    title={n ? `See the plan to rename, repack and ${homeRoot ? "import" : "move"} ${games} (those identified), as Settings says; apply from the dialog, or use Apply now in the menu` : pickFirst}
    disabled={!!busy}
    mainDisabled={!n}
    onclick={() => cleanup.openCleanup(null, "cleanup", chosen)}
    items={[
      { label: "Rename & Cleanup all…", title: `See the plan to rename, repack and ${homeRoot ? "import" : "move"} every identified game in the library (no selection needed); apply from the dialog`, onclick: () => cleanup.openCleanup(null, "cleanup", null) },
      { label: "Rename & Cleanup [apply now]", title: n ? "Do it for the selected games straight away without showing the plan (Undo is in the dry-run dialog)" : pickFirst, disabled: !n, onclick: renameCleanup },
    ]}
  />
  <button class="tool" onclick={() => cleanup.openCleanup(null, "convert", chosen)} disabled={!!busy || !n} title={n ? `Compress the disc images of ${games} where they are: CHD, RVZ, Z3DS or WUA, and Switch NSZ/XCZ back to NSP/XCI (shows what it would do first)` : pickFirst}>
    <UiIcon name="convert" />Convert
  </button>
  <span class="spacer"></span>
  <button class="tool" onclick={fullscreen} title="The fullscreen mode, for a game pad and a TV (F11; Back to desktop is in its Start menu)">
    <UiIcon name="fullscreen" />Fullscreen
  </button>
  <button class="tool" onclick={() => settings.openSettings()} disabled={!!busy} title="Folders, Rename &amp; Cleanup, display, online sources, Steam and uQ search">
    <UiIcon name="settings" />Settings
  </button>
  <button class="tool" onclick={() => emulators.openEmulatorSettings()} disabled={!!busy} title="Settings for every emulator at once, and for each installed one">
    <UiIcon name="emulators" />Emulator Settings
  </button>
  <button class="tool" onclick={play} disabled={!canStart(row) || !!playing} title={playing ? "A game is running: stop it first" : "Start the selected game"}>
    <UiIcon name="play" />Play
  </button>
</header>

<style>
  .brand { align-self: center; margin: 0 0.75rem 0 0.25rem; }
  .toolbar { display: flex; gap: 0.25rem; padding: 0.4rem 0.75rem; border-bottom: 1px solid var(--line); background: var(--panel); }
  .tool { display: flex; flex-direction: column; align-items: center; border: none; padding: 0.2rem 0.6rem; font-size: 0.8rem; gap: 0.2rem; }
  .tool:hover:not(:disabled) { background: var(--accent-bg); }
</style>
