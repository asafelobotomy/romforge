<script>
  import { invoke } from "@tauri-apps/api/core";
  import { open as pickFolder } from "@tauri-apps/plugin-dialog";

  // Settings → Online sources → ScummVM games: a folder (or the zip or 7z
  // a game came in) that neither ScummVM's list nor ScummVM itself names,
  // named by hand with its ScummVM game id. Identified by you, never
  // detected; Forget in its Details takes it back.
  let code = $state("");
  let title = $state("");
  let note = $state("");
  let busy = $state(false);

  async function nameIt(archive) {
    const place = await pickFolder(
      archive
        ? { multiple: false, title: "The game's zip, 7z or RAR", filters: [{ name: "Archive", extensions: ["zip", "7z", "rar"] }] }
        : { directory: true, multiple: false, title: "The game's folder" },
    );
    if (typeof place !== "string") return;
    busy = true;
    note = "";
    try {
      const named = await invoke("scummvm_name", { place, code, title: title || null });
      note = `${place} is now ${named} (identified by you).`;
      code = "";
      title = "";
    } catch (e) {
      note = String(e).replace(/^search: /, "");
    }
    busy = false;
  }
</script>

<div class="pick">
  <input aria-label="ScummVM game id" placeholder="Game id (monkey, kq5)" bind:value={code} />
  <input aria-label="Title" placeholder="Title (optional)" bind:value={title} />
  <button onclick={() => nameIt(false)} disabled={busy || !code.trim()}>Name a folder…</button>
  <button onclick={() => nameIt(true)} disabled={busy || !code.trim()}>Name a zip or 7z…</button>
</div>
<p class="hint">For a game neither names: its ScummVM id is on ScummVM's compatibility list. The title defaults to libretro's name for the id.</p>
{#if note}<p class="hint" role="status">{note}</p>{/if}
