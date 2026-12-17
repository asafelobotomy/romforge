<script>
  import { invoke } from "@tauri-apps/api/core";
  import { ask, open as pickFile, save as pickTarget } from "@tauri-apps/plugin-dialog";
  import ConsoleCard from "./ConsoleCard.svelte";
  import SaveIcon from "./SaveIcon.svelte";
  import { size } from "./lib.js";

  // A system's saves as its console showed them (milestone 27, stages 3
  // and 4), with the Memory Card screen's Copy and Delete, and Export and
  // Import, beside them. The core reads, plans, writes and journals (a
  // card is rewritten only once the new one reads back, what it replaces
  // goes to the trash); this only shows and asks.
  let { system, look, openGame, note = $bindable(""), error = $bindable("") } = $props();

  let view = $state(null);
  let last = $state(null);
  let picked = $state(null);
  let busy = $state(false);
  let copyTo = $state("");

  export async function load() {
    try {
      [view, last] = await invoke("console_saves", { system });
    } catch (e) {
      view = null;
      error = String(e);
    }
  }
  $effect(() => {
    system;
    picked = null;
    load();
  });

  // ScummVM's cards (one a game) share their folder: the save's id tells them apart.
  const card = $derived(
    view?.cards.find((c) => c.path === picked?.card && c.entries.some((e) => e.id === picked?.id)) ?? null,
  );
  const entry = $derived(card?.entries.find((e) => e.id === picked?.id) ?? null);
  // Where the picked save can be copied: the other cards (GCI folders for
  // GameCube) romforge may change.
  const targets = $derived(
    view && card ? view.cards.filter((c) => c.path !== card.path && c.editable) : [],
  );
  $effect(() => {
    if (!targets.some((t) => t.path === copyTo)) copyTo = targets[0]?.path ?? "";
  });
  const importable = $derived((view?.cards ?? []).filter((c) => c.editable && (look === "ps1" || look === "ps2" || look === "game_cube")));

  function pick(c, e) {
    picked = { card: c.path, id: e.id };
  }

  async function change(action, what) {
    busy = true;
    try {
      const plan = await invoke("save_edit_plan", { system, action });
      if (plan.problem) {
        error = `Can't ${what}: ${plan.problem}.`;
        return;
      }
      if (!(await ask(`${plan.says}? Undo takes it back.`, { title: what[0].toUpperCase() + what.slice(1), kind: "warning" }))) return;
      note = `${await invoke("save_edit", { system, action })}: done.`;
      picked = null;
      await load();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function undo() {
    if (!(await ask(`Take back "${last}"?`, { title: "Undo", kind: "warning" }))) return;
    busy = true;
    try {
      note = `Taken back: ${await invoke("undo_save_edit", { system })}.`;
      await load();
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }

  function exportName() {
    if (look === "ps1") return `${entry.subtitle || entry.title}.mcs`;
    if (look === "ps2") return `${entry.id}.psu`;
    if (look === "game_cube") return entry.id.endsWith(".gci") ? entry.id : `${entry.serial}-${entry.title}.gci`.replace(/[/\\:]/g, "_");
    if (look === "slots") return entry.id;
    if (look === "titles") return `${entry.title} (${entry.serial}).zip`.replace(/[/\\:]/g, "_");
    return `${entry.id.replace(/\//g, "-")}.zip`;
  }

  async function exportSave() {
    const to = await pickTarget({ defaultPath: exportName(), title: "Export save" });
    if (!to) return;
    try {
      await invoke("export_save", { card: card.path, id: entry.id, to });
      note = `Written: ${to}`;
    } catch (e) {
      error = String(e);
    }
  }

  async function importSave(target) {
    const ext = look === "ps1" ? ["mcs"] : look === "ps2" ? ["psu"] : ["gci"];
    const file = await pickFile({ title: "Import a save", filters: [{ name: "Save file", extensions: ext }] });
    if (file) await change({ action: "import", file, card: target.path }, "import the save");
  }
</script>

{#if view}
  <div class="console">
    <div class="cards">
      {#each view.cards as c (`${c.path}\n${c.name}`)}
        <ConsoleCard card={c} {look} {picked} {pick} />
      {:else}
        <p class="hint">No saves for this system's own view yet.</p>
      {/each}
    </div>
    <aside class="side">
      {#if entry}
        <div class="about">
          {#if entry.banner}<img class="banner" class:shot={look === "slots"} src={entry.banner} alt="" />{/if}
          <div class="head">
            {#if entry.icon.frames.length}<SaveIcon icon={entry.icon} size={look === "saved_data" || look === "titles" ? 48 : 32} />{/if}
            <h3><bdi>{entry.title}</bdi></h3>
          </div>
          {#if entry.subtitle}<p><bdi>{entry.subtitle}</bdi></p>{/if}
          {#if entry.detail}<p class="hint"><bdi>{entry.detail}</bdi></p>{/if}
          <p class="hint">
            {[entry.serial, entry.blocks ? `${entry.blocks} block${entry.blocks === 1 ? "" : "s"}` : null, size(entry.size)].filter(Boolean).join(" · ")}
          </p>
          {#if entry.row}
            <button class="linkish" onclick={() => openGame(entry.row)}>{entry.game}: show in the library</button>
          {:else if entry.game}
            <p class="hint">{entry.game}</p>
          {/if}
        </div>
        <div class="actions">
          {#if targets.length && !["saved_data", "wii", "titles", "slots"].includes(look)}
            <label class="copy">
              <span>Copy to</span>
              <select bind:value={copyTo}>
                {#each targets as t}<option value={t.path}>{t.name}</option>{/each}
              </select>
              <button disabled={busy} onclick={() => change({ action: "copy", from: card.path, id: entry.id, to: copyTo }, "copy the save")}>Copy</button>
            </label>
          {/if}
          {#if look !== "vmu" && look !== "notes"}<button disabled={busy} onclick={exportSave}>Export…</button>{/if}
          {#if card.editable}
            <button class="danger" disabled={busy} onclick={() => change({ action: "delete", card: card.path, id: entry.id }, "delete the save")}>Delete…</button>
          {/if}
        </div>
      {:else}
        <p class="hint">Pick a save to copy, export or delete it.</p>
      {/if}
      <div class="actions more">
        {#each importable as c (c.path)}
          <button disabled={busy} onclick={() => importSave(c)}>Import into {c.name}…</button>
        {/each}
        {#if last}<button disabled={busy} onclick={undo} title={last}>Undo: {last}</button>{/if}
      </div>
    </aside>
  </div>
{/if}

<style>
  .console { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1.5fr) minmax(15rem, 1fr); gap: 0.6rem; }
  .cards { overflow-y: auto; min-height: 0; display: flex; flex-wrap: wrap; align-content: flex-start; gap: 0.6rem; }
  .cards > :global(*) { flex: 1 1 18rem; }
  .side { border-left: 1px solid var(--line); padding: 0 0 1rem 0.9rem; overflow-y: auto; min-width: 0; display: flex; flex-direction: column; gap: 0.8rem; }
  .about p { margin: 0.2rem 0; font-size: 0.85rem; overflow-wrap: anywhere; }
  .head { display: flex; align-items: center; gap: 0.6rem; }
  h3 { margin: 0.3rem 0; font-size: 1rem; overflow-wrap: anywhere; }
  .banner { width: 100%; max-width: 288px; image-rendering: pixelated; border-radius: var(--radius-small); display: block; }
  .banner.shot { image-rendering: auto; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; }
  .actions.more { flex-direction: column; align-items: flex-start; }
  .copy { display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; font-size: 0.85rem; }
  .copy select { max-width: 14rem; }
  .linkish { border: none; background: none; padding: 0; color: var(--accent); cursor: pointer; text-align: left; font: inherit; }
  .linkish:hover { text-decoration: underline; }
  @media (max-width: 900px) {
    .console { grid-template-columns: 1fr; }
    .side { border-left: none; padding-left: 0; }
  }
</style>
