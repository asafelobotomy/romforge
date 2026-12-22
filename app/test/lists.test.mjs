import { test } from "node:test";
import assert from "node:assert/strict";
import { grouped, libraryRows } from "../src/listing.js";
import { gameKey } from "../src/fullscreen/fshome.js";
import { fileUnder, jumpGame, jumpTo, letterOf, shownPlatforms, typedMatch } from "../src/lists.js";

const row = (id, title, group = null, main = true, system = "snes") => ({ id, title, group, main, system, system_name: system.toUpperCase(), status: "verified" });
const lib = [row("a", "Alpha"), row("b", "Beta", "g:beta"), row("b2", "Beta (Europe)", "g:beta", false), row("c", "Gamma"), row("d", "Delta", null, true, "nes")];
const marks = ({ fav = [], played = [], hidden = [], platforms = [] } = {}) => ({
  favourites: new Set(fav.map(gameKey)),
  hidden: new Set(hidden.map(gameKey)),
  hiddenPlatforms: new Set(platforms),
  played: new Map(played.map(([r, seconds, last_played]) => [gameKey(r), { seconds, last_played, sessions: 1 }])),
});
const ids = (list, m, platform = "*") => libraryRows(grouped(lib, { key: "title", dir: 1 }), platform, "", () => false, list, m).map((r) => r.id);

test("each list holds its games, in its order", () => {
  const m = marks({ fav: [lib[3]], played: [[lib[0], 60, 30], [lib[2], 600, 20]] });
  assert.deepEqual(ids("all", m), ["a", "b", "d", "c"]);
  assert.deepEqual(ids("fav", m), ["c"]);
  assert.deepEqual(ids("recent", m), ["a", "b"], "latest first; a version's play is its game's");
  assert.deepEqual(ids("most", m), ["b", "a"], "longest first");
  assert.deepEqual(ids("never", m), ["d", "c"]);
  assert.deepEqual(ids("hidden", m), []);
});

test("a hidden game or platform shows only in Hidden", () => {
  const m = marks({ fav: [lib[0]], hidden: [lib[0]], platforms: ["nes"] });
  assert.deepEqual(ids("all", m), ["b", "c"]);
  assert.deepEqual(ids("fav", m), [], "not even as a favourite");
  assert.deepEqual(ids("hidden", m), ["a", "d"]);
  assert.deepEqual(ids("hidden", m, "snes"), ["a"]);
  const platforms = [{ system: "snes", games: 3 }, { system: "nes", games: 1 }, { system: null, games: 0 }];
  assert.deepEqual(shownPlatforms(platforms, lib, m), [{ system: "snes", games: 2 }, { system: null, games: 0 }]);
  assert.equal(shownPlatforms(platforms, lib, marks()), platforms, "nothing hidden: the same list");
  const gone = marks({ hidden: [lib[4]] });
  assert.deepEqual(shownPlatforms(platforms, lib, gone).map((p) => p.system), ["snes", null], "a platform with every game hidden goes");
});

test("titles are filed under a letter, or # for the rest", () => {
  assert.deepEqual(["zelda", " Élan", "1942", "", "'Allo"].map(letterOf), ["Z", "E", "#", "#", "#"]);
  assert.equal(fileUnder({ title: "Mario", year: 1990 }, "year"), 1990);
  assert.equal(fileUnder({ title: "Mario" }, "status"), null);
});

test("a jump goes to the next letter's first game, and back by letters", () => {
  const keys = ["#", "A", "A", "A", "B", "D", "D"];
  assert.equal(jumpTo(keys, 0, 1), 1);
  assert.equal(jumpTo(keys, 2, 1), 4);
  assert.equal(jumpTo(keys, 5, 1), 6, "past the last letter: the last game");
  assert.equal(jumpTo(keys, 3, -1), 1, "first to this letter's first");
  assert.equal(jumpTo(keys, 1, -1), 0, "then the letter before");
  assert.equal(jumpTo(keys, 6, -1), 5);
  assert.equal(jumpTo(keys, 5, -1), 4);
  assert.equal(jumpTo(keys, 0, -1), 0);
  assert.equal(jumpTo([null, null, null], 1, 1), 2, "no order to jump by: the ends");
  assert.equal(jumpTo([null, null, null], 1, -1), 0);
  assert.equal(jumpTo([], 0, 1), 0);
  const games = [{ title: "Actraiser" }, { title: "Axelay" }, { title: "Contra" }];
  assert.deepEqual(jumpGame(games, 0, 1, "title"), { index: 2, under: "C" });
  assert.deepEqual(jumpGame(games, 0, 1, "title", true), { index: 2, under: "" });
});

