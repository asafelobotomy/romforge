<script>
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { KEY_PAGE, SITE } from "./cheevos.js";

  // Signing in to RetroAchievements: the password gets the token the
  // emulators sign in with (romforge keeps the token, not the password);
  // the Web API key lets this page read your progress. `account`: who is
  // signed in already (to add what is missing), `done` after a sign-in.
  let { account = null, busy = $bindable(""), done, oncancel = null } = $props();

  let user = $state(account?.user ?? "");
  let password = $state("");
  let webKey = $state("");
  let error = $state("");

  async function signIn(e) {
    e.preventDefault();
    error = "";
    busy = "Signing in to RetroAchievements…";
    try {
      await invoke("cheevos_sign_in", { user, password: password || null, webKey: webKey || null });
      password = "";
      webKey = "";
      await done?.();
    } catch (err) {
      error = String(err);
    }
    busy = "";
  }
  const open = (url) => openUrl(url).catch((err) => (error = String(err)));
</script>

<form class="signin" onsubmit={signIn}>
  <h2>{account ? "Finish signing in" : "Sign in to RetroAchievements"}</h2>
  <p class="hint">
    Your games played from romforge count on RetroAchievements: romforge signs RetroArch, DuckStation, PCSX2, PPSSPP,
    Dolphin and Flycast in each time a game starts. No account yet?
    <button type="button" class="link" onclick={() => open(`${SITE}/createaccount.php`)}>Create one on retroachievements.org</button>.
  </p>
  <label for="ra-user">User name</label>
  <input id="ra-user" autocomplete="username" bind:value={user} required disabled={!!account} />
  <label for="ra-password">Password <span class="hint">for your emulators</span></label>
  <input id="ra-password" type="password" autocomplete="current-password" bind:value={password} placeholder={account?.emulators ? "Signed in: leave empty" : ""} />
  <p class="hint">Sent once to RetroAchievements for a sign-in token, the same one the emulators ask for. romforge keeps the token, never the password.</p>
  <label for="ra-key">Web API key <span class="hint">for this page</span></label>
  <input id="ra-key" type="password" autocomplete="off" bind:value={webKey} placeholder={account?.web ? "Set: leave empty" : ""} />
  <p class="hint">
    Lets romforge read your profile, games, achievements, play time and leaderboards. Find it on
    <button type="button" class="link" onclick={() => open(KEY_PAGE)}>retroachievements.org, Settings, Authentication</button>.
  </p>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="actions">
    {#if oncancel}<button type="button" onclick={oncancel}>Cancel</button>{/if}
    <button type="submit" class="primary" disabled={!!busy || !user.trim() || (!password && !webKey)}>Sign in</button>
  </div>
</form>

<style>
  .signin { display: flex; flex-direction: column; gap: 0.3rem; max-width: 34rem; padding: 1rem 0; }
  .signin h2 { font-size: 1.15rem; margin: 0 0 0.25rem; }
  label { font-weight: 600; margin-top: 0.5rem; }
  label .hint { font-weight: 400; }
  .hint { margin: 0; }
  .link { border: none; background: none; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; }
  .error { color: var(--bad); margin: 0.4rem 0 0; }
  .actions { display: flex; gap: 0.5rem; justify-content: flex-end; margin-top: 0.75rem; }
</style>
