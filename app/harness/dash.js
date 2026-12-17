import { mount } from "svelte";
import { mockIPC } from "@tauri-apps/api/mocks";
import Wrap from "./Wrap.svelte";
import "../src/app.css";
import "../src/vendor/uq-tokens/uq-tokens.css";

const P = [
  ["snes", "Nintendo - Super Nintendo Entertainment System", 22, 20, 98e6],
  ["gba", "Nintendo - Game Boy Advance", 14, 14, 210e6],
  ["ps1", "Sony - PlayStation", 9, 8, 4.1e9],
  ["gc", "Nintendo - GameCube", 6, 6, 8.2e9],
  ["ps2", "Sony - PlayStation 2", 5, 4, 17.5e9],
  ["md", "Sega - Mega Drive - Genesis", 8, 7, 22e6],
  ["n64", "Nintendo - Nintendo 64", 7, 7, 160e6],
  ["gb", "Nintendo - Game Boy", 5, 5, 3e6],
  ["saturn", "Sega - Saturn", 3, 2, 1.6e9],
  ["dc", "Sega - Dreamcast", 2, 2, 2.1e9],
  ["psp", "Sony - PlayStation Portable", 2, 2, 1.3e9],
  ["scummvm", "ScummVM", 2, 0, 0.9e9],
];
const platforms = P.map(([system, name, games, verified]) => ({ system, name, short: system.toUpperCase(), manufacturer: "", games, verified }));
const states = { ps2: "missing", saturn: "missing", ps1: "ready", gc: "not_needed", dc: "ready", psp: "not_needed", snes: "not_needed", gba: "ready", md: "not_needed", n64: "not_needed", gb: "not_needed", scummvm: "no_emulator" };
const now = Date.now() / 1000;
const dashboard = {
  overview: {
    totals: { games: 85, verified: 77, incomplete: 3, unidentified: 4, bios_files: 6, files: 131, size: 35.9e9 },
    platforms,
    recent: [["Luigi's Mansion", "Nintendo - GameCube"], ["Super Mario All-Stars", "Nintendo - Super Nintendo Entertainment System"], ["Torneko no Daibouken", "Nintendo - Super Nintendo Entertainment System"], ["Discworld", "ScummVM"], ["Metroid Fusion", "Nintendo - Game Boy Advance"], ["Gran Turismo 2", "Sony - PlayStation"]].map(([title, system_name], i) => ({ id: `g${i}`, title, system_name, system: { "Nintendo - GameCube": "gc", ScummVM: "scummvm", "Nintendo - Game Boy Advance": "gba", "Sony - PlayStation": "ps1" }[system_name] ?? "snes", added: "" })),
    bios: [],
    lists: { dats: 14, missing: [{ system: "scummvm", name: "ScummVM" }] },
  },
  bios: platforms.map((p) => ({ system: p.system, name: p.name, short: p.short, games: p.games, state: states[p.system], emulator: "RetroArch" })),
  saves: { saves: 41, states: 23, systems: 7, games: 29, bytes: 61e6, latest: now - 3 * 3600 },
  storage: {
    scanned_files: 131, scanned_bytes: 36.4e9,
    folders: [["games", 35.9e9], ["media", 1.4e9], ["emulators", 0.82e9], ["cache", 0.31e9], ["databases", 0.12e9], ["saves", 61e6], ["bios", 52e6], ["trash", 0], ["screenshots", 8e6]].map(([key, bytes]) => ({ key, bytes, files: 10, path: `/home/you/RomForge/${key}` })),
    drive_free: 612e9, drive_size: 1.86e12,
  },
  convert: { games: 7, bytes: 11.3e9, kinds: [{ format: "chd_dvd", games: 3, bytes: 7.9e9 }, { format: "chd_cd", games: 3, bytes: 2.1e9 }, { format: "rvz", games: 1, bytes: 1.3e9 }], skipped: 1, skipped_why: [["A Wii game", "needs the Wii common key"]] },
  platform_bytes: P.map(([s, , , , b]) => [s, b]),
};
const feeds = [
  ["time-extension", "Time Extension", true], ["retro-dodo", "Retro Dodo", true], ["retrorgb", "RetroRGB", true], ["retronauts", "Retronauts", true], ["vghf", "Video Game History Foundation", true], ["retro-game-corps", "Retro Game Corps", false],
].map(([id, name, on]) => ({ id, name, on, about: "…", site: "", url: "", domain: "", default: on }));
const items = [
  ["retrorgb", "ArchGX Open-source firmware for the Hyperkin RetroN GX", "A community firmware for the RetroN GX adds new video modes and fixes long-standing input lag.", 11.6],
  ["time-extension", "Review: Polymega Remix - Modular Emulation Goes PC & Portable, but Times Have Changed", "The Polymega returns as a PC app and a handheld, but is its modular idea still worth it?", 19.5],
  ["retro-dodo", "The First GameCube Emulator For The PS3 Is Coming Soon", "A homebrew developer has shown GameCube games running on a modded PlayStation 3.", 19.4],
  ["time-extension", "New FM Towns Marty CD Optical Drive Emulator 'ARES' Is in the Works", "", 20.5],
  ["vghf", "Episode 170: Minnesota State Lottery Program", "How Nintendo nearly ran a state lottery from your living room.", 195],
  ["retronauts", "The Master System Directory: (Dra-Dy)", "Our trek through every Master System game reaches Dragon Crystal and Dynamite Dux.", 43],
].map(([feed, title, summary, h]) => ({ feed, title, summary, link: `https://example.org/${h}`, published: now - h * 3600 }));
const CARDS = [["platforms", "Platforms", [1, 3, 2], [3, 9, 5]], ["bios", "BIOS check", [1, 2, 1], [3, 7, 5]], ["storage", "Disk space", [1, 2, 1], [3, 6, 5]], ["saves", "Save files", [1, 2, 1], [2, 5, 4]], ["convert", "Left to convert", [1, 2, 1], [2, 6, 4]], ["recent", "New arrivals", [1, 3, 2], [2, 6, 4]]].map(([id, name, w, h]) => ({ id, name, w, h }));
let layout = { cards: CARDS.map((k) => ({ id: k.id, w: k.w[2], h: k.h[2] })), news: true };
const THEMES = { famicom: {"cream": {"--fs-bg": "#e9dfc8", "--fs-bg-2": "#f6efdf", "--fs-panel": "#f8f2e4", "--fs-text": "#3a1712", "--fs-muted": "#7c5a4c", "--fs-accent": "#a3201c", "--fs-accent-text": "#fff8e8", "--fs-line": "#a3201c33", "--fs-focus": "#c9971f", "--fs-radius": "0.3vh", "--fs-shelf-wood": "#a3201c", "--fs-shelf-back": "#5c0f0c", "--fs-shelf-plate": "#e0b040", "--fs-shelf-plate-text": "#3a1712"}, "red": {"--fs-bg": "#5c0f0c", "--fs-bg-2": "#8a1915", "--fs-panel": "#701411", "--fs-text": "#f6efdf", "--fs-muted": "#e0c9a6", "--fs-accent": "#e0b040", "--fs-accent-text": "#3a1712", "--fs-line": "#f6efdf33", "--fs-focus": "#e0b040", "--fs-radius": "0.3vh", "--fs-shelf-wood": "#c9971f", "--fs-shelf-back": "#3a0907", "--fs-shelf-plate": "#f6efdf", "--fs-shelf-plate-text": "#5c0f0c"}}, "game-boy": {"dmg": {"--fs-bg": "#9bbc0f", "--fs-bg-2": "#8bac0f", "--fs-panel": "#8bac0f", "--fs-text": "#0f380f", "--fs-muted": "#306230", "--fs-accent": "#0f380f", "--fs-accent-text": "#9bbc0f", "--fs-line": "#30623066", "--fs-focus": "#0f380f", "--fs-radius": "0", "--fs-font": "ui-monospace, \"DejaVu Sans Mono\", monospace", "--fs-title-font": "ui-monospace, \"DejaVu Sans Mono\", monospace", "--fs-shelf-wood": "#306230", "--fs-shelf-back": "#0f380f", "--fs-shelf-plate": "#9bbc0f", "--fs-shelf-plate-text": "#0f380f", "--fs-shelf-text": "#9bbc0f", "--fs-shelf-spine": "#306230"}, "night": {"--fs-bg": "#0f380f", "--fs-bg-2": "#306230", "--fs-panel": "#1d4a1d", "--fs-text": "#9bbc0f", "--fs-muted": "#8bac0f", "--fs-accent": "#9bbc0f", "--fs-accent-text": "#0f380f", "--fs-line": "#8bac0f44", "--fs-focus": "#9bbc0f", "--fs-radius": "0", "--fs-font": "ui-monospace, \"DejaVu Sans Mono\", monospace", "--fs-title-font": "ui-monospace, \"DejaVu Sans Mono\", monospace", "--fs-shelf-wood": "#306230", "--fs-shelf-back": "#071d07", "--fs-shelf-plate": "#9bbc0f", "--fs-shelf-plate-text": "#0f380f", "--fs-shelf-text": "#9bbc0f", "--fs-shelf-spine": "#306230"}} };
const want = new URLSearchParams(location.search).get("theme");
const applied = want ? { theme: want, stamp: 0, layout: "grid", fallback: "title", scheme: Object.keys(THEMES[want])[new URLSearchParams(location.search).get("s") === "1" ? 1 : 0], schemes: THEMES[want], vars: {}, attrs: {}, scale: 1, desktop: false } : null;
if (new URLSearchParams(location.search).get("edit")) layout = { cards: layout.cards.filter((c) => c.id !== "convert"), news: true };
mockIPC((cmd, args) => {
  if (cmd === "dashboard_layout") return { layout, cards: CARDS, columns: 4 };
  if (cmd === "set_dashboard_layout") { layout = args.layout; return { layout, cards: CARDS, columns: 4 }; }
  if (cmd === "themes_view") return applied ? { applied, themes: [], selection: {} } : null;
  if (cmd === "dashboard") return dashboard;
  if (cmd === "all_systems") return Object.entries({ snes: "#c62828", gba: "#c62828", n64: "#c62828", gb: "#c62828", gc: "#c62828", ps1: "#3d3d48", ps2: "#3d3d48", psp: "#3d3d48", md: "#1e5bb8", saturn: "#1e5bb8", dc: "#1e5bb8", scummvm: "#2f7a4b" }).map(([key, accent]) => ({ key, name: key, accent }));
  if (cmd === "news_feeds") return feeds;
  if (cmd === "news") return { items, fetched_at: now - 600, feeds: [], failed: [] };
  return null;
});
const lib = { platforms: platforms.map((p) => ({ ...p, games: p.games })), rows: [] };
mount(Wrap, { target: document.getElementById("app"), props: { lib } });
