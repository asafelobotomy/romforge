<script>
  // A menu at a place on the page: a right click's, or a game pad's
  // Select on what has the focus. `menu`: { x, y, title, items: [{ label,
  // run, disabled }] }, or null for none. A click outside, Escape or a
  // pad's B closes it; an item closes it and runs.
  let { menu = $bindable(null) } = $props();
  let box = $state(null);
  let at = $state({ left: 0, top: 0 });
  // What had the focus as it opened gets it back when it closes without a
  // choice (Escape, a pad's B), so the keyboard isn't left on nothing.
  let before = null;
  // Kept on the page: up and left of the pointer when it would run off.
  $effect(() => {
    if (!menu || !box) return;
    const r = box.getBoundingClientRect();
    at = { left: Math.max(4, Math.min(menu.x, innerWidth - r.width - 4)), top: Math.max(4, Math.min(menu.y, innerHeight - r.height - 4)) };
    if (!box.contains(document.activeElement)) before = document.activeElement;
    box.querySelector("button:not(:disabled)")?.focus({ preventScroll: true });
  });
  function close() {
    const inside = box?.contains(document.activeElement);
    menu = null;
    if (inside && before?.isConnected && before !== document.body) before.focus({ preventScroll: true });
  }
  function pick(item) {
    close();
    item.run();
  }
  // The arrows move, as in any menu.
  function keys(e) {
    if (e.key === "Escape") return void (e.stopPropagation(), close());
    const by = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!by) return;
    e.preventDefault();
    e.stopPropagation();
    const items = [...box.querySelectorAll("button:not(:disabled)")];
    items[(items.indexOf(document.activeElement) + by + items.length) % items.length]?.focus();
  }
</script>

<svelte:window onpointerdown={(e) => menu && box && !box.contains(e.target) && close()} onblur={close} />

{#if menu}
  <div class="ctx">
    <!-- A pad's B closes a menu by its opener (padnav.js): this stands in for one. -->
    <button class="opener" aria-haspopup="menu" aria-label="Close the menu" tabindex="-1" data-pad-skip onclick={close}></button>
    <div class="menu" role="menu" aria-label={menu.title} tabindex="-1" bind:this={box} style:left="{at.left}px" style:top="{at.top}px" onkeydown={keys}>
      {#each menu.items as item}
        <button role="menuitem" data-pad-first={item === menu.items.find((i) => !i.disabled) ? "" : undefined} disabled={!!item.disabled} onclick={() => pick(item)}>{item.label}</button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .opener { position: fixed; width: 0; height: 0; padding: 0; border: 0; opacity: 0; pointer-events: none; }
  .menu { position: fixed; z-index: 40; min-width: 11rem; max-width: 22rem; padding: 0.25rem; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius-control); box-shadow: 0 6px 18px #0005; display: flex; flex-direction: column; }
  .menu button { border: none; background: none; text-align: left; padding: 0.35rem 0.6rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; border-radius: var(--radius-small); font-size: 0.85rem; }
  .menu button:hover:not(:disabled), .menu button:focus-visible { background: var(--accent-bg); outline: none; }
  .menu button:disabled { color: var(--muted); }
</style>
