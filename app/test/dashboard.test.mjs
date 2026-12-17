// The Dashboard's bar widths and names.
import { test } from "node:test";
import assert from "node:assert/strict";
import { share, count, BIOS_STATES, FORMAT_NAMES } from "../src/dashboard.js";

test("a bar is its share of the largest, a sliver when not zero", () => {
  assert.equal(share(50, 100), "50%");
  assert.equal(share(1, 1000), "1.5%");
  assert.equal(share(0, 100), "0%");
  assert.equal(share(5, 0), "0%");
});

test("counts and names", () => {
  assert.equal(count(undefined), "0");
  assert.equal(BIOS_STATES[0][0], "missing", "the worst first");
  for (const f of ["chd_cd", "chd_dvd", "rvz", "z3ds", "wua"]) assert.ok(FORMAT_NAMES[f], f);
});

test("a platform's name without its maker", async () => {
  const { plain } = await import("../src/dashboard.js");
  assert.equal(plain("Sega - Mega Drive - Genesis"), "Mega Drive - Genesis");
  assert.equal(plain("ScummVM"), "ScummVM");
  assert.equal(plain(null), "");
});

test("scores show leading zeros like an arcade counter", async () => {
  const { score } = await import("../src/dashboard.js");
  assert.equal(score(85), "085");
  assert.equal(score(4, 2), "04");
  assert.equal(score(12345), "12345");
  assert.equal(score(undefined), "000");
});

test("moving and resizing cards stays within each card's limits", async () => {
  const { moved, resized, themeStyle } = await import("../src/dashboard.js");
  const cards = ["a", "b", "c"].map((id) => ({ id, w: 1, h: 3 }));
  assert.deepEqual(moved(cards, "a", "c").map((c) => c.id), ["b", "c", "a"]);
  assert.deepEqual(moved(cards, "c", "a").map((c) => c.id), ["c", "a", "b"]);
  assert.equal(moved(cards, "a", "nope"), cards);
  const kind = { w: [1, 2, 1], h: [2, 4, 3] };
  assert.deepEqual(resized({ id: "a", w: 1, h: 3 }, kind, 5, -5), { id: "a", w: 2, h: 2 });
  assert.equal(themeStyle(null), "");
  assert.equal(themeStyle({ "--fs-bg": "#111", "--fs-focus": "gold" }), "--bg: #111");
  assert.match(themeStyle({ "--fs-shelf-back": "#0f380f", "--fs-focus": "#306230", "--fs-accent": "#9bbc0f" }), /--board-label: #9bbc0f/);
});

test("the scoreboard's labels are a colour that reads on it", async () => {
  const { readable } = await import("../src/dashboard.js");
  assert.equal(readable("#0f380f", ["#306230", "#8bac0f", "#ffd23f"]), "#8bac0f");
  assert.equal(readable("#fff", ["#eee", "#000"]), "#000");
  assert.equal(readable("#000", ["var(--x)", "#111"]), "#111", "none reads: the last");
});
