<script>
  import Changed from "./Changed.svelte";
  // How many copies of each save folder romforge keeps outside `Saves/`
  // (the data trees of RPCS3, Cemu, the 3DS emulators and Dolphin's Wii NAND).
  let { draft = $bindable() } = $props();
</script>

<section class="setting">
  <Changed bind:draft keys={["save_copies"]} />
  <label class="flabel" for="save-copies">Copies of each save</label>
  <select id="save-copies" bind:value={draft.save_copies}>
    {#each [1, 3, 5, 10, 20] as n}<option value={n}>{n}</option>{/each}
    <!-- A number set with the CLI stays as it is. -->
    {#if ![1, 3, 5, 10, 20].includes(draft.save_copies)}<option value={draft.save_copies}>{draft.save_copies}</option>{/if}
  </select>
  <p class="hint">Saves that have to stay inside an emulator's own data are copied into Saves/ after a game ends. This many copies of each stay, newest first, so a broken save doesn't replace the good one.</p>
</section>
