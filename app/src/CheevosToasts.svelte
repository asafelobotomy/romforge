<script>
  import { invoke } from "@tauri-apps/api/core";
  import RaPic from "./RaPic.svelte";
  import { badge } from "./cheevos.js";

  // Back from a game: a toast for each achievement earned in it, where
  // the options put pop-ups (the emulator showed its own while you
  // played). Nothing without an account, a Web API key or pop-ups.
  let toasts = $state([]);
  let position = $state("bottom-right");
  let seq = 0;

  // A game that ran `seconds` just ended.
  export async function after(seconds) {
    let got;
    try {
      got = await invoke("cheevos_recent", { minutes: Math.ceil(seconds / 60) + 2 });
    } catch {
      return; // offline, or the site busy: the page's next sync shows them
    }
    const [unlocks, options] = got;
    if (!options.popups || !unlocks.length) return;
    position = options.position;
    unlocks.forEach((u, i) => setTimeout(() => show(u), i * 900));
  }

  function show(u) {
    const id = ++seq;
    toasts = [...toasts, { id, u }];
    setTimeout(() => (toasts = toasts.filter((t) => t.id !== id)), 6000);
  }
</script>

{#if toasts.length}
  <div class="toasts {position}" role="status" aria-live="polite">
    {#each toasts as { id, u } (id)}
      <button class="toast" onclick={() => (toasts = toasts.filter((t) => t.id !== id))} title="Dismiss">
        <RaPic path={badge(u, true)} size={48} />
        <span class="what">
          <span class="kicker">Achievement unlocked{#if u.hardcore}{" · "}hardcore{/if}</span>
          <strong>{u.title}</strong>
          <span class="desc">{u.description}</span>
          <span class="kicker">{u.game_title} · {u.points} points</span>
        </span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .toasts { position: fixed; z-index: 1000; display: flex; flex-direction: column; gap: 0.5rem; padding: 1rem; pointer-events: none; max-width: min(26rem, calc(100vw - 2rem)); }
  .top-left, .top-center, .top-right { top: 0; }
  .bottom-left, .bottom-center, .bottom-right { bottom: 0; flex-direction: column-reverse; }
  .top-left, .bottom-left { left: 0; }
  .top-right, .bottom-right { right: 0; }
  .top-center, .bottom-center { left: 50%; transform: translateX(-50%); }
  .toast { pointer-events: auto; display: flex; gap: 0.7rem; align-items: center; text-align: left; padding: 0.6rem 0.8rem; border: 1px solid var(--line); border-left: 4px solid var(--accent); border-radius: var(--radius); background: var(--panel); color: var(--text); font: inherit; box-shadow: 0 6px 20px #0004; cursor: pointer; animation: rise 160ms ease-out; }
  .what { display: flex; flex-direction: column; min-width: 0; }
  .kicker { font-size: 0.72rem; color: var(--muted); }
  .desc { font-size: 0.82rem; }
  @keyframes rise { from { opacity: 0; transform: translateY(0.5rem); } }
  @media (prefers-reduced-motion: reduce) { .toast { animation: none; } }
</style>
