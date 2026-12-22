// What the library and Details call things, and the lines they make of a
// game's facts.

export const statusLabel = {
  verified: "Verified",
  incomplete: "Incomplete",
  candidate: "Candidate",
  wrong_system: "Wrong system or DAT",
  duplicate: "Duplicate",
  by_you: "Identified by you",
  derivative: "Translation or hack (identified by you)",
  detected: "Identified by ScummVM's game list",
  unknown: "Unknown",
  firmware: "BIOS file",
  missing: "Not in your library",
  patch: "Patch file",
};
// Statuses in the order lists sort them; one not listed goes last.
export const statusOrder = ["verified", "incomplete", "by_you", "derivative", "detected", "candidate", "duplicate", "wrong_system", "firmware", "missing", "patch", "unknown"];
export const statusRank = (s) => {
  const i = statusOrder.indexOf(s);
  return i < 0 ? statusOrder.length : i;
};

// Each status's mark in the list; the picture grid marks only those that
// need saying (`flagged`). Only a verified game gets the tick (house rule
// 8: one identified by you never shows as verified).
export const statusMark = { verified: "✓", by_you: "✎", derivative: "✎", detected: "◆", unknown: "?", missing: "○", patch: "✚" };
export const markOf = (s) => statusMark[s] ?? "~";
export const flagged = new Set(["missing", "patch", "unknown", "candidate", "wrong_system", "incomplete"]);

export const artLabel = {
  boxart: "Box art",
  shot: "Your screenshot",
  box3d: "3D box",
  title: "Title screen",
  snap: "In-game",
  hero: "Fanart",
  logo: "Logo",
  icon: "Icon",
  spine: "Box spine",
  boxback: "Box back",
  boxfull: "Full cover",
  media: "Cartridge or disc",
  marquee: "Marquee",
  flyer: "Flyer",
  cabinet: "Cabinet",
  video: "Video snap",
};
// Box art, fanart and logo have their own places; the rest sit under Media.
export const mediaKinds = ["box3d", "boxback", "spine", "boxfull", "media", "marquee", "flyer", "cabinet", "title", "snap", "icon"];
export const sourceLabel = {
  libretro: "libretro", screenscraper: "ScreenScraper", steamgriddb: "SteamGridDB", igdb: "IGDB", launchbox: "LaunchBox",
  adb: "Arcade Database", gametdb: "GameTDB", titledb: "titledb (eShop)",
  gamefile: "the game's own file", pscovers: "xlenore's PlayStation covers",
};
// Where a field's value came from, as Details names it.
export const extdbLabel = {
  openvgdb: "OpenVGDB", launchbox: "LaunchBox", libretro: "libretro", wikidata: "Wikidata",
  wikipedia: "Wikipedia", screenscraper: "ScreenScraper", igdb: "IGDB", adb: "Arcade Database",
  mame: "MAME software list", titledb: "titledb (eShop)", pcsx2: "PCSX2", duckstation: "DuckStation",
};

// The name a game is shown by everywhere: the clean title from its
// parsed name, else the set's label, else the DAT title.
export const displayTitle = (r) => r?.name?.title || r?.label || r?.title || "";

// How long something ran: "45 s", "12 min", "3.2 h". `seconds: false`
// rounds anything short to at least "1 min" (recorded play time).
export function duration(s, { seconds = true } = {}) {
  if (seconds && s < 90) return `${s} s`;
  if (s < 5400) return `${Math.max(1, Math.round(s / 60))} min`;
  return `${(s / 3600).toFixed(1)} h`;
}

// What the name says, as one line: "USA · En, Ja · Rev 1 · Beta".
// `flags`: the regions are shown as flags, so leave them out.
export function edition(n, flags = false) {
  if (!n) return "";
  return [
    flags ? "" : n.regions.join(", "),
    n.languages.join(", "),
    n.version,
    n.status,
    n.disc && `Disc ${n.disc}`,
    n.translation && `translation: ${n.translation}`,
    n.hack && `hack: ${n.hack}`,
    n.bad_dump && "bad dump",
    n.alternate && "alternate dump",
    n.unlicensed && "unlicensed",
  ].filter(Boolean).join(" · ");
}

// A picture's caption: what it is, its size as loaded (`dims`: kind ->
// [width, height]) and where it came from.
export function caption(kind, dims, detail) {
  const d = dims[kind];
  const src = detail?.art_sources?.[kind];
  return [artLabel[kind], d ? `${d[0]}×${d[1]}` : "", src ? sourceLabel[src] ?? src : ""].filter(Boolean).join(" · ");
}

// 1991, 1991-08 or 1991-08-21.
export function released(f) {
  if (!f.releaseyear) return "";
  return [f.releaseyear, f.releasemonth, f.releaseday]
    .filter(Boolean)
    .map((v, i) => (i ? String(v).padStart(2, "0") : v))
    .join("-");
}

// Play time romforge recorded: "3.2 h · 5 times · last 19 Oct 2026".
export function played(p) {
  const time = duration(p.seconds, { seconds: false });
  const last = new Date(p.last_played * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
  return `${time} · ${p.sessions === 1 ? "once" : `${p.sessions} times`} · last ${last}`;
}

// How long ago `secs` (seconds since 1970) was: "3 days ago", "in 2 hours".
export function ago(secs) {
  const d = secs - Date.now() / 1000;
  const steps = [["year", 31536000], ["month", 2592000], ["week", 604800], ["day", 86400], ["hour", 3600], ["minute", 60]];
  const [unit, len] = steps.find(([, l]) => Math.abs(d) >= l) ?? ["minute", 60];
  return new Intl.RelativeTimeFormat(undefined, { numeric: "auto" }).format(Math.round(d / len), unit);
}

// A game's saves for its Details: "2 saves, 1 state, last 3 days ago".
export function savesLine(s) {
  const n = (k, one) => (k === 1 ? `1 ${one}` : `${k} ${one}s`);
  const parts = [s.count && n(s.count, "save"), s.states && n(s.states, "state")].filter(Boolean);
  const what = parts.join(", ") || "0 saves";
  return s.latest ? `${what}, last ${ago(s.latest)}` : what;
}

// A title as lists file it: without a leading "The", "A" or "An", so
// "The Legend of Zelda" sorts, and jumps by letter, under L.
export const sortTitle = (title) => (title ?? "").replace(/^(the|an|a)\s+(?=\S)/i, "");
