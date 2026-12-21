<script>
  import { invoke } from "@tauri-apps/api/core";

  // Emulator Settings → Global: the emulator each platform's games start
  // in. romforge recommends the best one installed (or the one to
  // install), and Play uses it unless you pick another; a pick that is no
  // longer installed gives way to the recommendation. `view`: what is
  // installed, so the list is looked at again after an install.
  let { view, error = $bindable("") } = $props();
  let platforms = $state([]);
  let saving = $state("");

  async function load() {
    try {
      platforms = await invoke("platform_emulators");
    } catch (e) {
      error = String(e).replace(/^(settings|launch): /, "");
    }
  }
  $effect(() => {
    void view;
    load();
  });

  const label = (p, n) => p.labels[n] ?? n;

  async function pick(p, name) {
    error = "";
    saving = p.system;
    try {
      await invoke("set_platform_emulator", { system: p.system, name: name || null });
      await load();
    } catch (e) {
      error = String(e).replace(/^(settings|launch): /, "");
    }
    saving = "";
  }
</script>

<section class="setting">
  <span class="flabel">Emulator for each platform</span>
  <p class="hint">What Play starts a platform's games in. romforge recommends the best emulator you have installed and uses it unless you pick another; if yours is uninstalled, the recommendation takes over. A game's own pick (fullscreen mode's Emulator menu) still comes first.</p>
  {#if !platforms.length}
    <p class="hint">No platform to show yet: add games, or install an emulator.</p>
  {/if}
  <ul class="list">
    {#each platforms as p (p.system)}
      {@const gone = p.picked && !p.installed.includes(p.picked)}
      <li>
        <label for="pe-{p.system}">{p.name}</label>
        {#if p.installed.length}
          <select id="pe-{p.system}" value={gone ? "" : (p.picked ?? "")} disabled={saving === p.system} onchange={(ev) => pick(p, ev.currentTarget.value)}>
            <option value="">Recommended: {label(p, p.installed[0])}</option>
            {#each p.installed as n}<option value={n}>{label(p, n)}{n === p.installed[0] ? " (recommended)" : ""}</option>{/each}
          </select>
        {:else}
          <span class="hint">Nothing installed plays it. Recommended: {label(p, p.recommended)} (Install for my games gets it).</span>
        {/if}
        {#if gone}<span class="hint">Your pick, {label(p, p.picked)}, isn't installed: the recommendation is used.</span>{/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  .list { list-style: none; padding: 0; margin: 0; }
  .list li { display: grid; grid-template-columns: minmax(8rem, 14rem) 1fr; gap: 0.2rem 0.6rem; align-items: center; padding: 0.3rem 0; border-top: 1px solid var(--line); }
  .list li .hint { margin: 0; grid-column: 2; }
  select { max-width: 100%; }
</style>
