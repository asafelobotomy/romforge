// The DAT download questions' wording (node --test app/test).
import { test } from "node:test";
import assert from "node:assert/strict";
import { downloadable, systemList, unrecognisedLine, withoutDats } from "../src/recognised.js";

const sys = (key, name, files, dl = true) => ({ key, name, files, by: ["extension"], downloadable: dl });
const r = {
  systems: [sys("SNES", "Super Nintendo Entertainment System", 120), sys("PlayStation", "Sony PlayStation", 1), sys("Nintendo Switch", "Nintendo Switch", 3, false)],
  files: 130,
  unrecognised: 6,
  unrecognised_exts: [["bin", 4], ["iso", 2]],
};

test("only systems with DATs are downloaded", () => {
  assert.deepEqual(downloadable(r), ["SNES", "PlayStation"]);
  assert.deepEqual(downloadable(null), []);
  assert.equal(withoutDats(r), "No DATs to download for Nintendo Switch.");
});

test("the systems read as a list", () => {
  assert.equal(systemList(r), "Super Nintendo Entertainment System (120 files) and Sony PlayStation (1 file)");
  assert.equal(systemList(r, 1), "Super Nintendo Entertainment System (120 files) and 1 more");
  assert.equal(systemList({ systems: [] }), "");
});

test("unrecognised files are named by extension", () => {
  assert.equal(unrecognisedLine(r), "6 files weren't recognised (bin, iso): the DATs for all systems would cover them.");
  assert.equal(unrecognisedLine({ unrecognised: 0 }), "");
});
