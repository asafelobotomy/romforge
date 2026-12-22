import { test } from "node:test";
import assert from "node:assert/strict";
import { closest, nearest } from "../src/pad/spatial.js";
import { hints } from "../src/pad/hints.js";
import { NAMES, LABELS, press, rows } from "../src/pad/keys.js";
import { BOX, boxed, holds } from "../src/pad/box.js";

const at = (left, top, w, h) => ({ left, top, right: left + w, bottom: top + h });
const near = (...a) => ({ rect: at(...a), near: true });
const far = (...a) => ({ rect: at(...a), near: false });

test("a press goes to the nearest thing that way", () => {
  // Three rows of a list, one button beside the second.
  const from = at(0, 100, 200, 30);
  const items = [near(0, 70, 200, 30), near(0, 130, 200, 30), near(210, 105, 40, 20)];
  assert.equal(nearest(from, items, "up"), 0);
  assert.equal(nearest(from, items, "down"), 1);
  assert.equal(nearest(from, items, "right"), 2);
  assert.equal(nearest(from, items, "left"), -1);
});

test("down never passes by a line whose only button is far aside", () => {
  const from = at(850, 412, 290, 30);
  // "Get themes…" at the left, then two more lines at the right.
  const items = [near(297, 480, 114, 30), near(777, 525, 126, 30), near(855, 607, 288, 30)];
  assert.equal(nearest(from, items, "down"), 0);
  // Two columns: each keeps to its own.
  const columns = [near(0, 200, 100, 30), near(0, 300, 100, 30), near(400, 190, 100, 200)];
  assert.equal(nearest(at(0, 150, 100, 30), columns, "down"), 0);
});

test("left and right stay on the line, but cross to another part of the window", () => {
  const from = at(300, 500, 300, 30);
  assert.equal(nearest(from, [near(650, 100, 50, 30)], "right"), -1);
  assert.equal(nearest(from, [far(650, 100, 50, 30)], "right"), 0);
});

test("from the toolbar, what lies straight below wins over what is nearer but aside", () => {
  assert.equal(nearest(at(1100, 0, 80, 50), [far(100, 60, 300, 30), far(1000, 160, 200, 30)], "down"), 1);
});

test("what is closest takes over from what went", () => {
  assert.equal(closest(at(100, 100, 50, 20), [at(0, 0, 50, 20), at(100, 130, 50, 20), at(100, 300, 50, 20)]), 1);
  assert.equal(closest(at(0, 0, 1, 1), []), -1);
});

test("the pad bar names what the buttons do on what has the focus", () => {
  const of = (o) => Object.fromEntries(hints(o));
  const row = of({ kind: "row", library: true, play: true, fold: true });
  assert.deepEqual([row.accept, row.west, row.page, row.back], ["Play", "Versions", "Platform", "Sidebar"]);
  assert.equal(of({ kind: "row", library: true }).accept, "Details", "a game that can't be played");
  assert.equal(of({ kind: "row", library: true, picking: true }).back, "Pick one");
  const dialog = of({ kind: "text", scope: "dialog", tabs: true });
  assert.deepEqual([dialog.accept, dialog.page, dialog.back, dialog.menu], ["Type", "Tabs", "Close", undefined]);
  assert.equal(of({ kind: "button", sidebar: true, library: true }).back, undefined, "nowhere further back");
  assert.equal(of({ overlay: "keyboard" }).west, "Delete");
});

test("the keyboard types at its cursor", () => {
  let now = { text: "ab", at: 1 };
  now = press(now, "X");
  assert.deepEqual(now, { text: "aXb", at: 2 });
  now = press(press(now, "right"), "space");
  assert.deepEqual(now, { text: "aXb ", at: 4 });
  assert.deepEqual(press(press(now, "left"), "delete"), { text: "aX ", at: 2 });
  assert.deepEqual(press({ text: "a", at: 0 }, "delete"), { text: "a", at: 0 });
  assert.deepEqual(press({ text: "a", at: 1 }, "enter"), { text: "a\n", at: 2 });
});

test("its keys can write any path, key or emulator option", () => {
  const all = [{}, { shift: true }, { signs: true }].flatMap((o) => rows(o).flat());
  for (let c = 33; c < 127; c++) assert.ok(all.includes(String.fromCharCode(c)), String.fromCharCode(c));
  for (const k of [...all, ...rows({ lines: true }).flat(), ...rows({ number: true }).flat()]) assert.ok(k.length === 1 || LABELS[k], k);
  for (const k of Object.keys(NAMES)) assert.ok(LABELS[k], k);
  assert.ok(rows({ number: true }).flat().every((k) => k.length > 1 || /[-.\d]/.test(k)));
});

test("the box stays on the page", () => {
  let b = BOX;
  for (let i = 0; i < 100; i++) b = boxed(boxed(b, "right"), "down");
  assert.ok(b[0] + b[2] <= 1.0001 && b[1] + b[3] <= 1.0001);
  for (let i = 0; i < 100; i++) b = boxed(boxed(b, "page_up"), "first");
  assert.ok(b[2] > 0 && b[3] > 0);
  assert.ok(holds([0.1, 0.1, 0.5, 0.5], [0.2, 0.2, 0.1, 0.1]));
  assert.ok(!holds([0.1, 0.1, 0.5, 0.5], [0.55, 0.2, 0.3, 0.1]));
});
