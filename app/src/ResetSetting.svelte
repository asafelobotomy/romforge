<script>
  import { invoke } from "@tauri-apps/api/core";
  import ErrorLine from "./ErrorLine.svelte";
  import { run } from "./jobs.svelte.js";
  import { size } from "./lib.js";

  // Settings → Reset: pick what to wipe, see what each holds, then type
  // RESET to confirm. Nothing is picked to begin with. The window reloads
  // afterwards, so nothing shown still holds what went.
  const WORD = "RESET";
  let open = $state(false);
  let parts = $state(null);
  let picked = $state({});
  let typed = $state("");
  let error = $state("");
  let busy = $state(false);
  let results = $state(null);

  const chosen = $derived((parts ?? []).filter((p) => picked[p.key]));
  const lost = $derived(chosen.filter((p) => p.irreplaceable));

  async function start() {
    open = true;
    parts = null;
    picked = {};
    typed = "";
    error = "";
    results = null;
    try {
      parts = await invoke("reset_preview");
    } catch (e) {
      error = String(e);
    }
  }

  function amount(p) {
    if (!p.available) return "No RomForge folder";
    if (!p.items && !p.bytes) return "Empty";
    const n = `${p.items.toLocaleString()} item${p.items === 1 ? "" : "s"}`;
    return p.bytes ? `${n}, ${size(p.bytes)}` : n;
  }

  // Settings kept by this window, not the library: views and sort orders.
  function forgetWindowSettings() {
    const mine = (k) => /^(sort:|view:|romforge\.)/.test(k);
    for (const k of Object.keys(localStorage)) if (mine(k)) localStorage.removeItem(k);
  }

  async function reset() {
    if (typed.trim().toUpperCase() !== WORD || !chosen.length) return;
    busy = true;
    error = "";
    const keys = chosen.map((p) => p.key);
    const done = await run("Resetting romforge…", "reset_romforge", { parts: keys });
    busy = false;
    if (done === null) {
      error = "The reset didn't run: see the status line.";
      return;
    }
    if (keys.includes("settings")) forgetWindowSettings();
    results = done;
    if (done.every((d) => !d.error)) location.reload();
  }

  const nameOf = (key) => parts?.find((p) => p.key === key)?.name ?? key;
</script>

<section class="setting">
  <span class="flabel">Reset romforge</span>
  <p class="hint">
    Start again, in part or whole: settings, the library list, DATs, downloaded databases, metadata and art, BIOS files,
    games, saves or downloaded emulators. You pick which, see what each holds, and confirm before anything goes.
  </p>
  <button class="danger" onclick={start}>Reset romforge…</button>
</section>

{#if open}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && !busy && (open = false)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="reset-title">
      <h2 id="reset-title">Reset romforge</h2>
      {#if results}
        <p>Some parts couldn't be reset:</p>
        <ul class="hint">
          {#each results as d}
            <li>{nameOf(d.part)}: {d.error ? d.error : "reset"}</li>
          {/each}
        </ul>
        <div class="actions"><button class="primary" onclick={() => location.reload()}>Reload romforge</button></div>
      {:else}
        <p class="hint">Tick what to wipe. Deleted files don't go to the trash; this can't be undone.</p>
        {#if !parts && !error}<p class="hint" role="status">Measuring…</p>{/if}
        {#if parts}
          <ul class="parts">
            {#each parts as p (p.key)}
              <li class:off={!p.available}>
                <label class="toggle">
                  <input type="checkbox" bind:checked={picked[p.key]} disabled={!p.available || busy} />
                  <span class="name">{p.name}</span>
                  <span class="amount">{amount(p)}</span>
                </label>
                <p class="hint">{p.about}{#if p.irreplaceable}{" "}<strong class="warn">Can't be downloaded again.</strong>{/if}</p>
              </li>
            {/each}
          </ul>
          {#if chosen.length}
            {#if lost.length}
              <p class="warn" role="alert">
                {lost.map((p) => p.name).join(", ")}: back them up first if you may want them; romforge can't get them back.
              </p>
            {/if}
            <label for="reset-word">Type {WORD} to confirm</label>
            <input id="reset-word" bind:value={typed} autocomplete="off" disabled={busy} />
          {/if}
        {/if}
        {#if error}<ErrorLine text={error} />{/if}
        <div class="actions">
          <button onclick={() => (open = false)} disabled={busy}>Keep everything</button>
          <button
            class="danger"
            onclick={reset}
            disabled={busy || !chosen.length || typed.trim().toUpperCase() !== WORD}
          >
            {busy ? "Resetting…" : chosen.length ? `Reset ${chosen.length} part${chosen.length === 1 ? "" : "s"}` : "Reset"}
          </button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .parts { list-style: none; padding: 0; margin: 0.5rem 0; }
  .parts li { padding: 0.35rem 0; border-top: 1px solid var(--line); }
  .parts li.off { opacity: 0.6; }
  .parts .toggle { display: flex; align-items: center; gap: 0.5rem; margin: 0; font-size: 0.95rem; }
  .parts .name { font-weight: 600; flex: 1; }
  .parts .amount { color: var(--muted); font-size: 0.85rem; }
  .parts .hint { margin: 0.1rem 0 0 1.6rem; }
  .warn { color: var(--warn); }
  .danger { color: var(--bad); border-color: var(--bad); }
  #reset-word { width: 100%; box-sizing: border-box; }
</style>
