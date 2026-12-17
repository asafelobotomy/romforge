<script>
  import { artSrc } from "./lib.js";
  import { accents, loadAccents } from "./accents.svelte.js";

  // A platform's picture (its logo or icon, Settings' icon theme), else its
  // badge in its maker's colour, as the sidebar draws them; `size` in rem
  // (the height; the width is a little more).
  let { system, short, icons = {}, iconStyle = "", size = 1.6 } = $props();
  loadAccents();
  let failed = $state(false);
  let file = $derived(icons[system]);
</script>

{#if file && !failed}
  <img class="mark" class:logo={iconStyle === "logo"} style:--h="{size}rem" src={artSrc(file)} alt="" onerror={() => (failed = true)} />
{:else}
  <span class="mark pm-badge" style:--h="{size}rem" style:--maker={accents[system]}>{short}</span>
{/if}

<style>
  .mark { flex: none; box-sizing: border-box; width: calc(var(--h) * 1.3); height: var(--h); object-fit: contain; }
  .mark.logo { padding: 0.1rem 0.15rem; background: #f4f4f4; border-radius: 2px; }
  .pm-badge { display: grid; place-items: center; overflow: hidden; border-radius: 2px; background: var(--maker, #5c5c6a); color: #fff; font: 700 calc(var(--h) * 0.34) / 1 ui-monospace, monospace; letter-spacing: 0; white-space: nowrap; }
</style>
