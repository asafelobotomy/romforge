# House rules

1. **Library first.** All logic lives in `crates/romforge-core`. The CLI and
   the Tauri app are thin shells that call it. If a shell has an `if` about
   ROMs, it belongs in the core.
2. **Checks green before main.** `cargo fmt --check`, `cargo clippy
   -- -D warnings` and `cargo test` must pass before every commit. GitHub
   Actions is not used: before a merge to main, `scripts/uq-release check
   romforge` in the uQ repo runs all of `scripts/check.sh` in a clean
   container. Releases are made with it too (GUIDE.md, "Packages and
   building").
3. **No ROMs or DATs in git.** Only the tiny hand-made fixtures in
   `fixtures/`. Real DATs and dumps stay on the user's disk.
4. **One table of systems** (`crates/romforge-core/src/systems/table.rs`) and **one
   table of copier headers** (`headers.rs`). Never a second detector or a
   second list. The same goes for names shared across modules: the files
   and folders romforge writes and the XDG folders are in `layout.rs`,
   `settings` table keys in `settings/key.rs` (read and written through
   `settings/row.rs`), URL host checks in `fetch/host.rs`, and uQ's
   values in the vendored `uq_consts.rs`. Spell such a name there once.
5. **No pile of docs, reports or scripts.** README (for users: short),
   GUIDE.md (the technical detail), PLAN.md and this file. Besides them,
   only the community files GitHub looks for (CODE_OF_CONDUCT.md,
   CONTRIBUTING.md, SECURITY.md, the `.github/` templates), each under
   about 20 lines and pointing to README, GUIDE or this file rather than
   repeating them. Ideas for later milestones go in PLAN.md, not into
   code; PLAN.md keeps each milestone's plan, what was built and what is
   still open, the technical detail of what was built belonging in GUIDE.
6. **Stay in the milestone.** See PLAN.md. Scanning and identifying never
   move, rename or write ROM files; only organize and cleanup do, and only
   after a dry run, journaled for undo.
7. **No external tools.** No shelling out to 7z, unzip, chdman, etc. Archives
   are read as streams. Only cleanup & rename (milestone 10) rewrites ROMs,
   with these guardrails: repack stream to stream (no temporary extraction
   where avoidable), re-hash the new archive against the DAT before the
   original goes, keep originals in a trash folder for undo, and never let
   extra files (art, `.nfo`, `.romforge.md`) shadow the ROM: they go in a
   `romforge/` folder inside the archive, the ROM stays at the top level.
   Besides the emulators (and asking them for their own lists, versions,
   default settings or installers: ScummVM's `--dump-all-detection-entries`,
   `--detect` and `--version`, MAME's `-listxml`, `-version` and
   `-createconfig`, RPCS3's `--installfw`, Azahar's `-i`), the programs romforge runs are
   `flatpak`, to start Flatpak emulators, Steam Linux Runtime's `run`
   script, to start Steam's RetroArch in its container (`launch/steam_ra.rs`), and to install emulators from
   Flathub, and lsfg-vk's and vkBasalt's layers for them, when the user asks
   (`obtain/flathub.rs`, `framegen/find.rs`, `filters/vkbasalt.rs`), uQ's `uqctl osk
   show|hide`, to bring up uQ's on-screen keyboard for the fullscreen
   search (`uq/osk.rs`), and the antivirus
   (`av.rs`): oysterAV's `oyst-cli`, else ClamAV's `clamdscan`/`clamscan`,
   which look at downloads, at files a scan or BIOS import sees for the
   first time, and at what romforge keeps when asked (and `oyst-cli job
   cancel`, to stop romforge's own oysterAV scan when the user stops the
   job). A scan never moves,
   renames or deletes what they flag; only the user's Quarantine, Restore
   or Delete on a flagged file does (`av/vault.rs`).
   In the Flatpak build every one of these programs is found in the host's
   system folders (`/run/host`) and started on the host with
   `flatpak-spawn --host` (`host.rs`), a game's emulator below the
   Flatpak's own `reaper` script when Steam started romforge (for Game
   Mode); nothing else leaves the sandbox.
8. **Matching is strict.** A match needs size + SHA1 or size + MD5. CRC32
   alone is only a candidate. Never fall back to a default system, never
   `LIMIT 1` over a hash that may belong to many games. A title the user
   picks by hand is its own status ("identified by you") and is never shown
   or counted as verified.
9. **Licenses:** dependencies must be MIT, Apache-2.0, BSD, Zlib, ISC,
   Unlicense, BSL-1.0 or similar. MPL-2.0 is accepted only for the crates Tauri
   itself pulls into the app, each named in `deny.toml`; never in
   romforge-core or the CLI. The one artwork under another licence is the
   ScummVM Team's logo (GPL) on romforge's ScummVM platform icon
   (`assets/platform-icons/ScummVM.png`), credited in GUIDE.md; nothing
   else of theirs is shipped.
10. **Data sources in order of preference.** (1) Free, no account and no
    key: libretro, Wikidata, plain search links. (2) Free key, no account:
    ScreenScraper with app credentials. (3) Free account and free key:
    SteamGridDB, IGDB. A later tier only fills what earlier tiers left
    empty, and keys are optional settings, never required. Free data
    published without a licence (OpenVGDB, LaunchBox's Metadata.zip) may be
    used, but never shipped: no copies in git, fixtures or releases; the user
    downloads it from inside romforge, and it fills only what the open
    sources leave empty.
11. **No code file over 400 lines.** Rust, Svelte, JS and CSS, tests
    included. A long module becomes a folder of child modules behind the
    same root file; a long component becomes smaller components. The one
    exemption is the systems table (`systems/table.rs`), which is data.
    `crates/romforge-core/tests/file_length.rs` enforces it.