test("typing goes to the first title that starts so, else a word in one", () => {
  const rows = [{ head: true, id: "h" }, row("a", "Alpha"), row("b2", "Beta (Europe)", "g", false), row("s", "Super Beta")];
  assert.equal(typedMatch(rows, "al"), "a");
  assert.equal(typedMatch(rows, "be"), "s", "a version's row isn't one to go to");
  assert.equal(typedMatch(rows, "zz"), null);
});

test("status lists, minus words and titles filed without their article", async () => {
  const { filterWords } = await import("../src/listing.js");
  const { sortTitle } = await import("../src/labels.js");
  const { gamesFor, nextSort } = await import("../src/fullscreen/fshome.js");
  const m = { ...marks(), status: new Map([[gameKey(lib[0]), "playing"], [gameKey(lib[3]), "finished"]]) };
  const ids = (list, filter = "") => libraryRows(grouped(lib, { key: "title", dir: 1 }), "*", filter, () => false, list, m).map((r) => r.id);
  assert.deepEqual(ids("playing"), ["a"]);
  assert.deepEqual(ids("finished"), ["c"]);
  assert.deepEqual(ids("dropped"), []);
  // "-word" leaves titles out; a hyphen inside a word is text.
  assert.deepEqual(filterWords("Soccer  -FIFA -pro"), { has: "soccer", lacks: ["fifa", "pro"] });
  assert.deepEqual(filterWords("x-men - 2"), { has: "x-men - 2", lacks: [] });
  assert.deepEqual(ids("all", "a -alpha"), ["b", "d", "c"]);
  assert.deepEqual(ids("all", "-beta -delta"), ["a", "c"]);
  // Articles: filed, sorted and jumped to under the next word.
  assert.equal(sortTitle("The Legend of Zelda"), "Legend of Zelda");
  assert.equal(sortTitle("A Boy and His Blob"), "Boy and His Blob");
  assert.equal(sortTitle("An Untitled Story"), "Untitled Story");
  assert.equal(sortTitle("Theme Park"), "Theme Park");
  assert.equal(sortTitle("A"), "A");
  const the = [row("z", "Zed"), row("t", "The Castle"), row("b", "Bomber")];
  assert.deepEqual(grouped(the, { key: "title", dir: 1 }).all.map((r) => r.id), ["b", "t", "z"]);
  assert.equal(fileUnder(the[1], "title"), "C");
  const none = { ...marks({ played: [[the[0], 50, 9], [the[2], 900, 5]] }) };
  assert.deepEqual(gamesFor("*", the, none, "title").map((r) => r.id), ["b", "t", "z"]);
  assert.deepEqual(gamesFor("*", the, none, "played").map((r) => r.id), ["b", "z", "t"]);
  assert.deepEqual(gamesFor("*", the, none, "recent").map((r) => r.id), ["z", "b", "t"]);
  assert.equal(nextSort("recent"), "title");
});

test("the fullscreen mode's filters: genre, players, region", async () => {
  const { active, choices, genresOf, passes, playersOf } = await import("../src/fullscreen/fsfilter.js");
  const { gamesFor } = await import("../src/fullscreen/fshome.js");
  const g = (id, genre, players, regions) => ({ ...row(id, id), genre, players, name: { region_codes: regions } });
  const games = [g("a", "Action, Platform", "1", ["US"]), g("b", "Role-playing", "1-4", ["JP", "US"]), g("c", "Action/Shooter", "2", ["EU"]), g("d", null, null, [])];
  assert.deepEqual(genresOf(games[2]), ["Action", "Shooter"]);
  assert.deepEqual([playersOf(games[0]), playersOf(games[1]), playersOf(games[3])], [1, 4, null]);
  const ids = (f) => games.filter((r) => passes(f, r)).map((r) => r.id);
  assert.deepEqual(ids({ genre: "action" }), ["a", "c"]);
  assert.deepEqual(ids({ players: 1 }), ["a"]);
  assert.deepEqual(ids({ players: 2 }), ["b", "c"]);
  assert.deepEqual(ids({ players: 3 }), ["b"]);
  assert.deepEqual(ids({ region: "US" }), ["a", "b"]);
  assert.deepEqual(ids({ genre: "Action", region: "EU", players: 2 }), ["c"]);
  assert.deepEqual(ids(null), ["a", "b", "c", "d"]);
  assert.deepEqual(choices("genre", games)[0], ["Action", "Action", 2]);
  assert.deepEqual(choices("players", games).map((c) => [c[0], c[2]]), [[1, 1], [2, 2], [3, 1], [4, 1]]);
  assert.deepEqual(choices("region", games).map((c) => c[0]), ["US", "EU", "JP"]);
  assert.equal(active({ genre: "x", players: null, region: "US" }), 2);
  assert.deepEqual(gamesFor("*", games, marks(), "title", { region: "US" }).map((r) => r.id), ["a", "b"]);
});
