import { test } from "node:test";
import assert from "node:assert/strict";
import { framegenMenu, openFramegen, picture, pictureMenu } from "../src/fullscreen/fsframegen.js";

const SETTINGS = [
  { key: "framegen", label: "Frame generation", kind: "choice", choices: [["off", "Off"], ["2", "2×"]] },
  { key: "framegen_flow", label: "Frame generation: motion detail", kind: "choice", choices: [["1.0", "100%"], ["0.8", "80%"]] },
  { key: "framegen_fast", label: "Frame generation: performance mode", kind: "bool", choices: [] },
];
const view = (status = {}, global = {}, game = {}) => ({ status: { missing: [], can_install: false, ...status }, settings: SETTINGS, global, game });
const labels = (m) => m.items.map((i) => i.label);

test("each press goes to the next value, keeps it and stays there", () => {
  const kept = [];
  const io = { set: async (...a) => void kept.push(a) };
  let m = framegenMenu(view(), null, null, io);
  assert.deepEqual(labels(m), ["Frame generation: Left to lsfg-vk", "Motion detail: 100%", "Performance mode: Off"]);
  m = m.items[0].run().items[0].run();
  assert.equal(m.items[0].label, "Frame generation: 2×");
  m = m.items[2].run();
  assert.equal(m.index, 2);
  assert.equal(m.items[0].label, "Frame generation: 2×", "the others stay");
  m.items[0].run();
  assert.deepEqual(kept, [[null, "framegen", "off"], [null, "framegen", "2"], [null, "framegen_fast", "true"], [null, "framegen", null]]);
});

test("a game's own values are its own", async () => {
  const kept = [];
  const io = { view: async () => view({}, { framegen: "2" }), set: async (...a) => void kept.push(a) };
  const m = await openFramegen({ system: "SNES", title: "G (USA)", name: "G" }, io);
  assert.equal(m.title, "G: frame generation");
  assert.equal(m.items[0].label, "Frame generation: As in Emulator Settings");
  m.items[0].run();
  assert.deepEqual(kept, [[{ system: "SNES", title: "G (USA)" }, "framegen", "off"]]);
});

test("what is missing is said, and installed from there", async () => {
  const io = { install: async () => ["25.08"], view: async () => view() };
  const m = framegenMenu(view({ missing: ["lsfg-vk for Flatpaks isn't installed."], can_install: true }), null, null, io);
  assert.equal(m.index, 1, "the install is focused");
  const holder = m.items[1].run();
  const after = await holder.next;
  assert.equal(after.items.length, 3);
  const failed = framegenMenu(view({ can_install: true }), null, null, { install: async () => Promise.reject("install: no network") }).items[0].run();
  assert.equal((await failed.next).items[0].label, "no network");
});

test("the screen filter's menu: every look in turn, Off once for every game", () => {
  const settings = [{ key: "filter", label: "Screen filter", kind: "choice", default: "off", choices: [["off", "Off"], ["auto", "Automatic"]] }];
  const v = { ...view(), settings };
  const kept = [];
  const io = { what: picture.filter, set: async (...a) => void kept.push(a[2]) };
  let m = framegenMenu(v, null, null, io);
  assert.equal(m.title, "Screen filter");
  assert.deepEqual(labels(m), ["Screen filter: Off"]);
  m = m.items[0].run();
  assert.deepEqual(labels(m), ["Screen filter: Automatic"]);
  m.items[0].run();
  assert.deepEqual(kept, ["auto", null]);
  const one = framegenMenu(v, { system: "SNES", title: "G", name: "G" }, null, io);
  assert.equal(one.title, "G: screen filter");
  assert.deepEqual(labels(one.items[0].run()), ["Screen filter: Off"], "a game can go without");
  assert.deepEqual(pictureMenu({ filter: () => "f", framegen: () => "g" }).items.map((i) => i.run()), ["f", "g"]);
});
