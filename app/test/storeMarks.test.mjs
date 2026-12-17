// The Steam and GOG badges' words (node --test app/test).
import { test } from "node:test";
import assert from "node:assert/strict";
import { storeKinds, storeTip } from "../src/storeMarks.js";

test("a store sells the game itself, or says what else", () => {
  assert.equal(storeKinds({ store: "gog", kinds: ["original"] }), "");
  assert.equal(storeKinds({ store: "steam", kinds: ["remake"] }), "remake");
  assert.equal(storeKinds({ store: "steam", kinds: ["original", "remaster"] }), "the original, remaster");
  assert.equal(storeKinds({ store: "steam", kinds: ["version"] }), "new version");
  assert.equal(storeTip({ store: "steam", kinds: ["original", "remake"] }), "Steam: the original, remake");
});
