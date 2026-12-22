<script>
  import ErrorLine from "./ErrorLine.svelte";
  import { run } from "./jobs.svelte.js";

  // Search's "Name as suggested": the selected rows that need naming, each
  // with its strongest suggestion; the ticked ones are named by it (a
  // translation or hack as one when its name says so), never verified.
  // Only a name match or better can be ticked; weaker ones go to Search.
  // `call` reports errors on the status line; `load` reloads the library.
  // Naming is a job in the queue (footer): the dialog closes.
  // Auto-identify (`auto`) is the same list for every file no hash
  // identified (or the selected ones), where only the sure suggestions can
  // be ticked: several facts agree, one from the file itself, none
  // contradicts and no other game fits as well. The rest say why.
  let { open = $bindable(false), note = $bindable(""), call, load, searchFor } = $props();
  let busy = $state("");
  let items = $state.raw([]);
  let ticked = $state({});
  let error = $state("");
  let auto = $state(false);

  const strong = (it) => (auto ? !!it.sure : it.acceptable);
  const label = (s) => s.derived ? `${s.derived.relation} of ${s.title}${s.derived.tag ? ` (${s.derived.tag})` : ""}` : s.title;
  const rest = $derived(items.filter((it) => !strong(it)).map((it) => it.row_id));
  const n = $derived(items.filter((it) => ticked[it.row_id]).length);

  export async function openNaming(only, sure = false) {
    error = "";
    auto = sure;
    if (auto && !only?.length) only = null;
    const q = (await call("search_queue", { only }))?.filter((it) => it.need === "identify");
    if (!q) return; // the status line says why
    if (!q.length) {
      note = only ? "Nothing selected needs naming: each is matched by hash or named by you." : "Nothing is unidentified.";
      return;
    }
    items = q;
    ticked = Object.fromEntries(q.map((it) => [it.row_id, strong(it)]));
    open = true;
  }

  async function name() {
    const only = items.filter((it) => ticked[it.row_id]).map((it) => it.row_id);
    open = false;
    const done = await run(auto ? `Auto-identifying ${only.length} games…` : `Naming ${only.length} games…`, auto ? "search_auto" : "search_accept", { only });
    if (done) {
      const named = done.filter((d) => d.named).length;
      const left = done.filter((d) => !d.named);
      note = `Named ${named} (identified by you, never verified)` + (left.length ? `; left ${left.length}: ${left.map((d) => `${d.file} (${d.why_not})`).join("; ")}` : "");
    }
    await load();
  }
</script>

{#if open}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && !busy && (open = false)}>
    <div class="dialog wide-dialog" role="dialog" aria-modal="true" aria-labelledby="name-title">
      <h2 id="name-title">{auto ? "Auto-identify" : "Name as suggested"}</h2>
      {#if auto}
        <p class="hint">
          {items.filter(strong).length} of {items.length} can be named for sure: at least three facts agree (title, header title and
          platform, serial, size, CRC32, region, a patch beside it), one read from the file itself, nothing contradicts and no
          other game fits as well. They show as "identified by you", marked as romforge's pick, never verified; Forget undoes
          it and keeps romforge from naming it again. The others say why.
        </p>
      {:else}
      <p class="hint">
        Each ticked file is named by its suggestion, as you would in Search: "identified by you", or a translation or hack of
        the game when its name says so. Nothing is verified, and Forget undoes it. Only a name match or better can be
        ticked.
      </p>
      {/if}
      <ul class="choices">
        {#each items as it (it.row_id)}
          <li class:weak={!strong(it)}>
            <input type="checkbox" bind:checked={ticked[it.row_id]} disabled={!strong(it) || !!busy} aria-label="Name {it.title}" />
            <span class="file" title={it.title}>{it.title}</span>
            {#if it.suggestion}
              <span class="to" title={it.suggestion.evidence.map((e) => `${e.agrees ? "+" : "−"} ${e.text}`).join("\n")}>
                → {label(it.suggestion)} <span class="sys">{it.suggestion.system}</span>
              </span>
              {#if auto}
                <span class="band" title={it.sure ?? it.doubt ?? ""}>{it.sure ? `${it.sure.split("; ").length} facts agree` : it.doubt}</span>
              {:else}
                <span class="band">{it.suggestion.band.replaceAll("_", " ")}</span>
              {/if}
            {:else}
              <span class="to hint">no suggestion</span><span></span>
            {/if}
          </li>
        {/each}
      </ul>
      {#if error}<ErrorLine text={error} cls="error" />{/if}
      <div class="actions">
        {#if rest.length}
          <button onclick={() => ((open = false), searchFor(rest))} disabled={!!busy} title="Close this without naming anything, and go through the files that can't be ticked one by one">Search {rest.length === items.length ? "these" : "the other"} {rest.length} one by one…</button>
          <span class="spacer"></span>
        {/if}
        <button onclick={() => (open = false)} disabled={!!busy}>Close</button>
        <button class="primary" onclick={name} disabled={!n || !!busy}>{busy || `Name ${n}`}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .choices { list-style: none; padding: 0; margin: 0.4rem 0 0; max-height: 24rem; overflow-y: auto; }
  .choices li { display: grid; grid-template-columns: auto minmax(0, 1fr) minmax(0, 1.2fr) auto; gap: 0.6rem; align-items: center; padding: 0.3rem 0; border-bottom: 1px solid var(--line); font-size: 0.85rem; }
  .choices li.weak { color: var(--muted); }
  .file, .to { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sys, .band { color: var(--muted); font-size: 0.75rem; }
  .band { max-width: 16rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
