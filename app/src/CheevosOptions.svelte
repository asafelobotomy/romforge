<script>
  import { invoke } from "@tauri-apps/api/core";
  import { POSITIONS } from "./cheevos.js";

  // How achievements are tracked and shown. Saved as each is changed;
  // the emulators get it at their next start. `options` is the page's
  // copy, replaced by what was saved.
  let { options = $bindable(), tracking = [], onclose, signOut } = $props();
  let error = $state("");
  // romforge's own emulator names for the list of those that track.
  const NAMES = { retroarch: "RetroArch", duckstation: "DuckStation", pcsx2: "PCSX2", ppsspp: "PPSSPP", dolphin: "Dolphin", flycast: "Flycast" };

  async function save(change) {
    error = "";
    try {
      options = await invoke("cheevos_set_options", { options: { ...options, ...change } });
    } catch (e) {
      error = String(e);
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="ra-options-title">
    <h2 id="ra-options-title">Achievement options</h2>
    <div class="setting">
      <label class="toggle"><input type="checkbox" checked={options.track} onchange={(e) => save({ track: e.currentTarget.checked })} /> Sign my emulators in</label>
      <p class="hint">
        Each time a game starts: {tracking.map((t) => NAMES[t] ?? t).join(", ")}. Other emulators don't speak to
        RetroAchievements, so play those systems through RetroArch to earn achievements.
      </p>
    </div>
    <div class="setting">
      <label class="toggle"><input type="checkbox" checked={options.hardcore} onchange={(e) => save({ hardcore: e.currentTarget.checked })} /> Hardcore mode</label>
      <p class="hint">Unlocks count double on the site, but save states, rewind, slow motion and cheats are off while you play.</p>
    </div>
    <div class="setting">
      <label class="toggle"><input type="checkbox" checked={options.popups} onchange={(e) => save({ popups: e.currentTarget.checked })} /> Show a pop-up when I earn an achievement</label>
      <p class="hint">In the game (by the emulator), and in romforge when you're back from it.</p>
      <label for="ra-position">Where pop-ups appear</label>
      <select id="ra-position" value={options.position} disabled={!options.popups} onchange={(e) => save({ position: e.currentTarget.value })}>
        {#each POSITIONS as [v, label]}<option value={v}>{label}</option>{/each}
      </select>
      <p class="hint">RetroArch, DuckStation, PCSX2 and PPSSPP put theirs there; Dolphin and Flycast keep their own place.</p>
    </div>
    <div class="setting">
      <label class="toggle"><input type="checkbox" checked={options.sounds} onchange={(e) => save({ sounds: e.currentTarget.checked })} /> Play a sound on unlocks</label>
    </div>
    <div class="setting">
      <label class="toggle"><input type="checkbox" checked={options.hide_locked} onchange={(e) => save({ hide_locked: e.currentTarget.checked })} /> Hide achievements I haven't earned</label>
      <p class="hint">Their titles and descriptions stay hidden on this page until you earn them, so nothing is spoiled.</p>
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      <button onclick={signOut} title="Forget the account here and sign your emulators out">Sign out</button>
      <span class="spacer"></span>
      <button class="primary" onclick={onclose}>Close</button>
    </div>
  </div>
</div>

<style>
  .setting { padding: 0.5rem 0; border-top: 1px solid var(--line); }
  .setting:first-of-type { border-top: none; }
  .setting label[for] { display: block; font-weight: 600; margin-top: 0.4rem; }
  .error { color: var(--bad); }
  .actions { display: flex; gap: 0.5rem; margin-top: 0.75rem; }
  .spacer { flex: 1; }
</style>
