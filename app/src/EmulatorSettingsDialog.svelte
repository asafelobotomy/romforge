<script>
  import Changed from "./Changed.svelte";
  import ErrorLine from "./ErrorLine.svelte";
  import GameDataPanel from "./GameDataPanel.svelte";
  import SavesPanel from "./SavesPanel.svelte";
  import BackupPanel from "./BackupPanel.svelte";
  import { edit, run } from "./jobs.svelte.js";
  import { size } from "./lib.js";
  import { ask, open as pickFile } from "./dialogs.js";
  import CoresPanel from "./CoresPanel.svelte";
  import HotkeysPanel from "./HotkeysPanel.svelte";
  import RawSettings from "./RawSettings.svelte";
  import CustomEmulators from "./CustomEmulators.svelte";
  import EmulatorCatalog from "./EmulatorCatalog.svelte";
  import PictureStatus from "./PictureStatus.svelte";
  import PlatformEmulators from "./PlatformEmulators.svelte";
  import { connectedPads, padName, padOptions } from "./padchoice.js";

  // Emulator Settings: a Global tab for every emulator at once, then one
  // tab per installed emulator. An emulator takes the global value unless
  // its own tab sets one. What the settings are comes from the core
  // (`emusettings::SETTINGS`), so this only draws them.
  let { open = $bindable(false), note = $bindable(""), call } = $props();
  let view = $state(null);
  // The values being edited, saved on "Save": { global, emulators }.
  let draft = $state({ global: {}, emulators: {} });
  let tab = $state("global");
  let pads = $state([]);
  let error = $state("");

  export async function openEmulatorSettings() {
    error = "";
    const v = await call("get_emulator_settings");
    if (!v) return;
    view = v;
    connectedPads().then((p) => (pads = p));
    draft = { global: { ...v.values.global }, emulators: {} };
    for (const e of v.installed) draft.emulators[e.name] = { ...(v.values.emulators[e.name] ?? {}) };
    if (tab !== "global" && tab !== "hotkeys" && !v.installed.some((e) => e.name === tab)) tab = "global";
    open = true;
  }

  const def = (key) => view.settings.find((s) => s.key === key);
  const globals = () => view.settings.filter((s) => s.global);
  // The value an emulator gets when it sets none ("" = its own config's).
  const globalValue = (key) => draft.global[key] || def(key).default;
  // A value as the dialog shows it.
  function shown(s, v) {
    if (!v) return "emulator's own";
    if (s.kind === "bool") return v === "false" ? "Off" : "On";
    return s.kind === "pad" ? padName(v) : (s.choices.find(([c]) => c === v)?.[1] ?? v);
  }
  // The installed emulators a global setting reaches.
  const usedBy = (key) => view.installed.filter((e) => e.settings.includes(key)).map((e) => e.label);
  // A setting's choices for a select: On/Off for a yes-or-no one.
  const options = (s) => (s.kind === "bool" ? [["true", "On"], ["false", "Off"]] : s.choices);
  // Those an emulator has (Dolphin has no automatic renderer).
  const optionsFor = (s, e) => (s.kind === "pad" ? padOptions(pads, draft.emulators[e.name]?.[s.key]) : options(s)).filter(([v]) => !e.choices[s.key] || e.choices[s.key].includes(v));

  async function browse(name, key) {
    const file = await pickFile({ multiple: false, directory: false, title: "Program to start" });
    if (typeof file === "string") draft.emulators[name][key] = file;
  }

  // "Import my existing setup": copy what the emulator keeps in its usual
  // folders (memory cards, saves, controller mappings, settings) into
  // romforge's folder for it, or take the last import back.
  let setupBusy = $state(false);
  async function setup(name, undo) {
    const ok = await ask(
      undo
        ? `Take back the last setup import for ${name}?`
        : `Copy ${name}'s existing setup (saves, memory cards, mappings) into romforge?`,
      { title: undo ? "Undo setup import" : "Import setup", kind: "warning" },
    );
    if (!ok) return;
    error = "";
    setupBusy = true;
    // Jobs in the queue (footer); their errors go to the status line.
    if (undo) {
      const u = await run(`Taking back ${name}'s setup…`, "undo_emulator_setup", { emulator: name });
      if (u) note = `Setup import taken back: ${u.files} file${u.files === 1 ? "" : "s"} moved to the trash` + (u.changed.length ? ` (${u.changed.length} changed since the import, saves made since among them; they are in ${u.trash})` : "") + ".";
    } else {
      const r = await run(`Copying ${name}'s setup…`, "import_emulator_setup", { emulator: name });
      if (r) note = `Setup imported: ${r.copied} file${r.copied === 1 ? "" : "s"} copied` + (r.saves ? ` (${r.saves} saves and states)` : "") + (r.kept ? `, ${r.kept} already there kept.` : ".");
    }
    if (open) {
      const keep = draft;
      await openEmulatorSettings();
      draft = keep;
    }
    setupBusy = false;
  }

  // Look again at what is installed (after an install), keeping edits.
  async function reload() {
    if (!open) return;
    const keep = draft;
    await openEmulatorSettings();
    draft = { ...keep, emulators: { ...draft.emulators, ...keep.emulators } };
  }

  async function save() {
    error = "";
    try {
      // Behind a scan or the like it waits its turn: the dialog closes.
      const onWait = (why) => {
        open = false;
        note = `Saving emulator settings ${why}`;
      };
      await edit("Saving emulator settings…", "save_emulator_settings", { settings: draft }, { onWait });
      open = false;
      note = "Emulator settings saved; they apply from the next game you start.";
    } catch (e) {
      error = String(e).replace(/^settings: /, "");
    }
  }
