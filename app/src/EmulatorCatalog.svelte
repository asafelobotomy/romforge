<script>
  import { invoke } from "@tauri-apps/api/core";
  import { ask } from "./dialogs.js";
  import { run } from "./jobs.svelte.js";

  // Every emulator romforge knows, grouped by the platforms it plays, with
  // a line on what it is and its latest release; install buttons on the
  // ones not installed, Install all / Install for my games, and Update on
  // an installed one with a newer release.
  // `reload`: look again at what is installed (the dialog's view).
  let { view, note = $bindable(""), error = $bindable(""), reload } = $props();
  let groups = $state([]);
  let versions = $state({ checked: null, releases: {} });
  let checking = $state(false);
  let updates = $state([]);
  let installing = $state("");
  const why = (e) => String(e).replace(/^(launch|settings|install): /, "");
  const missing = (name) => view.not_installed.find((n) => n.name === name);

  async function loadList() {
    try {
      groups = await invoke("emulator_catalog");
    } catch (e) {
      error = why(e);
    }
  }
  // The releases as last fetched; fetched again when a day old.
  async function loadVersions() {
    try {
      versions = await invoke("emulator_versions", { refresh: false });
    } catch {
      return; // no folder for downloaded lists: no versions shown
    }
    if (!versions.checked || Date.now() / 1000 - versions.checked > 86400) await check();
  }
  async function check() {
    checking = true;
    try {
      versions = await invoke("emulator_versions", { refresh: true });
    } catch (e) {
      error = why(e);
    }
    checking = false;
  }
  // The installed ones behind their latest release (Flatpak is asked, which takes a moment).
  async function loadUpdates() {
    updates = await invoke("emulator_updates", { refresh: false }).catch(() => []);
  }
  const updateOf = (name) => updates.find((u) => u.name === name);
  const to = (u) => (u.latest ? ` to ${u.latest}` : "");
  loadList();
  loadVersions().then(loadUpdates);

  function release(e) {
    if (e.discontinued) return `Discontinued · last release: ${e.discontinued}`;
    const r = versions.releases[e.name];
    if (r) return `Latest ${r.version}${r.date ? ` · released ${r.date}` : ""} (${r.from})`;
    return checking ? "Checking the latest version…" : "Latest version not published where romforge looks";
  }

  async function after() {
    await reload();
    await loadList();
  }

  // Its developers' AppImage, from their own releases, into RomForge/Emulators/.
  async function appimage(n) {
    const ok = await ask(`Download ${n.label}'s official AppImage from its own releases into RomForge's Emulators folder?`, { title: "Download AppImage", kind: "info" });
    if (!ok) return;
    error = "";
    installing = `appimage:${n.name}`;
    const at = await run(`Downloading ${n.label}'s AppImage…`, "install_appimage", { emulator: n.name }, { key: `appimage:${n.name}` });
    if (at) note = `${n.label}'s AppImage is in ${at}; romforge starts it from now on.`;
    installing = "";
    if (at) await after();
  }

  // Its Flatpak (Flathub, or its developers' own repository).
  async function install(n) {
    const fallback = !n.flatpak.includes("not official")
      ? ""
      : n.appimage
        ? ` Flathub's ${n.label} is made by others, not by its developers; their official AppImage (the other button) is recommended.`
        : ` ${n.label} makes no Linux build of its own: this is Flathub's, the one most used, made by others.`;
    const replace = n.unofficial_flatpak ? ` The Flatpak of it you have now isn't its developers' and is replaced.` : "";
    const ok = await ask(`Install ${n.label} from ${n.flatpak} into your Flatpak? This can take a while.${fallback}${replace}`, { title: "Install emulator", kind: "info" });
    if (!ok) return;
    error = "";
    installing = n.name;
    const id = await run(`Installing ${n.label} from ${n.flatpak}…`, "install_emulator", { emulator: n.name }, { key: `install:${n.name}` });
    if (id) note = `${n.label} installed (${id}).`;
    installing = "";
    if (id) await after();
  }

  // One update, or with none named all of them: an AppImage is downloaded again
  // (the one before is kept in Emulators/old), a Flatpak updated where it is installed.
  async function update(one) {
    const todo = one ? [one] : updates;
    const lines = todo.map((u) => `• ${u.label}${to(u)} (${u.kind === "appimage" ? "its official AppImage" : u.system ? "its Flatpak, in the system's installation" : "its Flatpak"})`);
    if (!one && !(await ask(`Update these ${todo.length}? This can take a while.\n\n${lines.join("\n")}`, { title: "Update all", kind: "info" }))) return;
    error = "";
    installing = one ? `update:${one.name}` : "updates";
    const r = await run(one ? `Updating ${one.label}${to(one)}…` : `Updating ${todo.length} emulators…`, "update_emulators", { emulator: one?.name ?? null }, { key: "update:emulators" });
    if (r) {
      const failed = r.filter(([, x]) => x.Err !== undefined);
      note = one && !failed.length ? `${r[0][1].Ok}.` : `${r.length - failed.length} updated${failed.length ? `; ${failed.length} failed` : ""}.`;
      if (failed.length) error = failed.map(([w, x]) => `${w}: ${why(x.Err)}`).join("; ");
    }
    installing = "";
    await after();
    await loadUpdates();
  }

  // Every emulator not installed, or what the platforms you have ROMs of need, each
  // from where its own button gets it: shown first, then one job.
  async function installAll(games) {
    error = "";
    installing = "plan";
    let plan;
    try {
      plan = await invoke("install_plan", { games });
    } catch (e) {
      error = why(e);
    }
    installing = "";
    if (!plan) return;
    const leftOut = plan.left_out.map((l) => `• ${l.label}: ${l.why}`).join("\n");
    if (!plan.steps.length) {
      note = (games ? "Every platform you have ROMs of has what it needs." : "Every emulator romforge can install is installed.") + (plan.left_out.length ? ` Left out: ${plan.left_out.map((l) => `${l.label} (${l.why})`).join("; ")}.` : "");
      return;
    }
    const lines = plan.steps.map((s) => {
      const made = s.official ? "" : ", made by others";
      const replaces = s.replaces ? ", replacing yours made by others" : "";
      return `• ${s.label} (${s.source}${made}${replaces})${s.systems.length ? ` for ${s.systems.join(", ")}` : ""}`;
    });
    const ok = await ask(
      `Install these ${plan.steps.length}? Flatpaks go into your own Flatpak installation (no password needed), AppImages and cores into RomForge's Emulators folder. This can take a while.\n\n${lines.join("\n")}${leftOut ? `\n\nLeft out:\n${leftOut}` : ""}`,
      { title: games ? "Install for my games" : "Install all", kind: "info" },
    );
    if (!ok) return;
    const nc = plan.steps.filter((s) => s.non_commercial);
    const accept =
      nc.length > 0 &&
      (await ask(`${nc.map((s) => s.label).join(", ")}: ${nc.length === 1 ? "its licence forbids" : "their licences forbid"} commercial use. Include ${nc.length === 1 ? "it" : "them"}, for your own use?`, { title: "Non-commercial cores", kind: "warning" }));
    installing = "all";
    const r = await run(`Installing ${plan.steps.length} emulators and cores…`, "install_all", { games, accept }, { key: "install:all" });
    if (r) {
      const failed = r.filter(([, x]) => x.Err !== undefined);
      note = `${r.length - failed.length} installed${failed.length ? `; ${failed.length} failed (${failed.map(([w, x]) => `${w}: ${x.Err}`).join("; ")})` : ""}.`;
    }
    installing = "";
    await after();
  }
