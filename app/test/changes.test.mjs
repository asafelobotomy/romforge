import { test } from "node:test";
import assert from "node:assert/strict";
import { isChanged, knowDefaults, putBack, standardOf, words } from "../src/changes.js";

// As settings_info sends them (the core's Settings::default).
const defaults = { save_copies: 5, region_flags: true, platform_icons: "", music_dir: null, fs_details: ["a", "b"], fs_bookshelf: { sort: "title", recent: false } };
knowDefaults({ defaults });
const draft = (change) => ({ ...structuredClone(defaults), ...change });

test("a setting that differs from its default is changed", () => {
  assert.equal(isChanged(draft({}), Object.keys(defaults)), false);
  assert.equal(isChanged(draft({ save_copies: 3 }), ["save_copies"]), true);
  assert.equal(isChanged(draft({ save_copies: 3 }), ["region_flags"]), false);
  assert.equal(isChanged(draft({ fs_details: ["a"] }), ["fs_details"]), true);
  assert.equal(isChanged(draft({ fs_bookshelf: { sort: "newest", recent: false } }), ["fs_bookshelf.recent"]), false);
  assert.equal(isChanged(draft({ fs_bookshelf: { sort: "newest", recent: false } }), ["fs_bookshelf.sort"]), true);
});

test("the same default stored another way isn't, nor is one the core says nothing of", () => {
  assert.equal(isChanged(draft({ platform_icons: "logo" }), ["platform_icons"]), false);
  assert.equal(isChanged(draft({ region_flags: undefined }), ["region_flags"]), false);
  assert.equal(isChanged(draft({ music_dir: undefined }), ["music_dir"]), false);
  assert.equal(isChanged(draft({ newer: 1 }), ["newer"]), false);
});

test("putting back changes only the settings named, and never the defaults", () => {
  const d = draft({ save_copies: 1, fs_details: [], fs_bookshelf: { sort: "newest", recent: true } });
  putBack(d, ["fs_details", "fs_bookshelf.sort"]);
  assert.deepEqual(d.fs_details, ["a", "b"]);
  assert.deepEqual(d.fs_bookshelf, { sort: "title", recent: true });
  assert.equal(d.save_copies, 1);
  d.fs_details.push("c");
  assert.deepEqual(standardOf("fs_details"), ["a", "b"]);
});

test("defaults are told in words", () => {
  assert.equal(words(true), "On");
  assert.equal(words(5), "5");
  assert.equal(words(null), "");
});
