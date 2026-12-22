import { test } from "node:test";
import assert from "node:assert/strict";
import { helpBar } from "../src/fullscreen/fshelp.js";

test("the help bar names what each screen's buttons do", () => {
  const home = helpBar({ screen: "home", focus: "grid", layout: "bookshelf", fav: true });
  assert.deepEqual(home[0], ["accept", "Take out"]);
  assert.deepEqual(home[1], ["west", "Unfavourite"]);
  assert.deepEqual(helpBar({ screen: "home", boxOpen: true })[0], ["side", "Turn"]);
  assert.deepEqual(helpBar({ menu: {}, screen: "game" })[2], ["back", "Close"], "a menu first");
  const game = helpBar({ screen: "game", buttons: [{ label: "Play" }], quitChord: "Select+Start" });
  assert.deepEqual(game[0], ["accept", "Play"]);
  assert.deepEqual(game.at(-1), ["Select+Start", "Held: quits a game"]);
});

test("the help bar for uQ's keyboard, the results and a game running", () => {
  assert.deepEqual(helpBar({ screen: "search", keyboard: "uq" }).at(-1), ["back", "Close keyboard"]);
  assert.deepEqual(helpBar({ screen: "search", keyboard: "uq", searchOn: "results" })[1], ["accept", "Open"]);
  assert.deepEqual(helpBar({ screen: "search" })[1], ["accept", "Type"]);
  assert.deepEqual(helpBar({ screen: "game", playing: true, quitChord: "Select+Start" }), [["accept", "Stop the game"], ["north", "Frame generation"], ["Select+Start", "Held: quits a game"]]);
  assert.deepEqual(helpBar({ screen: "game", playing: true, menu: {} })[1], ["accept", "Choose"], "the Stop question");
});

test("the search's help bar on a keyboard names its keys", () => {
  const keys = helpBar({ screen: "search", keys: true, searchOn: "typed" });
  assert.deepEqual(keys[0], ["accept", "Results"], "once typed, Enter goes to the results");
  assert.deepEqual(helpBar({ screen: "search", keys: true })[1], ["accept", "Type"], "before that, Enter presses the key lit");
  assert.deepEqual(keys.at(-1), ["back", "Close"], "Escape leaves");
  assert.deepEqual(helpBar({ screen: "search", keys: true, searchOn: "results" })[2], ["back", "Keyboard"]);
});
