import { test } from "node:test";
import assert from "node:assert/strict";
import { enrichJob, unenriched } from "../src/selection.js";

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
