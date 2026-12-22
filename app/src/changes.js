// Which of Settings' choices aren't at their default. The defaults are the
// core's (Settings::default, in settings_info).

let standard = {};

// Called wherever settings_info is read.
export function knowDefaults(info) {
  standard = info?.defaults ?? {};
}

// A setting at its default can be stored in more than one way.
const PLAIN = {
  platform_icons: (v) => (v === "logo" ? "" : (v ?? "")),
  region_flags: (v) => v !== false,
};
const plain = (key, v) => JSON.stringify((PLAIN[key] ?? ((x) => x ?? null))(v));

// "fs_bookshelf.sort" is a setting inside one.
const at = (o, key) => key.split(".").reduce((v, k) => v?.[k], o);
export const standardOf = (key) => at(standard, key);

// Whether any of `keys` differs from its default. One the core gave no
// default for isn't.
export const isChanged = (draft, keys) =>
  keys.some((k) => standardOf(k) !== undefined && plain(k, at(draft, k)) !== plain(k, standardOf(k)));

// Put `keys` back in `draft`.
export function putBack(draft, keys) {
  for (const key of keys) {
    const path = key.split(".");
    const last = path.pop();
    const holder = path.reduce((v, k) => v[k], draft);
    holder[last] = structuredClone(standardOf(key));
  }
}

// The default in words, for the button's tip.
export function words(v) {
  if (typeof v === "boolean") return v ? "On" : "Off";
  return v === null || v === undefined || v === "" ? "" : String(v);
}
