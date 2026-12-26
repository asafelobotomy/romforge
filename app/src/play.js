import { displayTitle } from "./labels.js";

// Starting a game, the same from the desktop and the fullscreen mode:
// never queued (a game starts at once, whatever job is running), then the
// splash with the art there is (`art`: { box3d, boxart, platform }).
export async function startGame(row, art, { call, nowPlaying, setNote }) {
  // A second press while one start is under way is the same press: the
  // core would only refuse it, and its error would outlast the game.
  if (!row || starting) return;
  starting = true;
  try {
    setNote(`Starting ${displayTitle(row)}…`);
    const r = await call("launch", { rowId: row.id });
    const passed = r?.skipped?.length ? `Started with ${r.emulator}; passed over ${r.skipped.join("; ")}.` : "";
    setNote([passed, r?.framegen?.note, r?.filter?.note].filter(Boolean).join(" "));
    if (r) nowPlaying.started(r, { box3d: art?.box3d ?? null, boxart: art?.boxart ?? null, platform: art?.platform ?? row.system_name ?? r.system });
  } finally {
    starting = false;
  }
}
let starting = false;

// Play on a row (the core decides, `play_choice`): a game with several
// playable versions offers them, `pick(versions)`, unless one was kept
// with "Don't ask again", which starts at once; so does a version picked on its
// own, or a game with one. Resolves to the row to start, or null.
export async function playChoice(row, call, rows, pick) {
  if (!row) return null;
  const c = await call("play_choice", { rowId: row.id });
  if (!c) return null;
  if (c.run) return rows.find((r) => r.id === c.run) ?? row;
  pick(c.versions);
  return null;
}


// Started by a game's own Steam entry (`--play=`; `game`: [system key,
// title]): that game starts at once, and romforge goes when it ends
// (`quit`: not when romforge was already open). `rows()`: the library's
// rows as they are now (the library is replaced whole when it loads, so
// one handed over at the start would stay empty).
export async function steamPlay(game, quit, call, rows, playRow) {
  if (!game) return;
  const id = await call("row_to_play", { system: game[0], title: game[1] });
  if (!id) return;
  // The library may still be loading at the start.
  const find = () => rows().find((r) => r.id === id);
  for (let i = 0; i < 100 && !find(); i++) await new Promise((r) => setTimeout(r, 100));
  const row = find();
  if (!row) return;
  await playRow(row, { boxart: row.pictures?.boxart, box3d: row.pictures?.box3d });
  if (quit) await call("quit_when_game_ends", undefined, true);
}
