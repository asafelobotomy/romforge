// Guides' text: reading a file whatever its encoding, headings' anchors,
// and which links go to another page of RetroAchievements' guides wiki.
// No DOM here (test/guides.test.mjs); guideHtml.js does the drawing.

export const WIKI = "https://github.com/RetroAchievements/guides/wiki/";

// The files a guide of yours may be (romforge_core::guide::EXTENSIONS).
export const EXTENSIONS = ["pdf", "txt", "md", "markdown", "html", "htm"];
export const isGuide = (path) => EXTENSIONS.includes(path.toLowerCase().split(".").pop());

// Searches for a game's guides on sites romforge doesn't copy from: they
// open in the browser. VGMaps has no search of its own.
export const guideSearches = (name) => {
  const q = encodeURIComponent;
  return [
    ["GameFAQs", `https://gamefaqs.gamespot.com/search?game=${q(name)}`],
    ["VGMaps", `https://duckduckgo.com/?q=${q(`site:vgmaps.com "${name}"`)}`],
    ["archive.org", `https://archive.org/search?query=${q(`"${name}" guide`)}`],
  ];
};

// A text file's words: UTF-8 (or UTF-16 with its mark), else Windows-1252,
// as the older plain-text walkthroughs are.
export function decode(bytes) {
  const b = new Uint8Array(bytes);
  if (b[0] === 0xff && b[1] === 0xfe) return new TextDecoder("utf-16le").decode(b);
  if (b[0] === 0xfe && b[1] === 0xff) return new TextDecoder("utf-16be").decode(b);
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(b);
  } catch {
    return new TextDecoder("windows-1252").decode(b);
  }
}

// A heading's anchor as GitHub makes it: "1) The Way In!" is "1-the-way-in".
export const slug = (text) =>
  text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, "")
    .replaceAll(" ", "-");

const unescaped = (s) => {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
};

// The wiki page a link in one of its guides goes to: { page, anchor }, or
// null for a link to elsewhere.
export function wikiLink(href) {
  const [at, anchor = ""] = href.split("#");
  let name = at;
  if (at.toLowerCase().startsWith(WIKI.toLowerCase())) name = at.slice(WIKI.length);
  else if (/^[a-z][a-z0-9+.-]*:\/\//i.test(at) || at.startsWith("mailto:")) return null;
  name = unescaped(name);
  if (!name || /[/\\]/.test(name)) return null;
  return { page: name, anchor: unescaped(anchor) };
}

// A wiki page's name as a title: "Final-Fantasy-VI-(SNES)" → "Final Fantasy VI (SNES)".
export const pageTitle = (page) => page.replaceAll("-", " ").replace(/\s+/g, " ").trim();
