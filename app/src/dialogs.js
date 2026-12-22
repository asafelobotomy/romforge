// The system's dialogs (a question, a file or folder to pick), with
// romforge's own in their place while a game pad is used: the system's
// open in a window of their own, which a pad can't reach. Same arguments
// and answers as `@tauri-apps/plugin-dialog`.
import * as system from "@tauri-apps/plugin-dialog";
import { pad } from "./pad/pad.svelte.js";

const own = (what, options) =>
  new Promise((resolve) => {
    // One at a time: a second question answers the first with "no".
    pad[what]?.done(null);
    pad[what] = { ...options, done: (answer) => ((pad[what] = null), resolve(answer)) };
  });

export async function ask(message, options = {}) {
  const o = typeof options === "string" ? { title: options } : options;
  return pad.on ? !!(await own("question", { message, ...o })) : system.ask(message, options);
}

export const open = async (options = {}) => (pad.on ? own("files", { ...options, how: options.directory ? "folder" : options.multiple ? "files" : "file" }) : system.open(options));

export const save = async (options = {}) => (pad.on ? own("files", { ...options, how: "save" }) : system.save(options));
