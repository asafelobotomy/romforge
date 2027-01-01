<script>
  import { invoke } from "@tauri-apps/api/core";
  import { screenSrc } from "../lib.js";
  import { isGame } from "../listing.js";
  import { justBack, ui } from "../ui.svelte.js";
  import FsToast from "./FsToast.svelte";
  import Wordmark from "../Wordmark.svelte";
  import { fs, leave, remembered, remember } from "./fs.svelte.js";
  import { homeAction, keyAction, listMove, menuMove, shortcut } from "./fsnav.js";
  import { alwaysRunMenu, ask, contextMenu, emulatorMenu, hiddenMenu, mainMenu, optionsMenu, playMenu, storeMenu, unpackMenu } from "./fsmenus.js";
  import { canStart } from "../unpack.js";
  import { run } from "../jobs.svelte.js";
  import FsCarousel from "./FsCarousel.svelte";
  import FsBox from "./FsBox.svelte";
  import FsHome from "./FsHome.svelte";
  import { theme, loadThemes, pickTheme, followTheme } from "./theme.svelte.js";
  import { SHOWN } from "./fsdetails.js";
  import { followMenu, pictureActs, pictureMenu } from "./fsframegen.js";
  import { knowFsInfo } from "./fsinfo.js";
  import FsGame from "./FsGame.svelte";
  import FsMenu from "./FsMenu.svelte";
  import FsHelp from "./FsHelp.svelte";
  import FsSearch from "./FsSearch.svelte";
  import FsAttract from "./FsAttract.svelte";
  import FsPlaying from "./FsPlaying.svelte";
  import { idle, poke, followIdle } from "./attract.svelte.js";
  import { music, nextTrack, toggleMusic, setVolume } from "./music.svelte.js";
  import { gameKey, gamesFor, shelvesFor, virtualPlatforms, HISTORY } from "./fshome.js";
  import { bookcase, SHELF } from "./fsshelf.js";
  import { marks, loadMarks, isFavourite, toggleFavourite, isHidden, setHidden, setPlatformHidden } from "./marks.svelte.js";
  import { jumpGame, shownPlatforms } from "../lists.js";
  import FsJump from "./FsJump.svelte";
  import { listen } from "@tauri-apps/api/event";
  import "./fullscreen.css";
  import { accents, loadAccents } from "../accents.svelte.js";

  // romforge's fullscreen mode (stage 2): the platforms along the top, a
  // platform's games below with the focused one's facts beside them, a
  // game's own page, menus, and a help bar; all of it by pad or keyboard.
  // `play(row, art)` starts a game as the desktop's Play does;
  // `desktop(id)` leaves for the desktop library with that game picked.
  // `unpack(row, how)` unpacks a ScummVM game still in its archive (unpack.js).
  let { lib, icons = {}, iconStyle = "", playing = null, play, unpack, desktop, note = "", error = "" } = $props();

  const saved = remembered();
  let sort = $state(saved.sort ?? "title");
  let art = $state(saved.art ?? "boxart");
  let platformKey = $state(saved.platform ?? "*");
  let gameId = $state(saved.game ?? null);
  let focus = $state("grid");
  let screen = $state("home");
  let menu = $state(null);
  let button = $state(0);
  let cols = $state(5);
  let rows = $state(2);
  $effect(() => remember({ sort, art, platform: platformKey, game: gameId }));

  // The screen's shape, for themes (data-fs-aspect): wide, standard, tall.
  let winW = $state(window.innerWidth);
  let winH = $state(window.innerHeight);
  let aspect = $derived(winW / winH > 1.6 ? "wide" : winW / winH < 1 ? "tall" : "standard");

  // Favourites and play time (step 6): loaded now and after each game.
  loadMarks();
  $effect(() => {
    const off = listen("game-ended", () => loadMarks());
    return () => off.then((f) => f());
  });
  let all = $derived(lib.rows.filter((r) => isGame(r) && r.system && !isHidden(r)));
  let hidden = $derived(lib.rows.filter((r) => isGame(r) && r.system && marks.hidden.has(gameKey(r))));
  // A favourite unmarked while Favourites is shown stays there (☆) until
  // another platform is picked: the focus doesn't jump, nor the platform go.
  let unmarked = $state(new Set());
  let listed = $derived(unmarked.size ? { ...marks, favourites: new Set([...marks.favourites, ...unmarked]) } : marks);
  let platforms = $derived([...virtualPlatforms(all, listed), ...shownPlatforms(lib.platforms, lib.rows, marks).filter((p) => p.system && p.games)]);
  let pIndex = $derived(Math.max(0, platforms.findIndex((p) => p.system === platformKey)));
  // By the platform's key, not the list's object: a favourite toggled
  // makes `platforms` anew without changing which one is shown.
  let pKey = $derived(platforms[pIndex]?.system ?? "*");
  let games = $derived(gamesFor(pKey, all, listed, sort, fs.filters));
  $effect(() => void (pKey !== "*fav" && unmarked.size && (unmarked = new Set())));
  function favourite(g) {
    if (pKey === "*fav" && isFavourite(g)) unmarked = new Set(unmarked).add(gameKey(g));
    toggleFavourite(g);
  }
  // The settings read once on opening (the details shown of the focused game, how the bookshelf stands them) and the
  // core's lists (settings_info). A change made here before they answer isn't overwritten by them.
  const settings = invoke("get_settings").catch(() => ({}));
  invoke("settings_info").then(knowFsInfo, () => {});
  let shown = $state(SHOWN);
  let shelfPrefs = $state(SHELF.default);
  const changed = { shown: false, shelf: false };
  settings.then((s) => {
    if (!changed.shown && s?.fs_details) shown = s.fs_details;
    if (!changed.shelf && s?.fs_bookshelf) shelfPrefs = s.fs_bookshelf;
  });
  // Shelves: the rows, the focused one (the first holding the game when the remembered one doesn't), and the
  // game's place in it. With no game picked yet, the focus starts on the first shelf's first box.
  let shelfRow = $state(0);
  let pName = $derived(platforms[pIndex]?.name ?? "All games");
  let layout = $derived(theme.applied?.layout ?? "grid");
  let shelves = $derived(
    layout === "shelves" ? shelvesFor(games, marks, pName, pKey) : layout === "bookshelf" ? bookcase(games, marks, shelfPrefs, pName, gameKey, pKey) : [],
  );
  let game = $derived(games.find((r) => r.id === gameId) ?? shelves[0]?.games[0] ?? games[0] ?? null);
  let gIndex = $derived(Math.max(0, games.indexOf(game)));
  const holds = (s) => s?.games.some((r) => r.id === game?.id);
  let sRow = $derived(holds(shelves[shelfRow]) ? shelfRow : Math.max(0, shelves.findIndex(holds)));
  let sCol = $derived(Math.max(0, shelves[sRow]?.games.findIndex((r) => r.id === game?.id) ?? 0));
  const versionsOf = (g) => (g?.group ? lib.rows.filter((r) => r.group === g.group && r.id !== g.id && !r.head) : []);

  // The focused game's details (facts, art) and fanart (`rested`), a
  // moment after the focus stops: none loaded for games scrolled past.
  let detail = $state(null);
  let rested = $state(null);
  $effect(() => {
    const id = game?.id;
    if (!id) return void (rested = null);
    const t = setTimeout(async () => {
      rested = game;
      const d = await invoke("game_detail", { id }).catch(() => null);
      if (!d || game?.id !== id) return;
      d.art = Object.fromEntries(Object.entries(d.art ?? {}).map(([k, p]) => [k, screenSrc(p)]));
      detail = d;
    }, 150);
    return () => clearTimeout(t);
  });

  // The theme (theme.svelte.js' followTheme), the system's light or dark.
  let root = $state(null);
  const system = followTheme(() => root);
  let dark = $derived(system.dark);
  // The wheel and hero rows are led by the game's fanart: theirs is always on.
  const ART_LED = ["wheel", "hero", "hero-bottom"];
  let backdrop = $derived(screen === "home" && (ART_LED.includes(layout) || shown.includes("backdrop")) ? screenSrc(rested?.pictures?.hero) : null);
  // The bookshelf: the box taken off it (Accept), turned a quarter at a time; Accept again opens its page, B puts it back.
  let boxOpen = $state(false);
  let boxTurn = $state(0);
  // Put back when the layout or the screen changes under it.
  $effect(() => {
    if (layout !== "bookshelf" || screen !== "home") boxOpen = false;
  });
  // The platforms' colours (as the splashes'), for boxes without art.
  loadAccents();
  const act = {
    themes: () => theme.view,
    details: () => shown,
    bookshelf: () => (layout === "bookshelf" ? shelfPrefs : null),
    setBookshelf: (b) => {
      changed.shelf = true;
      shelfPrefs = b;
      invoke("set_fs_bookshelf", { shelf: b }).then((kept) => (shelfPrefs = kept), () => {});
      return b;
    },
    // Shown at once, then kept (as the core cleaned it).
    setDetails: (s) => {
      changed.shown = true;
      shown = s;
      invoke("set_fs_details", { shown: s }).then((kept) => (shown = kept), () => {});
      return s;
    },
    theme: (s) => void pickTheme(s),
    // Get themes: fetched, then shown (the menu says so meanwhile).
    store: () => later("Get themes", "Fetching the list…", () => invoke("themes_available").then((a) => storeMenu(act, a), () => storeMenu(act, null))),
    install: (t) => void run(`Getting the ${t.name} theme…`, "theme_install", { id: t.id }).then(async (done) => {
      if (done === null) return;
      await loadThemes();
      // Only if nothing else is open by now (it may have taken minutes).
      if (!menu && !playing) menu = ask(`${t.name} is in. Use it now?`, () => act.useTheme(t.id));
    }),
    useTheme: (id) => void pickTheme({ ...theme.view.selection, theme: id, scheme: "", layout: "" }),
    leave,
    quit: () => void invoke("quit"),
    sort: (s) => void (sort = s),
    all: () => all,
    art: (a) => void (art = a),
    desktop: (g) => void desktop(g.id),
    play: (g) => void choose(g),
    unpack: (g, how) => void unpack(g, how).then((r) => r && start(r)),
    playVersion: (g, v, always) => void (always ? invoke("set_always_run", { rowId: g.id, version: v.id }).catch(() => {}) : Promise.resolve()).then(() => start(v)),
    alwaysRun: (g) => later("Version to play", "Looking…", () => invoke("always_run", { rowId: g.id }).then((k) => alwaysRunMenu(act, g, k))),
    forgetAlwaysRun: (g) => void invoke("set_always_run", { rowId: g.id, version: null }).catch(() => {}),
    favourite: (g) => void favourite(g),
    random: () => void (games.length && ((gameId = games[Math.floor(Math.random() * games.length)].id), (focus = "grid"), openPage())),
    hide: (g) => void ((gameId = (games[games.indexOf(g) + 1] ?? games[games.indexOf(g) - 1])?.id ?? null), (screen = "home"), setHidden(g, true)),
    hidden: () => (hidden.length || marks.hiddenPlatforms.size ? hiddenMenu(act, hidden, lib.platforms.filter((p) => marks.hiddenPlatforms.has(p.system))) : null),
    unhide: (g) => void setHidden(g, false),
    showPlatform: (p) => void setPlatformHidden(p.system, false),
    search: () => void (screen = "search"),
    music: () => (music.tracks.length ? music : null),
    nextTrack: () => nextTrack(),
    toggleMusic: () => toggleMusic(),
    volume: (v) => setVolume(v),
    // The emulator for this game: fetched, then a menu of the installed ones.
    emulator: (g) => later("Emulator", "Looking…", () => invoke("game_emulator", { system: g.system, title: g.title }).then((e) => emulatorMenu(act, g, e))),
    ...pictureActs((...a) => later(...a), () => playing),
    setEmulator: (g, name) => void invoke("set_game_emulator", { system: g.system, title: g.title, name }).catch(() => {}),
  };
  // A menu that has to fetch first: a placeholder now, the menu once `load` answers, but only if the placeholder is
  // still the one open (B, or another menu, meanwhile wins). Pressing the placeholder keeps it.
  let waits = 0;
  function later(title, waiting, load) {
    const id = ++waits;
    const holder = { title, index: 0, waiting: id, items: [{ label: waiting, run: () => menu }] };
    load()
      .then((m) => menu?.waiting === id && (menu = m))
      .catch(() => menu?.waiting === id && (menu = null));
    return holder;
  }

  // Play: a game with several versions asks which (unless one is kept with "Don't ask again"); anything else
  // starts at once. A game whose own file can't play (Missing, Incomplete) while another version can is still
  // played: `can_play`, and the core picks. One still in its archive (ScummVM) asks how to unpack it first.
  async function choose(g) {
    if (!canStart(g)) return;
    if (g.packed && !(await invoke("scummvm_cached", { rowId: g.id }).catch(() => false))) {
      if (!menu && !playing) menu = unpackMenu(act, g);
      return;
    }
    const c = await invoke("play_choice", { rowId: g.id }).catch(() => ({ run: g.id }));
    if (c.run) start(lib.rows.find((r) => r.id === c.run) ?? g);
    else if (!menu && !playing) menu = playMenu(act, g, c.versions);
  }
  function start(g) {
    if (!canStart(g)) return;
    const p = g.pictures ?? {};
    play(g, { box3d: screenSrc(p.box3d), boxart: screenSrc(p.boxart), platform: g.system_name }, () => null);
  }

  let buttons = $derived(
    game
      ? [
          ...(canStart(game) ? [{ id: "play", label: "Play", primary: true, run: () => choose(game) }] : []),
          ...(versionsOf(game).length ? [{ id: "versions", label: "Versions", run: () => (menu = optionsMenu(act, game, versionsOf(game))) }] : []),
          { id: "favourite", label: isFavourite(game) ? "★ Favourite" : "☆ Favourite", run: () => favourite(game) },
          ...(game.can_play ? [{ id: "emulator", label: "Emulator…", run: () => (menu = act.emulator(game)) }] : []),
          { id: "back", label: "Back", run: () => (screen = from) },
        ]
      : [],
  );

  const pressMenu = (i) => (menu = followMenu(menu?.items[i]?.run() ?? null, () => menu, (m) => (menu = m)));

  // Attract mode, the screensaver and music (attract.svelte.js).
  followIdle(settings, () => playing);
  // Woken on a game: it is the one focused.
  function wokeOn(g) {
    if (!g) return;
    menu = null;
    boxOpen = false;
    platformKey = "*";
    gameId = g.id;
    screen = "home";
    focus = "grid";
  }
  let attractGame = null;

  let finder = $state(null);
  // How the last input came (the search's keyboard follows it), and the search's keyboard and focus (for the help bar).
  let input = $state("pad");
  let keyboard = $state("romforge");
  let searchOn = $state("keys");
  // A game's page, and where its Back goes ("home", or "search" for a result, which comes back with its query).
  let from = $state("home");
  function openPage(back = "home") {
    from = back;
    screen = "game";
    button = 0;
  }
  function openFound(g) {
    platformKey = "*";
    gameId = g.id;
    openPage("search");
  }

  // The box taken out: on to the game's page.
  const openBox = () => ((boxOpen = false), openPage());
  const pickShelf = (row, col) => ((shelfRow = row), (gameId = shelves[row]?.games[col]?.id ?? gameId));
  // The triggers on the games: the next or previous letter (or year, as sorted), shown large for a moment.
  let jump = $state({ text: "", n: 0 });

  // Stop the game running (asked first: No is focused).
  const askStop = () => (menu = ask(`Stop ${playing?.game ?? "the game"}? It is asked to save and quit first.`, () => void invoke("stop_game").catch(() => {})));

  // One action from the pad or the keyboard. While a game runs, only once
  // romforge is in front again (the pad's presses are the game's while it
  // is), and then only to stop it.
  function handle(action) {
    if (justBack() || (playing && (ui.splash || !document.hasFocus()))) return;
    if (poke()) return wokeOn(attractGame);
    if (screen === "search" && !menu && !playing) return finder?.pad(action);
    if (menu) {
      // B closes it, and Start too (it opened Start's).
      if (action === "back" || action === "menu") menu = null;
      else if (action === "accept") pressMenu(menu.index);
      else menu.index = menuMove(menu.index, menu.items.length, action);
      return;
    }
    if (playing) return void (action === "accept" ? askStop() : action === "north" && (menu = pictureMenu(act)));
    if (action === "menu") {
      // Themes added to the folder since show up in Start → Theme.
      loadThemes();
      return void (menu = mainMenu(act, () => ({ sort, art })));
    }
    if (screen === "game") {
      if (action === "back") screen = from;
      else if (action === "accept") buttons[button]?.run();
      else if (action === "north") menu = optionsMenu(act, game, versionsOf(game));
      else if (action === "context") menu = contextMenu(act, game, versionsOf(game));
      else if (action === "west") favourite(game);
      else if (action === "left" || action === "right") {
        // Along the shelf it is on (the shelf layouts), else the games.
        const order = shelves[sRow]?.games ?? games;
        const i = order.indexOf(game) + (action === "left" ? -1 : 1);
        if (i >= 0 && i < order.length) gameId = order[i].id;
        button = 0;
      } else button = listMove(button, buttons.length, action === "up" ? "left" : action === "down" ? "right" : action);
      return;
    }
    if (action === "west" && focus === "grid") return void favourite(game);
    if (boxOpen) {
      if (action === "left" || action === "right") boxTurn += action === "left" ? -1 : 1;
      else if (action === "back") boxOpen = false;
      else if (action === "accept") openBox();
      else if (action === "north") menu = optionsMenu(act, game, versionsOf(game));
      return;
    }
    if ((action === "first" || action === "last") && focus === "grid" && !shelves.length && games.length) {
      const to = jumpGame(games, gIndex, action === "last" ? 1 : -1, sort, HISTORY.includes(pKey));
      return void ((gameId = games[to.index].id), (jump = { text: to.under, n: jump.n + 1 }));
    }
    const shelf = { row: sRow, col: sCol, lengths: shelves.map((s) => s.games.length), wrap: shelfPrefs.direction === "vertical" };
    const r = homeAction({ focus, platform: pIndex, platforms: platforms.length, game: gIndex, count: games.length, cols, rows, layout, shelf }, action);
    if (r.platform !== undefined) {
      platformKey = platforms[r.platform].system;
      gameId = null;
      shelfRow = 0;
    }
    // A platform picked: its first game (the first shelf's on shelves).
    if (r.game !== undefined && r.platform === undefined) gameId = games[r.game]?.id ?? null;
    if (r.shelf) pickShelf(r.shelf.row, r.shelf.col);
    if (r.focus) focus = r.focus;
    if (r.intent === "open" && layout === "bookshelf") ((boxOpen = true), (boxTurn = 0));
    else if (r.intent === "open") openPage();
    else if (r.intent === "options") menu = optionsMenu(act, game, versionsOf(game));
    else if (r.intent === "context") menu = contextMenu(act, focus === "grid" ? game : null, focus === "grid" ? versionsOf(game) : []);
    else if (r.intent === "leave") menu = ask("Back to desktop?", leave);
  }

  $effect(() => {
    fs.pad = (a) => ((input = "pad"), handle(a));
    return () => (fs.pad = null);
  });

  // What the help bar names (fshelp.js; FsHelp adds Quit's chord).
  let help = $derived({ menu, screen, buttons, button, boxOpen, focus, layout, fav: isFavourite(game), keyboard, searchOn, playing: playing && !ui.splash, keys: !fs.padSeen });