</script>

<section class="setting">
  <span class="flabel">Emulators by platform</span>
  <p class="hint">Each emulator's official build: its developers' Flatpak (from Flathub or their own repository) into your own Flatpak installation (no password needed), or their AppImage into RomForge's Emulators folder. For one whose developers make no Linux build, the Linux build most used, marked as not official. An installed one that is behind its latest release has an <strong>Update</strong> button: its AppImage is downloaded again (the one before is kept in Emulators/old), its Flatpak updated where it is installed; one from your distribution is your package manager's. <strong>Install for my games</strong> covers every platform you have at least one ROM of: its own emulator when nothing installed plays it, and RetroArch with a core for every platform RetroArch plays.</p>
  <div class="pick">
    <button onclick={() => installAll(false)} disabled={!!installing || !view.not_installed.length}>{installing === "all" ? "Installing…" : "Install all"}</button>
    <button onclick={() => installAll(true)} disabled={!!installing}>Install for my games</button>
    <button onclick={() => check().then(loadUpdates)} disabled={checking}>{checking ? "Checking…" : "Check latest versions"}</button>
    {#if updates.length}<button onclick={() => update()} disabled={!!installing}>{installing === "updates" ? "Updating…" : `Update all (${updates.length})`}</button>{/if}
  </div>
  {#each groups as g}
    <h4>{g.platforms.length ? g.platforms.join(" · ") : "Many platforms, through RetroArch's cores"}</h4>
    <ul class="list">
      {#each g.emulators as e}
        {@const n = missing(e.name)}
        {@const u = updateOf(e.name)}
        <li>
          <div class="who">
            <span><strong>{e.label}</strong>{#if e.installed}<span class="ok"> · installed{u ? " · update available" : ""}</span>{/if}</span>
            <span class="hint">{e.about}</span>
            <span class="hint">{release(e)}</span>
          </div>
          {#if u}
            <div class="buttons">
              <button onclick={() => update(u)} disabled={!!installing}>{installing === `update:${u.name}` ? "Updating…" : `Update${to(u)}`}</button>
            </div>
          {:else if n}
            <div class="buttons">
              <!-- Its developers' AppImage first (recommended), Flathub's build by others as the alternative. -->
              {#if n.appimage}
                <button onclick={() => appimage(n)} disabled={!!installing}>{installing === `appimage:${n.name}` ? "Downloading…" : n.flatpak?.includes("not official") ? "Download official AppImage (recommended)" : "Download official AppImage"}</button>
              {/if}
              {#if n.flatpak}
                <button onclick={() => install(n)} disabled={!!installing}>{installing === n.name ? "Installing…" : n.flatpak === "Flathub" ? "Install from Flathub" : n.flatpak.includes("not official") ? "Install Flathub's (not official)" : "Install its official Flatpak"}</button>
              {/if}
              {#if !n.flatpak && !n.appimage && !n.discontinued}<span class="hint">Install it from your distribution</span>{/if}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/each}
</section>

<style>
  h4 { margin: 0.8rem 0 0.2rem; font-size: 0.85rem; }
  .list { list-style: none; padding: 0; margin: 0; }
  .list li { display: flex; gap: 0.5rem; align-items: center; justify-content: space-between; padding: 0.3rem 0; border-top: 1px solid var(--line); }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .who .hint { margin: 0; }
  .ok { font-size: 0.8rem; color: var(--muted, inherit); }
  .buttons { display: flex; gap: 0.4rem; flex-wrap: wrap; justify-content: flex-end; }
</style>
