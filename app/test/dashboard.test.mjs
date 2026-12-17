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
