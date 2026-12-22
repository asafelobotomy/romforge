import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { copyText } from "./copyText.js";
import { displayTitle } from "./labels.js";
import { canStart } from "./unpack.js";
import { inCollectionNow, inSteam, isFavourite, isHidden, marks, setHidden, setInCollection, setInSteam, setPlatformHidden, setStatus, statusOf, toggleFavourite } from "./fullscreen/marks.svelte.js";
import { STATUSES } from "./lists.js";

// The menu of a game's row (a right click, the Menu key, a pad's Select):
// Play, its favourite, status and hidden marks, and where its file is. `d`: {
// rows (the library's), play(id), playing, say(note), fail(error) }.

// Where the row's first file is on disk (an archive's member: the
// archive), looked up as the menu opens so Copy has it at the click.
const fileOf = (r) => invoke("game_detail", { id: r.id }).then((d) => d?.files?.[0]?.path?.split("#")[0] ?? r.folder ?? null, () => r.folder ?? null);

export function gameMenu(r, d) {
  // Marks are the game's, whichever of its versions was clicked.
  const game = (!r.main && r.group && d.rows.find((x) => x.main && x.group === r.group)) || r;
  const items = [];
  if (canStart(r)) items.push({ label: "Play", run: () => d.play(r.id), disabled: !!d.playing });
  if (game.system && !game.unmatched) {
    const platform = marks.hiddenPlatforms.has(game.system);
    items.push({ label: isFavourite(game) ? "Remove from favourites" : "Add to favourites", run: () => toggleFavourite(game) });
    const now = statusOf(game);
    for (const [s, label] of STATUSES) items.push({ label: now === s ? `No longer ${label.toLowerCase()}` : `Mark as ${label.toLowerCase()}`, run: () => setStatus(game, now === s ? null : s) });
    for (const [name, c] of marks.collections) if (!c.search) items.push({ label: inCollectionNow(name, game) ? `Take out of ${name}` : `Add to ${name}`, run: () => setInCollection(name, game, !inCollectionNow(name, game)).catch((e) => d.fail(String(e))) });
    items.push({ label: inSteam(game) ? "Take out of Steam" : "Add to Steam", run: () => setInSteam(game, !inSteam(game)).then(() => d.say(inSteam(game) ? `${displayTitle(game)} gets a Steam entry of its own: Settings → Steam puts it in Steam's list` : "Settings → Steam takes it out of Steam's list"), (e) => d.fail(String(e))) });
    if (platform) items.push({ label: `Show ${game.system_name ?? game.system} again`, run: () => setPlatformHidden(game.system, false) });
    else items.push({ label: isHidden(game) ? "Show in the lists again" : "Hide from the lists", run: () => (setHidden(game, !isHidden(game)), d.say(isHidden(game) ? `${displayTitle(game)} is hidden: the Hidden list has it` : "")) });
  }
  let path;
  const found = fileOf(r).then((p) => (path = p));
  const withPath = (use) => async () => {
    const p = path ?? (await found);
    if (p) use(p);
    else d.fail(`${displayTitle(r)} has no file on disk`);
  };
  items.push(
    { label: "Show in folder", run: withPath((p) => revealItemInDir(p).catch((e) => d.fail(String(e)))) },
    { label: "Copy its path", run: withPath((p) => copyText(p).then((ok) => ok && d.say(`Copied ${p}`))) },
  );
  return { title: displayTitle(r), items };
}

// A platform's menu in the sidebar (`then`: after it is hidden).
export const platformMenu = (p, then) => ({ title: p.name, items: [{ label: `Hide ${p.name}`, run: () => (setPlatformHidden(p.system, true), then?.()) }] });
