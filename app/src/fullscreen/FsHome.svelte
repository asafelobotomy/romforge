<script>
  import FsGrid from "./FsGrid.svelte";
  import FsFlow from "./FsFlow.svelte";
  import FsList from "./FsList.svelte";
  import FsWheel from "./FsWheel.svelte";
  import FsTiles from "./FsTiles.svelte";
  import FsShelves from "./FsShelves.svelte";
  import FsBookshelf from "./FsBookshelf.svelte";
  import FsInfo from "./FsInfo.svelte";

  // The home screen's games in the theme's layout, and the focused game's
  // facts beside them. `pick(i)` focuses a game by its place in `games`,
  // `pickShelf(row, col)` one on a shelf; `open()` is Accept on it.
  let { layout, games, index, focused, art, icons, fav, shelves, row, col, accents, dark, game, detail, shown, cols = $bindable(5), rows = $bindable(2), pick, pickShelf, open } = $props();
</script>

<main class="home">
  {#if layout === "list"}
    <FsList {games} {index} {focused} {art} {icons} {fav} bind:rows {pick} {open} />
  {:else if layout === "wheel"}
    <FsWheel {games} {index} {focused} {fav} bind:rows {pick} {open} />
  {:else if layout === "hero" || layout === "hero-bottom"}
    <FsTiles {games} {index} {focused} {art} {icons} {fav} bind:rows {pick} {open} />
  {:else if layout === "bookshelf"}
    <FsBookshelf {shelves} {accents} {row} {col} {focused} {fav} bind:rows pick={pickShelf} {open} />
  {:else if layout === "shelves"}
    <FsShelves {dark} {shelves} {row} {col} {focused} {art} {icons} {fav} bind:rows pick={pickShelf} {open} />
  {:else if layout === "cover-flow"}
    <FsFlow {dark} {games} {index} {focused} {art} {icons} {fav} bind:rows {pick} {open} />
  {:else}
    <FsGrid {dark} {games} {index} {focused} {art} {icons} {fav} bind:cols bind:rows {pick} {open} />
  {/if}
  <FsInfo {game} {detail} {shown} />
</main>
