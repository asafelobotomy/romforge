// Left and Right along a row of tabs (tabkeys.js).
import assert from "node:assert/strict";
import { test } from "node:test";
import { tabAfter } from "../src/tabkeys.js";

test("the arrows go round a row of tabs", () => {
  const tabs = ["details", "manual", "guide"];
  assert.equal(tabAfter(tabs, "details", 1), "manual");
  assert.equal(tabAfter(tabs, "guide", 1), "details");
  assert.equal(tabAfter(tabs, "details", -1), "guide");
  assert.equal(tabAfter(["only"], "only", 1), null);
  assert.equal(tabAfter(tabs, "gone", 1), null);
});
