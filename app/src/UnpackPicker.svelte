<script>
  import { displayTitle } from "./labels.js";
  import { UNPACK_CHOICES } from "./unpack.js";

  // Play on a ScummVM game still in its archive: how to unpack it first
  // (unpack.js). `ask(game)` opens it and resolves to the choice's `how`,
  // or null when it is closed.
  let { open = $bindable(false) } = $props();
  let game = $state(null);
  let list = $state(null);
  let done = () => {};

  export function ask(g) {
    game = g;
    open = true;
    return new Promise((resolve) => (done = resolve));
  }
  function pick(how) {
    open = false;
    done(how);
  }
  // The first choice has the focus, so Enter (or a pad's A) takes it.
  $effect(() => void (open && list?.querySelector("button")?.focus()));
</script>

{#if open && game}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && pick(null)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="unpack-title">
      <h2 id="unpack-title">Play {displayTitle(game)}</h2>
      <p class="hint">It is still in its archive, and ScummVM can't play from one. Unpack it first:</p>
      <ul class="choices" bind:this={list}>
        {#each UNPACK_CHOICES as c (c.how)}
          <li>
            <button class:primary={c.how === "here"} onclick={() => pick(c.how)}>{c.label}</button>
            <span class="hint">{c.hint}</span>
          </li>
        {/each}
      </ul>
      <div class="actions"><button onclick={() => pick(null)}>Cancel</button></div>
    </div>
  </div>
{/if}

<style>
  .choices { list-style: none; padding: 0; margin: 0.4rem 0 0.6rem; }
  .choices li { display: grid; grid-template-columns: 11rem minmax(0, 1fr); gap: 0.75rem; align-items: center; padding: 0.45rem 0; border-bottom: 1px solid var(--line); }
  .choices .hint { margin: 0; }
</style>
