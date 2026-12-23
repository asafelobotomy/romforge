<script>
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { edit } from "./jobs.svelte.js";
  import { connectedPads, padOptions } from "./padchoice.js";

  // "Settings for this game": the settings RetroArch (a game override) and
  // DuckStation (its game settings file) can have for one game, each "the
  // emulator's setting" unless set here. The core writes them where the
  // emulator reads them when the game starts. The screen filter can be set for
  // a game in any emulator, frame generation (lsfg-vk) in any that draws with
  // Vulkan.
  let { row, note = $bindable(""), error = $bindable("") } = $props();

  let view = $state(null);
  let draft = $state({});
  // The game the form holds: what Save writes to, whatever `row` is now.
  let shownFor = $state(null);
  let asked = 0;

  async function load() {
    const seq = ++asked;
    const game = { system: row.system, title: row.title };
    // Not another game's values while this one's are on their way.
    if (shownFor?.system !== game.system || shownFor?.title !== game.title) view = null;
    const got = await invoke("game_settings", game).catch(() => null);
    if (seq !== asked) return;
    view = got;
    connectedPads().then((p) => (pads = p));
    draft = { ...(got?.values ?? {}) };
    shownFor = game;
  }
  $effect(() => {
    row.system;
    row.title;
    // Not on what load() itself sets: it would load again without end.
    untrack(load);
  });

  let pads = $state([]);
  const options = (s) =>
    s.kind === "bool" ? [["true", "On"], ["false", "Off"]] : s.kind === "pad" ? padOptions(pads, draft[s.key]) : s.choices;
  const names = { retroarch: "RetroArch", duckstation: "DuckStation" };

  async function save() {
    if (!shownFor) return;
    error = "";
    try {
      await edit("Saving this game's settings…", "set_game_settings", { ...shownFor, values: draft });
      note = "This game's settings are saved; they apply when it next starts.";
      await load();
    } catch (e) {
      error = String(e).replace(/^settings: /, "");
    }
  }
</script>

{#if view?.settings.length}
  <div class="group">
    <h3>Settings for this game</h3>
    <p class="hint">Only for this game, over the emulator's own. DuckStation needs the disc's serial, read when it was scanned. Frame generation changes a running game at once, if it started with it; so does the screen filter in Steam's Game Mode.</p>
    <dl class="facts">
      {#each view.settings as g}
        <dt><label for="game-{g.setting.key}">{g.setting.label}</label></dt>
        <dd>
          <select id="game-{g.setting.key}" value={draft[g.setting.key] ?? ""} onchange={(ev) => (draft[g.setting.key] = ev.currentTarget.value)} title={g.setting.hint}>
            <option value="">The emulator's setting</option>
            {#each options(g.setting) as [v, label]}<option value={v}>{label}</option>{/each}
          </select>
          <span class="hint">{g.setting.key === "filter" ? "Any emulator" : g.setting.key.startsWith("framegen") ? "Any emulator that draws with Vulkan" : g.emulators.map((e) => names[e] ?? e).join(", ")}</span>
        </dd>
      {/each}
    </dl>
    <button onclick={save}>Save for this game</button>
  </div>
{:else if view}
  <p class="hint">No emulator for this platform reads settings of a game's own (RetroArch and DuckStation do).</p>
{/if}
