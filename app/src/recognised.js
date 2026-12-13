// What romforge recognised your files as (`recognised_systems`,
// `recognise_folder`), in words for the DAT download questions. Plain
// functions, so Node can test them (app/test/recognised.test.mjs).

// The systems romforge can download DATs for, as keys for `download_dats`.
export const downloadable = (r) => (r?.systems ?? []).filter((s) => s.downloadable).map((s) => s.key);

const plural = (n, one, many = `${one}s`) => `${n.toLocaleString()} ${n === 1 ? one : many}`;

// "SNES (120 files), PlayStation (40 files) and 3 more".
export function systemList(r, max = 6) {
  const shown = (r?.systems ?? []).filter((s) => s.downloadable);
  const parts = shown.slice(0, max).map((s) => `${s.name} (${plural(s.files, "file")})`);
  const more = shown.length - parts.length;
  if (more > 0) parts.push(`${more} more`);
  if (parts.length < 2) return parts.join("");
  return `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}`;
}

// The files nothing singled out a system for, if any: "12 files weren't
// recognised (bin, iso)."
export function unrecognisedLine(r) {
  if (!r?.unrecognised) return "";
  const exts = (r.unrecognised_exts ?? []).slice(0, 4).map(([e]) => e).join(", ");
  const n = r.unrecognised;
  return `${plural(n, "file")} ${n === 1 ? "wasn't" : "weren't"} recognised${exts ? ` (${exts})` : ""}: the DATs for all systems would cover them.`;
}

// Recognised systems with no DAT to download (Switch, Arcade), named so
// the user knows why they are left out.
export function withoutDats(r) {
  const names = (r?.systems ?? []).filter((s) => !s.downloadable).map((s) => s.name);
  return names.length ? `No DATs to download for ${names.join(", ")}.` : "";
}

// The download's result as the DATs screen's note.
export const downloadNote = (r) =>
  `DATs: ${r.imported} imported, ${r.unchanged} unchanged` + (r.errors.length ? `; errors: ${r.errors.join("; ")}` : "");
