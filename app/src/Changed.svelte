<script>
  import { isChanged, putBack, standardOf, words } from "./changes.js";

  // Marks a setting that isn't at its default, as uQ Settings does: put it
  // first in the setting's section and the section is tinted (app.css),
  // with a button that puts the default back. For a draft of the settings
  // name the `keys` the section holds; for anything else say `when` it is
  // changed and how to go `back`. `text`: the default in words.
  let { draft = $bindable(null), keys = [], when, back, text } = $props();
  const changed = $derived(when ?? (!!draft && isChanged(draft, keys)));
  const was = $derived(text ?? (keys.length === 1 ? words(standardOf(keys[0])) : ""));
  const tip = $derived(`Changed from the default${was ? ` (${was})` : ""}. Click to put it back.`);
</script>

{#if changed}
  <button type="button" class="changed-mark" title={tip} aria-label={tip} onclick={() => (back ? back() : putBack(draft, keys))}>
    <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
      <path d="M7 9a7 7 0 1 1-1.5 6M6 4v5.5h5.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  </button>
{/if}
