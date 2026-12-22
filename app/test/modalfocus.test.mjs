// Tab in an open dialog (modalfocus.js).
import assert from "node:assert/strict";
import { test } from "node:test";
import { nextInTrap } from "../src/modalfocus.js";

const items = ["a", "b", "c"];

test("Tab goes round inside the dialog", () => {
  assert.equal(nextInTrap(items, "c", false), "a");
  assert.equal(nextInTrap(items, "a", true), "c");
});

test("the browser moves between the ones in the middle", () => {
  assert.equal(nextInTrap(items, "a", false), null);
  assert.equal(nextInTrap(items, "b", true), null);
});

test("focus behind the dialog is brought in", () => {
  assert.equal(nextInTrap(items, "behind", false), "a");
  assert.equal(nextInTrap(items, "behind", true), "c");
  assert.equal(nextInTrap([], "behind", false), null);
});
