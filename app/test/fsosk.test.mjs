import { test } from "node:test";
import assert from "node:assert/strict";
import { uqPad, wantsUq } from "../src/fullscreen/fsosk.js";
import { menuMove } from "../src/fullscreen/fsnav.js";

test("uQ's keyboard when uQ drives it, or for a pointer", () => {
  assert.equal(wantsUq(null, "pad"), false, "no uQ");
  assert.equal(wantsUq({ drives: true }, "pad"), true);
  assert.equal(wantsUq({ drives: false }, "pad"), false, "uQ stands back for romforge: its own keyboard");
  assert.equal(wantsUq({ drives: false }, "pointer"), true, "a touch screen");
  assert.equal(wantsUq({ drives: true }, "key"), true);
  assert.equal(wantsUq({ drives: false }, "key"), false, "a real keyboard: nothing pops up");
  assert.equal(uqPad({ drives: true }), "ignore");
  assert.equal(uqPad({ drives: false }), "take");
});

test("the shoulders jump five in a menu, stopping at its ends", () => {
  assert.equal(menuMove(0, 12, "page_down"), 5);
  assert.equal(menuMove(9, 12, "page_down"), 11);
  assert.equal(menuMove(3, 12, "page_up"), 0);
  assert.equal(menuMove(0, 12, "up"), 11, "up still wraps");
  assert.equal(menuMove(0, 0, "page_down"), 0);
});