</script>

<svelte:window
  bind:innerWidth={winW}
  bind:innerHeight={winH}
  onmousemove={() => poke() && wokeOn(attractGame)}
  onpointerdown={() => ((input = "pointer"), poke() && wokeOn(attractGame))}
  onkeydown={(e) => {
    input = "key";
    // Any key holds attract mode off (typing a search too), and one that wakes it does nothing else.
    if (poke()) return void (e.preventDefault(), wokeOn(attractGame));
    if (shortcut(e)) return;
    if (screen === "search" && !menu && !playing) return finder?.key(e);
    if (e.key === "/" && !menu && !playing) return void (e.preventDefault(), (screen = "search"));
    const a = keyAction(e.key, e.repeat);
    if (!a) return;
    e.preventDefault();
    handle(a);
  }}
/>

<div class="fs" data-fs-root data-fs-screen={screen} data-fs-layout={layout} data-fs-shelf-details={layout === "bookshelf" && shelfPrefs.details !== "top" ? shelfPrefs.details : undefined} data-fs-aspect={aspect} bind:this={root} onmousedown={(e) => e.preventDefault()}>
  {#if backdrop}<img class="backdrop" src={backdrop} alt="" data-fs-detail="backdrop" />{/if}
  <FsToast {note} {error} top={!!menu} /><FsJump at={jump} />
  {#if screen === "home"}
    <header class="top" data-fs-wordmark><Wordmark height="3.2vh" /></header>
    <FsCarousel {platforms} index={pIndex} focused={focus === "carousel" && !menu} {icons} {iconStyle} pick={(i) => ((platformKey = platforms[i].system), (gameId = null), (focus = "carousel"))} />
    <FsHome {layout} {games} index={gIndex} focused={focus === "grid" && !menu && !boxOpen} {art} {icons} fav={marks.favourites} {shelves} row={sRow} col={sCol} {accents} {dark} {game} {detail} {shown} bind:cols bind:rows
      pick={(i) => ((gameId = games[i].id), (focus = "grid"))} pickShelf={(r, c) => (pickShelf(r, c), (focus = "grid"))} open={() => handle("accept")} />
  {:else if screen === "search"}
    <header class="top" data-fs-wordmark><Wordmark height="3.2vh" /></header>
    <FsSearch bind:this={finder} {all} {input} resume={from === "search"} bind:keyboard bind:on={searchOn} open={openFound} close={() => (screen = "home")} />
  {:else if game}
    <FsGame {game} {detail} {buttons} focus={button} press={(i) => buttons[i]?.run()} />
  {/if}
  <FsHelp shown={help} pad={fs.padSeen} press={handle} />
  {#if boxOpen && layout === "bookshelf" && screen === "home" && game}
    <FsBox {game} {detail} turn={boxTurn} accent={accents[game.system]} turnBy={(d) => (boxTurn += d)} close={() => (boxOpen = false)} open={openBox} />
  {/if}
  {#if playing && !ui.splash}<FsPlaying {playing} stop={askStop} picture={() => (menu = pictureMenu(act))} />{/if}
  {#if menu}<FsMenu {menu} press={pressMenu} point={(i) => menu && (menu.index = i)} close={() => (menu = null)} />{/if}
  {#if idle.mode}<FsAttract {all} saver={idle.mode === "saver"} shown={(g) => (attractGame = g)} />{/if}
</div>
