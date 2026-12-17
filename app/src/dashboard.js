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
export const BIOS_STATES = [
  ["missing", "BIOS missing", "bad"],
  ["ready", "BIOS in place", "ok"],
  ["not_needed", "No BIOS needed", "muted"],
  ["no_emulator", "No emulator yet", "muted"],
  ["unknown", "Can't tell", "muted"],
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

// `part` of `whole` as a width for a bar, at least a sliver when not zero.
export const share = (part, whole) => (whole > 0 && part > 0 ? `${Math.max(1.5, (100 * part) / whole)}%` : "0%");

// A platform's name without its maker in front: "Super Nintendo
// Entertainment System" of "Nintendo - Super Nintendo Entertainment System".
export const plain = (name) => (name ?? "").replace(/^[^-]+? - /, "");
