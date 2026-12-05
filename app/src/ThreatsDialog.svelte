<script>
  import ErrorLine from "./ErrorLine.svelte";
  import { flagged, act, showFlagged } from "./threats.svelte.js";

  // Flagged files: what the antivirus found as a scan or BIOS import first
  // saw them, and what to do with each. Held files stay out of the library
  // until you choose; nothing here happens without a click.
  const STATES = {
    held: "Held out of your library",
    warned: "In your library (Settings: warn only)",
    quarantined: "In quarantine",
    allowed: "Allowed in",
    deleted: "Deleted",
  };
  let confirming = $state(null);
  const name = (p) => p.split("/").pop();
  const folder = (p) => p.slice(0, p.length - name(p).length);
</script>

{#if flagged.open}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && (flagged.open = false)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="threats-title">
      <h2 id="threats-title">Flagged files</h2>
      <p class="hint">
        The antivirus flagged these when romforge first looked at them. Quarantine moves a file out of reach (into oysterAV's quarantine when oysterAV is installed,
        else romforge's own); Allow lets a false alarm into your library at the next scan.
      </p>
      {#if flagged.error}<ErrorLine text={flagged.error} />{/if}
      {#if flagged.list.length}
        <ul class="list">
          {#each flagged.list as t (t.id)}
            <li>
              <div class="what">
                <span class="file" title={t.path}>{name(t.path)}</span>
                <span class="hint where" title={t.path}>{folder(t.path)}</span>
                <span class="threat">{t.threat}</span>
                <span class="hint">{t.engine} · {STATES[t.state] ?? t.state}</span>
              </div>
              <div class="do">
                {#if t.state === "held" || t.state === "warned"}
                  <button class="primary" onclick={() => act(t.id, "quarantine")}>Quarantine</button>
                  <button onclick={() => act(t.id, "allow")} title="A false alarm: the next scan of its folder adds it">Allow</button>
                {:else if t.state === "quarantined"}
                  <button onclick={() => act(t.id, "restore")} title="Put it back where it was, still held out of the library">Restore</button>
                  {#if confirming === t.id}
                    <button class="danger" onclick={() => ((confirming = null), act(t.id, "delete"))}>Delete for good</button>
                  {:else}
                    <button onclick={() => (confirming = t.id)}>Delete…</button>
                  {/if}
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="hint">Nothing flagged{flagged.all ? "" : " and waiting"}.</p>
      {/if}
      <div class="actions">
        {#if !flagged.all}<button onclick={() => showFlagged(true)}>Show all, past ones too</button>{/if}
        <span class="spacer"></span>
        <button onclick={() => (flagged.open = false)}>Close</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .list { list-style: none; padding: 0; margin: 0 0 0.75rem; max-height: 24rem; overflow-y: auto; }
  .list li { display: flex; align-items: center; gap: 0.75rem; padding: 0.5rem 0; border-bottom: 1px solid var(--line); }
  .what { flex: 1; min-width: 0; display: grid; gap: 0.1rem; }
  .file { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .where { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin: 0; }
  .threat { color: var(--bad); }
  .do { display: flex; gap: 0.4rem; flex: none; }
  .danger { color: var(--bad); border-color: var(--bad); }
</style>
