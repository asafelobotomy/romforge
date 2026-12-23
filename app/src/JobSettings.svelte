<script>
  import Changed from "./Changed.svelte";
  import { standardOf } from "./changes.js";
  import SaveCopiesSetting from "./SaveCopiesSetting.svelte";
  import SavesCopySetting from "./SavesCopySetting.svelte";

  // Settings → Display: what romforge does while a game plays, how often
  // Refresh goes online, the save copies kept, the unpack cache and the
  // threads long jobs use. Part of the dialog's draft, saved with Save.
  let { draft = $bindable() } = $props();
</script>

  <section class="setting">
    <Changed bind:draft keys={["while_playing"]} text="Hide romforge to the tray" />
    <label class="flabel" for="while-playing">While a game plays</label>
    <select id="while-playing" bind:value={draft.while_playing}>
      <option value="tray">Hide romforge to the tray</option>
      <option value="minimise">Minimise romforge</option>
      <option value="stay">Keep romforge open</option>
    </select>
    <p class="hint">Once the game is up. romforge comes back by itself when the game ends; from the tray, Show romforge brings it back sooner and Stop asks the game to quit. Without a tray (some desktops have none), romforge minimises instead.</p>
  </section>

  <section class="setting">
    <Changed bind:draft keys={["list_age_days"]} text={`Every ${standardOf("list_age_days")} days`} />
    <label class="flabel" for="list-age">Online lists on Refresh</label>
    <select id="list-age" bind:value={draft.list_age_days}>
      {#each [[7, "Every 7 days"], [14, "Every 14 days"], [30, "Every 30 days"], [0, "Never"]] as [d, label]}<option value={d}>{label}</option>{/each}
      <!-- A number set with the CLI stays as it is. -->
      {#if ![7, 14, 30, 0].includes(draft.list_age_days)}<option value={draft.list_age_days}>Every {draft.list_age_days} days</option>{/if}
    </select>
    <p class="hint">Refresh first reads ScummVM's and MAME's lists again when the installed program changed, and downloads the DATs and lists of the systems you have files for once they are this old. Never: Refresh doesn't go online for them (Download DATs still does).</p>
  </section>

  <section class="setting">
    <Changed bind:draft keys={["auto_identify"]} />
    <label class="toggle">
      <input type="checkbox" bind:checked={draft.auto_identify} />
      Auto-identify after Scan folder and Refresh
    </label>
    <p class="hint">Names the unidentified files Search is sure of, as Search → Auto-identify does: several facts agree, one read from the file itself, and no other game fits as well. They show as identified by you, never verified; Forget undoes one.</p>
  </section>

  <SaveCopiesSetting bind:draft />
  <SavesCopySetting />

  <section class="setting">
    <Changed bind:draft keys={draft.unpack_cache === "days" ? ["unpack_cache", "unpack_cache_days"] : ["unpack_cache"]} text="Clean up automatically" />
    <label class="flabel" for="unpack-cache">Unpack cache</label>
    <select id="unpack-cache" bind:value={draft.unpack_cache}>
      <option value="auto">Clean up automatically</option>
      <option value="keep">Don't clean up</option>
      <option value="days">Clear after a number of days</option>
    </select>
    {#if draft.unpack_cache === "days"}
      <label class="flabel" for="unpack-days">Days without playing</label>
      <input id="unpack-days" type="number" min="1" max="3650" bind:value={draft.unpack_cache_days} />
    {/if}
    <p class="hint">Copies Play's "Unpack to cache" makes of ScummVM games still in their zip. Automatically: a copy goes once its archive is gone or changed (unpacked for good, replaced or deleted). After a number of days: those too, and any copy not played for that many days. Checked when romforge starts and before each new copy.</p>
  </section>

  <section class="setting">
    <Changed bind:draft keys={["threads"]} text="Automatic" />
    <label class="flabel" for="threads">Threads for long jobs</label>
    <select id="threads" bind:value={draft.threads}>
      <option value={0}>Automatic (one per CPU, at most 8)</option>
      <option value={1}>1 (a slow spinning disk)</option>
      {#each [2, 4, 8] as n}<option value={n}>{n}</option>{/each}
    </select>
    <p class="hint">How many files Scan and Refresh hash, and how many games Rename & Cleanup and Convert write, at once; downloads use up to four. Each website still gets no more than its own pace.</p>
  </section>
