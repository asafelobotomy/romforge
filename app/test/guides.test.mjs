import { guideSearches } from "../src/guides.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { decode, isGuide, pageTitle, slug, wikiLink } from "../src/guides.js";

test("text reads whatever its encoding", () => {
  const bytes = (...b) => new Uint8Array(b).buffer;
  assert.equal(decode(new TextEncoder().encode("Pokémon ★").buffer), "Pokémon ★");
  assert.equal(decode(bytes(0x50, 0x6f, 0x6b, 0xe9)), "Poké", "Windows-1252");
  assert.equal(decode(bytes(0xff, 0xfe, 0x41, 0x00)), "A", "UTF-16");
});

test("headings get GitHub's anchors", () => {
  assert.equal(slug("3) Walkthrough"), "3-walkthrough");
  assert.equal(slug("Tips & Tricks: Pokémon's_end"), "tips--tricks-pokémons_end");
});

test("the wiki's links stay in the reader", () => {
  assert.deepEqual(wikiLink("Final-Fantasy-VI-(SNES)#top"), { page: "Final-Fantasy-VI-(SNES)", anchor: "top" });
  assert.deepEqual(wikiLink("https://github.com/RetroAchievements/guides/wiki/A-%E2%80%90-B"), { page: "A-‐-B", anchor: "" });
  for (const other of ["https://retroachievements.org/game/341", "mailto:a@b.c", "../x", "/x", "https://github.com/RetroAchievements/guides/wiki/", "javascript:alert(1)//"])
    assert.equal(wikiLink(other), null, other);
  assert.equal(wikiLink("100%-Guide").page, "100%-Guide");
  assert.equal(pageTitle("Final-Fantasy-VI-(SNES)"), "Final Fantasy VI (SNES)");
});

test("the files a guide may be", () => {
  assert.ok(isGuide("/a/Walkthrough.TXT") && isGuide("x.htm"));
  assert.ok(!isGuide("x.docx") && !isGuide("txt.exe"));
});

test("searches of other sites carry the game's name", () => {
  const all = guideSearches("Ratchet & Clank");
  assert.deepEqual(all.map(([site]) => site), ["GameFAQs", "VGMaps", "archive.org"]);
  for (const [, url] of all) assert.match(decodeURIComponent(new URL(url).search), /Ratchet & Clank/);
});
