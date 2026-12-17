<script>
  import Sidebar from "../src/Sidebar.svelte";
  import DashboardView from "../src/DashboardView.svelte";
  let { lib } = $props();
  let platform = $state("*");
</script>
<div class="app"><div class="body">
  <Sidebar {lib} games={85} view="dashboard" bind:platform icons={{}} iconStyle="" show={() => {}} needs={[{ system: "ps2", emulator: "PCSX2" }]} />
  <DashboardView active={true} icons={{}} iconStyle="" go={() => {}} convert={() => {}} />
</div></div>
<style>
  .app { display: flex; flex-direction: column; height: 100vh; }
  .body { flex: 1; display: grid; grid-template-columns: 6.5rem minmax(0, 1.2fr) minmax(0, 1fr); min-height: 0; }
</style>
