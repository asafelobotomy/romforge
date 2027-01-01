import { test } from "node:test";
import assert from "node:assert/strict";
import { enrichJob, key, unenriched } from "../src/selection.js";

test("Enrich all takes identified games with neither metadata nor art", () => {
  const r = (id, status, metadata, art, system = "snes") => ({ id, status, metadata, art, system });
  const rows = [
    r("bare", "verified", false, []),
    r("named", "by_you", false, []),
    r("meta", "verified", true, []),
    r("art", "detected", false, ["boxart"]),
    r("unknown", "unknown", false, []),
    r("candidate", "candidate", false, []),
    r("nosys", "verified", false, [], null),
  ];
  assert.deepEqual(unenriched(rows), ["bare", "named"]);
});

test("Enrich's three jobs", () => {
  const rows = [{ id: "a", status: "verified", metadata: false, art: [], system: "snes" }, { id: "b", status: "verified", metadata: true, art: [], system: "snes" }];
  assert.deepEqual(enrichJob("chosen", ["b"], rows).args, { system: null, only: ["b"] });
  assert.deepEqual(enrichJob("all", [], rows).args, { system: null, only: ["a"] });
  assert.deepEqual(enrichJob("full", [], rows).args, { system: null, only: null, overwrite: true });
  assert.ok(enrichJob("all", [], [rows[1]]).note);
});

test("arrows in a picture view go where the view says", () => {
  const rows = ["a", "b", "c", "d"].map((id) => ({ id }));
  const sel = { picked: new Set(["b"]), anchor: "b", focus: "b" };
  // Two to a line: a b / c d.
  const step = (id, k) => ({ ArrowRight: "c", ArrowDown: "d", ArrowLeft: "a", ArrowUp: id })[k];
  const press = (k, more = {}) => key(sel, rows, { key: k, ...more }, step);
  assert.equal(press("ArrowDown").focus, "d");
  assert.equal(press("ArrowRight").focus, "c");
  assert.deepEqual([...press("ArrowDown", { shiftKey: true }).picked], ["b", "c", "d"], "Shift still picks the run");
  assert.equal(press("End").focus, "d", "other keys keep the list's order");
  // The list has one column: left and right are not its keys, down is the next row.
  assert.equal(key(sel, rows, { key: "ArrowRight" }), null);
  assert.equal(key(sel, rows, { key: "ArrowDown" }).focus, "c");
  assert.equal(key({ ...sel, focus: null }, rows, { key: "ArrowDown" }, step).focus, "a", "nothing focused yet: the first");
});
