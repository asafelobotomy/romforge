<script>
  import { BOX, boxed } from "./box.js";

  // Marking part of a manual's page with a pad: a box over the page, moved
  // with the d-pad, made wider with the shoulders and taller with the
  // triggers. A marks what is in it (`done([x, y, w, h])`, fractions of
  // the page), B leaves (`done(null)`).
  let { done } = $props();
  let box = $state.raw(BOX);
  let el = $state(null);
  $effect(() => {
    void box;
    el?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
  function onpad(e) {
    if (["menu", "context", "north", "west"].includes(e.detail)) return e.preventDefault();
    e.preventDefault();
    if (e.detail === "accept") done(box);
    else if (e.detail === "back") done(null);
    else box = boxed(box, e.detail);
  }
</script>

<div class="box" role="dialog" aria-label="Part of the page to mark" tabindex="-1" data-pad-overlay="box" bind:this={el} {onpad} style:left="{box[0] * 100}%" style:top="{box[1] * 100}%" style:width="{box[2] * 100}%" style:height="{box[3] * 100}%"></div>

<style>
  .box { position: absolute; z-index: 5; box-sizing: border-box; border: 3px dashed var(--accent); background: #3b5ab033; outline: none; scroll-margin: 24px; }
</style>
