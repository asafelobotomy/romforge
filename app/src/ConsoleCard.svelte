<script>
  import SaveIcon from "./SaveIcon.svelte";
  import { size } from "./lib.js";
  import { ago } from "./labels.js";

  // One card or folder of saves, drawn after its console's own screen (in
  // romforge's colours, never the console maker's art): a PS1 card's 3 × 5
  // blocks, GameCube's list of banners and comments, the XMB's Saved Data
  // list (PSP, PS3), PS2's Browser colours, the
  // VMU's file manager, N64 and Saturn's text lists, Wii's grid of banners. Picking a save selects it.
  let { card, look, picked = null, pick } = $props();

  const isPicked = (e) => picked?.card === card.path && picked?.id === e.id;
  // PS1: which save each of the 15 blocks holds, and whether it is the
  // save's first block.
  const blocks = $derived.by(() => {
    if (look !== "ps1") return [];
    const out = Array.from({ length: 15 }, () => null);
    for (const e of card.entries) {
      e.places.forEach((b, i) => (out[b] = { e, first: i === 0 }));
    }
    return out;
  });
  const when = (e) => (e.modified ? ago(e.modified) : "");
  // PS2: the Browser's background, its four corner colours blended.
  const ps2bg = (e) => {
    const [tl, tr, bl] = e.colours.length === 4 ? e.colours : ["#334", "#334", "#223", "#223"];
    return `background: linear-gradient(to bottom, transparent, ${bl}), linear-gradient(to right, ${tl}, ${tr})`;
  };
</script>

<section class="card {look}" aria-label={card.name}>
  <header>
    <h3><bdi>{card.name}</bdi></h3>
    {#if card.blocks}<span class="hint">{card.free} of {card.blocks} blocks free</span>{/if}
  </header>
  {#if card.note}<p class="hint">{card.note}</p>{/if}

  {#if look === "ps1"}
    <div class="grid" role="listbox" aria-label="Blocks of {card.name}">
      {#each blocks as b, i}
        {#if b}
          <button
            role="option"
            aria-selected={isPicked(b.e)}
            class="block"
            class:picked={isPicked(b.e)}
            class:more={!b.first}
            title="{b.e.title} · {b.e.blocks} block{b.e.blocks === 1 ? '' : 's'}"
            onclick={() => pick(card, b.e)}
          >
            {#if b.first}<SaveIcon icon={b.e.icon} size={32} label={b.e.title} />{:else}<span class="link" aria-hidden="true">⋯</span>{/if}
          </button>
        {:else}
          <span class="block free" aria-label="Block {i + 1}: free"></span>
        {/if}
      {/each}
    </div>
  {:else if look === "wii"}
    <div class="banners">
      {#each card.entries as e (e.id)}
        <button class="banner" class:picked={isPicked(e)} onclick={() => pick(card, e)} title={e.title}>
          {#if e.banner}<img src={e.banner} alt={e.title} />{:else}<SaveIcon icon={e.icon} size={48} label={e.title} />{/if}
        </button>
      {/each}
    </div>
  {:else}
    <ul class="rows">
      {#each card.entries as e (e.id)}
        <li>
          <button class="row" class:picked={isPicked(e)} onclick={() => pick(card, e)}>
            {#if look === "saved_data"}
              {#if e.icon.frames.length}<img class="xmb" src={e.icon.frames[0]} alt="" />{:else}<span class="xmb none"></span>{/if}
            {:else if look === "ps2"}
              <span class="ps2bg" style={ps2bg(e)} aria-hidden="true">{#if e.icon.frames.length}<img src={e.icon.frames[0]} alt="" />{/if}</span>
            {:else if look === "slots"}
              {#if e.banner}<img class="shot" src={e.banner} alt="" />{:else}<span class="shot none"></span>{/if}
            {:else if look === "titles"}
              <SaveIcon icon={e.icon} size={48} label="" />
            {:else if look !== "notes"}
              <SaveIcon icon={e.icon} size={32} label="" />
              {#if e.banner}<img class="gcbanner" src={e.banner} alt="" />{/if}
            {/if}
            <span class="text">
              <strong><bdi>{e.title}</bdi></strong>
              {#if e.subtitle}<span><bdi>{e.subtitle}</bdi></span>{/if}
              <span class="hint">
                {[e.blocks ? `${e.blocks} block${e.blocks === 1 ? "" : "s"}` : size(e.size), when(e)].filter(Boolean).join(" · ")}
              </span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if !card.entries.length}<p class="hint">No saves here.</p>{/if}
</section>

<style>
  .card { border: 1px solid var(--line); border-radius: var(--radius); padding: 0.6rem 0.75rem; min-width: 0; }
  header { display: flex; justify-content: space-between; align-items: baseline; gap: 0.6rem; flex-wrap: wrap; }
  h3 { margin: 0 0 0.4rem; font-size: 0.95rem; overflow-wrap: anywhere; }
  button { font: inherit; color: inherit; cursor: pointer; }
  .picked { outline: 2px solid var(--accent); outline-offset: 1px; }
  /* PS1: the Memory Card screen's 3 × 5 blocks. */
  .grid { display: grid; grid-template-columns: repeat(3, 3.25rem); gap: 0.35rem; padding: 0.5rem; border-radius: var(--radius-small); background: var(--accent-bg, #8882); width: max-content; }
  .block { width: 3.25rem; height: 3.25rem; display: grid; place-items: center; border: 1px solid var(--line); border-radius: var(--radius-small); background: var(--bg, transparent); padding: 0; }
  .block.free { border-style: dashed; opacity: 0.5; }
  .block.more { opacity: 0.7; }
  .link { color: var(--muted); font-weight: 700; }
  /* Wii: Data Management's banners. */
  .banners { display: grid; grid-template-columns: repeat(auto-fill, minmax(12rem, 1fr)); gap: 0.5rem; }
  .banner { padding: 0; border: 1px solid var(--line); border-radius: var(--radius-small); background: #000; aspect-ratio: 3 / 1; overflow: hidden; display: grid; place-items: center; }
  .banner img { width: 100%; height: 100%; object-fit: cover; display: block; }
  /* GameCube and the XMB: a list. */
  .rows { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.35rem; }
  .row { width: 100%; display: flex; align-items: center; gap: 0.6rem; padding: 0.35rem 0.5rem; border: 1px solid var(--line); border-radius: var(--radius-control); background: none; text-align: left; }
  .row:hover { border-color: var(--accent); }
  .gcbanner { width: 96px; height: 32px; image-rendering: pixelated; flex: none; }
  .xmb { width: 72px; height: 40px; object-fit: cover; border-radius: 3px; flex: none; }
  .shot { width: 80px; height: 50px; object-fit: cover; border-radius: 3px; flex: none; }
  .shot.none { background: var(--accent-bg, #8883); }
  .xmb.none { background: var(--accent-bg, #8883); }
  .ps2bg { width: 48px; height: 36px; border-radius: 3px; flex: none; border: 1px solid var(--line); display: grid; place-items: center; overflow: hidden; }
  .ps2bg img { width: 34px; height: 34px; }
  .text { display: flex; flex-direction: column; gap: 0.05rem; min-width: 0; font-size: 0.85rem; }
  .text strong { overflow-wrap: anywhere; }
</style>
