<script>
  import { artSrc } from "./lib.js";
  import { iconSvg } from "./facts.js";
  import { accents, loadAccents } from "./accents.svelte.js";
  import UiIcon from "./UiIcon.svelte";
  import ContextMenu from "./ContextMenu.svelte";
  import { platformMenu } from "./gameMenu.js";

  // The Dashboard on top, the platforms down the left (all games, each
  // platform, the unidentified files), and the Saves, Achievements, DATs,
  // BIOS and Organize screens at the foot.
  // `icons`: system key -> file of its picture; one that fails to load
  // keeps its badge, also after the next load (no retry, no flicker).
  // `needs`: systems whose emulator lacks a required BIOS file.
  // `platforms`: the ones shown (a hidden one comes back from the Hidden
  // list); a right click, or a pad's Select, on one offers to hide it.
  let { platforms, games, view, platform = $bindable(), icons, iconStyle, show, needs = [] } = $props();
  let menu = $state(null);
  function openMenu(e, p, x, y) {
    if (!p.system) return;
    e.preventDefault();
    const box = e.currentTarget.getBoundingClientRect();
    menu = { ...platformMenu(p, () => platform === p.system && (platform = "*")), x: x ?? box.right, y: y ?? box.top };
  }
  loadAccents();
  let lacking = $derived(new Map(needs.map((n) => [n.system, n.emulator])));
  let failed = $state(new Set());
</script>

<nav class="platforms" aria-label="Platforms">
  <button class="plat small" class:active={view === "dashboard"} onclick={() => show("dashboard")}><UiIcon name="dashboard" size={22} /><span class="pname">Dashboard</span></button>
  <button class="plat" class:active={view === "library" && platform === "*"} onclick={() => { show("library"); platform = "*"; }}>
    <span class="icon all">{@html iconSvg("library")}</span><span class="pname">All games</span><span class="count">{games}</span>
  </button>
  {#each platforms as p}
    <button
      class="plat"
      class:active={view === "library" && platform === (p.system ?? "")}
      onclick={() => { show("library"); platform = p.system ?? ""; }}
      oncontextmenu={(e) => openMenu(e, p, e.clientX, e.clientY)}
      onpad={(e) => e.detail === "context" && openMenu(e, p)}
      title={p.name}
    >
      {#if !p.system}
        <span class="icon unknown">{@html iconSvg("unknown")}</span>
      {:else if icons[p.system] && !failed.has(icons[p.system])}
        <img class="picon" class:logo={iconStyle === "logo"} src={artSrc(icons[p.system])} alt="" onerror={() => (failed = new Set(failed).add(icons[p.system]))} />
      {:else}
        <span class="pbadge" style:--maker={accents[p.system]}>{p.short}</span>
      {/if}
      <span class="pname">{p.name}</span>
      {#if p.system && lacking.has(p.system)}
        <span
          class="bios"
          role="link"
          tabindex="-1"
          title={`${lacking.get(p.system)} lacks a required BIOS file: see BIOS`}
          onclick={(e) => { e.stopPropagation(); show("bios"); }}
          onkeydown={() => {}}
        >BIOS</span>
      {/if}
      <span class="count">{p.games}</span>
    </button>
  {/each}
  <span class="spacer"></span>
  {#each [["saves", "Saves"], ["achievements", "Achievements"], ["dats", "DATs"], ["bios", "BIOS"], ["organize", "Organize"]] as [key, label]}
    <button class="plat small" class:active={view === key} onclick={() => show(key)}><UiIcon name={key} size={22} /><span class="pname">{label}</span></button>
  {/each}
</nav>
<ContextMenu bind:menu />

<style>
  .platforms { display: flex; flex-direction: column; gap: 0.15rem; padding: 0.4rem; border-right: 1px solid var(--line); overflow-y: auto; }
  .plat { display: flex; flex-direction: column; align-items: center; border: none; padding: 0.4rem 0.2rem; border-radius: var(--radius-control); gap: 0.15rem; }
  .plat:hover { background: var(--accent-bg); }
  .plat.active { background: var(--accent); color: var(--accent-text, white); }
  .plat.small { font-size: 0.8rem; padding: 0.3rem 0.1rem; }
  /* One word each: small enough for "Achievements", never broken in two. */
  .plat.small .pname { font-size: 0.68rem; overflow-wrap: normal; hyphens: manual; }
  .icon { width: 3rem; height: 2.4rem; border-radius: var(--radius-control); display: grid; place-items: center; font-size: 0.7rem; font-weight: 700; letter-spacing: 0.02em; color: white; background: #6b7078; }
  .picon { width: 3rem; height: 2.4rem; object-fit: contain; }
  /* Logos are often dark lettering on nothing: on a light tile. */
  .picon.logo { box-sizing: border-box; padding: 0.2rem 0.25rem; background: #f4f4f4; border-radius: var(--radius-control); }
  .icon.all { background: var(--accent); }
  /* Files no platform could be found for. */
  .icon.unknown { background: #6b7078; }
  /* A platform's whole name, wrapped (never cut short), in bold. */
  .pname { font-size: 0.72rem; font-weight: 700; text-align: center; line-height: 1.15; white-space: normal; overflow-wrap: anywhere; hyphens: auto; max-width: 100%; }
  .count { font-size: 0.7rem; color: var(--muted); }
  /* The emulator Play would use lacks a required BIOS file. */
  .bios { font-size: 0.6rem; font-weight: 700; padding: 0 0.3rem; border-radius: 999px; background: var(--bad); color: #fff; cursor: pointer; }
  .plat.active .count { color: #fffc; }
</style>
