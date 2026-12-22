<script>
  import ErrorLine from "./ErrorLine.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open as pickFolder } from "./dialogs.js";
  import { size } from "./lib.js";

  // A copy of Saves/ in a second folder (one Syncthing or a cloud drive
  // watches, or another disk). Kept at once, apart from the dialog's Save:
  // out after every game and on demand; in only when asked, shown first.
  let folder = $state(null);
  let incoming = $state(null);
  let busy = $state(false);
  let message = $state("");
  let error = $state("");
  invoke("saves_copy_dir").then((f) => (folder = f), () => {});

  async function act(work) {
    busy = true;
    error = "";
    message = "";
    try {
      await work();
    } catch (e) {
      error = String(e).replace(/^settings: /, "");
    }
    busy = false;
  }
  const count = (p) => `${p.files.length} file${p.files.length === 1 ? "" : "s"} (${size(p.bytes)})`;
  const choose = () =>
    act(async () => {
      const dir = await pickFolder({ directory: true, multiple: false, defaultPath: folder ?? undefined, title: "Folder for the copy of your saves" });
      if (typeof dir !== "string") return;
      folder = await invoke("set_saves_copy_dir", { folder: dir });
      message = `Copied ${count(await invoke("saves_copy", { pull: false, apply: true }))} there.`;
    });
  const stop = () => act(async () => ((folder = await invoke("set_saves_copy_dir", { folder: null })), (incoming = null), (message = "No copy is made any more; the one made so far stays where it is.")));
  const copyNow = () => act(async () => (message = `Copied ${count(await invoke("saves_copy", { pull: false, apply: true }))}.`));
  const look = () =>
    act(async () => {
      const p = await invoke("saves_copy", { pull: true, apply: false });
      if (p.files.length) incoming = p;
      else message = "The folder has nothing newer than your saves.";
    });
  const bringIn = () => act(async () => ((message = `Brought in ${count(await invoke("saves_copy", { pull: true, apply: true }))}.`), (incoming = null)));
</script>

<section class="setting">
  <label class="flabel" for="saves-copy">A copy of your saves in a second folder</label>
  <div class="pick">
    <input id="saves-copy" value={folder ?? ""} placeholder="None" readonly />
    <button onclick={choose} disabled={busy}>Choose…</button>
    {#if folder}<button onclick={stop} disabled={busy}>Stop copying</button>{/if}
  </div>
  <p class="hint">For a folder that Syncthing or a cloud drive keeps in step with your other computers, or another disk. After every game, new and newer saves (states and backups too) are copied there. Nothing is deleted on either side, and a save is only ever replaced by a newer one.</p>
  {#if folder}
    {#if incoming}
      <p>The folder has {count(incoming)} newer than yours{incoming.files.length ? `: ${incoming.files.slice(0, 4).join(", ")}${incoming.files.length > 4 ? "…" : ""}` : ""}.</p>
      <div class="bar">
        <button onclick={bringIn} disabled={busy}>Bring them in</button>
        <button onclick={() => (incoming = null)}>Cancel</button>
      </div>
    {:else}
      <div class="bar">
        <button onclick={copyNow} disabled={busy}>Copy now</button>
        <button onclick={look} disabled={busy}>Bring in newer saves…</button>
      </div>
    {/if}
  {/if}
  {#if message}<p class="hint">{message}</p>{/if}
  {#if error}<ErrorLine text={error} cls="hint bad" />{/if}
</section>
