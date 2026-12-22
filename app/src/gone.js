import { invoke } from "@tauri-apps/api/core";

// Forget files deleted, moved or renamed since the last scan (kept while
// their drive isn't connected), then `reload` the library if any were. A
// scan holding the library forgets them itself when it ends.
export async function forgetGone(reload) {
  const forgotten = await invoke("forget_gone").catch(() => 0);
  if (forgotten) await reload();
}
