<script>
  import { pad } from "./pad.svelte.js";
  import PadBar from "./PadBar.svelte";
  import PadChoices from "./PadChoices.svelte";
  import PadFiles from "./PadFiles.svelte";
  import PadKeyboard from "./PadKeyboard.svelte";

  // What the desktop shows for a game pad: the bar with its buttons, and
  // over everything the pickers a pad can use where the mouse and keyboard
  // have the system's (drop-downs, typing, questions, files). The keyboard
  // is last: it opens over the file picker's name field.
  let q = $derived(pad.question);
</script>

{#if pad.files}<PadFiles {...pad.files} />{/if}
{#if q}
  <div class="scrim over" role="presentation" onclick={(e) => e.target === e.currentTarget && q.done(false)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-label={q.title ?? "romforge"}>
      <h2>{q.title ?? "romforge"}</h2>
      <p class="says">{q.message}</p>
      <div class="actions">
        <button data-pad-first={q.kind === "warning" ? "" : undefined} onclick={() => q.done(false)}>{q.cancelLabel ?? "No"}</button>
        <button class="primary" data-pad-first={q.kind === "warning" ? undefined : ""} onclick={() => q.done(true)}>{q.okLabel ?? "Yes"}</button>
      </div>
    </div>
  </div>
{/if}
{#if pad.choices}<PadChoices el={pad.choices.el} />{/if}
{#if pad.typing}<PadKeyboard el={pad.typing.el} />{/if}
{#if pad.on}<PadBar />{/if}

<style>
  .over { z-index: 70; }
  .says { white-space: pre-line; margin: 0; }
</style>
