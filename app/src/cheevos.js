// The Achievements page's words and numbers (RetroAchievements,
// milestone 28).

import { invoke } from "@tauri-apps/api/core";
import { artSrc } from "./lib.js";

export const SITE = "https://retroachievements.org";
// Where the Web API key is on the site.
export const KEY_PAGE = `${SITE}/settings`;

// A game's highest award, as the site names it.
const AWARDS = {
  mastered: "Mastered",
  completed: "Completed",
  "beaten-hardcore": "Beaten",
  "beaten-softcore": "Beaten (softcore)",
};
export const awardLabel = (kind) => AWARDS[kind] ?? "";

// Where a pop-up shows, in the options' words.
export const POSITIONS = [
  ["top-left", "Top left"],
  ["top-center", "Top centre"],
  ["top-right", "Top right"],
  ["bottom-left", "Bottom left"],
  ["bottom-center", "Bottom centre"],
  ["bottom-right", "Bottom right"],
];

export const percent = (n, of) => (of > 0 ? Math.round((100 * n) / of) : 0);

// Hours and minutes from seconds ("12 h 5 min", "45 min", "—" for none).
export function hours(s) {
  if (!s) return "—";
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min`;
  return `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ""}`;
}

// "2023-03-09 08:20:34" or "2023-10-27T02:52:34+00:00" (UTC) as a local date.
export function day(at) {
  if (!at) return "";
  const d = new Date(at.includes("T") ? at : at.replace(" ", "T") + "Z");
  return isNaN(d) ? at.slice(0, 10) : d.toLocaleDateString();
}

// Pictures, fetched once each into the cache (path -> art:// URL or
// null), shared by every picture on screen.
const pictures = new Map();
function fetched(key, cmd, args) {
  if (!pictures.has(key)) {
    pictures.set(
      key,
      invoke(cmd, args).then(
        (f) => (f ? artSrc(f) : null),
        // Asked again next time: the network may be back.
        () => (pictures.delete(key), null),
      ),
    );
  }
  return pictures.get(key);
}
export const picture = (path) => (path ? fetched(path, "cheevos_picture", { path }) : Promise.resolve(null));
// A guide's button: what the wiki's list calls it ("Full guide", "Items").
export const guideLabel = (g) => (/guide/i.test(g.label) ? g.label : `Guide: ${g.label}`);
// A picture in one of the guides wiki's guides, by its address.
export const guidePicture = (url) => (/^https?:\/\//i.test(url) ? fetched(url, "cheevos_guide_picture", { url }) : Promise.resolve(null));

// An achievement's badge: its locked (grey) picture until earned.
export const badge = (a, earned) => (earned ? `/Badge/${a.badge}.png` : `/Badge/${a.badge}_lock.png`);
export const earnedAt = (a) => a.earned_hardcore_at ?? a.earned_at;
