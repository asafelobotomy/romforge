// Before Scan folder: with no DAT imported a scan identifies nothing (every
// file stays unknown), so offer to download them first: only the DATs of
// the systems romforge recognises in `dir` when it recognises any, else
// every system's. Resolves once the scan may go ahead: always, whether the
// user downloads them or not. `run` is the jobs queue's run (the look at
// the folder and the download are jobs like any other).
import { invoke } from "@tauri-apps/api/core";
import { ask } from "@tauri-apps/plugin-dialog";
import { downloadable, systemList, unrecognisedLine } from "./recognised.js";

export async function datsFirst(run, dir) {
  // Can't tell (the library is busy, say): scan as asked.
  const has = await invoke("has_dats").catch(() => true);
  if (has) return;
  const seen = dir ? await run("Looking at what the folder holds…", "recognise_folder", { dir }) : null;
  const keys = downloadable(seen);
  if (keys.length) {
    const these = keys.length === 1 ? "this system" : `these ${keys.length} systems`;
    const download = await ask(
      `No DATs are downloaded yet, so romforge can't identify any game in this folder. ` +
        `It holds files for ${systemList(seen)}. Download the DATs for ${these} first, then scan?` +
        (seen.unrecognised ? `\n\n${unrecognisedLine(seen)} Download DATs for all systems is on the DATs screen.` : ""),
      { title: "Download DATs first?", kind: "info", okLabel: `Download DATs for ${these}`, cancelLabel: "Scan without them" },
    );
    if (download) await run(`Downloading DATs for ${keys.length === 1 ? "1 system" : `${keys.length} systems`}…`, "download_dats", { extras: false, systems: keys }, { key: "download_dats" });
    return;
  }
  const download = await ask(
    "No DATs are downloaded yet, so romforge can't identify any game in this folder: every file would stay unidentified. " +
      (seen ? "romforge couldn't tell which systems its files are for, so it would need the DATs for all systems. " : "") +
      "Download the DATs first (a few minutes the first time), then scan?",
    { title: "Download DATs first?", kind: "info", okLabel: "Download DATs, then scan", cancelLabel: "Scan without them" },
  );
  if (download) await run("Downloading DATs… (a few minutes the first time)", "download_dats", { extras: false }, { key: "download_dats" });
}
