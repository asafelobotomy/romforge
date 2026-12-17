// The Dashboard's words: what each folder, BIOS state and format is called.

export const FOLDER_NAMES = {
  games: "Games",
  media: "Art & media",
  saves: "Saves & states",
  bios: "BIOS",
  screenshots: "Screenshots",
  emulators: "Emulators",
  databases: "Databases",
  trash: "Trash (undo)",
  cache: "Cache",
};

// Where a platform stands on BIOS files, worst first: [state, label, tone].
// The mark is the tile's glyph, so a state never reads by colour alone.
export const BIOS_STATES = [
  ["missing", "BIOS missing", "bad", "✕"],
  ["ready", "BIOS in place", "ok", "✓"],
  ["not_needed", "No BIOS needed", "muted", "–"],
  ["no_emulator", "No emulator yet", "muted", "?"],
  ["unknown", "Can't tell", "muted", "?"],
];

export const FORMAT_NAMES = {
  chd_cd: "CD → CHD",
  chd_dvd: "DVD → CHD",
  rvz: "GameCube/Wii → RVZ",
  z3ds: "3DS → Z3DS",
  wua: "Wii U → WUA",
};

// "1,234".
export const count = (n) => (n ?? 0).toLocaleString();

// A score as an arcade counter shows it: at least `digits` digits, zeros
// in front ("085"); a bigger number as it is.
export const score = (n, digits = 3) => String(Math.max(0, Math.round(n ?? 0))).padStart(digits, "0");

// `part` of `whole` as a width for a bar, at least a sliver when not zero.
export const share = (part, whole) => (whole > 0 && part > 0 ? `${Math.max(1.5, (100 * part) / whole)}%` : "0%");

// A platform's name without its maker in front: "Super Nintendo
// Entertainment System" of "Nintendo - Super Nintendo Entertainment System".
export const plain = (name) => (name ?? "").replace(/^[^-]+? - /, "");

// The Dashboard in the colours of the theme picked for romforge (Settings
// → Display → Themes): its scheme's variables (`themeVars`) as the
// desktop's names, and the scoreboard in its darkest colour with its focus
// colour for labels. The default theme following the system keeps the
// desktop's own colours (and uQ's): no variables. A CSS style string.
export function themeStyle(vars) {
  if (!vars) return "";
  const v = (k) => vars[`--fs-${k}`];
  const pairs = [
    ["--bg", v("bg")],
    ["--panel", v("panel")],
    ["--text", v("text")],
    ["--muted", v("muted")],
    ["--accent", v("accent")],
    ["--accent-text", v("accent-text")],
    ["--line", v("line")],
    ["--accent-bg", v("accent") && `color-mix(in srgb, ${v("accent")} 20%, ${v("panel") ?? "transparent"})`],
    ["--board-bg", v("shelf-back")],
    ["--board-label", v("shelf-back") && readable(v("shelf-back"), [v("focus"), v("accent"), v("shelf-plate"), v("bg-2"), v("bg"), "#ffd23f"])],
    ["--board-shadow", v("accent")],
    ["--dash-title-font", v("title-font")],
  ];
  return pairs.filter(([, x]) => x).map(([k, x]) => `${k}: ${x}`).join("; ");
}

// The first of `colours` that reads on `back` (contrast 4.5:1 or more;
// colours that aren't hex can't be checked and are passed over).
export function readable(back, colours) {
  const lum = (hex) => {
    const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex?.trim() ?? "");
    if (!m) return null;
    const h = m[1].length === 3 ? [...m[1]].map((c) => c + c).join("") : m[1];
    const [r, g, b] = [0, 2, 4].map((i) => {
      const c = parseInt(h.slice(i, i + 2), 16) / 255;
      return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const b = lum(back);
  if (b == null) return colours.at(-1);
  return colours.find((c) => {
    const l = lum(c);
    return l != null && (Math.max(l, b) + 0.05) / (Math.min(l, b) + 0.05) >= 4.5;
  }) ?? colours.at(-1);
}

// `layout`'s cards with `id` moved to just before (or, when it was before,
// just after) `target`: the order a drag over `target` shows.
export function moved(cards, id, target) {
  const from = cards.findIndex((c) => c.id === id);
  const to = cards.findIndex((c) => c.id === target);
  if (from < 0 || to < 0 || from === to) return cards;
  const out = [...cards];
  const [c] = out.splice(from, 1);
  out.splice(to, 0, c);
  return out;
}

// A card's columns and rows after `dw`, `dh` more, within its kind's least
// and most (`kind.w`, `kind.h`: [least, most, first]).
export const resized = (card, kind, dw, dh) => ({
  ...card,
  w: Math.min(kind.w[1], Math.max(kind.w[0], card.w + dw)),
  h: Math.min(kind.h[1], Math.max(kind.h[0], card.h + dh)),
});
