<script>
  import { invoke } from "@tauri-apps/api/core";
  import { size } from "../lib.js";

  // Picking a folder or files with a pad (the system's picker is a window
  // of its own, out of a pad's reach). `how`: "folder", "file", "files" or
  // "save"; the rest as the dialog plugin's `open` and `save` take it.
  // `done` gets a path, a list of them ("files") or null. X goes up a
  // folder.
  let { how, title = "", filters = [], defaultPath = null, done } = $props();
  // svelte-ignore state_referenced_locally
  const extensions = filters.flatMap((f) => f.extensions);
  let at = $state.raw(null);
  let error = $state("");
  let chosen = $state.raw(new Set());
  // svelte-ignore state_referenced_locally
  let name = $state(how === "save" ? (defaultPath ?? "").split("/").pop() : "");
  let replacing = $state(false);
  const heading = $derived(title || { folder: "Pick a folder", file: "Pick a file", files: "Pick files", save: "Save as" }[how]);

  async function go(dir) {
    error = "";
    try {
      at = await invoke("list_folder", { dir, extensions, files: how !== "folder" });
      replacing = false;
    } catch (e) {
      error = String(e);
      if (!at && dir) go(null);
    }
  }
  // svelte-ignore state_referenced_locally
  go((how === "save" ? defaultPath?.split("/").slice(0, -1).join("/") : defaultPath) || null);

  const under = (n) => `${at.path === "/" ? "" : at.path}/${n}`;
  function pick(e) {
    if (e.dir) return go(e.path);
    if (how === "file") return done(e.path);
    if (how === "save") return void (name = e.name);
    const next = new Set(chosen);
    if (!next.delete(e.path)) next.add(e.path);
    chosen = next;
  }
  function saveHere() {
    const file = name.trim();
    if (!replacing && at.entries.some((e) => e.name === file)) return void (replacing = true);
    done(under(file));
  }
  function onpad(e) {
    if (e.detail !== "west") return;
    e.preventDefault();
    if (at?.parent) go(at.parent);
  }
</script>

<div class="scrim over" role="presentation" onclick={(e) => e.target === e.currentTarget && done(null)}>
  <div class="dialog tall" role="dialog" aria-modal="true" aria-label={heading} tabindex="-1" {onpad}>
    <h2>{heading}</h2>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#if at}
      <div class="places">{#each at.places as p (p.path)}<button class:on={p.path === at.path} onclick={() => go(p.path)}>{p.name}</button>{/each}</div>
      <div class="where">
        <button onclick={() => go(at.parent)} disabled={!at.parent} title="The folder above (X)">↑ Up</button>
        <span class="fpath"><bdi>{at.path}</bdi></span>
      </div>
      <div class="body">
        {#each at.entries as e, i (e.path)}
          <button class="entry" class:on={chosen.has(e.path)} aria-pressed={how === "files" && !e.dir ? chosen.has(e.path) : undefined} data-pad-first={i === 0 ? "" : undefined} onclick={() => pick(e)}>
            <span aria-hidden="true">{e.dir ? "📁" : chosen.has(e.path) ? "☑" : "📄"}</span><span class="ctitle">{e.name}</span><span class="hint">{e.dir ? "" : size(e.size)}</span>
          </button>
        {:else}
          <p class="hint">{how === "folder" ? "No folders in here." : `Nothing to pick in here${extensions.length ? ` (${extensions.map((x) => `.${x}`).join(", ")})` : ""}.`}</p>
        {/each}
        {#if at.more}<p class="hint">{at.more} more aren't shown.</p>{/if}
      </div>
      {#if how === "save"}
        <div class="pick"><input bind:value={name} oninput={() => (replacing = false)} aria-label="File name" placeholder="File name" /></div>
        {#if replacing}<p class="warn" role="alert">{name.trim()} is there already: save again to replace it.</p>{/if}
      {/if}
    {/if}
    <div class="actions">
      <button onclick={() => done(null)}>Cancel</button>
      {#if how === "folder"}<button class="primary" disabled={!at} onclick={() => done(at.path)}>Use this folder</button>{/if}
      {#if how === "files"}<button class="primary" disabled={!chosen.size} onclick={() => done([...chosen])}>Use {chosen.size || ""} file{chosen.size === 1 ? "" : "s"}</button>{/if}
      {#if how === "save"}<button class={replacing ? "danger" : "primary"} disabled={!at || !name.trim() || name.includes("/")} onclick={saveHere}>{replacing ? "Replace it" : "Save here"}</button>{/if}
    </div>
  </div>
</div>

<style>
  .over { z-index: 70; }
  .places { display: flex; flex-wrap: wrap; gap: 0.35rem; }
  .places .on, .entry.on { background: var(--accent-bg); border-color: var(--accent); }
  .where { display: flex; align-items: center; gap: 0.6rem; margin: 0.6rem 0; }
  .entry { display: flex; align-items: center; gap: 0.6rem; width: 100%; min-height: 2.1rem; border-color: transparent; text-align: left; }
  .pick { margin-top: 0.6rem; }
  .warn { margin: 0.4rem 0 0; color: var(--warn); }
</style>
