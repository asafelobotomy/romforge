import { test } from "node:test";
import assert from "node:assert/strict";
import { unenriched } from "../src/selection.js";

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
