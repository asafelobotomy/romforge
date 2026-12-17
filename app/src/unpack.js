import { displayTitle } from "./labels.js";
import { cleanupNote } from "./notes.js";

// Play on a ScummVM game still in its zip, 7z or RAR (`packed`): ScummVM
// can't play from one, so Play asks how to unpack it first (the desktop's
// UnpackPicker, the fullscreen mode's menu), unless a copy is in the
// cache already. The same three choices in both, by `how`.
export const UNPACK_CHOICES = [
  {
    how: "here",
    label: "Unpack here",
    short: "a folder beside the archive",
    hint: "Into a folder beside the archive, named as it is. The archive is kept or goes to the trash as Rename & Cleanup's setting says; Undo puts it back.",
  },
  {
    how: "cache",
    label: "Unpack to cache",
    short: "the archive stays as it is",
    hint: "A copy in romforge's cache to play from. The archive stays as it is.",
  },
  {
    how: "cleanup",
    label: "Rename & Cleanup",
    short: "renamed and filed as Rename & Cleanup does",
    hint: "Rename & Cleanup on this game: unpacked into a folder named by its title, where Rename & Cleanup puts games.",
  },
];

// A game Play can start, or offer to unpack.
export const canStart = (r) => !!r && (r.can_play || r.packed);

// The row to start for `row`: itself, unless it is still packed with no
// copy in the cache; then `ask(row)` (resolves to the row to start, or
// null when nothing was unpacked).
export async function readyToPlay(row, call, ask) {
  if (!row?.packed) return row;
  if (await call("scummvm_cached", { rowId: row.id })) return row;
  return ask(row);
}

// Unpack `row` as `how` says, as a job, then load the library again.
// Resolves to the row to start (the game's folder, or the same row for
// the cache), or null (`say(note)` says why).
export async function unpackFor(row, how, { run, load, rows, say }) {
  const title = displayTitle(row);
  const r =
    how === "cleanup"
      ? await run(`Renaming and cleaning up ${title}…`, "cleanup_apply", { only: [row.id], from: null })
      : await run(`Unpacking ${title}…`, "scummvm_unpack", { rowId: row.id, to: how });
  if (!r) return null;
  if (how === "cleanup" && (r.failed?.length || !r.done)) {
    say(cleanupNote(r));
    return null;
  }
  await load();
  const all = rows();
  if (how === "cache") return all.find((x) => x.id === row.id) ?? row;
  const found = all.find((x) => x.system === row.system && x.title === row.title && x.can_play && !x.packed);
  if (!found) say(`${title} was unpacked, but the library doesn't show it yet: rescan its folder.`);
  return found ?? null;
}

// App's wiring: `unpack(row, how)` (how null: nothing), and `ask(row)`,
// which asks the desktop's UnpackPicker (`picker()`) first. The
// fullscreen mode asks with its own menu and calls `unpack`.
export function unpacker(ctx, picker) {
  const unpack = (r, how) => (how ? unpackFor(r, how, ctx) : null);
  return { unpack, ask: async (r) => unpack(r, await picker().ask(r)) };
}