</script>

{#if open && view}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && (open = false)}>
    <div class="dialog tall" role="dialog" aria-modal="true" aria-labelledby="emu-title">
      <h2 id="emu-title">Emulator Settings</h2>

      <div class="tabs" role="tablist">
        <button role="tab" aria-selected={tab === "global"} class:active={tab === "global"} onclick={() => (tab = "global")}>Global</button>
        <button role="tab" aria-selected={tab === "hotkeys"} class:active={tab === "hotkeys"} onclick={() => (tab = "hotkeys")}>Hotkeys</button>
        {#each view.installed as e}
          <button role="tab" aria-selected={tab === e.name} class:active={tab === e.name} onclick={() => (tab = e.name)}>{e.label}</button>
        {/each}
      </div>

      <div class="body">
      {#if tab === "hotkeys"}
        <HotkeysPanel installed={view.installed} on={globalValue("hotkeys") !== "false"} />
      {:else if tab === "global"}
        <p class="hint">For every emulator at once. An emulator's own tab can set something else for it.</p>
        {#each globals() as s}
          {@const users = usedBy(s.key)}
          <section class="setting">
            <Changed when={!!draft.global[s.key] && draft.global[s.key] !== s.default} back={() => (draft.global[s.key] = "")} text={s.default ? shown(s, s.default) : "Each emulator's own"} />
            {#if s.kind === "bool" && s.default}
              <label class="toggle">
                <input type="checkbox" checked={globalValue(s.key) === "true"} onchange={(ev) => (draft.global[s.key] = ev.currentTarget.checked ? "true" : "false")} />
                {s.label}
              </label>
            {:else}
              <label for="g-{s.key}">{s.label}</label>
              <select id="g-{s.key}" value={draft.global[s.key] ?? ""} onchange={(ev) => (draft.global[s.key] = ev.currentTarget.value)}>
                <option value="">{s.default ? shown(s, s.default) : "Each emulator's own"}</option>
                {#each options(s).filter(([v]) => v !== s.default) as [v, label]}<option value={v}>{label}</option>{/each}
              </select>
            {/if}
            <p class="hint">{s.hint} {users.length ? `Used by ${users.join(", ")}.` : "No installed emulator uses it yet."}</p>
            {#if s.key === "framegen" || s.key === "filter"}<PictureStatus of={s.key} />{/if}
          </section>
        {/each}
        {#if view.installed.length === 0}
          <p class="hint">No emulator is installed yet. romforge finds RetroArch and standalone emulators on your PATH, as Flatpaks, and as AppImages in ~/Applications or RomForge/Emulators.</p>
        {/if}
        <PlatformEmulators {view} bind:error />
        <CustomEmulators bind:note bind:error {call} />
        <EmulatorCatalog {view} bind:note bind:error {reload} />
      {:else}
        {@const e = view.installed.find((x) => x.name === tab)}
        {@const mine = draft.emulators[e.name]}
        <p class="hint">Started as <code>{e.found}</code>{#if e.systems.length}; runs {e.systems.join(", ")}{/if}.</p>
        {#if e.name === "retroarch"}<CoresPanel bind:note bind:error />{/if}
        {#if e.existing}
          <section class="setting">
            <span class="flabel">Your existing setup</span>
            {#if e.existing.sources.length}
              <p class="hint">
                romforge starts {e.label} from its own folder, so what's in its usual one isn't seen there: {e.existing.files}
                file{e.existing.files === 1 ? "" : "s"} ({size(e.existing.bytes)}) in {e.existing.sources.map((s) => s.from).join(", ")}{#if e.existing.saves}, and {e.existing.saves} save{e.existing.saves === 1 ? "" : "s"} and state{e.existing.saves === 1 ? "" : "s"} that go into romforge's folder for each platform{/if}{#if e.existing.unplaced} ({e.existing.unplaced} more whose platform can't be told stay where they are){/if}.
                Importing copies them across (memory cards, saves, controller mappings, settings; caches stay behind). Your
                files aren't touched, and nothing already in romforge's folder is replaced except its settings file.
              </p>
              <div class="pick">
                <button onclick={() => setup(e.name, false)} disabled={setupBusy}>Import my existing setup</button>
                <button onclick={() => setup(e.name, true)} disabled={setupBusy}>Undo import</button>
              </div>
            {:else}
              <p class="hint">No existing {e.label} setup found on this computer.</p>
            {/if}
          </section>
        {/if}
        {#if e.fallback}
          <section class="setting">
            <span class="flabel">Not an official build</span>
            <p class="hint">{e.fallback}</p>
          </section>
        {/if}
        <!-- Each emulator its own panels: one tab's plan, answer or unsaved
             change never shows (or is acted on) under another's. -->
        {#key e.name}
          {#if e.movable}<GameDataPanel emulator={e.name} label={e.label} bind:note bind:error />{/if}
          {#if e.gathers}<SavesPanel emulator={e.name} label={e.label} bind:note bind:error />{/if}
          {#if e.backs_up}<BackupPanel emulator={e.name} label={e.label} bind:note bind:error />{/if}
        {/key}
        {#each e.settings.map(def) as s}
          <section class="setting">
            <Changed when={!!mine[s.key]} back={() => (mine[s.key] = "")} text={s.global ? "As Global" : ""} />
            {#if s.kind === "bool" || s.kind === "choice" || s.kind === "pad"}
              <label for="emu-{s.key}">{s.label}</label>
              <p class="hint">{s.hint}</p>
              <select id="emu-{s.key}" value={mine[s.key] ?? ""} onchange={(ev) => (mine[s.key] = ev.currentTarget.value)}>
                <option value="">{s.global ? `As Global (${shown(s, globalValue(s.key))})` : s.kind === "pad" ? "Whichever is connected first" : "Emulator's own"}</option>
                {#each optionsFor(s, e) as [v, label]}<option value={v}>{label}</option>{/each}
              </select>
            {:else if s.kind === "path"}
              <label for="emu-{s.key}">{s.label}</label>
              <p class="hint">{s.hint}</p>
              <div class="pick">
                <input id="emu-{s.key}" bind:value={mine[s.key]} placeholder="Found by romforge" />
                <button onclick={() => browse(e.name, s.key)}>Browse…</button>
                {#if mine[s.key]}<button onclick={() => (mine[s.key] = "")}>Clear</button>{/if}
              </div>
            {:else}
              <label for="emu-{s.key}">{s.label}</label>
              <p class="hint">{s.hint}</p>
              <input id="emu-{s.key}" bind:value={mine[s.key]} placeholder="None" />
            {/if}
          </section>
        {/each}
        {#key e.name}<RawSettings emulator={e.name} label={e.label} bind:note bind:error />{/key}
      {/if}
      </div>

      {#if error}<ErrorLine text={error} />{/if}
      <div class="actions">
        <button onclick={() => (open = false)}>Cancel</button>
        <button class="primary" onclick={save}>Save</button>
      </div>
    </div>
  </div>
{/if}

<style>
  select { min-width: 12rem; }
  code { font-size: 0.8rem; word-break: break-all; }
</style>
