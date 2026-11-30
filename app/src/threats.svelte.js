import { invoke } from "@tauri-apps/api/core";

// Files the antivirus (oysterAV, else ClamAV) flagged when a scan or a
// BIOS import first saw them. Any job whose result carries an antivirus
// check with threats in it opens the Flagged files dialog at once, so they
// are dealt with as soon as they are found.
export const flagged = $state({ open: false, list: [], all: false, error: "" });

// The antivirus check in a job's result: a scan's (`report.antivirus`), a
// Refresh's or a BIOS import plan's (`antivirus`).
export const avOf = (v) => v?.antivirus ?? v?.report?.antivirus ?? null;

export function notice(value) {
  const av = avOf(value);
  if (!av?.threats?.length) return;
  flagged.list = av.threats;
  flagged.all = false;
  flagged.error = "";
  flagged.open = true;
}

export async function showFlagged(all = false) {
  flagged.all = all;
  flagged.error = "";
  try {
    flagged.list = await invoke("threats", { all });
  } catch (e) {
    flagged.error = String(e);
  }
  flagged.open = true;
}

// `quarantine`, `restore`, `delete` or `allow` one flagged file.
export async function act(id, action) {
  flagged.error = "";
  try {
    const t = await invoke("threat_action", { id, action });
    flagged.list = flagged.list.map((x) => (x.id === id ? t : x));
  } catch (e) {
    flagged.error = String(e);
  }
}

// What the status line adds after a scan: a word when nothing could check.
export function avNote(av) {
  if (!av) return "";
  if (!av.engine && av.unchecked) return `; ${av.unchecked} new files not checked for malware (install oysterAV or ClamAV)`;
  if (av.error) return `; ${av.unchecked} files couldn't be checked for malware (${av.error})`;
  if (av.threats.length) return `; ${av.threats.length} flagged by ${av.engine ?? "the antivirus"}`;
  return av.checked ? `; ${av.engine} found nothing in ${av.checked} new files` : "";
}
