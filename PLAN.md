# romforge plan

## Goal

One desktop app to catalog, identify, organize and enrich a retro ROM
collection. Rust core, Tauri 2 + Svelte UI, SQLite. Free licenses only
(MIT / Apache / BSD style).

## Rule

**No milestone starts before the previous one is solid** — meaning it works
end to end on the real collection, not just on fixtures.

On 2026-10-17 the owner chose to build milestones 2–5 before milestone 1
was proven on the whole collection (it was run on one 30-file library). All
five now exist in the core, CLI and app; what is left to prove on real data
is listed under each milestone as **Open**.

## Milestones

1. **Scan and identify** — import Logiqx/No-Intro DATs, scan
   folders and zip/7z members, hash raw and header-stripped data, match on
   size + SHA1/MD5, have/missing per DAT. Read-only: never moves or renames a
   file. Also CHD tracks (milestone 4). `dat download` fetches DATs (terms checked 2026-10-17); where from
   is in the `redump` and `nointro` columns of `systems/table.rs`:
   - **Redump**: game zips and BIOS DATs from `redump.org/datfile/<code>/`.
   - **No-Intro**: the data license allows any reuse, but DAT-o-MATIC serves
     DATs only through its download form (throttled, may show a captcha), so
     romforge takes them from libretro-database's public mirror on GitHub
     (`metadat/no-intro`, clrmamepro format, updated about weekly). Hand
     downloads from DAT-o-MATIC still import, and `dat check` compares them
     with the public `profile.xml`.
   - **TOSEC**: home computers (and other systems neither covers), from the
     complete DAT pack of the latest release on tosecdev.org (~100 MB zip,
     read in memory; skipped when that release is already imported).
   - **Extras** (`--extras`): libretro-database's ROM hack and homebrew DATs.
   Requests to one host are kept 1 s apart (5 s for DAT-o-MATIC, per its
   robots.txt).
   Checked 2026-11-03 on a copy of the real database: refresh over the
   Source folder (31 GB, 86 files) and `Games/` (70 files) gives 117 matched,
   0 candidate, 0 wrong system, 10 unknown (all English-patched or hacked
   dumps, none in a DAT), 40 identified by you.
   **Open:** a collection with systems beyond NES, SNES, Genesis, GBA, N64,
   PlayStation, PlayStation 2 and PSP.
2. **Organize** — `organize plan|apply|undo|history`: rename/move matched
   files into `<dest>/<system>/…` named by the DAT, a dry run first, every
   move journaled in the database for undo, nothing ever overwritten
   (hard link + delete, rename, or a byte-checked copy across drives).
   Archives move whole (never split or repacked). Loose disc sets move only
   complete, or with their own sheet listing exactly their tracks, names
   kept. 1G1R keeps one version per title: releases over betas/protos, then
   region order (`--regions`, default USA, World, Europe, Japan), then
   highest revision. Tried on a copy of the real library: 22 moves, rescan,
   undo restored the tree exactly.
   Again on 2026-11-03 on a scratch copy of today's `Games/` (70 entries,
   5 GiB): 46 moves applied, 0 failed; undo restored 46, and the tree (names
   and sizes) matched the one before.
   **Open:** apply on the real collection (owner's call).
3. **Enrich** — `enrich`, `info`: metadata (genre, developer, publisher,
   franchise, release date, players, some descriptions) from
   libretro-database's `metadat/<field>/` files and box art / title / snap
   images from thumbnails.libretro.com, for the games you have complete,
   matched by exact DAT name or ROM CRC32. Cached in the database and under
   `$ROMFORGE_CACHE` (default `~/.cache/romforge`); nothing is written next
   to ROMs. libretro was used instead of the three named sources because it
   needs no account and is keyed by the same No-Intro/Redump names.
   ScreenScraper, SteamGridDB and IGDB came in milestone 9 (optional keys),
   the LaunchBox database in 11 (a download the user makes).
4. **Discs** — Redump DATs (milestone 1), cue and gdi sheets (scan reports
   tracks a sheet names that are missing; organize uses the sheet), and CHD:
   each CD track is rebuilt as its Redump `.bin` (subcode dropped, track
   padding skipped, audio byte order restored, unstored pregap as silence)
   and hashed as a member; a DVD CHD hashes as its `.iso`. A disc whose
   tracks all match but whose cue differs is "have (cue differs)".
   Real CHDs scanned 2026-11-03 (PlayStation: Blood Omen, Castlevania SotN,
   Medal of Honor, Silent Hill, Parasite Eve, Tenchu and more): they verify
   against Redump.
   **Open:** GD-ROM CHDs follow the format but are untested (no Dreamcast
   dump in the collection).
5. **Launch** — `launch`, `emulator list|add|remove`: RetroArch (on `PATH`
   or Flatpak) with the system's first installed core from the `cores`
   column, else a standalone emulator from the `emulators` column
   (DuckStation, PCSX2, Dolphin, PPSSPP, Flycast, mGBA, melonDS, xemu, RPCS3,
   Mednafen, Cemu; on `PATH` or Flatpak), with user-added emulators first.
   Archives go to RetroArch as is; standalone emulators get them only if
   they read archives, since romforge never extracts. Discs start from
   their sheet. `--dry-run` prints the command. Milestone 14 added DOSBox
   Staging, DOSBox-X, ScummVM and MAME, and the first runs with real
   programs.
   Real runs on 2026-11-17 (see "Real emulator runs" below): DuckStation,
   PCSX2, PPSSPP, mGBA, melonDS, Azahar, Dolphin and RetroArch installed
   by romforge from Flathub; eight of them started a real game.
   Flycast, xemu, RPCS3, Cemu and Mednafen ran for real on 2026-12-07
   (stand-in games; "Real emulator runs, the other five").
   **Open:** PS1 and PS2 past the BIOS screen (owner).

## UI and data milestones (decided 2026-10-17)

Layout after tinyMediaManager: a toolbar on top (Refresh, Search, Enrich,
Cleanup & rename, Play), platforms down the left (icon and name), one list
of games in the middle (one row per game; unidentified files are their own
rows) with columns showing what has been gathered, and a detail panel on the
right with tabs: Details (box, banner, hero, 3D box, title, snap, icon,
description, players, genre), Development (developer, publisher, country,
credits), Series (related games in order, with years) and Links (MobyGames,
RetroAchievements, Wikipedia, IGDB, HowLongToBeat).

6. **Layout** *(built; Details reorganized 2026-10-17: fanart, box +
   logo + facts, overview, Media; true aspect and size; empty boxes hidden
   unless Settings shows them)* — the layout above on the data romforge already has;
   Refresh rescans every source folder; Links as plain search links (opened
   with Tauri's opener plugin, https only). Search (milestone 8) and
   Cleanup & rename (10) have since been built.
7. **Settings and refresh** *(built)* — Settings for the Source folder, an
   optional Library folder, Keep originals, the staging folder and optional
   credentials (ScreenScraper developer + user login, SteamGridDB key, IGDB
   via a Twitch app; stored locally, shown masked). Refresh scans Source
   and Library and skips files whose path, size and modification time are
   unchanged (`--rehash` reads everything again); the game list is drawn
   virtually so tens of thousands of rows stay quick. ScreenScraper needs
   developer credentials issued to an app: the owner registers romforge, or
   uses their own.
8. **Search** *(built)* — a queue dialog going game by game through every
   row not verified by hash and every game whose Wikidata match is
   ambiguous or missing: DAT title suggestions (shared words, limited to
   platforms using the file's extension), your own title and platform, or
   a Wikidata item (from the kept candidates, or an id you paste). Titles
   picked by hand are "identified by you" (status `manual`, house rule 8),
   stored by SHA1 + size so they survive moves and rescans; they get
   metadata, art and Play like any game. CLI: `romforge-cli search`.
   Laid out after tinyMediaManager's search window (2026-10-17): a
   scraper (DAT titles offline, or Wikidata's entity search, plus the
   candidates Enrich kept) with search text and platform; a results table
   (title, year, platform, id, fit %), box art (art cache, else libretro's
   thumbnail) and details (DAT ROMs set against your file's size); "Not
   listed?" for your own title; chips for what to fetch for that game once
   a result is taken, and "Do not overwrite existing data". Later: the
   keyed sources (ScreenScraper, IGDB) as scrapers too.
9. **Deeper enrich** — Wikidata *(built)*: only the titles you have are
   looked up, 20 per SPARQL query, through Wikidata's own search run inside
   the query service (`haswbstatement` on the platform item and "video
   game"); listing every game on a platform got one query per run past the
   rate limit. A game is matched when exactly one candidate has the same
   title (narrowed by release year), ambiguous ones are kept for Search.
   Candidates and searched titles are kept per platform item, so a run
   stopped by a 429 resumes where it stopped and still fetches details for
   games matched before; `--refresh` searches again.
   Stores developer, publisher, country, director, composer, designer,
   genre, modes, the series with its ordinal and every member, and IDs for
   MobyGames, IGDB, HowLongToBeat, RetroAchievements and Wikipedia (direct
   links). Requests are 2 s apart; 429/503 answers are retried after
   Retry-After up to 30 s, beyond that the run stops asking and reports the
   wait. Platform items are in the `wikidata` column of
   `systems/table.rs`, each checked against Wikidata (labels and game
   counts, 2026-12-16): every system has one but the three arcade ones,
   Pocket Challenge V2 and Amiga CD. Where Wikidata files games under a
   model of its own, that item is listed too: Neo Geo Pocket Color,
   WonderSwan Color, Apple II and IIGS, DSi, New 3DS, Famicom, Neo Geo
   MVS and AES, Amiga 1200. Keyed art sources *(built, not yet tried with real keys)*:
   ScreenScraper (by ROM hashes: 2D/3D box, wheel logo, fanart, title,
   screenshot), then SteamGridDB (exact title: grid, hero, logo, icon), then
   IGDB (exact title + platform: cover, artwork, screenshot), each filling
   only what is still missing and asked once per game (`--refresh` asks
   again). Their system ids (`screenscraper`, `igdb` columns) are from
   memory and must be checked once keys are entered. A source that answers
   "rate limited" is left alone for the rest of the run.
10. **Cleanup & rename** *(built)* — repack each game into one archive named by the
    owner's title preferences, with a `romforge/` folder inside holding the
    art and a `.romforge.md` / `.nfo` with its details, under the guardrails
    of house rule 7. Decided 2026-10-17: archives are named by the DAT name
    as is ("Super Mario World (USA).zip"); cartridge games are repacked as
    zip; disc games become CHD (CHD can't hold extra files) with art and
    details in a sidecar folder named like the game next to it.
    Built: hash-verified and identified-by-you games with a file in Source
    go to `<Library or Source>/<system>/`. ROMs stream from the old file or
    zip into the new one; only 7z members (one compressed stream) and zip
    members over 64 MiB are unpacked into staging. CD CHDs take `.bin`
    tracks (type from the first sector, pregaps from the game's own cue);
    DVD CHDs one `.iso`. Each new file is read back and re-hashed before
    anything else; originals (and other verified copies in Source) go to
    `.romforge-trash/<batch>/` next to them only when everything in them
    was written, never with Keep originals. Journaled; undo removes the new
    files and moves the originals back. Since built: emptying the trash
    from the app (milestone 16) and multi-disc `.m3u` playlists (milestone
    14, 5). Since built (2026-11-03): an `.nfo` (XML, `cleanup/nfo.rs`)
    beside the `.romforge.md`. Not yet: GDI/Dreamcast and `.img`/`.ccd`
    discs.
11. **More free sources** (tier 1 of house rule 10: free, no account, no
    key; reviewed 2026-10-17), in this order:
    1. *libretro, more of it*: `Named_Logos` from the thumbnail server
       (free logos before any keyed source), and the `metadat` fields not
       fetched yet: `esrb`, `bbfc`, `elspa` (ratings), `origin` (country),
       `serial`, `rumble`, `analog`, `enhancement_hw` (e.g. Super FX) and
       `magazine` (review scores). Same code path as today.
    2. *Wikipedia summaries* (REST `page/summary`, no key, descriptive
       User-Agent) for games with no description: most of the library has
       none. Only for games whose article Wikidata names (no guessing).
       Text is CC BY-SA 4.0: shown and written to `.romforge.md` with
       "From Wikipedia" and a link. Never its thumbnail (usually a
       non-free cover).
    3. *More Wikidata properties* in the same details query: P154 logo
       image (Commons, free files only, licence checked per file), P444
       review scores with their source, ratings (P852 ESRB, P908 PEGI,
       P853 CERO, P914 USK), P1705 native title, P437 distribution format,
       regional release dates (P577 with place qualifiers), and IDs for
       more links: P4769 GameFAQs, P6783 speedrun.com.
    4. *What the DAT names already say* (offline): region, languages,
       revision, and flags such as Proto, Beta, Demo, Unl, parsed from
       No-Intro / Redump / TOSEC naming. Shown in Details and Search.
       *(Built with 12.4: Details' "Edition" line. Search shows the
       evidence of 12.6, region agreement among it.)*
    5. *MAME software lists* (`hash/*.xml`, CC0-1.0) for consoles and
       handhelds, matched by SHA1 only (house rule 8): publisher, year,
       serial, release date, alternate (Japanese) title, cartridge hardware
       (PCB, chips, battery save) and parent/clone links, which 1G1R needs.
       Downloaded like DATs, read offline.
    Worth a look before use (free, terms or access unclear): Hasheous
    (AGPL, free public hash lookup that maps to IGDB and VIMM's Lair
    manuals; no account per its README), GameTDB (GameCube/Wii/DS/3DS XML,
    open wiki, no stated licence, covers unclear), Recalbox Game DB (no
    stated licence or API). Not used: RetroAchievements' hash library
    (needs a login token), Giant Bomb IDs on Wikidata (former scheme).

    *Downloaded by the user* *(built 2026-10-17)*: OpenVGDB and the
    LaunchBox Games Database are free downloads with no account but no
    licence or terms published (all rights reserved by default, and much of
    the text comes from box backs and GameFAQs). So romforge never ships
    them (AGENTS.md rule 10): DATs view → Game databases (or `romforge-cli
    databases download|import|list|remove`) fetches them from their makers
    into `databases/` next to the library. Enrich then fills only empty
    fields (and libretro's `???`): OpenVGDB by SHA1, then LaunchBox by exact
    title on the system's LaunchBox platforms (new `launchbox` column in
    `systems/table.rs`, accents folded, alternate names, exactly one game or
    nothing); LaunchBox images come after libretro and before the keyed
    sources, the game's region first. Each field and image keeps its source
    (`game_meta.source`, migration 13), shown in Details and noted in
    `.romforge.md`. Import takes about 8 s; the LaunchBox index is about
    280 MB. On a copy of the real library: descriptions for 22 of 22 games
    (from 3), and 21 each of 3D boxes, fanart and logos. Findings:
    - **OpenVGDB** v29 (Nov 2021, 9 MB zip, 42 MB SQLite). Tables ROMs
      (system, region, CRC/MD5/SHA1, size, DAT file name, parent, serial,
      language, dump source: No-Intro 30k, MAME 11k, Redump 11k) and
      RELEASES (title, region, front/back/cart/disc cover URLs,
      description, developer, publisher, genre, date, GameFAQs page).
      Apparently built by matching DAT entries to GameFAQs (each release
      links its GameFAQs page); covers hot-linked from
      GameFAQs or the maintainer's GitHub. Keyed by hash, so it fits
      house rule 8: 21 of the library's 28 hashed files found by SHA1, 18
      with a description. Not updated since 2021; no build scripts
      published.
    - **LaunchBox Games Database** (`Metadata.zip`, 108 MB, re-exported
      daily): Metadata.xml has Game (190k: name, platform, overview,
      developer, publisher, genres, release date/year, max players,
      cooperative, ESRB, community rating and count, release type, video
      and Wikipedia URLs, Steam id), GameAlternateName (71k, by region),
      GameImage (1.3M: GUID file name on images.launchbox-app.com, type,
      region, CRC32) and Platform (hardware specs). Files.xml maps 86k
      known file names (mostly DAT names) to game names; Mame.xml has
      MAME sets with flags (bootleg, prototype, mature, mahjong…), genre,
      play mode and clone-of. **No ROM hashes**: LaunchBox identifies by
      file name, then title + platform. Community-edited with moderator
      approval, exported nightly. Exact title + platform matched 21 of the
      22 games here (the miss: "Pokémon" with its accent), all with an
      overview and many art kinds.
    - **Lessons for romforge** (usable without their data): a finer art
      taxonomy (box back, spine, cart, disc, banner, title vs gameplay
      screenshot, clear logo, background), each image tagged with region
      and CRC32 to drop duplicates; alternate names per region; a known
      file name → title table like Files.xml to tidy names before title
      matching; folding accents ("Pokémon" = "Pokemon") in title matching;
      a nightly single-file export as a model if romforge ever shares its
      own data.
12. **Sharper identification** (researched 2026-10-18). Size + SHA1 or
    size + MD5 stays the only "verified" (house rule 8). Each step below
    either finds exact matches that are missed today, or gathers evidence
    for files that stay unknown, shown as a suggestion the user confirms
    (it then becomes "identified by you"). In this order:
    1. *Close the normalized-hash gaps* (small) *(built 2026-10-18)*.
       `headers.rs` rules can now reorder bytes as well as skip a header:
       - N64 `.v64` (16-bit swapped) and `.n64` (32-bit reversed) are
         recognized by their first word and also hashed as `.z64`;
       - Super Magic Drive `.smd` (magic AA BB, 16 KiB blocks of odd then
         even bytes) is de-interleaved after its 512-byte header.

       Same raw + stripped columns, one pass, no rewriting. Migration 14
       has `.v64`/`.n64`/`.smd` files hashed again on their next scan.
       Not needed after all:
       - the SNES `size % 1 KiB == 512` rule already strips PC Engine
         copier headers (their data is a multiple of 128 KiB);
       - RetroAchievements' `% 8 KiB` would only miss more;
       - NES 2.0 headers are the same 16 bytes as iNES.

       Cleanup still copies such files as they are (a `.v64` in a zip
       named `.z64`). Writing the DAT's byte order instead is a cleanup
       follow-up: the new file would then hash exactly as the DAT says.
    2. *Keep more of the DAT* (small) *(built 2026-10-18)*. Games keep
       `cloneof`, `region` (libretro's No-Intro mirror has it on most
       games) and Redump's `category`. Serials go in a `serials` table by
       system and title, so they outlive a DAT's re-import, with a key of
       letters and digits only (`SLUS_000.67` = `SLUS-00067`). Sources:
       - Redump DATs are now fetched as `datfile/<code>/serial,version`,
         which lists each game's serials without an account (PS1: 10,641
         of 10,914 games); same source family as before, so it replaces
         the old import. Redump leaves `&` unescaped in some serials
         (`H&D/CDCRYST/E`), so a bare `&` is escaped before parsing;
       - for cartridge systems, libretro's `metadat/serial` list
         (CC BY-SA 4.0) right after the No-Intro DATs. It is stored under
         its own title and under every DAT game with the same CRC32.

       `Library::titles_by_serial` narrows by serial: several discs or
       versions share one (Final Fantasy VII's three discs). Migration 15
       clears the DATs' stored hashes, so the next download reads them
       all again. Parent/clone: libretro's mirror and Redump carry none,
       and No-Intro's own parent/clone DATs need DAT-o-MATIC's form.
       *(Built 2026-10-18.)* Retool's clone lists (BSD-3-Clause, on
       GitHub, still updated though Retool itself isn't) fill the gap.
       - **Fetching:** `dat download` stores each system's list (`<DAT
         name> (No-Intro|Redump).json`) in `clone_groups` (migration 21).
         Compilation-only and regex entries are skipped.
       - **1G1R:** titles a list groups are one title ("Aero Fighters" =
         "Sonic Wings"). It ranks retail, then region, then the list's
         priority, then revision.
       - **On the real library:** lists for SNES, Genesis, PS1 and GBA
         (3,477 titles), and the 1G1R plan is unchanged.
    3. *Read the game's own ID* (medium), with one table of readers per
       system, like `headers.rs`:
       - SNES internal title, region and checksum (LoROM or HiROM by the
         checksum complement);
       - Mega Drive serial and region (`0x180`, `0x1F0`), GBA game code
         (`0xAC`), GB title (`0x134`), N64 ID (`0x3B`), NDS code (`0x0C`);
       - PS1/PS2 `BOOT=` in `SYSTEM.CNF`, from the first few MB of track
         1 (on the real library: `SLUS_000.67`, `SLUS_007.07`,
         `SLUS_009.74`, each in seconds);
       - Saturn, Sega CD and Dreamcast IP.BIN, the GameCube/Wii 6-byte
         ID, and PSP `PARAM.SFO`.

       Stored per file. Never a match on its own, since revisions and
       discs share serials, but a filter and tie-breaker, and the system
       hint the parked "scan-time system hints" idea wanted.

       *(Built 2026-10-18.)* `ident.rs` holds one table of readers. Each
       checks a structure that can't occur by chance (a checksum, a magic,
       ISO 9660 boot files), so nothing is guessed from extensions:
       - GBA, NDS, GB/GBC, N64, Mega Drive, SNES;
       - PS1/PS2 `SYSTEM.CNF`, or a root file named like `SLUS_007.47`
         when `SYSTEM.CNF` lies beyond reach;
       - PSP `UMD_DATA.BIN`, Saturn, Sega CD, Dreamcast, GameCube, Wii.

       How it runs:
       - readers get the first 1 MiB of each stream as it is hashed, in
         the DAT's form (header stripped, byte order fixed), falling back
         to the raw bytes;
       - results go in `files.id_*` (migration 16, which also re-reads
         files not matched yet) and show next to each file in Details;
       - not yet read: Switch, Xbox, GDI's high-density area (3DS and
         Wii U: milestones 24 and 25).

       On the real library:
       - every cartridge and all 5 PS1 discs gave an ID;
       - each one's serial leads back to its own game. PS1 serials match
         one game exactly; 4-letter cartridge codes (`BPEE`, `ADZE`)
         narrow to 1–3 titles, matched inside the full serial
         (`AGB-BPEE-USA`) in step 6;
       - the fan translation reads `AQ3J`, Dragon Quest III's code.
    4. *Parse names* (small to medium). `shiratsu-naming` (MIT, 1.1.0)
       tokenizes No-Intro, TOSEC and GoodTools names into base title,
       region, languages, revision, dev status and flags (`[b]`, `[!]`,
       `[h]`, `[tr en]`, `[T+Eng]`). It serves 11.4 too, and reads the file
       names of unknown files.

       *(Built 2026-10-18.)* `names::parse` gives one `Name`: title,
       regions (as written and as codes), languages, version, release
       status, disc, bad / verified / alternate dump, hack, translation,
       unlicensed. The order it tries:
       - No-Intro (and Redump);
       - TOSEC, when there is a date;
       - GoodTools, only when a GoodTools-only token is present;
       - otherwise a loose reading: the title before the first bracket;
         an unknown first group as the region ("Czech"); `(Disc N)`; and
         translation or hack markers ("(English v2.0)[Addendum]",
         "[Hack by X]").

       Over the 889,831 names in all imported DATs (under 2 s), 99.9% are
       read by their own convention; the rest are BIOS short names and
       hack entries, which the loose reading handles. 1G1R now ranks
       with it: retail first, then region, then revision (now also
       "Rev A"). Details shows an "Edition" line, e.g. "USA · Rev 1" or
       "Japan · translation: English v2.0 Addendum".
    5. *A title index with vetoes* (medium), built per system from the
       DATs:
       - normalize articles, "&", accents and punctuation, turn Roman
         numerals into digits, and keep the subtitle as a field of its
         own;
       - hard tokens veto a match: numerals, years, and Jr./DX/Plus/
         Turbo/Special ("Street Fighter II" never matches "III");
       - score token-set similarity, built on `strsim` (MIT). Jaro-Winkler
         alone is unsafe ("II" vs "III" scores about 0.98).

       *(Built 2026-10-18.)* `titles.rs` keys a title: tags dropped,
       articles dropped wherever they are, accents folded, "&" as "and",
       Roman numerals II–XX as digits ("I" only at the end), and the
       subtitle as a field of its own. Hard tokens are numbers, years and
       edition words (Jr., DX, Turbo, Gold/Silver, ...).

       Scores:
       - 1.0: the same words;
       - 0.9: the same main title, one side without a subtitle;
       - 0.85: every word of one side (two at least) is in the other;
       - otherwise word overlap, below 0.85, with one-typo tolerance for
         long words;
       - 0 when the hard tokens differ, or when no ordinary word is
         shared.

       `TitleIndex` finds candidates through shared words. Search's DAT
       suggestions and Wikidata labels both use the score; a search takes
       about 0.25 s on the real library. There, the fan translation's top
       suggestion is Dragon Quest III (Japan) at 90% (the next at 37%),
       and "zelda link to the past" finds A Link to the Past at 85%.
    6. *Suggestions with evidence* (medium). Each unknown file gets scored
       suggestions, shown in the library and as the top three in the
       Search dialog, each with its evidence: "name exact, size equal,
       region Japan agrees (header), hash differs". The bands are never
       counted as verified:
       - *Likely, CRC match*;
       - *Likely, modified copy of X*: same size, the name agrees, the hash
         differs (bad dump or hack);
       - *Suggested, name match*;
       - *Possible, similar name*;
       - *Unknown*.

       Confirming a suggestion makes it "identified by you".

       *(Built 2026-10-18.)* `suggest.rs` gathers candidates for a row
       from three places:
       - CRC32-only hits;
       - DAT games whose serial carries the file's header ID (exact, or a
         4-letter code inside the serial);
       - titles alike to the file name or the header title, on the row's
         systems (its own; else the ID's kind via the new `ident` column
         in `systems/table.rs`, then the extension).

       Each candidate is weighed on name, header title (compared run
       together and as a prefix, since headers squash and cut titles),
       size, CRC, serial, region (header or name) and hash. The bands:
       - *Likely: CRC match*: CRC and size agree;
       - *Likely: modified copy*: same size, and the name or serial agrees;
       - *Suggested: name match*: the name scores 0.9 or more, or the
         serial agrees with a fitting name or header title;
       - *Possible: similar name*: anything weaker that still shares a
         name or serial.

       Search's DAT results now come from it, with a band and a list of
       evidence (+/−) in the dialog; the queue (CLI and app) shows each
       unknown file's top suggestion. A `Suggester` keeps each set of
       systems' title index across rows (the queue takes about 0.6 s on
       the real library). On the real library the fan translation shows:
       *Suggested: Dragon Quest III - Soshite Densetsu e... (Japan)*, with
       + the same title (subtitle missing), + header title DRAGONQUEST3,
       + header code AQ3J in its serial SHVC-AQ3J-JPN, + region Japan,
       − 6 MiB vs 4 MiB, − no SHA1/MD5 match.
    7. *Hacks and translations* (medium). Strip patch tags ("(English
       v2.0)[Addendum]", `[T+Eng]`, `[tr en]`, `(Hack)`), match the base
       title, and label the file "translation of X" or "hack of X": a
       status of its own, never verified. Evidence comes from the internal
       header and libretro `metadat/hacks`. A BPS patch beside the ROM
       records the CRC32s of the source and the target, which proves the
       base. On the real library, "Dragon Quest III (English
       v2.0)[Addendum]":
       - matches one SNES DAT title, "Dragon Quest III - Soshite Densetsu
         e... (Japan)" (4 MiB, serial SHVC-AQ3J-JPN);
       - has internal title DRAGONQUEST3, region byte Japan and a valid
         checksum;
       - is 6 MiB, because the patch expands the ROM.

       *(Built 2026-10-18.)*
       - **Status:** `RowStatus::Derivative`, "translation of X" or "hack
         of X". `manual_ids` keeps `base`, `relation` and `tag`
         (migration 17). It counts as identified wherever "identified by
         you" does (cleanup, play, the queue) and is never verified.
       - **Listing:** it is listed as "<base> [Translation: tag]".
         Details shows "Translation of …"; metadata and art fall back to
         the base game's, which Enrich now fetches too (also in a
         one-title run).
       - **Suggestions** propose the relation when the file's name says
         translation or hack ("its name says translation: English v2.0
         Addendum"). Taking such a result in Search records it. The CLI
         has `search name --translation-of BASE` / `--hack-of BASE` and
         `--tag`.
       - **Patches:** a valid BPS or UPS patch beside a plain file (same
         stem) gives the source and target size and CRC32, checked by the
         patch's own CRC32. A DAT ROM with the source size and CRC32
         becomes a candidate. "Turns its ROM into this file" (target CRC
         = the file's) makes it *Likely: modified copy*, proposed as a
         hack. This is CRC-level evidence, so never verified. IPS has no
         checksums and is not read.
       - *(Built 2026-10-18, follow-up.)* `patch.rs` reads and applies
         IPS (with RLE and truncation), BPS and UPS. It finds patches
         beside a file on disk or in the same zip / 7z.
         - **Proof:** a patch applied to your hash-verified copy of the
           base, giving exactly the file's SHA1, gives the band *Patch of
           it (proven)*, still never verified.
         - **IPS:** it names no source, so it is tried on your verified
           copies of the best candidates.
       - **Not yet:** libretro's `metadat/hacks` as a source of base
         names (its entries are hash-matched DAT games already).

       On the real library, the fan translation's top suggestion now
       reads *Suggested: name match · translation of Dragon Quest III -
       Soshite Densetsu e... (Japan)*, with 5 points for (title, header
       title, header code AQ3J in SHVC-AQ3J-JPN, region, "its name says
       translation: English v2.0 Addendum") and 2 against (size, hash).
    8. *Cue sheets by content* (small). Compare a cue's tracks (file names,
       modes, indexes) with the DAT's cue instead of its bytes. A cue
       rewritten with CRLF or other spacing then shows as "cue fits", not
       as an unknown file. The library's Symphony of the Night cue is 252
       bytes against Redump's 282, with the same two tracks.

       *(Built 2026-10-18.)* A DAT keeps a cue's hash, not its text, so
       "by content" means by its tracks:
       - **Scan:** keeps the FILE names of every small text file that
         reads as a cue sheet (`files.sheet_files`).
       - **Identify:** a cue with no hash match whose FILE lines name
         exactly a game's DAT tracks, in order, all hash-matched in the
         same archive or folder, gets the new file status `sheet`. It is
         matched to the game's cue ROM with `via = 'sheet'`, which never
         counts as had or verified.
       - **Library:** the sheet joins its game's row, which shows "cue
         rewritten" instead of "cue differs" (`cue_fits`).
       - **Migration 18:** rebuilds `files` for the new status (SQLite
         can't change a CHECK) and re-reads cue sheets not matched.
       - **On the real library:** the Symphony of the Night cue is now a
         `sheet` of its game, and only the fan translation stays unknown.
       - *(Follow-up.)* GDI sheets are read too. Redump's Dreamcast DATs
         use cue sheets, so a user's GDI fits like a rewritten cue
         (migration 20).
    9. *Containers* (large, last). RVZ/WIA/WBFS/CISO/GCZ store the disc's
       6-byte ID and size (RVZ: `iso_file_size`) but no hash of the
       original ISO. ID + size gives a suggestion at once; a strict match
       needs streaming decompression inside romforge (house rule 7).
       CSO/ZSO/PBP work the same way for PSP and PS1. NKit keeps only the
       source CRC32, so it gives a candidate at most.

       *(Built 2026-10-18.)* `ident::read_container` reads just a plain
       file's header and first block (seeking; the 1 MiB prefix can't
       hold GCZ's or CSO's block tables). What it reads:
       - RVZ / WIA (Dolphin's layout: big-endian ISO size at 0x24, the
         disc's first 0x80 bytes at 0x58);
       - WBFS (the disc head after the first HD sector);
       - Wii/GC CISO (the disc from 0x8000);
       - GCZ (header with the disc size, then the first zlib block);
       - PSP/PS2 CSO (deflate) and ZSO (LZ4, `lz4_flex`, MIT): the first
         1 MiB of blocks, read as an ISO for `UMD_DATA.BIN` /
         `SYSTEM.CNF`;
       - PBP's PARAM.SFO (DISC_ID, TITLE; CATEGORY "ME" is a PS1
         classic).

       How it is used:
       - the plain image's size goes in `files.id_size` (migration 19,
         which re-reads such files);
       - suggestions compare that size with the DAT's, and a GameCube /
         Wii ID's 4-letter game code with Redump's serials
         (`DL-DOL-GALE-USA`);
       - a new band, *Likely: compressed image*, means the image size
         and serial agree. A strict match still needs the whole image
         decompressed, which romforge doesn't do;
         *(Since 2026-12-16 for RVZ and 2026-12-21 for CSO, ZSO and GCZ,
         the whole image is decompressed and matched: "Identification
         by format".)*
       - *(Follow-up.)* NKit keeps the disc header, so its ID is read as
         usual. Its header also gives the original image's CRC32 at 0x208
         ([docs.fileformat.com](https://docs.fileformat.com/id/disc-and-media/nkit);
         byte order undocumented, so both are tried). A DAT ROM with that
         CRC32 and an agreeing serial is *Likely: compressed image*.
         Stored as `files.id_crc`.

    Milestone 12 is done (2026-10-18). On the real library 28 of 30
    files match by hash, the Symphony of the Night cue is a `sheet` of its
    game, and the one unknown file (a fan translation) is suggested as a
    translation of Dragon Quest III (Japan) with five points of evidence.

    Not used:
    - RetroAchievements' hash database needs an account key. Its
      per-system hashing rules (MIT, in rcheevos) can guide steps 1 and 3.
    - ScreenScraper needs keys; it is already tier 2.
    - Hasheous: a keyless lookup isn't confirmed (see 11).

    Small fixes found along the way:
    - a second copy of a shared audio track is marked "duplicate" by path
      order, even when it belongs to another disc;
    - files with unknown extensions are skipped silently (only counted).

13. **One RomForge folder** (decided 2026-10-18; *built* the same day:
    `home.rs`, `home create|show`, `import`, the app's first-run dialog and
    Add folder → import plan). Everything romforge keeps
    lives in one portable folder, `RomForge/`, inside a parent folder the
    owner picks on first run (home suggested; Settings can move it, and
    the folder is always named RomForge). Moving or backing up that folder
    takes the whole library with it:

    ```
    RomForge/
      Games/<System>/<Title>.zip       cartridges: ROM at the top level,
                                       art and <Title>.romforge.md in romforge/
      Games/<System>/<Title>.chd       discs, with a sidecar folder <Title>/
      Media/<System>/<kind>/<Title>.*  the art (today ~/.cache/romforge/art)
      Databases/                       OpenVGDB, LaunchBox (downloaded by you)
      romforge.db                      today ~/.local/share/romforge
      .romforge-staging/  .romforge-trash/   same drive; undo
    ```

    - *Import* replaces Organize's destination and Cleanup's Library
      folder. Adding a folder scans it (read-only, rule 6 unchanged), then
      shows the import plan: which games go where in `Games/`, and what
      stays (unidentified files, partial games, conflicts). One click
      moves them, repacked as Cleanup does; journaled; "Undo last import".
    - Originals are not kept by default; they go to `RomForge/.trash/`
      until undone or emptied (the "Keep originals" setting still exists).
    - Only verified games and games you named move. Unknown files stay
      where they are until Search identifies them; then they import too.
    - First run (or an existing setup): create `RomForge/`, then move the
      database, art cache and downloaded databases into it, by the same
      journaled, verified moves. The old locations are left empty.
    - The scanned folders stay in the list, so Refresh finds new files
      dropped into them and offers them for import.
    - `RomForge/Games` itself is scanned like any folder; files put there
      by hand are identified, and renamed only by an import plan.
    - The CLI and app find the folder through `~/.config/romforge/location`
      (or `ROMFORGE_HOME`); `--db` / `ROMFORGE_DB` still override.
    - Not yet run on the real collection.

    Decided 2026-10-18 for what was left open (*built* the same day; not
    yet run on the real collection):
    1. *Copies.* A verified copy outside RomForge of a game already in
       `Games/` is trashed with the import as a copy (undo restores it),
       unless Keep originals is on or its file holds other games.
    2. *Moving the folder.* The database records the folder it was last
       opened in; opened somewhere else (moved by hand), it rewrites its
       stored paths (files, scan roots, art, journals) to the new place.
       Settings gets "Move RomForge…": pick a new parent, the folder moves
       (verified, never overwriting), the pointer file follows.
    3. *Versions grouped, not filtered* (replaces 1G1R). Every version
       imports and is kept: regions, revisions, translations, hacks. The
       library list shows one row per game, its main version chosen by
       a region order set in Settings (e.g. USA, Europe, Japan); the row
       expands to every version you have. Groups come from the clone
       lists (milestone 12, `clone_groups`) and DAT `cloneof`, then the
       base title; translations and hacks join their base game's group.
    4. *Organize* stays for setups without a RomForge folder; with one,
       its screen and command point to Import.

14. **DOS, ScummVM and Japanese computers** (decided 2026-10-18; *built*
    the same day: `scummvm.rs`, folder rows in `view.rs`, folder imports
    in `cleanup.rs`, `scummvm read|import`; not yet run with real games or
    emulators). Researched: PC-88 and PC-98 are already systems with TOSEC
    DATs; `PC` has TOSEC and Redump but nothing to run it; libretro's
    `dat/DOS.dat` (24,631 games) names each game by one `.exe`, size and
    CRC only; `dat/ScummVM.dat` only maps ScummVM game ids to titles.
    1. *Folder games.* DOS and ScummVM games are folders of many files
       (`.exe`, `.ovl`, `MONKEY.000`, ...), which the scan skips today
       (it hashes by extension). A folder whose files make up a known
       game is one game. Import packs a DOS game into
       `Games/DOS/<Title>.zip` (DOSBox Pure runs it as is) and keeps a
       ScummVM game as the folder `Games/ScummVM/<Title>/`, with a
       `<id>.scummvm` file for RetroArch's core. Rule 6 is unchanged:
       scanning reads, only import moves.
    2. *DOS identification stays strict.* TOSEC disk images and Redump CDs
       verify (size + SHA1/MD5). A `DOS.dat` hit (size + CRC of the main
       `.exe`) is only a likely title, shown as a suggestion; confirming
       it makes the game "identified by you", never verified.
    3. *ScummVM identification from your own ScummVM.* romforge runs the
       installed ScummVM once with `--dump-all-detection-entries`, which
       writes its detection list as a DAT (files by name, size and MD5 of
       their first N bytes, usually 5000), stores it in `Databases/`, and
       matches folders itself, as ScummVM does: every listed file present
       with that size and partial MD5. That needs a partial-MD5 hash in the
       scan, kept apart from full hashes. ScummVM's detection data is GPL:
       generated on the user's machine, never shipped (rule 10's terms).
       Unverified: whether the SCUMM engine's own games (Monkey Island,
       ...) are in that dump; if not, they are named by hand from
       `ScummVM.dat`'s list.
    4. *Launch.* DOS: the `dosbox_pure` core (zip or image as is), then
       DOSBox Staging and DOSBox-X (on `PATH` or Flatpak) with the folder
       or image mounted. ScummVM: the `scummvm` core with the `.scummvm`
       file, then standalone ScummVM (`--path=<folder> <id>`). PC-88 gets
       `quasi88`; PC-98 more disk formats (`hdm`, `nhd`, `fdd`, `thd`,
       ...).
    5. *Multi-disk playlists* (from Later ideas). For a set of disks
       ("Disk 1 of 4"), import writes a `<Title>.m3u` next to them, so
       the emulator can swap disks; launch starts the playlist.
    6. *More Japanese computers.* Launchers for Sharp X1 (`x1` core),
       FM-7 and FM Towns where a free emulator exists (to check which).
    As built: a new `DOS` system takes TOSEC's IBM PC DATs and `DOS.dat`
    from `PC` (which keeps Redump's CDs and Windows); `ScummVM` and `FM-7`
    are new systems. A ScummVM folder is "identified by ScummVM's list"
    (its own status), worked out again after every scan. A program loose
    in a scanned folder is not taken as a folder game. Playlists list the
    zips (or CHDs) as imported.
    *(Fixed 2026-12-07.)* A ScummVM folder (or zip / 7z) is named by
    hand with its game id: `scummvm name <place> <id> [--title]`,
    Settings → ScummVM games → Name a folder…; identified by you, kept
    with `--detect`'s names by fingerprint (migration 53, `by_you`),
    Forget (or `scummvm forget`) takes it back.

    Checked 2026-10-18 (the cores' and ScummVM's source, the TOSEC pack,
    libretro's servers, Wikidata, the local LaunchBox and OpenVGDB copies):
    - *Floppy cores and playlists.* None reads a zip listed in a playlist:
      each opens playlist entries itself as plain files. `quasi88` (PC-88)
      reads `.m3u`, but takes content without a full path, so a zipped
      game likely fails too. `np2kai` (PC-98) dropped `.m3u` under
      libretro; it reads a `.cmd` file (a command line of disk images,
      which it puts in its disk-swap list) and gets single zips unpacked
      by RetroArch. `x1` lists `zip` as its own format but has no zip
      code, so RetroArch hands it the zip unopened: zipped X1 games fail;
      no playlist, disks swap from RetroArch's menu only. So the playlists
      import writes today (zips) don't work for these cores.
    - *ScummVM's dump leaves out SCUMM, SCI, Sky and Glk.* Their
      `dumpDetectionEntries` is empty or `#if 0`: no LucasArts or
      Humongous game, no Sierra SCI game (King's Quest IV on, Space Quest,
      ...), not Beneath a Steel Sky, no interactive fiction. The rest
      (AGI, AGOS, Kyra, Lure, Queen, ...) are in it.
    - *TOSEC.* "Fujitsu FM-7" is right (10 DATs: 111 D77 and 169 T77
      games). Also in the pack and now added: "Fujitsu FM77-AV" (to FM-7)
      and "IBM PCjr" (to DOS). Not added: NEC PC-8001, PC-6001, PC-88VA,
      Sharp MZ (no system or core here yet).
    - *Thumbnails (libretro).* DOS 4,470 box arts, named by `DOS.dat`
      names (what a confirmed DOS game is called); PC-98 726 and PC-88 322,
      named by TOSEC names; X68000 2,140; X1 only 13; FM-7 and FM Towns
      none. PC-88's folder is "NEC - PC-8001 - PC-8801" (fixed in the
      table). ScummVM 728, named by `ScummVM.dat` names, which romforge's
      ScummVM titles ("Beneath a Steel Sky (CD) (pc) (en)") don't match.
    - *Metadata.* libretro has no `metadat/<field>/` files for DOS,
      ScummVM or these computers. But `dat/DOS.dat` carries genre, year
      and developer per game, and `dat/ScummVM.dat` description, year,
      developer and publisher per ScummVM game id; romforge reads neither
      as metadata yet.
    - *Wikidata* (video games per platform item, now in the table): DOS
      2,414 (Q170434) + 302 (MS-DOS, Q47604); PC-98 223; PC-88 131
      (Q1338888); FM Towns 93; X68000 84; X1 67; FM-7 57. ScummVM isn't a
      platform there.
    - *LaunchBox* (the downloaded copy): MS-DOS 7,199; PC-9801 2,388;
      X68000 1,114; PC-8801 1,080; FM Towns Marty 626; X1 334. It has no
      FM-7 and no ScummVM platform (ScummVM games are under MS-DOS);
      FM-7's made-up LaunchBox name is gone from the table.
    - *OpenVGDB* has none of these systems. ScreenScraper and IGDB ids for
      them are in the table from memory, unverified like the others.
    - *Versions.* TOSEC lists each disk as its own game, so the disks of a
      set may group as "versions" of disk 1 in the library; not checked.

    Decided 2026-10-18 from that (*built* the same day; not yet run with
    real games or emulators):
    1. *Floppy sets loose.* For PC-88, PC-98, X1 and FM-7, import puts a
       multi-disk set's images unzipped in `Games/<System>/<Set>/`, with
       the playlist its core reads (`.m3u` for quasi88, `.cmd` for
       np2kai); X1 has none (RetroArch's disk menu). Single disks stay one
       zip each. An exception to milestone 10's one archive per game, for
       these systems only. Still journaled and verified; undo as before.
    2. *ScummVM's own --detect for what its list misses.* A folder the list
       didn't name (SCUMM, SCI, Sky, Glk) is shown to the installed
       ScummVM with `--detect --path=<folder>`; the game id it prints
       names the folder ("identified by ScummVM", never verified). An
       exception to rule 7, for folders the list missed only.
    3. *libretro's DOS.dat and ScummVM.dat as names and metadata.* A
       ScummVM folder is titled by `ScummVM.dat`'s name for its game id
       (so libretro's box arts match), versions told apart as now; DOS
       and ScummVM games get description, genre, year, developer and
       publisher from those files. Never used to verify (ScummVM.dat's
       own hashes are of `.scummvm` text files).
    As built: `loose_sets` in `systems/table.rs` (PC-88 `m3u`, PC-98 `cmd`, X1
    and FM-7 none); a set's folder is journaled (`setdir`) and removed by
    undo once empty. `scummvm read` also runs `--detect --recursive` once
    per scanned folder (`scummvm_ids`, by path and file fingerprint);
    `ScummVM.dat` is downloaded to `Databases/scummvm-titles.dat` (the
    `titles` column: read for names and metadata, never imported); enrich
    reads `dat/<name>.dat` for the `dats` and `titles` columns, filling
    only empty fields. Details files (`*.romforge.md`) are no longer
    scanned as Mega Drive ROMs.
    Run with the real programs 2026-10-18 (installed: RetroArch, its
    scummvm core, ScummVM 2026.3.0 and MAME from Manjaro; np2kai, quasi88,
    x1 and dosbox_pure from libretro's buildbot into
    `~/.config/retroarch/cores`; DOSBox Staging and DOSBox-X from
    Flathub), on ScummVM's freeware Flight of the Amazon Queen, Lure of
    the Temptress and Beneath a Steel Sky, in scratch folders:
    - The real dump has 15,598 entries; 12,746 are usable (the rest need
      Mac forks or name wildcards). It escapes quotes (`5.25\" Booter`)
      and has files with no MD5 (`md5-0  )`): both broke the parser, now
      handled. Queen and Lure were named by the list, Steel Sky by
      `--detect` (which lists a folder once per variant; the first is
      kept). Import, refresh and both ScummVM and RetroArch's core
      started Lure.
    - Fixed: a ScummVM folder holding a DOS program (Lure.exe) was started
      from the program; the CLI's `launch <title>` found no folder games.
    - The DOSBox Flatpaks see only home ("Image file not found" for a
      folder elsewhere): every Flatpak emulator now gets the game's folder
      for that run (`flatpak run --filesystem=<folder>`). DOSBox Pure ran
      a zipped DOS folder as is.
    **Open:** np2kai, quasi88, x1 and MAME's FM-7 / FM Towns need the
    machines' own BIOS files (not shipped; the user supplies them), so no
    floppy game was started; single zipped PC-88 and X1 games likely don't
    start (see above) and stay zipped as decided. Parsing the 4 MB list
    takes about 2 s (debug build) on every scan.

15. **Packages** (decided 2026-10-18; *built* the same day:
    `tauri.conf.json` bundles, then a release workflow; released
    from v0.1.0, 2026-10-18). romforge starts host
    programs (RetroArch, ScummVM, MAME, `flatpak run`), reads and moves
    files on any drive, and needs WebKitGTK (134 MiB installed on Arch).
    So:
    - *Native packages first.* An AUR package (PKGBUILD in the AUR's own
      git, not here; rule 5) and Tauri's `.deb` and `.rpm`: the system's
      WebKitGTK, nothing sandboxed, the app and `romforge-cli` together,
      and the emulators as optional dependencies (RetroArch and its cores,
      ScummVM, MAME, DOSBox).
    - *AppImage* stays as the portable fallback (it bundles WebKit and
      GStreamer: much bigger, and needs FUSE).
    - *No Flatpak*: its sandbox can start host emulators only through
      `flatpak-spawn --host` (in effect an escape) and needs the whole
      filesystem.
    - *Releases from CI* (until 2026-12-28; GitHub Actions is no longer
      used, and uQ's `scripts/uq-release` does it on the maintainer's
      machine: GUIDE.md, "Packages and building"). A new version pushed to main (one with no tag
      yet; since 2026-10-24), or a tag `vX.Y.Z` pushed by hand, builds every
      package and attaches them, with SHA-256 checksums, to a GitHub
      release; from main the workflow made the tag.
    As built and tried locally: `.deb` and `.rpm` 14.9 MiB each (app,
    `romforge-cli`, desktop entry, icons, licence; they depend on the
    system's WebKitGTK and GTK, and recommend only RetroArch, ScummVM,
    gtk-layer-shell and GStreamer's good and libav plugins (music), since
    apt and dnf install recommended packages by default and Tauri has no
    "suggests"); AppImage 105 MiB (app only). The release job
    writes the AUR's `romforge-bin` PKGBUILD (repackaging the `.deb`, all
    emulators as optdepends); `makepkg` builds it and `namcap` is clean.
    The packaged app and the AppImage started on a scratch library.
    Every tag from v0.1.0 to v0.13.0 was built and released by the
    workflow (six files each). Both AUR packages (`romforge`,
    `romforge-bin`) are pushed with every release since 0.15.
    *(Checked 2026-12-07.)* The `.deb`'s names are all Debian's own in
    bookworm, trixie and sid. No `.rpm` is built since 0.22.3; should one
    come back, Fedora's names are `retroarch`, `scummvm`,
    `gtk-layer-shell`, `gstreamer1-plugins-good` and
    `gstreamer1-plugin-libav` (in Fedora itself; `gstreamer1-libav` is
    RPM Fusion's).

16. **Trash, two matching fixes, deterministic zips** (decided
    2026-10-18; *built* the same day, tested on scratch folders).
    1. *Empty the trash.* Import and cleanup keep originals in
       `.romforge-trash/<batch>/` for undo, and nothing ever removes them
       (the app even says "until you undo or empty it"). An "Empty trash"
       action in the app and `cleanup empty-trash` in the CLI: every
       batch, or those older than N days; it shows what goes and how much
       space it frees, asks first, deletes for good, and marks those
       batches as no longer undoable (their journal says so).
    2. *Shared audio tracks.* A second copy of a track two discs share is
       marked "duplicate" by path order even when it belongs to the other
       disc; the copy beside each disc's other tracks should count for
       that disc.
    3. *Unknown extensions shown.* Files the scan skips for their
       extension are only counted; list them (path and extension) in the
       scan report and the app, so a format romforge doesn't know is
       visible.
    4. *Deterministic zips.* Import writes zips with the current time, so
       the same game zips to different bytes each time. Fixed timestamps,
       members in a fixed order, one compression setting (TorrentZip's
       rules, as far as the `zip` crate allows): the same game always
       gives the same file, so re-checks, syncs and backups are exact.
    As built: `cleanup empty-trash [--older-than N] [--yes]` and "Empty
    trash…" in the dialog; a batch is marked emptied (migration 28) before
    anything is deleted, and undo refuses it. ROM ownership is per ROM and
    recorded (`matches.owns`, migration 29, seeded from the old rule until
    the next scan): a game's row lists the copies that own its ROMs and
    their duplicates, and import prefers the owning copy. Scan reports
    carry `skipped_kinds`. Zips: fixed date, 0644, level 6, members by
    lower-case name, zip64 only when needed; a folder game from a 7z is
    unpacked to staging first, and one that changed since the plan is
    refused (it goes to the trash whole).

17. **Arcade: MAME and FBNeo** (decided 2026-10-18; *built* the same day,
    tested on scratch sets; not yet run on real arcade sets). Checked:
    libretro mirrors per-ROM MAME XMLs with SHA1 (2003, 2003-Plus, 2010,
    2015, 2016) and DATs of whole TorrentZipped sets (one hash per zip,
    matching only byte-identical zips); FBNeo's own DATs list CRC32 only;
    an installed MAME writes its own (`-listxml`, SHA1 per ROM and disk).
    1. *Three arcade systems, one per emulator family*, since a set only
       runs in the version its DAT belongs to: Arcade (current MAME: the
       installed MAME's `-listxml`, made on the owner's machine like
       ScummVM's list, never shipped), MAME 2003-Plus (libretro's per-ROM
       XML, the `mame2003_plus` core) and FBNeo (FBNeo's DAT, the `fbneo`
       core). Each has its own `Games/<System>/` folder.
    2. *FBNeo verified through MAME.* FBNeo's DAT has only CRC32 (never a
       match, rule 8). An FBNeo ROM counts when the file's size and CRC32
       fit it and the file's SHA1 fits the same ROM (size and CRC32) in a
       MAME DAT you have; else it stays a suggestion.
    3. *Sets move as they are.* Zips keep their set names (emulators find
       them by name) and their merged / split / non-merged form; a clone
       goes with its parent, BIOS sets go along; nothing is repacked.
    4. *Disks by the CHD's own SHA1.* MAME's DAT gives each disk's SHA1,
       which a CHD keeps in its header: read without decompressing; the
       set's CHD folder moves with it.
    The scan hashes every member of a zip or 7z named after an arcade set
    (arcade ROMs have no telling extensions).
    As built: `arcade` and `urls` columns in `systems/table.rs` (Arcade, MAME
    2003-Plus, FBNeo); the DAT parser reads MAME's `<mame>` / `<machine>`
    (devices skipped), `<disk>` (a ROM with `disk`, migration 30) and
    `optional`; `files.chd_sha1` from each CHD's header; via `confirmed`
    for FBNeo (in `strong!()`); `Format::Set` copies whole files; rows
    carry `label` (the description); `{dir}` and `{set}` in emulator
    arguments; `romforge-cli dat mame` and "Read MAME's list". The real
    MAME 0.289 list imports in 10 s (43,050 games, 370,102 ROMs, 1,402
    disks; 70 MB of database); MAME 2003-Plus 4,874 games, FBNeo 8,451.
    *(Fixed 2026-12-16:)* RetroArch couldn't start a clone of a merged
    set (it has no zip of its own; MAME can): the core now gets
    `<clone>.zip` beside the parent's, a path that need not exist
    (`launch/merged.rs`). Not yet tried with the real cores.
    *(Fixed 2026-12-07:)* a set two arcade systems' DATs verify was
    imported into both systems' folders; now once, into the system
    Settings `arcade_first` names (else the table's order), the other
    row covered (`cleanup/plan/arcade.rs`; `settings --arcade-first`,
    Rename & Cleanup tab). A CHD whose header SHA1 is a DAT's disk is
    no longer decompressed by the scan: one row from its header
    (`scan::Arcade::disks`). Arcade genre and year were already fetched
    from the Arcade Database since 2026-10-24 (metadata step 2).

## Launcher (milestone 18; researched 2026-10-18, partly built)

Folded in from the separate launcher plan the owner kept apart until it was
decided.

### Goal

romforge becomes a self-contained launcher, like RetroDECK or LaunchBox /
Big Box: pick a game, it plays, with no emulator UI, setup or desktop in
between. Emulators run "headless" where possible, meaning romforge owns
their window, config, folders, hotkeys and exit.

### Where we start

Milestone 5 already launches. `launch.rs` finds RetroArch (on `PATH` or
the Flatpak `org.libretro.RetroArch`) and its cores, and 16 standalone
emulators (`KNOWN_EMULATORS`; milestone 14 added DOSBox Staging, DOSBox-X,
ScummVM and MAME), using the `cores` and `emulators` columns of
`systems/table.rs`. It builds a command line and spawns it; a Flatpak emulator is
given the game's folder for that run. What is missing:
- romforge does not own any emulator's config, so each one opens with its
  own UI, windowed, with its own save folders and hotkeys;
- no way to install an emulator or core from romforge;
- no BIOS check, no unified saves, no controller-driven exit;
- only ScummVM, RetroArch's ScummVM core and DOSBox Pure have been run
  for real (milestone 14); the console emulators only with stand-in
  scripts.

### What "headless" can mean

| Approach | Fits | Cost |
|---|---|---|
| **A. Drive external emulators headlessly**: RetroArch and standalone emulators started fullscreen, with configs and folders romforge writes | every system, including 3D (GameCube, PS2, PS3, Switch...) | small; no linking |
| **B. Embed libretro cores**: romforge loads `*_libretro.so` itself and draws the frames | software-rendered cores (8/16-bit, handhelds, PS1 software, arcade) | large; audio/video sync, input, states |
| **C. Embed HW-rendered cores** (Dolphin, LRPS2, Flycast, Mupen64Plus-Next, Beetle PSX HW) | 3D systems | very large: GL/Vulkan context negotiation (`SET_HW_RENDER`, `libretro_vulkan.h`) |
| **D. Host standalone emulators inside romforge's window** (a nested Wayland compositor) | systems with no libretro core: PS3, Wii U, Xbox, Vita, Switch, Xbox 360 | very large; no launcher found that does it |

No mainstream launcher embeds cores. ES-DE, Playnite and LaunchBox all start
RetroArch or standalone emulators; RetroDECK bundles them in one Flatpak and
pre-writes their configs (romforge itself is not a Flatpak: milestone 15).

**Decided 2026-10-18:** romforge first *feels* like one app, the RetroDECK /
Big Box way (A, stages 1 and 2): it hands the screen to a fullscreen
emulator behind a splash and takes it back on one controller combo. *Truly
one window for everything* (B, C and D) is a planned future stage (stage 3),
built only after stages 1 and 2 are solid. Stage 1 stays as its fallback.

### Stage 1: own the emulators (approach A)

#### 1.1 One emulator table

Extend `KNOWN_EMULATORS` (one table, rule 4) after ES-DE's model:
- find rules in order: `PATH`, Flatpak (`/var/lib/flatpak/exports/bin`,
  `~/.local/share/flatpak/exports/bin`), AppImage globs
  (`~/Applications/<name>*.AppImage`), `RomForge/Emulators/`, a user path;
- a command template with variables (`{rom}`, `{core}`, `{config}`,
  `{saves}`, `{states}`, `{bios}`);
- per emulator: fullscreen/no-UI flags, how to point it at a config dir,
  whether it reads archives, how to quit cleanly.

ES-DE's `es_find_rules.xml` and `es_systems.xml` are MIT and can be adapted
with attribution. Playnite's `emulator.yaml` definitions are MIT too, but
Windows-oriented.

*(Built 2026-10-19, first part.)* `launch/table.rs` is the one table,
RetroArch included (`RETROARCH`, `known(name)`). Each entry has its
game arguments (`{rom}`, `{dir}`, `{set}`, `{core}`), `fullscreen`
flags put before them on every start, `config` flags for a romforge
config folder (`{config}`, used from 1.3), and an AppImage prefix.
Flags are filled in only once checked; so far on the dev machine's
installs: RetroArch 1.22.2 (`-f`, `--config`), ScummVM 2026.3.0 (`-f`,
`--config=`), MAME 0.289 (`-nowindow`, `-inipath`), DOSBox Staging 0.83
(`--fullscreen`, `--noprimaryconf --conf`), DOSBox-X 2026.10.01
(`-fullscreen`, `-conf`). Find order: the program set in Emulator
Settings (milestone 21), `PATH`,
Flatpak, then `~/Applications` and `RomForge/Emulators/` (a program by
name or `<name>*.AppImage`, any case, newest name first);
`RomForge/Emulators/cores/` is searched before the system's cores.
`Library::env()` builds this for the CLI and the app.
The console emulators' flags followed the same day, read from each
one's source at its release (see 1.3). Since built: the per-emulator
quit (stage 2, step 3: RetroArch's UDP `QUIT`, the others' own hotkey
bindings or SIGTERM; `launch/controls.rs`) and the path setting in the
app (Emulator Settings' **Program**, milestone 21).

#### 1.2 RomForge folder grows

```
RomForge/
  Emulators/            cores and AppImages romforge downloaded for you
  Emulators/config/     romforge-owned configs, one folder per emulator
  Bios/                 RetroArch's system layout
  Saves/<System>/       SRAM / memory cards
  Saves/<System>/states/ save states (States/<System>/ until 0.18)
  Screenshots/<System>/
```

Saves in one tree means backup or sync is a copy of one folder (rclone or
Syncthing, outside romforge).

*(Built 2026-10-19.)* `Emulators/` (with `config/<emulator>/`), `Bios/`,
`Saves/`, `States/` and `Screenshots/` are in `layout.rs` and `Home`;
`home create` makes them, and a launch makes what it needs in an
existing folder. Per-system folders are named by the system's key, as
`Games/` is (`Saves/Game Boy Advance/`).

#### 1.3 Owned configs, written as patches

*Changed 2026-10-19 (owner's choice):* romforge runs every emulator from
its own copy of the config in `RomForge/Emulators/config/<emulator>/`
and controls that copy completely; the user changes any setting from
inside romforge (milestone 21). The emulator's own config (the one it
uses when started outside romforge) is never read or written. romforge
records what it wrote, so drift after an emulator update can be seen and
re-applied. Config schemas are versioned per emulator, with migrations in
the core (RetroDECK's `post_update` idea). "Reset to romforge's
settings" per emulator.

- **RetroArch:** `retroarch -f -L <core> --config <RomForge>/Emulators/config/retroarch/retroarch.cfg --appendconfig <per-game.cfg> <rom>`.
  The config sets `savefile_directory`, `savestate_directory`,
  `system_directory`, `screenshot_directory` into RomForge,
  `config_save_on_exit = "false"`, `pause_nonactive = "false"`, the menu
  toggle unbound, and `network_cmd_enable = "true"` (UDP 55355). Then
  romforge can send `PAUSE_TOGGLE`, `SAVE_STATE`, `LOAD_STATE`,
  `SCREENSHOT`, `RESET`, `QUIT`, and poll `GET_STATUS`.
- **Standalone** (read from each one's source at the release named,
  2026-10-19; fullscreen flags are in `launch/table.rs`). Data folders:

  | Emulator | Its data folder |
  |---|---|
  | DuckStation (rolling, 2026-10-13) | `portable.txt` next to the program or AppImage; no flag |
  | PCSX2 2.8.2 | `-datapath <dir>` (data in `<dir>/PCSX2`), or `portable.txt` |
  | Dolphin 2609a | `-u <dir>`; ignored under Flatpak (always XDG) |
  | PPSSPP 1.20.4 | none on Linux (`$XDG_CONFIG_HOME/ppsspp`) |
  | Flycast 2.7 | `$XDG_CONFIG_HOME` / `$XDG_DATA_HOME`, `FLYCAST_BIOS_PATH` |
  | mGBA 0.10.5 | `portable.ini` next to the program |
  | melonDS 1.1 | a `portable/` folder next to the program |
  | xemu 0.8.137 | `-config_path <file.toml>` (the TOML only); `xemu.toml` next to the program |
  | RPCS3 0.0.43 | a `portable/` folder next to the program; `--config <file>` for a boot |
  | Mednafen 1.32.1 | `MEDNAFEN_HOME` |
  | Cemu 2.6 | a `portable/` folder next to the program or AppImage |

  So for most, 1.3 sets environment variables (`XDG_CONFIG_HOME`,
  `XDG_DATA_HOME`, `MEDNAFEN_HOME`) for the child process, or keeps a
  portable copy of the program in `RomForge/Emulators/`. Clean quit:
  DuckStation, PCSX2, Dolphin and Mednafen shut down cleanly on
  SIGINT/SIGTERM; PPSSPP quits on Esc with `--escape-exit`; the rest are
  unchecked (1.6).

  Flatpak emulators keep config under `~/.var/app/<id>/`; they get
  `--filesystem=<RomForge>` and config written there, or a portable dir
  where the emulator supports one.

*(Built 2026-10-19 for RetroArch.)* `launch/owned.rs`: with a RomForge
folder, RetroArch starts as `retroarch -f --config
<RomForge>/Emulators/config/retroarch/retroarch.cfg --appendconfig
…/systems/<system>.cfg -L <core> <game>`. romforge sets, on every start,
in `retroarch.cfg`: `system_directory` (`Bios/RetroArch`),
`config_save_on_exit` false, `pause_nonactive` false, the
`*_in_content_dir` and `sort_*` keys false; in the system's file:
`savefile_directory`, `savestate_directory` and `screenshot_directory`
(`Saves/`, `States/`, `Screenshots/` per system; RetroArch has one save
folder, so each system gets an append file). Every other key in those
files is kept, in order. Keys checked in RetroArch 1.22.2's own config;
`--save`/`--savestate` are deprecated there, hence `--appendconfig`.
The files are written when the game starts (`spawn`), never by a plan or
`--dry-run`, which prints them. A Flatpak RetroArch is also given the
RomForge folder for that run. Without a RomForge folder RetroArch starts
as it is set up.
Since built (stage 2, step 3, `launch/controls.rs`):
`network_cmd_enable` on a free port per game, and RetroArch's own pad
hotkeys (the menu toggle included) unbound, romforge's L3+R3 opening the
menu instead.
Not yet:
- a new copy starts from RetroArch's built-in defaults: whether
  controller autoconfig and assets still resolve is to check on a real
  start (else seed those paths, or import the user's config once);
- the other emulators' configs: all ten are done (milestone 20, step 4;
  RPCS3, Cemu and xemu with their game data pointed at where it is).

*(Built 2026-10-19, RetroArch's settings.)* Emulator Settings rows with
config keys (`emusettings/table.rs`, `keys`) are written into romforge's
`retroarch.cfg` at start: video driver (RetroArch's tab), and as global
settings VSync, smooth picture, integer scaling, rewind, run-ahead,
"resume where you left off" (save and load a state) and show FPS. A
setting not set anywhere is taken out of that copy, so RetroArch's own
default applies; a key set by hand there for one of these settings is
therefore replaced. Keys checked in RetroArch 1.22.2's config.

#### 1.4 Get emulators from inside romforge

Like rule 10's "the user downloads it": never shipped, fetched on request.
- **Cores** from the libretro buildbot
  (`buildbot.libretro.com/nightly/linux/x86_64/latest/`, no published terms
  found; RetroArch's own updater does the same), into
  `RomForge/Emulators/cores/`. Read each core's `.info` (licence,
  extensions, firmware). Show the licence before download and warn on
  non-commercial ones (Genesis Plus GX, the Snes9x family, PicoDrive, the
  MAME 2000–2014 family, FB Alpha, fMSX, Opera; FinalBurn Neo
  *(unverified)*).
- **RetroArch and standalone emulators:** offer the Flathub install (user
  scope) or the project's AppImage, then detect it. romforge itself never
  bundles a GPL emulator, so its MIT licence and rule 9 stay intact.

*(Built 2026-10-19.)* `obtain.rs`:
- **Cores:** Emulator Settings → RetroArch → Cores, and `emulator cores
  [--refresh]` / `get-core NAME [--yes]` / `remove-core NAME [--yes]`. The
  buildbot's `.index-extended` (date and the CRC32 of the core inside
  each zip, checked 2026-10-19) and libretro's `info.zip` are kept in
  `Databases/`; the cores romforge's platforms use are listed with
  licence, where they're installed and whether the buildbot has a newer
  build. A download is checked against that CRC32 and written to
  `Emulators/cores/` (looked in first, 1.1), recorded in
  `romforge-cores.json`; only those can be updated or removed. A
  non-commercial core asks first (the app; `--yes` on the CLI). Tried on
  a scratch folder with Gambatte.
- **Emulators:** "Install from Flathub" for each emulator not installed
  (`emulator install NAME --apply`): `flatpak remote-add --user
  --if-not-exists flathub …` then `flatpak install --user
  --noninteractive`. Without `--apply` the CLI only prints what it would
  do. Every Flatpak id in the table was checked on Flathub
  (`api/v2/appstream`); Mednafen isn't on Flathub (its id was wrong and
  is gone). Not run for real here (it installs software).
- **Not yet:** AppImages from each project's releases; uninstalling.

#### 1.5 BIOS check

*Replaced 2026-10-19 by milestone 20* (the BIOS page): RetroBIOS's
metadata covers `System.dat`'s list (its RetroArch platform is built from
it) plus every standalone emulator, and files go to `RomForge/Bios/`.
RetroDECK's `bios.json` is GPL-3.0: not used.

#### 1.6 Seamless start and exit

- A borderless fullscreen splash (box art, title) from Play until the
  emulator's window maps; borderless over exclusive fullscreen. Under
  gamescope, just start the child.
- Graceful exit: the emulator's own quit (RetroArch `QUIT`, a hotkey
  chord), then SIGTERM, then kill after a timeout. Never kill first, or
  the save is lost.
- Play time and last played recorded from the process lifetime (the
  parked "play history" idea).

*(Built 2026-10-19.)* `launch/session.rs`, `launch/plays.rs`; app
`play.rs`, `NowPlaying.svelte`:
- **Start:** Play starts a tracked session (one game at a time). The
  window goes fullscreen behind a splash (`Splash.svelte`, owner's
  design): the ROMFORGE wordmark at the top, the game's box in the middle
  turning slowly (a 3D box render sways ±28°, since a full turn would
  show the picture from behind; flat box art is wrapped onto a CSS box
  with a spine that turns all the way round), and the platform's logo at
  the bottom, large (9rem, at most 16% of the screen's height) and on its
  own transparency (a faint light edge in
  dark mode so a dark logo still reads) (Wikidata's, fetched once and cached, whatever
  the sidebar shows; the platform's name until it arrives). No motion
  when the system asks for less. It stays until the emulator's window
  takes the focus, with a 15-second fallback. Not a separate borderless window, and focus
  is the sign the emulator is up (no window-mapping check on Wayland).
  Tried by the owner on KDE Plasma (Wayland) on 2026-10-21 with ScummVM
  (Darkseed): the splash works (it stayed about a second), but quitting
  the game didn't bring romforge back.
- **Tray** (2026-10-21, the owner's idea; `app/src-tauri/src/tray.rs`):
  once the game is up, romforge's window hides to a tray icon (Settings
  `while_playing`: tray, the default; minimise; stay) whose menu has Show
  romforge and Stop; when the game ends the tray icon goes and the
  window is shown again, un-minimised and focused (showing a hidden
  window comes to the front on Wayland where raising one may not).
  Without `libayatana-appindicator` (or no tray at all) it minimises
  instead. The packages depend on that library. Tried by the owner on
  KDE Plasma (Wayland) on 2026-10-21: the tray icon shows while the game
  runs, and romforge comes back in front when it ends.
- **Running:** a bar under the toolbar says what's playing, for how long,
  with Stop; Play is off meanwhile.
- **Stop:** SIGTERM first (RetroArch 1.22.2's first SIGTERM is a clean
  quit, read in `platform_unix.c`; DuckStation, PCSX2, Dolphin and
  Mednafen likewise), a kill only after 10 seconds. The process is polled,
  never reaped early, so the signal can't reach a reused pid. Checked
  2026-11-03 with the Dolphin Flatpak (Flatpak 1.18.2): `flatpak run`
  becomes `bwrap`, which does not pass SIGINT or SIGTERM on, so the program
  inside kept running. `launch/sandbox.rs` now signals the emulator itself
  (read from `/proc`, below the `bwrap` wrappers), for the quit and the
  kill. Not yet seen with an emulator that is quitting on SIGTERM.
- **Play time:** each run of 10 seconds or more goes into
  `play_sessions` (migration 38) by system key and title; Details shows
  "Played 3.2 h · 5 times · last 19 Oct 2026". CLI: `launch --wait`
  records it too.
- **Since built** (stage 2, step 3): the emulators' own quit commands
  (RetroArch's UDP `QUIT`, DuckStation's and PCSX2's hotkey bindings),
  the hotkey chords, and Select+Start to quit on the pad.

### Stage 2: controllers and a fullscreen mode (researched and decided 2026-10-20)

**Goal (owner's):** a fully native fullscreen experience like RetroDECK's
and EmuDeck's, with far more options and customization, and custom
themes. Researched online the same day (sources below); decided:

- **romforge's own fullscreen mode, in the same app**, not ES-DE or
  Pegasus in front of it. RetroDECK and EmuDeck are configurators around
  someone else's frontend: their UI is themable only as far as ES-DE or
  Pegasus allow, and their hotkeys are only as unified as each emulator
  lets them (RetroDECK lists Cemu, xemu and Vita3k as having little or
  none). romforge owns the launcher, every emulator's config, the BIOS
  setup and play time, so it can go further. The webview is fine for a
  10-foot UI; it is unfit only for reading pads (below).
- **Pads from Rust** with `gilrs` (Apache-2.0/MIT; evdev on Linux, SDL's
  GameControllerDB, hotplug, rumble), sent to the UI as events, never
  WebKitGTK's Gamepad API: WebKit gives pad input only to the focused,
  visible window, so romforge would go deaf whenever an emulator has the
  focus (and a pad appears only after a button press). Steam Input adds a
  virtual pad (28de:11ff) beside the physical one; gilrs doesn't dedupe,
  so romforge does: honour `SDL_GAMECONTROLLER_IGNORE_DEVICES` (what
  Steam sets for its games) and, when a Steam pad is there, use only
  Steam's. `tauri-plugin-gamepad` is out (non-standard licence, rule 9).
- **Navigation:** Norigin spatial navigation core (MIT) in the
  fullscreen mode, `simple-keyboard` (MIT) as the on-screen keyboard;
  not `js-spatial-navigation` (MPL-2.0, stale).
- **One hotkey table** (`hotkeys.rs`: a hotkey button plus a chord →
  an action), written into each emulator's config romforge owns:
  RetroArch's pad hotkeys and its command port (UDP, no authentication;
  1.22.2 binds every interface, so a free port per game) for QUIT /
  SAVE_STATE / MENU;
  PCSX2's and DuckStation's native chords (`A & B`) and their PINE socket
  for saving state; the native pad hotkeys of Dolphin, PPSSPP, melonDS,
  mGBA and Flycast. Where an emulator has none (xemu, Cemu: to check),
  romforge's own watcher still does **quit**, since it owns the process.
  Keyboard injection through `/dev/uinput` only if ever needed, off by
  default, and only where it is already allowed (Steam's udev rules); no
  portal. (Needed after all, 2026-12-21: the owner chose it on wherever
  Steam's rule allows it; step 3 below.)
- **Quit** (Hotkey+Start): the emulator's own quit command first, then
  SIGTERM (1.6), then a kill; romforge back in front. **Pause:** each
  emulator's own pause menu (RetroArch's menu, PCSX2's / DuckStation's
  fullscreen menu). A romforge menu drawn over the game (the radial
  menu, step 3) is a layer-shell overlay where the compositor has one
  (KWin, wlroots); GNOME has no overlay layer, and gamescope's
  external-overlay hook is undocumented.
- **Steam Deck:** romforge runs as the non-Steam game and starts
  emulators as its children (launchers that hand off and exit lose their
  windows under gamescope); a `--fullscreen` start option; later a
  `shortcuts.vdf` writer and Steam Input templates.
- **Themes are data, never code.** A theme is a manifest (built-in
  layouts to choose from: carousel, grid, list, game page; options it
  offers; colour schemes; aspect ratios, vertical ones too; font sizes;
  fallback variants when a game has no video or art) plus CSS variables,
  one scoped CSS file and its assets, served read-only through a custom
  protocol with a CSP (no `@import`, no remote URLs). No theme JavaScript:
  on Linux Tauri can't tell an iframe from its window, so theme code would
  get romforge's own rights, moving and deleting files included. A
  versioned theme API with stable `data-*` hooks and variables, never
  internal class names (Steam Deck CSS themes broke en masse when Valve
  renamed classes). Live reload and an in-app editor for a theme's
  options (Big Box's and Playnite's XAML with no live preview is their
  users' recurring complaint).
- **Where themes live:** romforge's own themes (its own assets) in this
  repo; **community themes in a separate `romforge-themes` repo** with a
  `themes.json` index, listed, downloaded and updated from inside romforge
  (as ES-DE's theme downloader does). Not a long-lived branch of this
  repo, which would drift into a second app. Each theme's licence is shown
  before download and none is bundled: many frontend themes are
  CC BY-NC-SA and carry console logos (rules 3 and 10). ES-DE's theme
  format is documented and MIT, so reading its themes is possible later,
  but costly; parked.

**Steps, in order:**
1. *Controller core:* `controller.rs` (gilrs, Steam dedupe, d-pad and
   stick to directions with a held-key repeat, buttons to actions),
   events to the app; the desktop UI driven by a pad too.
   *(Built 2026-10-20.)* `controller.rs`: Steam dedupe (`usable`, with
   `SDL_GAMECONTROLLER_IGNORE_DEVICES` / `SDL_GAMEPAD_IGNORE_DEVICES`),
   buttons to actions by SDL's names (South = accept, East = back, Start =
   menu, Select = context, shoulders page, triggers jump; the guide button
   left to Steam and the system), d-pad and left stick to directions (the
   stick past 0.6, let go under 0.35) repeating 400 ms then every 110 ms.
   gilrs itself (`controller/pad.rs`) is behind the `controller` feature,
   which only the app turns on, so the CLI needs no udev. The app listens
   from start-up and sends "pad" events; the desktop UI follows them
   (`padnav.js`): in a dialog the d-pad moves the focus, A presses, B
   closes; in the library up/down move, A plays, shoulders switch
   platform, triggers jump to the first or last game, Start opens
   Settings, Select Emulator Settings; nothing while a game runs. Pad
   access: systemd's udev rules give the logged-in user joysticks. Not yet
   tried with a real pad (none on the dev machine), nor with Steam's
   virtual pad.
2. *Fullscreen mode:* platform carousel, game grid and game page with the
   built-in theme; Start for the main menu, Select for a context menu,
   North for per-game options, left/right to switch platforms, shoulders
   to page, triggers to jump; a help bar always on; `--fullscreen`.
   *(Built 2026-10-21.)* `app/src/fullscreen/`: one home screen (the
   carousel over the grid, the focused game's facts beside it; the owner's
   choice), the game page (fanart behind, box, facts, overview; Play,
   Versions, Back), menus for Start, Select and North, the help bar (pad
   buttons once a pad was seen, else keys). Our own focus model
   (`fsnav.js`, pure, `node --test app/test`), not Norigin: the layouts
   are fixed; revisit with step 4's themes. In by the toolbar's
   Fullscreen, F11, `romforge-app --fullscreen` or Settings
   `start_fullscreen`; out by Start → Back to desktop (B on the carousel
   asks). Playing from it keeps the window fullscreen. `data-fs-*`
   attributes for step 4. Not yet: tried with a pad.
3. *Hotkeys:* the table above, written into every emulator; the graceful
   quit chord. *(Built 2026-10-21.)* As the owner decided, romforge is
   the controller layer: it reads the chords itself (`hotkeys.rs`, the
   one table, and its `Chords` state machine) and the emulators' own pad
   hotkeys are off. Select+Start quit, Select+R1/L1 save/load state,
   L3+R3 menu, Select+R2/L2 held fast forward/rewind, and L3 held 2 s for
   a radial menu the right stick picks from. `launch/controls.rs` routes
   each action, checked in source first:
   - RetroArch 1.22.2: UDP commands on a free port per game (it binds
     every interface; `network_cmd_bind_address` is master only). Holds
     last one frame, so they are re-sent every 10 ms; QUIT twice
     (`confirm_quit`); its `input_*_btn` hotkeys written `nul`. Tried
     live: QUIT closes it. The game still sees the chord's buttons
     (`input_hotkey_block_delay` needs a bound enable button).
   - DuckStation and PCSX2: no command channel for these (PCSX2's PINE is
     save/load only), so their own `[Hotkeys]` are written for exactly
     romforge's chords (`SDL-0/Back & SDL-0/+RightTrigger`). No PCSX2
     rewind. Quit is SIGTERM.
   - Everything else: quit only (SIGTERM).
   - Flatpak: SIGTERM to `flatpak run` reaches only bubblewrap's monitor
     (read in source, not tried), so a Flatpak emulator's quit needs its
     own command or the instance's child pid. Open.
   The radial menu is an overlay window (`overlay.rs`, `app/src/radial/`):
   a layer-shell surface (gtk-layer-shell loaded at run time, so it stays
   optional) above the fullscreen game, which keeps the focus; tried on
   KDE Plasma 6.7 Wayland with a virtual pad over ScummVM. Without
   layer-shell (GNOME, X11) it falls back to a plain fullscreen window,
   which KWin activates. Not yet: tried with a real pad, a hotkey editor.
   *(Built 2026-12-21, after an audit of every emulator's in-game
   actions.)* The other emulators, chosen by the owner: a virtual
   keyboard (`/dev/uinput`, `launch/controls/uinput.rs`) presses each
   emulator's own keyboard hotkeys (`launch/controls/keys.rs`, read in
   source), for the chords and the ring alike; on wherever a udev rule
   allows it (Steam's, or the one romforge's AUR and .deb packages
   install), the old routes where it doesn't. DuckStation and
   PCSX2 get keys written instead of chords; Dolphin, PPSSPP, mGBA,
   melonDS, Flycast, the Citra line, RPCS3, Cemu, xemu and MAME use their
   defaults. *(2026-12-26, an audit of each
   action.)* The missing actions bound in the config of Dolphin, PPSSPP,
   melonDS, Flycast, Azahar and mGBA; Eden's line, ScummVM, DOSBox and
   Mednafen added; keys pressed in nine real emulators. Still open: tried
   on a real desktop and in Game Mode; Ryujinx (its source unreachable);
   a user who rebinds a default key in an emulator romforge writes no keys
   for loses that action.
4. *Theme engine v1:* manifest, variables, options, fallback variants,
   live reload; two or three first-party themes, SNES UK the default.
   *(Built 2026-10-22.)* `themes.rs` in the core (manifest and CSS checks,
   the user's pick in one `settings` row, `fit`/`applied`), the
   `theme://` scheme serving CSS wrapped in `@scope ([data-fs-root])`
   under the CSP (style, img and font sources only), and the theme API
   1 GUIDE.md lists. Built in from `themes/`: SNES UK (light and dark
   with the system), Famicom, Mega Drive (a list by default) and Game Boy;
   user themes in `RomForge/Themes/<id>/`. Layouts: grid and the new list
   (`FsList`). Picked from Start → Theme by pad or Settings → Display,
   kept at once; live reload polls the theme's files each second while
   the mode is open. Tried with a virtual pad on the scratch library: all
   four themes, the list layout, a user theme edited live. Not yet:
   preview while moving through choices (a choice applies when pressed),
   aspect- and font-file variants in the built-in themes, theme options
   that pick layouts.
5. *`romforge-themes`:* the index, downloads and updates, licences shown.
   *(Built 2026-10-22.)* github.com/asafelobotomy/romforge-themes: a
   `themes.json` listing every file's size and SHA-256 (no archives, so
   nothing to unpack), written and checked by `romforge-cli themes index`
   (its CI runs it, building romforge-cli from main), and Neon Arcade
   (CC0) as the first theme. `themes::remote` fetches the index from
   raw.githubusercontent.com (free, no account), installs a theme file by
   file into a folder of its own, checks it as any theme, then swaps it in
   (`.romforge-source.json` marks it downloaded); updates by version;
   removes only downloads. Settings → Display → Get themes… and Start →
   Theme → Get themes show each licence before downloading. Tried: by the
   CLI from GitHub, by pad in the fullscreen mode, and by mouse in Settings.
6. *Extras:* favourites, recently and most played (from `play_sessions`),
   quick search with the on-screen keyboard, attract mode separate from a
   screensaver, background music (the user's files), per-game settings
   from the game page, startup and exit splashes per platform.
   *(Built 2026-10-22.)* `user_games` (migration 42: favourite, emulator,
   per system and title, apart from Enrich's `game_meta`), `play_summary`
   and `marks` (one command, outside the cached view, so a play never
   rebuilds it); Favourites, Recently played (50 latest) and Most played
   as carousel entries (`fshome.js`, node tests); X favourites. Search with
   our own on-screen keyboard (`fskeys.js`, node tests). Attract mode and
   screensaver, off by default (`attract_minutes`, `screensaver_minutes`).
   Music from the user's folder via a `music://` scheme, played as Blobs:
   WebKitGTK 2.52's media player drops a custom scheme's response after
   its first range (seen live), fetch() doesn't. A per-game emulator in
   `plan_row`, falling back to romforge's choice when it can't start the
   game. Splashes: the platform's colour (`System::accent`, by maker) and
   an exit splash. Tried with a virtual pad on a scratch library: all of
   it, the music paused (PulseAudio corked) while a game ran. Not yet: a
   theme styling the splashes (they sit outside `[data-fs-root]`), the
   Emulator menu hiding choices that can't start that game (RetroArch's
   ScummVM core before Import writes the `.scummvm` file), video snaps in
   attract mode.
7. *Steam Deck:* `shortcuts.vdf` entry with art, Steam Input templates.
   *(Built 2026-10-22.)* `steam.rs`: binary VDF read and write keeping
   unknown keys, the id `crc32(Exe + AppName) | 0x80000000`, users from
   `loginusers.vdf` (no `MostRecent` here: the newest `Timestamp`) and
   `userdata/`, Steam running seen in `/proc` (nothing written then); one
   romforge entry (tagged, replaced in place), our own art in `grid/`, a
   `controller_neptune` template in `controller_base/templates/`.
   Formats checked in Steam ROM Manager, BoilR / steam_shortcuts_util and
   EmuDeck. Settings → Steam (dry run, Add, Remove) and `romforge-cli
   steam`. Tried on a scratch Steam folder only. *(2026-12-14, Steam Deck
   pass.)* From romforge's Flatpak the shortcut starts `flatpak run <id>
   --fullscreen` and Steam running is also seen by its command pipe having
   a reader (the sandbox's `/proc` can't see Steam); the app puts its window
   on gamescope's Xwayland (`GDK_BACKEND=x11`), as the overlay was; the
   Flatpak reads `/run/media` (SD cards). Read in gamescope's source: an
   emulator the Flatpak starts on the host carries no Steam app id, so Game
   Mode may not show it; the Flatpak now starts a game's emulator below its
   own `reaper SteamLaunch AppId=<id>` stand-in, which gamescope reads
   (2026-12-16). Not yet: the template on a real Deck (the
   Select+Start chord from one back button is inferred), assigning the
   template for the user (SRM's configset), the pipe check and Game Mode
   window on a real Deck, Flatpak romforge's emulators in Game Mode on a
   real Deck (the reaper stand-in; that `SteamGameId` carries the
   shortcut's app id). Steam's RetroArch now starts in
   Steam's sniper runtime (`run --`), not yet tried on a real Steam
   install.

Not yet sourced: video snaps (no current art source has videos;
ScreenScraper does, keyed, so later as an art source); RetroAchievements
(a login token, optional, as before).

Sources (2026-10-20): ES-DE's THEMES.md and LICENSE (gitlab.com/es-de);
RetroDECK's wiki (hotkeys, known issues); EmuDeck's hotkey docs; Big Box
startup/pause/attract docs (launchbox.featurebase.app); Playnite theme
docs; DeckThemes CSS Loader docs and v2.1 notes; Tauri capabilities and
isolation docs; gilrs and SDL docs; WebKit bugs 160760 and 160699;
RetroArch's network control docs; PCSX2's `InputManager.cpp` and PINE;
gamescope-session; Valve's steam-devices rules. Unchecked and to verify
in source before use: gilrs with Steam's virtual pad, xemu's and Cemu's
hotkeys, DuckStation's PINE in current builds.

### Stage 3 (future): truly one window for everything

Planned, not scheduled: starts only after stages 1 and 2 are solid on the
real library. Every game then plays inside romforge's own window: no
fullscreen handoff, and the pause menu is romforge's UI drawn over the game.
Stage 1 stays the fallback for any emulator stage 3 can't host yet.

#### 3.1 One window that holds the library and the game

The Tauri webview can't take a game's frames directly (frames over IPC to
WebKitGTK cost latency and drop frames), so romforge's window becomes a
native winit window that both share:
- the game drawn with wgpu (or glow for OpenGL cores);
- the library and pause menu as a wry webview inside the same window
  (`build_as_child`), shown over the game or instead of it. To test early
  on Wayland.

Games run in a child process (`romforge-play`) that renders into a surface
romforge owns, so a crashing core or emulator can't take the library down.

#### 3.2 Built-in libretro player, software cores (approach B)

- `libloading` (ISC) loads a core; `rust-libretro-sys` (MIT) for the
  types. `retro-rs` exists but has no visible licence: check before use;
- audio with dynamic rate control (cores run at e.g. 60.098 fps), SRAM
  flushed on exit, save states through `retro_serialize`, input from
  `gilrs` mapped to the RetroPad, the same `Bios/`, `Saves/`, `States/`;
- covers 8/16-bit, handhelds, PS1 (software), arcade.

Reference frontends: Ludo (Go, libretro org, non-GL cores), nanoarch (one C
file), rustro_arch (small Rust tutorial), GameLord (Electron, frames to a
WebGL canvas).

#### 3.3 3D libretro cores (approach C)

The core draws into a GPU context romforge provides (`SET_HW_RENDER`):
create the context and its framebuffer, give `get_proc_address`, call
`context_reset` / `context_destroy` when the window is recreated (resize,
fullscreen), keep the core and its context on one thread. OpenGL first
(Mupen64Plus-Next, Flycast, Beetle PSX HW, PPSSPP, Dolphin), then Vulkan
(`libretro_vulkan.h`; LRPS2, Dolphin, paraLLEl). Where a core lags its
standalone emulator (Dolphin), the user can pick the standalone one.

#### 3.4 Standalone emulators inside the window (approach D)

For systems with no libretro core (PS3 / RPCS3, Wii U / Cemu, Xbox / xemu,
Vita / Vita3K, Switch, Xbox 360), and for any standalone emulator the user
prefers. On Wayland one program can't embed another's window, so romforge
runs a small nested Wayland compositor (Smithay, MIT) that the emulator
connects to as its display; romforge shows its output in the game area,
X11-only emulators through Xwayland. romforge then also owns input focus and
can draw its pause menu over the emulator. Gamescope does the nesting part
(in its own window) and is the model to study. No launcher found that does
this: an experiment first, on one emulator.

Licensing: romforge never ships cores or emulators. The user downloads each
one, so an MIT program loading a GPL core at runtime places no obligation
on romforge's distribution. Non-commercial cores carry their warning as in
1.4.

### Stage 4 (future): a romforge server, storage and streaming

Planned, not scheduled (researched 2026-10-22). romforge on a home server
in a container holds the library, BIOS, saves and emulators; other romforge
installs (desktop, Steam Deck) and web browsers use it. Two problems,
storage first.

**Storage.** A headless `romforge-server` binary, a thin shell over a new
core `server` module, in a rootless Podman quadlet:
- `Games/`, `Bios/`, `Media/` mounted read-only (rule 6 holds on the
  server too); an HTTP API (axum + tower-http `ServeDir`, byte ranges; all
  MIT/Apache).
- Found on the LAN by mDNS (`mdns-sd`); a device pairs with a PIN and gets
  its own revocable token; TLS with a self-signed certificate
  (rustls/rcgen) pinned on first use. LAN only by default; a VPN for away.
- Clients download a game into a capped cache (`.part`, kept only when its
  size and SHA1 match the library's: rule 8), rather than playing from an
  SMB/NFS mount (awkward on SteamOS, and no check).

**Save sync.** A negotiate API after RomM's: the client sends each save's
name, mtime and SHA1; the server answers upload, download, nothing or
conflict, judged against each device's last-synced hash; a conflict keeps
both copies; N versions per save. Plus the small WebDAV subset RetroArch's
own Cloud Sync speaks (GET/PUT/DELETE and its manifest; `dav-server`,
Apache-2.0), with its own app password since RetroArch keeps it in plain
text; a failed upload answers 409, never a false success. Save states are
opt-in and tagged with the emulator or core version (they load only on the
same one).

**Browser play without streaming.** EmulatorJS (GPL-3.0, the user fetches
it inside romforge as with OpenVGDB), served from the server's own origin
with COOP/COEP: up to PS1, N64, NDS, Saturn; PSP needs HTTPS and threads;
GameCube/Wii aren't practical. Its save hooks feed the save sync. Serving a
GPL `.wasm` core is distributing it: the page links the exact source.
Non-commercial cores (Snes9x) carry their warning.

**Streaming.** Wolf (Games on Whales, MIT) as a separate, rootful container
(rootless Podman breaks its device rules and uinput, wolf#477): one virtual
Wayland desktop per client, encoding NVENC → VAAPI → QSV → software,
virtual pads (inputtino, MIT), PulseAudio per session. romforge ships an
app image on GoW's `base-emu` that runs its fullscreen pad UI under nested
sway (headless gamescope has NVIDIA black-screen reports). Native clients
start Moonlight as a child process, as any emulator; browsers go through a
moonlight-web-stream container. Both GPL, both separate programs, never
linked. Sunshine's REST API is the fallback for one user on a host with a
real display. Not used: KasmVNC (on/off triggers, no rumble), Parsec (no
Linux host), Steam Remote Play (no API), RetroArch's RTMP (watch only).
Limits: consumer NVIDIA allows 8 encode sessions per system, one per
client; the image needs a current Mesa (Fedora base) for new AMD GPUs.

**Prior art, not reusable:** RomM and Gaseous (AGPL), Retrom (GPL; Rust,
Tauri, axum and gRPC: romforge's near twin, to study). Gaseous falls back
to file names (against rule 8). Playmatch (MIT, Rust) is the one reusable
piece found.

**Phases:** (1) the remote library and verified downloads, (2) save sync,
(3) browser play, (4) streaming through Wolf (or Sunshine), (5) maybe a
streamer of romforge's own (str0m or webrtc-rs, inputtino,
gst-wayland-display).

**Prototype first,** on scratch copies: a throwaway server and client
doing ranged, verified downloads of a big CHD to a Deck over Wi-Fi (cache
or stream?); and a rootful Wolf spike on the real GPU, a `base-emu` image
starting one game through `romforge-cli`, played from Moonlight on the Deck
and from moonlight-web-stream in a browser.

**Open:**
- Whether Wolf adds apps at runtime through its API (one "romforge" app,
  or one per game).
- Whether moonlight-qt can be started on a game from the command line.
- RetroArch's server manifest format and hash.
- axum 0.8 with tower-http 0.7; whether `ServeDir` sends ETag or
  Last-Modified (resumable downloads); dav-server with axum.
- Browsers need HTTPS for gamepads, WebCodecs and threads: certificate
  warnings on a LAN address.
- No trustworthy LAN latency figures for any stack: measure our own.
- Whether MPL-2.0 and LGPL (GStreamer, webrtcsink) count as "similar"
  under rule 9: the owner's call, and only for phase 5.

The research, with sources:
`romforge-research/reports/Romforge server storage and streaming.md`
(beside the repository, not in it).

### Order with milestones 20–22 (decided 2026-10-19)

Stage 1 and milestones 20–22 are one piece of work, built in this order:
1.1 the emulator table, 1.2 the folders, 1.3 owned configs with
milestone 21's settings (RetroArch first), milestone 20's BIOS page
(replacing 1.5), 1.4 getting emulators, 1.6 start and exit, then each
standalone emulator's settings, and milestone 22 (Switch).

### Not planned

- Shaders and overlays in the built-in player.
- Copying RetroDECK's or EmuDeck's configs (GPL-3.0); only their ideas.

### Open

- *(Done 2026-12-07.)* Check every flag and config dir above on the real
  emulators: RetroArch, mGBA, melonDS, DuckStation, PCSX2, Azahar and
  Dolphin on 2026-11-17, Flycast, xemu, RPCS3, Cemu and Mednafen on
  2026-12-07 ("Real emulator runs" below).
- *(Settled 2026-12-07.)* Flatpak emulators take romforge's config
  folder; `~/.var/app` gets only the runtime's caches.
- A licence for `retro-rs`, or write the small frontend layer ourselves
  (stage 3).
- Whether a wry child webview over a wgpu surface works on Plasma Wayland
  (stage 3.1), and whether a Smithay-nested emulator runs at full speed
  (stage 3.4).
- Whether RetroArch's UDP interface is enough for a pause menu (it saves
  only to the current slot).

## Patcher (milestone 19; decided 2026-10-19; built the same day, tested on scratch copies)

Apply a translation or hack to a game you have, making a new patched copy
and leaving the original as it is.

Checked 2026-10-19:
- romhacking.net went read-only in August 2024; its pages stay up but have
  no API and refuse automated requests (403). Its Internet Archive export
  (`romhacking.net-20240801`: SQL database and 12.5 GB of files) is
  private (401). Romhack Plaza documents no API or bulk data. So no source
  romforge could download from by itself without scraping.
- `patch.rs` already applies IPS, BPS and UPS in memory (to 64 MiB) to
  prove what a file is; BPS and UPS name their source's size and CRC32.
- Disc translations mostly ship as xdelta (VCDIFF), some as PPF.
  `oxidelta` (MIT) decodes VCDIFF in pure Rust; PPF is small enough to
  write here.

Decided:
1. *You fetch the patch, romforge applies it.* Details gets "Find a
   translation" (search links to romhacking.net and Romhack Plaza for the
   game, opened in the browser, like the other links) and "Apply patch…":
   a `.ips`, `.bps`, `.ups`, `.xdelta`/`.vcdiff` or `.ppf`, or a zip holding
   one (its readme kept with it). Patches found beside your ROMs (as Search
   already sees them) are offered too. No scraping.
2. *A new copy in RomForge, shown as a version.* The patched game is
   written into `Games/<System>/` as "<Game> [Translation: <tag>]" (or
   Hack), zipped or as a CHD like any import, journaled for undo; the
   original is never touched. It lists as a version under its base game,
   "patched by romforge from <patch>": proven (the patch applied to your
   verified copy gave it), never "verified" unless a hack DAT lists its
   hash (rule 8).
3. *Cartridges and discs.* Cartridges with IPS, BPS and UPS in memory, as
   today. Discs with xdelta and PPF, streamed: from the CHD (or loose
   tracks), patched, and written back as a CHD (or the patched track
   beside the others for loose discs).

To work out while building: which form of the ROM a patch wants (BPS/UPS
say it by CRC32: the raw file or the DAT's header-stripped form; IPS says
nothing: the DAT's form unless the patch's name says headered, and the
result is checked against hack DATs where there is one); which track of a
multi-track disc an xdelta patch targets; patches that need an older
revision than the one you have (refused, naming the one it wants).

As built: `patcher.rs` (plan, apply, patches beside a game), PPF 1-3 and
xdelta in `patch.rs` (oxidelta, MIT, its plain and LZMA secondary
compression; streamed for discs), `disc::read_chd` (a CHD's tracks to a
hasher or to files), `patched` (migration 31) for what made a copy,
`romforge-cli patch`, Details → **Patch…** and `patch_links`. Journaled as
a cleanup batch. Tested with an IPS on a headered NES ROM, a BPS (and one
for another ROM, refused), and an xdelta and a PPF on a two-track CHD.
Follow-up (2026-10-19, built and tested on scratch copies):
- `vcdiff.rs`: xdelta3's DJW and FGK secondary compression, ported from
  xdelta3 (Apache-2.0), rewriting such a patch as plain VCDIFF for
  oxidelta; its application header names the source file. Tested with
  patches xdelta3 made (`fixtures/patches/`; FGK single-window, as
  xdelta3's own multi-window FGK fails).
- Discs: the track an xdelta names, else the first that takes it.
- Cartridge games of several ROMs: BPS/UPS by their source, else by name,
  else the biggest (a note says so); the zip keeps the DAT's names.
- Patches join their game (migration 32: `patch_files`): a scan records
  the patch files it finds (loose, or a zip with one patch) and pairs
  each with a game by its source ROM, the file it names, a same-name file
  beside it, its names against your titles, or the title its readme
  names; translation or hack from its name and readme. Details → Patch…
  and `romforge-cli patch <game>` list them.
- Patched ROMs named on their own: an unknown cartridge ROM that a paired
  patch beside it makes from your verified copy of its game gets a
  derived name (`manual_ids.proof`), never verified; Forget puts it in
  `proofs_declined` so it isn't named again.
- Tried on a real patch (Ps2restIPS.zip, Phantasy Star II restoration):
  read with its readme, paired by the readme, applied to a stand-in ROM
  in scratch; not yet on the real game (not in the library).
- The list (2026-10-19): `view::listing` (the app's and `games`' view;
  `view::library` stays the plain one inside the core) puts a game's
  original on top, a placeholder row (status `missing`) when you have
  only translations, hacks or patches of it, and gives every other
  version a `Category` (region, edition, translation, hack, patch
  translation, patch hack) and `base_id` (the row it is made from). Patch
  files are rows (status `patch`); one for a game you don't have pairs
  with the DAT game its readme names (one platform, or the platform the
  readme names). The app folds each heading; a patch row's Apply opens
  the patcher on its game.
- List titles (2026-10-20): the main row shows the clean game name (no
  `(USA)` / language brackets); expanding shows Other regions / Editions /
  Translations / Hacks with flag emojis by default (Settings: text like
  `(USA)/(En)` instead), 🔤 for translations and 🔧 for hacks. Owned
  versions are not greyed; missing ones stay italic. Settings "Display
  missing versions" (off by default) lists every DAT title in the same
  group that you don't have. All games keeps each platform's release as
  its own row (groups are `v:{system_id}:…`); the platform's icon sits
  to the right of the title.
*(Fixed 2026-12-07.)* Discs are named on their own too
(`patcher/naming_disc.rs`): an unknown file beside a paired PPF of the
size of one of the game's verified loose tracks, or the file an xdelta
names as its target, is checked by applying the patch in passing and
only hashing the result (`patch::patched_sha1`; nothing written). A
verified track inside a CHD or archive isn't patched in passing. A zip
or 7z of several patches lists each (`archive.zip#member.ips`, one
`patch_files` row each), and a 7z holding one patch reads as a zip does.

## Details, Development, Series and sorting (2026-10-19, built)

- Details centred, its facts left of the box art.
- Development: Wikidata's developer, publisher, director, designer and
  composer kept as items (`credits`, migration 33) with each item's logo
  (P154) or image (P18) from Commons (`wikidata_pictures`), fetched by
  Enrich as 240 px thumbnails into the art folder (`wikidata/<qid>.png`);
  cards in the app link to the item and to the picture's Commons page.
  libretro-only names stay text.
- Series: each title once with the platforms you have it on; numbered
  entries apart from the rest.
- Sorting: every list (games with a release-year column, series, DATs, DAT
  games, Organize moves, Import items) by its headings, remembered per
  list; `view::sort_rows` for `romforge-cli games --sort`.
- Not checked yet with real Wikidata pictures (the test serves a stand-in).

## Fanart picker (2026-10-19, built)

- Every source now returns all its images of a kind, best first
  (`enrich::ArtFound`: URL, preview thumbnail, label); Enrich still keeps
  the first that downloads.
- `enrich::art_choices` asks libretro, the LaunchBox database and each
  keyed source for a game's pictures of a kind, downloads a preview of each
  (thumbnails where the source has them) into `<cache>/art-choices`;
  `choose_art` downloads the pick, keeps it as art and marks it `chosen`
  (migration 34, with each picture's `url`), and Enrich never replaces a
  chosen picture, even refreshing.
- The app: click the fanart in Details (or "No fanart yet: find one…").
  Only fanart for now; the core takes any kind, so box art, logos and
  screenshots can get the same picker.
- Not tried against the real sources yet (tested with a stand-in).

## Library views (2026-10-19, built)

- List, Box art, 3D box, Banner. Rows carry their picture files
  (`GameRow::pictures`: box art, 3D box, fanart, logo; translations,
  hacks, patches and missing originals borrow their game's).
- The app serves art through its own `art://` scheme (only image files
  under the cache and the RomForge folder's Media/), so a grid loads only
  what is on screen, straight from disk. Details, Development's pictures
  and the fanart picker's previews use it too (2026-10-19): sending a
  game's art as base64 (6.6 MB for one game here) froze the page for
  seconds on every pick.
- `PictureGrid.svelte`: virtualised lines of cards; headings and versions
  as in the list. Arrow keys move one card at a time.
- Box shapes (2026-10-19): `systems::box_aspect(system, BoxRegion)`, a
  short table of known shapes by platform and region (North America,
  Europe, Japan) and a rule for the rest; `GameRow::box_aspect`. Cards are
  one size (the widest box in view), boxes one height on a baseline, scans
  fitted inside (no crop). 3D boxes are drawn 15% wider for the spine.
  The shapes' table (`BOX_SHAPES`) was later merged into `BOX_SIZES`,
  which gives both `box_aspect` and `box_size`.
- Pictures only (2026-10-19): no card or title behind a picture (the name
  on hover, a placeholder with the name when there's no picture); banners
  all 3.2:1, the fanart cropped to fill. Details' facts in two equal
  columns. A Versions tab after Series: the game's group under the list's
  headings, in any of the four views (`GameTable.svelte` and
  `versions.js` shared with the library list).

## Toolbar: Scan folder, Rename & Cleanup, Convert (2026-10-19, built)

- Refresh (`refresh_settings`): only Source, Library and RomForge's Games;
  `refresh` (CLI, and after a cleanup, undo or convert) still takes every
  scanned folder. Greyed out until there is a folder (`can_refresh`).
- Scan folder (`scan_folder`): any folder, not kept as a setting, except
  the first while no Source is set, which becomes the Source. Its dry run
  (`scan_preview`) scans a `VACUUM INTO` copy of the library in the temp
  folder, lists the rows with files in that folder (new or not), and
  deletes the copy; accepting scans for real (the files are read again).
- Rename & Cleanup: opens the plan dialog first; Apply now is on the ▾
  menu for the old one-click path.
  Settings: move then trash (default), move and keep, or replace in place
  (`Settings::in_place`: written in the game's own folder, the original to
  the trash; arcade sets and folder games stay where they are).
- Convert (`cleanup::convert_plan`): identified disc images, not yet CHD,
  into a CHD beside themselves under their own names, no sidecar; only
  platforms whose extensions include `chd`. Cleanup now also skips CHD
  for the others (it used to write GameCube and Wii ISOs as CHD, which
  Dolphin can't read).

## Unknown files: ScummVM archives and translations (2026-10-20, built)

Found on the owner's folder: two ScummVM games in zips listed as ~210
unknown files, and ~25 fan translations unknown.

- `scummvm::packed`: the detection list matched inside zip and 7z (index
  names and sizes; only the members a fitting entry names are read for
  their MD5s, cached by the archive's size and time). The archive is the
  game's place, so its members join the row. `GameRow::packed`: not
  playable; cleanup unpacks it (`cleanup::unpack`, stream to file, read
  back) into `Games/ScummVM/<Title>/` or, in place, beside it; the archive
  to the trash. Tried: the owner's Darkseed and Discworld zips detected;
  Darkseed unpacked on a copy, ScummVM's `--detect` names the folder.
- Suggestions: a bare "English v2.00" or "(English)" is a translation tag;
  a trailing "1" is the first game; a translation's size only backs a same
  title (patches expand ROMs); LaunchBox's alternate names lead to DAT
  titles when nothing else is alike (`suggest::aliases`, house rule 10).
- `search::accept` (Search ▾ Name as suggested, `search accept`): each
  selected row's suggestion when a name match or better.
- Unknown cue sheets join the tracks they name; `GameRow::likely_system`
  by extension (`systems::by_extension`), a hint only.
- *(Fixed 2026-12-07.)* "(Addendum v1.03)" alone is read as a
  translation: a known fan-translation group's name tags one, as a
  language does (`names::TRANSLATION_GROUPS`).

## Selection: the toolbar acts on what is picked (2026-10-20, built)

- The list and picture views pick several games (`selection.js`: click,
  Ctrl/Shift+click, Shift/Ctrl with the arrows, Home, End and Page keys,
  Ctrl+A, Ctrl+Shift+A, Ctrl+I, Ctrl+Space). Details shows the focus.
- Search (`search_queue` `only`), Enrich (`Library::enrich_rows`: each
  row's game and a translation's or hack's base), Rename & Cleanup and its
  dry run, and Convert (`only`) take the picked rows still listed; a
  folded game brings its versions. Nothing picked: they are greyed out.
  The dialog's "Only the selected game" box is gone. A scoped cleanup
  plan passes over games you don't have instead of listing them.
- Refresh and Scan folder stay folder jobs; Organize's Import still
  takes everything outside RomForge.

## Platform icons and Settings tabs (2026-10-19, built)

- `enrich::platform_icons`: controllers (`flatui`, the default) or
  systems (`systematic`) from RetroArch's menu icons (retroarch-assets,
  CC BY 4.0, house rule 10 tier 1) by the platform's libretro name, or
  logos (`logo`) from Wikidata (P154 of the platform's item, a 256 px PNG
  Commons renders); `Settings::platform_icons`, fetched once into
  `<cache>/platform-icons/<style>/`; a missing one is remembered.
  Platform names in the sidebar wrap whole, in bold. Shown through `art://`; a platform without one keeps its
  coloured badge.
- Settings in tabs: Folders (the Source now shown with a RomForge folder
  too), Rename & Cleanup, Display (icons, regions, empty media boxes),
  Sources (keys, ScummVM), Credits.

## Caching for big libraries (2026-10-19, built)

Measured on a synthetic library of 20,000 verified games (release build):
building the list view 0.9-1.0 s, and it was rebuilt after any write at
all (a rescan finding nothing new, Enrich's bookkeeping), and the whole
7.6 MB view went to the page after every action.

- `view::fingerprint`: a hash of everything the list shows (each table it
  reads, only the columns it uses, through an `fp()` SQL function), worked
  out only after a write (a few tens of ms); the list is rebuilt only when
  it changes. Rescan with nothing new: 0.97 s to 48 ms.
- A snapshot of the view beside the database (`<db>-view.json`), keyed by
  the fingerprint, the database's path and the romforge build: opening
  the library reads it (81 ms) instead of building (1 s).
- The page asks with the generation it has (`library_view_since`) and gets
  the view only when it changed.
- Tried first and dropped: triggers bumping a counter on every write to
  those tables made a 20,000-file scan 2.0 s to 7.1 s (migration 35 now
  removes them from databases that got them).
- Thumbnails for the picture views (`thumbs::thumbnail`, the `image`
  crate with PNG, JPEG and WebP only): `art://…?h=<px>` serves the
  picture scaled to the height the grid draws it at (box 170 px, a
  banner's fanart as tall as a 16:9 picture the row's width; times the
  screen's density, in 60 px steps), made on first request in the
  scheme's own thread and kept in `<cache>/thumbs/`, named by the path,
  size, modification time and height (a changed picture gets a new one).
  JPEG q85 when opaque, PNG with see-through parts; a picture no taller
  than asked is served as it is; any error serves the original. Details
  keeps the full pictures. Measured on 3,000 box scans (512×720), 1,500
  3D boxes (800×1000, alpha) and 750 fanarts (1920×1080), release build,
  noisy synthetic pictures: decoding per card 41 → 3.9 ms (box), 28 → 4.8
  ms (3D, 1.6 MB → 173 kB), 14 → 8.2 ms (fanart at 780 px, little gained
  on a wide window); making one on first view 32 / 40 / 115 ms; finding
  it again 5-19 µs. Old thumbnails of changed pictures stay until the
  cache is cleared.

## Wordmark and app icon (2026-10-19, replaced the logos)

The five pasted logo images, the Logo setting (`Settings::logo`, its
stored key cleared on the next save) and the traced RF icon are gone.
A modern take (ROMFORGE in Audiowide, an "RF" icon from its outlines) was
tried first; the owner chose a colourful retro look instead:
- **Wordmark** (`Wordmark.svelte`, toolbar and first-run screen):
  original pixel lettering, 7×7 cells a letter with chunky strokes and an
  L-shaped highlight in each letter's top-left corner (after the owner's
  reference, which a font identifier matched to Rocabe and Square Byte,
  both commercial; so it is drawn, not set in a font), each row a stripe
  from yellow through orange and pink to purple, with a deep purple drop
  shadow. Drawn as SVG cells: sharp at any size, nothing to license.
  Recoloured the same day to the UK (PAL) SNES's colours: each letter
  in a face-button colour in the buttons' order (red, yellow, green,
  blue, twice), darker at its foot, with a console-grey shadow.
- **App icon** (`icons/romforge.svg`, rendered to the bundle's PNG
  sizes): original 32×32 pixel art on a transparent background: "ROM" in
  the wordmark's letters, R red, O yellow, M green, standing on an anvil
  in shades of the blue button, sparks flying. (Drafts first had no text:
  a cartridge, then a SNES-style cart on the anvil; the owner swapped the
  cart for the word.)
- **App theme** (`app.css`): the same palette, console greys for
  backgrounds and panels, the blue button as the accent, green, yellow
  and red for OK, warning and error (lighter shades in dark mode).
The font-recommendation and font-identification tools gave the direction
(squared, blocky, arcade); every font they named was commercial, which is
why both pieces are hand-drawn. Platform and genre icons are unchanged
(features, not branding).

## 400 lines per file (2026-10-19, built)

Every code file, tests and the app included, is at most 400 lines (house
rule 11). The long ones were split into child modules behind the same
root files, so public paths are unchanged; App.svelte became components;
the long test files became smaller test binaries with shared helpers in
`tests/common/`. Only the systems table (`systems/table.rs`) is exempt.
`tests/file_length.rs` fails on a file over the limit.

## Firmware (milestone 20; researched 2026-10-19, built 2026-10-25)

romforge knows which core runs a system but not whether that core has the
BIOS it needs: a PS1 game "launches" and RetroArch stops at a missing
`scph5501.bin`. RetroBIOS (github.com/Abdess/retrobios, site
abdess.github.io/retrobios) tracks, from each emulator's own source, every
file 530 emulators and 12 frontends load: name, where it goes, required or
optional, size, CRC32, MD5, SHA1.

**What is used and what never is.** Its metadata (scripts, schemas,
emulator profiles, platform lists, the generated database) is MIT and
served as versioned static files with no account or key
(`/retrobios/api/v1/`: `platforms.json` 2.5 MB, `emulators.json` 5.6 MB,
`emulators/<id>.json`; also a SQLite snapshot, CSVs and a Logiqx
"collection DAT", each with a published SHA256). That is tier 1 of house
rule 10, fetched like DATs (1 s per host). The BIOS files themselves (the
`bios/` tree, release packs, `install.sh`/`install.py`) are third-party
system software it redistributes without a licence: romforge never
downloads, links, ships or runs them (rules 7 and 10). It checks and
places the user's own dumps by the hashes, nothing more.

**Two kinds of "good".** RetroBIOS hashes say what an emulator's code
accepts, not that a file is a verified dump; only 563 of its 5,339 system
files are in No-Intro, Redump or TOSEC. So a firmware file matching by
size + SHA1/MD5 (rule 8) is "accepted by <core>", its own status, never
counted as DAT-verified. RetroArch only checks that the name exists, so a
right name with a wrong hash is shown as "present, hash unknown".

In this order:
1. *Fetch the requirements.* `firmware download` (and the BIOS page)
   stores, per emulator: its cores, systems, and each file (name,
   destination, required, size, hashes, archive contents for MAME-style
   BIOS zips). RetroBIOS system ids (`atari-7800`, `sony-playstation`)
   map to romforge systems through a new `retrobios` column in
   `systems/table.rs` (rule 4), checked against
   `platforms/_registry.yml`. Profiles carry the `source_commit` they were
   read from; stored with the rows, refreshed when `generated_at` changes.
2. *A BIOS page,* in the sidebar next to DATs, built like the DATs view:
   per system and per core, required and optional files with their state
   (accepted / present, hash unknown / missing / wrong hash), where each
   one goes, and a badge on the platform when its first core lacks a
   required file. CLI: `firmware check [--system X] [--core Y]`.

   *(Steps 1 and 2 built 2026-10-19.)* `firmware.rs`:
   - **List:** `firmware download` (and the page's button) keeps
     `api/v1/emulators.json` (534 profiles, 5.6 MB) as
     `Databases/retrobios-emulators.json`, read whole each time (no tables
     or migration). Read leniently (`firmware/data.rs`): a hash is one
     value, a list or comma-separated; aliases fold into their target's
     cores. Profiles cover nearly all of romforge's cores and emulators
     (a core listed with its `_libretro`, as `o2em_libretro`, is found).
   - **Systems:** the `retrobios` column lists each system's RetroBIOS ids
     (106 systems, every id checked against the list; several spellings
     each). Arcade systems have none: MAME's DATs cover their BIOS sets.
     A file tied to a RetroBIOS system is listed only for its systems; a
     file tied to none, for every system of its emulator, except a MAME
     machine's (`mame-fm7`, `mame-fmtowns`): MAME's profile covers every
     machine, so a machine gets only its own set (`fm7.zip`, added when
     the list has none). The `sub_systems` column names the ids that are
     sub-systems (Satellaview, DSi, Naomi 2…), not spellings.
   - **Check:** each file at its place, `Bios/RetroArch/<path>` for
     cores, `Bios/<emulator>/<path>` for the others (read once per run).
     States: accepted (size + SHA1/MD5), present (no hash listed), wrong
     file, missing.
   - **Ready:** every required file without an HLE fallback is there,
     except that files of one `variant_group` are alternatives and
     regional files (`region`) need one region's: "ready for
     north-america". DuckStation's three regional BIOS files are then one
     requirement, not three. A file only some games need (`only_for`: a
     sub-system's, "Satellaview games", or a coprocessor chip's, "games
     with that chip") is listed with that need and doesn't decide it.
   - **Page:** BIOS in the sidebar under DATs: platforms with "ready n /
     m", each emulator's files with state, need, region and where it goes.
     CLI `firmware check [--system X] [--all]`.
   - *(Built 2026-10-24.)* The platform badge (`FirmwareReport::needs`:
     the emulator Play would use is profiled and not ready), `--core`
     (`FirmwareReport::only`), BIOS zips checked by their members
     (`firmware/members.rs`: RetroBIOS's `contents` by size + SHA1/MD5;
     `State::Incomplete` with what is missing), and files outside `Bios/`:
     **Find BIOS on this computer** (`firmware/find.rs`, the usual places
     only) imports them like a drop. Owner's direction: romforge owns every
     BIOS file in `Bios/`; Settings **Leave BIOS files where they are**
     (on by default) copies, off moves each original to the trash
     (`firmware_trash`, undo, Empty trash). Links into data folders are
     symlinks to `Bios/` (a hard link, then a copy, where one can't be
     made).
3. *Import BIOS files by dropping them on the page* (or "Add BIOS…", or
   `firmware import <path>`). Dropping a folder or an archive starts the
   process; Tauri's webview drag-drop event gives the paths, and the app
   only passes them to the core (rule 1).
   - **Reading:** folders, zip, 7z, a zip inside a zip (packs nest them),
     several ordinary zips at once (a pack in parts). Read as streams by
     the readers romforge has (rule 7); BIOS files are small, so nested
     members are read in memory, never extracted to disk. Slices
     (`.zip.001`) are refused: none opens on its own.
   - **Matching** by contents, never by name: size + SHA1/MD5 against
     step 1 (rule 8), so a pack that renamed everything still works. Each
     file is *accepted* (romforge knows every system, core and name it
     serves), *name fits, hash unknown* (not placed unless the user picks
     it; then "placed by you", never "accepted"), an *arcade BIOS set*
     (`neogeo.zip`: goes to milestone 17's arcade import, MAME's DATs
     cover it) or *unknown* (listed, left alone).
   - **Plan first:** what goes where, which systems and cores become
     complete, what is still missing, what was skipped. Nothing written
     until the user confirms (rule 6).
   - **Apply:** copied, never moved (the dropped pack stays as it was),
     into `RomForge/Bios/` (milestone 18's folder):
     ```
     RomForge/Bios/
       RetroArch/            laid out exactly as RetroArch's system folder
         scph5501.bin
         dc/dc_boot.bin
       duckstation/  pcsx2/  ...   one per standalone emulator whose
                                   layout differs
     ```
     One file needed under several names or folders is stored once and
     hard-linked (same drive). Each new file is re-hashed, nothing is
     overwritten, the batch is journaled, and "Undo" removes it.

   *(Built 2026-10-19.)* `firmware/walk.rs` reads a drop (folders all
   the way down, files, zip and 7z with archives inside them one level,
   nested ones up to 256 MiB in memory) as streams; the same walk plans
   and copies. `firmware/import.rs`:
   - **Plan:** each file hashed and matched against every place a core
     or emulator of a romforge system loads it from (`Bios/RetroArch/…`,
     `Bios/<emulator>/…`), with who loads it. Per place: goes there /
     already there / another file there (left alone) / another dropped
     file goes there.
   - **Apply:** writes each file once (create-new, never replacing),
     re-hashes it, hard-links its other places (a copy where a link
     fails), and journals every file it makes (migration 36,
     `firmware_batches` / `firmware_outputs`); "Undo last import" removes
     them. Name-only files are placed only when ticked.
   - **App:** the BIOS page takes drops (Tauri's webview drag-drop event,
     paths passed to the core), plus Add folder… / Add files…; it shows the
     plan and imports on "Import (n places)". CLI: `firmware import PATH…
     [--apply] [--also NAME]`, `firmware undo --yes`.
   - *(Built 2026-10-24.)* A dropped zip holding every member of a BIOS
     zip is accepted and placed whole, whatever its name; a ticked
     name-only file is journaled (`firmware_outputs.picked`) and shows
     *placed by you*.
4. *Point the emulators at it.* Each emulator's BIOS path is set in
   romforge's own copy of its config (milestone 18, 1.3): RetroArch's
   `system_directory`, DuckStation's BIOS search folder, PCSX2's BIOS
   folder, and so on. An emulator with no BIOS-path setting keeps BIOS
   files inside its data folder, which romforge owns too
   (`RomForge/Emulators/config/<emulator>/`), so they are hard-linked
   there from `RomForge/Bios/`. Nothing is written outside RomForge. A
   Flatpak that can't read `RomForge/` is reported with the access it
   needs.
   *(Built 2026-10-19 for seven emulators.)* `launch/owned/standalone.rs`,
   each read from its source (keys and folders in the file's header):
   DuckStation (`XDG_CONFIG_HOME`, `[BIOS] SearchDirectory`), PCSX2
   (`-datapath`, `[Folders] Bios`), mGBA (`XDG_CONFIG_HOME`,
   `[ports.qt] gba.bios`… for files there are), Mednafen
   (`MEDNAFEN_HOME`, `filesys.path_firmware`), Flycast (XDG folders,
   `FLYCAST_BIOS_PATH`), Dolphin (`-u`; files linked into the user folder
   where it reads them, as it has no key) and PPSSPP (no BIOS). Each also
   gets the keys that keep its first-run wizard from opening or its
   settings from being reset (DuckStation's and PCSX2's wizard flags,
   PCSX2's `SettingsVersion`). The BIOS check and import use RetroBIOS's
   `standalone_path` for a standalone emulator where it gives one
   (Dolphin's `GC/<region>/IPL.bin`). Writers for INI and Mednafen's
   `key value` files are in `owned/formats.rs`; environment variables
   reach a Flatpak as `--env=`.
   *(Decided and built 2026-10-19: RPCS3, Cemu and xemu.)* They get
   romforge's own config like the others, but their game data stays where
   it is and romforge's config points at it (`launch/owned/gamedata.rs`,
   read from their source): RPCS3's `vfs.yml` devices at the user's own
   `dev_hdd0`, `dev_flash`… (their usual folder, or where their own
   `vfs.yml` moved them), its welcome dialog off; Cemu's `settings.xml`
   `<mlc_path>` at the user's MLC (installed titles, updates, DLC,
   saves), the file always written so "Getting started" doesn't open,
   `keys.txt` / `otp.bin` / `seeprom.bin` linked from `Bios/cemu/`;
   xemu's `xemu.toml` with `show_welcome = false`, the user's own
   `hdd_path` and `eeprom_path` (from their `xemu.toml`), else
   `Bios/xemu/`'s, and `bootrom_path` / `flashrom_path` from
   `Bios/xemu/`. PS3 firmware isn't a file to place: "Install into
   RPCS3" on the BIOS page (`firmware install-ps3 --apply`) runs RPCS3's own
   `--installfw … --headless` with romforge's config and checks the
   firmware landed (RPCS3 exits 0 even when it fails). Writers for TOML,
   flat YAML and Cemu's XML joined `owned/formats.rs`. RPCS3's Flatpak
   asks about being an unofficial build on every start (`gui_application.cpp`,
   whenever `FLATPAK_ID` is set; no setting). *(Owner's choice 2026-10-25.)*
   romforge prefers RPCS3's official AppImage (`official_appimage` in the
   launch table, found before the Flatpak) and downloads it on request
   from `RPCS3/rpcs3-binaries-linux` (`obtain/appimage.rs`, the release's
   SHA-256 checked); RPCS3's tab says why. Nothing is hidden from RPCS3.
   *(Built 2026-10-24: "move it in".)* `launch/owned/move_in.rs`: RPCS3's
   devices, Cemu's MLC, xemu's disk and EEPROM, the 3DS emulators' NAND
   and SD card (where `launch/owned/theirs.rs` finds them, the one place
   the config code reads too) moved into RomForge on request: a plan with
   sizes and free space (`rustix`), refused over files already there;
   every file copied and checked before any original moves to the trash
   (`data_moves`, `data_move_items`); a `.romforge-moved-in` marker makes
   the config use RomForge's copy; undo until the trash is emptied.
   Moving, undoing and "Import my existing setup" are refused while the
   emulator runs (`launch/running.rs`: `/proc`, by program, AppImage or
   Flatpak cgroup; started by romforge or not).
   *(Built 2026-10-19: "Import my existing setup".)* An emulator started
   from romforge's folder no longer sees its usual one, so Emulator
   Settings (each emulator's tab) and `emulator import-setup NAME
   --apply [--undo]` copy it across (`launch/owned/existing.rs`): the usual
   folders from each emulator's source, native and Flatpak
   (`~/.var/app/<id>/config|data`), caches and logs left behind. Files
   already in romforge's folder are kept, except the emulator's settings
   file, which becomes the base (romforge's keys go back in at the next
   start; the one replaced is kept beside it as `.romforge-before-import`).
   Journaled (migration 37); undo removes the copies and restores that
   file. RPCS3's devices and Cemu's MLC aren't copied (romforge points at
   them). RetroArch: its `retroarch.cfg` only, so its controller setup
   comes along and its autoconfig, assets and remaps are read where they
   are; its saves and states go to romforge's per-system folders (see
   step 6's leftover).
5. *Launch.* Before starting a core, check its required files. If they're
   missing, try the next core in the `cores` column whose files are
   complete (or that needs none, per its profile: an HLE BIOS), else say
   which file is missing and that the BIOS page takes it, and start
   nothing. `--dry-run` shows the check.
   *(Built 2026-10-25.)* `firmware/gate.rs`: the launch loop asks, for
   each core or emulator it would use, which required files it lacks
   (only those that decide readiness are hashed: no big optional ones);
   one lacking any is passed over with "<name>: no <file> (drop it on the
   BIOS page)", the error names them when nothing is left, and the
   started game carries what was passed over (`LaunchSpec::skipped`,
   `Playing::skipped`: the app's status line, `launch --dry-run`). No
   RomForge folder, no list or no profile: nothing is held back.
6. *BIOS found among games.* Loose BIOS files in scanned folders show as
   unknown today. Files matching RetroBIOS system files by size +
   SHA1/MD5 become "firmware for <system>" rows instead, with "Import to
   BIOS" (system files only: its arcade sets overlap MAME's DATs and its
   game-engine data is out of scope). The Redump BIOS DATs keep verifying
   where they cover.
   *(Built 2026-10-25.)* `firmware/index.rs`: `firmware_hashes`
   (migration 45) holds RetroBIOS's system files with a size and a SHA1
   or MD5, for non-arcade platforms, no BIOS zips; built from the list on
   download and when the BIOS page finds a newer one. An unknown file
   matching one is a `Firmware` row ("BIOS file", under Unidentified,
   with its platform and the file's name); "Import to BIOS…" on it and
   "From your library" on the BIOS page open the import plan
   (`firmware_in_library`).
   *(Built 2026-10-25, the leftover.)* "Import my existing setup" for
   RetroArch also brings its saves and states
   (`launch/owned/existing/saves.rs`): from the folders the user's
   `retroarch.cfg` names, flat or sorted by core or content folder, each
   into `Saves/<platform>/` or `States/<platform>/`, its platform from the
   library game it is named after, else from a core folder whose core runs
   one platform only; never over a file there, journaled for undo; one
   whose platform can't be told stays where it is (counted).

Not used: the `provenance/` catalog matches (No-Intro / Redump / TOSEC
already verify those files directly); the per-frontend pack layouts
other than RetroArch's (romforge launches RetroArch and standalone
emulators, whose BIOS folders come from their profiles in
`emulators.json`).

*Audit against a real BIOS folder (2026-11-23).* An import plan of a
16,700-file pack showed three faults, fixed (`firmware/known.rs`,
`import.rs`): (1) a file a profile lists without a hash took no dump as
accepted, so the usual GBA, GB/GBC, 32X, Saturn, FDS and Intellivision
BIOS files were only "name fits": such a file now borrows, as known
hashes, those other profiles give its name on its system (a match is
accepted, any other dump stays present); (2) a profile listing one file
several times (DOSBox's `MT32_CONTROL.ROM` nine times, blueMSX's files once
with and once without hashes) showed it as many lines, one accepted and
the rest wrong: repeats are now one file; (3) where two dropped files were
both accepted at one place, the first read won (`CM32LN_CONTROL.ROM` over
the real `CM32L_CONTROL.ROM`): a file of the place's own name now does.
*(Fixed 2026-12-16.)* A file whose name fits a hashless place and whose
contents RetroBIOS knows only under another name (melonDS's `bios7.bin`,
Flycast's `dc_boot.bin`, ProSystem's `7800 BIOS (U).rom`, Genesis Plus
GX's `bios_CD_U.bin`) was name-only. Known hashes now also follow
`aliases`, and a hashless file with a size takes, for a dump of its own
name only, the hashes of other names at that size on its system, except
names some profile lists beside it as another file and other regions'
(`firmware/known.rs`). Not tried on the real list or pack yet: the cloud
can't reach RetroBIOS. Still open: the label "hash unknown" also covers a
file whose hash is listed but differs.

*Second audit (2026-11-24, after 0.22.0).* The three fixes hold on the
same pack (1172 accepted, MT32 one line, `CM32L_CONTROL.ROM` wins). Two
more faults with name-only files, fixed (`firmware/fit.rs`, `import.rs`):
(1) one was offered for a place an accepted dropped file fills, and if
ticked could take it first (Cemu's Wii U `keys.txt` at Azahar's place
ahead of the accepted 3DS one; MAME's `disk.rom` and `kanji.rom` at
fMSX's): such a place is now "another dropped file goes there"; (2) one
was offered for every place of its name, whatever its folders said
(`GC/JAP/IPL.bin` for the EUR and USA places, Cemu's `otp.bin` for
Azahar's): its folders now narrow it to the emulator or sibling folder
they name. Still open as above.

## Emulator settings (milestone 21; decided 2026-10-19, built 2026-10-25)

romforge has full control of its own copy of each emulator's config
(milestone 18, 1.3: `RomForge/Emulators/config/<emulator>/`), so users
set up every emulator inside romforge instead of in each emulator's own
menus. The emulator's own config, used when it is started outside
romforge, is never touched. Milestone 20 uses this to set BIOS paths.

- *One table of emulators' config files* (like `headers.rs`): how to
  point the emulator at romforge's config folder (a flag, a portable
  marker, a Flatpak data path), its format (RetroArch
  `key = "value"` cfg, INI for DuckStation / PCSX2 / Dolphin, ...) and
  the settings romforge offers: BIOS and save folders, video (renderer,
  resolution scale, fullscreen), input, per-core options
  (`retroarch-core-options.cfg`), each with its type and allowed values.
- *Emulator Settings* (toolbar, next to Settings) to view and change
  them: a Global tab for every emulator at once, then a tab per installed
  emulator, each taking the global value unless it sets its own.
  *(Built 2026-10-19, first part.)* `emusettings.rs` holds the one table
  of settings (`SETTINGS`: key, label, kind, whether it can be global,
  default), stored as `emu.<global|emulator>.<key>` in `settings`. The
  dialog draws whatever the table holds. Today's rows are the ones
  romforge applies at launch: Fullscreen (global, overridable), Program
  (replaces 1.1's `emulator_paths`) and Extra arguments (per emulator).
  MAME's machine entries share MAME's tab (`shares`). CLI: `emulator
  settings`, `emulator set <global|emulator> KEY [VALUE]`. Not yet seen
  in the running app (checked by build and tests only). The settings
  written into romforge's config copies come with 1.3, as more rows:
  RetroArch's are in (see 1.3). A row lists the config keys it is
  written to per emulator; the global tab shows which installed
  emulators each one reaches.
- *Writing safely:* a new copy starts from the emulator's defaults
  (or, if the user asks, from a one-time read of their existing config).
  The file is parsed and rewritten keeping keys and comments romforge
  doesn't know, in order; the write is atomic (temp file + rename);
  every change is journaled with its old value, so one change or a whole
  batch can be undone. Not written while
  the emulator is running (it would overwrite on exit): romforge waits or
  says so.
- *Per game* where the emulator supports it (RetroArch per-game
  overrides, DuckStation game settings), from the game's detail panel.
- *Order* (decided 2026-10-19): RetroArch first (`retroarch.cfg`, core
  options, per-game overrides), then every mature, current emulator.
  "Mature and current" means a stable release, used for its system, and
  a release or steady commits in the last 12 months; checked when each
  one is started, and an emulator that stops qualifying keeps working
  but gets no new settings. Starting with the standalone emulators
  romforge already launches (milestones 5, 14, 17: DuckStation, PCSX2,
  Dolphin, PPSSPP, Flycast, mGBA, melonDS, xemu, RPCS3, Mednafen, Cemu,
  DOSBox Staging, DOSBox-X, ScummVM, MAME), then any other emulator that
  qualifies, added to the launch table and the config table together.
- *Exception: discontinued but well known* (decided 2026-10-19). An
  emulator no longer developed is still supported when it was widely
  used and the community still has its builds (yuzu, Ryujinx, Citra,
  ...). Its entries are pinned to its last release, which then never
  changes. romforge never downloads it (its official downloads are gone,
  and mirrors can't be trusted): it is only found where the user
  installed it (on `PATH`, Flatpak, AppImage, or a path set in
  Settings). Current emulators can be fetched from their own projects
  (milestone 18, 1.4); romforge never ships any.
- Each config format and key is checked against the emulator's source
  (pinned to a release), never written from memory.
- *Built 2026-10-25* (the owner chose: everything each emulator offers;
  per game now, RetroArch and DuckStation). Two layers:
  - *Curated settings* (`emusettings/table/`): each row lists its keys
    as `Key { emulator, file, key, format, words }`, `words` turning
    romforge's value into the emulator's (`Bool("True","False")`, a map,
    `Times(480)` for Flycast's resolution); a value an emulator lacks is
    not offered on its tab and, set globally, leaves its key out. Rows:
    renderer, internal resolution, VSync, show frame rate, aspect ratio,
    widescreen hack, screen layout, plus RetroArch's. Written at launch
    into the same file's write as romforge's own keys (`owned.rs`
    `with_settings`), never over one of romforge's. New writers: RPCS3's
    nested `config.yml`, Cemu's nested XML, Qt's `key\default=false`
    (Azahar, Lime3DS, Citra), each also taking keys out. DOSBox Staging,
    DOSBox-X, ScummVM and MAME now run from romforge's copy of their one
    file (their table `config` flags were never passed before), started
    from the user's own file when romforge has none (`existing::seed`),
    and importable.
  - *All settings* (`emusettings/raw.rs`): every key of romforge's
    copy, read back in each format (`formats/read.rs`), romforge's own
    keys locked with why; edits journaled in `config_edits` (migration
    44) with the old value, undo by batch, refused while the emulator
    runs; MAME's `-createconfig` on request (`launch::mame_write_defaults`).
  - *Per game* (`emusettings/per_game.rs`, `launch/owned/per_game.rs`):
    stored in `user_games` as `emu.<setting>`. RetroArch: romforge's
    `retroarch.cfg` sets `rgui_config_directory` to `config/` beside it;
    a game's override is `config/<corename>/<content name>.cfg`, the core
    name from the fetched core info, else `/usr/share/libretro/info`
    (no name: no override). DuckStation: `gamesettings/<serial>.ini`, the
    serial from the scanned disc's boot file. App: the Settings tab of a
    game; CLI `emulator game-settings`, `emulator config`.
  - *Checked on this machine* (2026-10-25, the eleven console emulators
    installed from Flathub into the owner's user Flatpak, each run once
    from a scratch folder and closed by process id; MAME, ScummVM,
    RetroArch native, DOSBox Staging and DOSBox-X from their system
    Flatpaks). Found: **Flatpak 1.18.2 sets the XDG folders over
    `--env=`**, so every Flatpak emulator romforge pointed at its config
    through `XDG_CONFIG_HOME` (DuckStation, PPSSPP, Flycast, mGBA,
    melonDS, the Citra line) had been using its own folder since
    milestone 18. romforge now starts a Flatpak's own command (from its
    `metadata`) through the runtime's `env` when it sets anything
    (`launch.rs` `command`); DuckStation then wrote its whole
    `settings.ini` into the scratch folder. Keys seen in the written files
    match the table (DuckStation, PCSX2, RPCS3, Azahar with its
    `key\default` pairs, mGBA's files, MAME, DOSBox Staging, DOSBox-X);
    Dolphin, xemu, ScummVM, Flycast and PPSSPP write only what was changed
    or on a clean exit (their key names were found in their programs);
    Cemu and melonDS wrote nothing before their first-run screens. RPCS3
    refuses to run from a config folder under `/tmp` (a RomForge folder
    there won't work with it). Added from
    the check: ScummVM's `stretch_mode` and 3D `renderer`, DOSBox-X's
    `default` output.
- *Official builds only* (the owner's rule, 2026-10-25): romforge uses
  and installs only each emulator's developers' own build.
  `KnownEmulator::flatpak_from` says where its Flatpak must come from:
  Flathub (verified there as published by its developers, checked on
  Flathub's API on 2026-10-25: DuckStation, PCSX2, PPSSPP, melonDS, xemu,
  Cemu, Azahar, Lime3DS, Citra, RetroArch, ScummVM, DOSBox Staging; and
  DOSBox-X, unverified but its own site's Linux download), its own
  repository (Dolphin: `flatpak.dolphin-emu.org/releases`; Flathub's is a
  community build), or nowhere (RPCS3, mGBA, Flycast, MAME). An installed
  Flatpak's origin is read from its `deploy` file and the installation's
  `repo/config` (`launch/flatpak.rs`); one from elsewhere is never
  started, and installing the official one replaces it (`--reinstall`).
  Official AppImages: RPCS3, mGBA (no SHA-256 published for 0.10.5: its
  size is checked), Flycast. Programs on `PATH` and ones set as
  **Program** stay the user's choice.
- *Fallbacks* (the owner's rule, 2026-10-25): an emulator whose
  developers make no Linux build falls back to the Linux build most used
  (`FlatpakFrom::Fallback`), after one on `PATH`, installable on request,
  and shown as not official (its tab, the install button and question).
  Checked 2026-10-25: MAME makes only Windows builds; Flathub's
  `org.mamedev.MAME` (1.09 million installs, 6,061 last month) is its
  fallback. Mednafen publishes source only and nothing of it is on
  Flathub but a separate front-end (Mednaffe): distribution packages,
  found on `PATH`, stay its only source. Every other emulator has an
  official Linux build.

## Nintendo Switch (milestone 22; decided 2026-10-19, built 2026-12-17)

**Built** (read in each emulator's source on 2026-12-17; GUIDE has the
detail):
- Title IDs from an NSP's or XCI's ticket names (`ident/nx.rs`).
- Play with **Eden**, **Citron**, **Ryujinx** (Ryubing 1.4.0's command
  line, which Ryujinx's last build also takes) and **yuzu** (discontinued),
  each in its RomForge data folder: the yuzu line by `XDG_*` (it has no
  data-folder flag) and a written `qt-config.ini`, Ryujinx by `-r`. Your
  own NAND is used where it is; Import setup copies your config and keys.
  No emulator reads NSZ or XCZ, so Play refuses them and says so.
- Keys and firmware on the BIOS page, told by their format (no hashes
  exist for them): `prod.keys`/`title.keys` by their lines, whatever the
  file is called; firmware as a folder or zip of 20 or more NCAs named by
  content ID with a `.cnmt.nca`. Placed where each emulator's launch
  links them in (yuzu line `keys/` and `nand/system/Contents/registered/`;
  Ryujinx `system/` and `bis/system/Contents/registered/<id>.nca/00`,
  checked in source), whatever RetroBIOS's list says; one firmware version
  per folder, never mixed. RetroBIOS's `<firmware>.zip` entries (install
  media) are not files and are left out.

**Not possible:** GameTDB's Switch list has 5-character IDs (no title
IDs) and no licence. No free Switch DAT was found. Names, metadata and
eShop art by title ID come from blawar/titledb instead (metadata sources
step 4, built 2026-12-17).

**Open:** the firmware version on the BIOS page (title
0100000000000809, encrypted: needs the user's keys); Ryujinx's own saves
are numbered folders, so the Saves page doesn't show them yet.

**Plan as decided:**

Switch is a system already (`nsp`, `xci`, no DATs, no emulator). It gets
launch, emulator settings (milestone 21) and its keys and firmware
through the BIOS page (milestone 20).

- *Which emulators.* Yuzu and Ryujinx stopped in 2024; their forks
  change fast, and Nintendo sent a DMCA notice covering about thirteen
  of them in February 2026. Checked in their source 2026-10-19:
  - **Eden** (yuzu fork, git.eden-emu.dev): alive, v0.2.1 (2026-06-01),
    commits daily; program `eden`, Flatpak `dev.eden_emu.eden`; `eden
    [-f] [-g] <file>`.
  - **Citron**: its old host is gone; github.com/citron-neo/emulator
    carries it on (release 2026-04-27, commits into October); program
    `citron`, `-f`, `-g <file>`, no Flatpak.
  - **Ryubing** (Ryujinx fork): its source host didn't answer; its
    Flathub app was taken down by a Nintendo DMCA notice on 2026-06-30.
    Command line and folders unverified.
  - **yuzu** (last: mainline-0-1734, 2024-03-04) and **Ryujinx** (last
    archived master 2024-09-15): `yuzu -f -g <file>`; `Ryujinx -f
    <file>`, `-r <dir>` for its data folder.
  - The yuzu family keeps its data in `./user` of the **working
    directory** on Linux (else `$XDG_DATA_HOME/<name>`), so romforge
    starts them in their RomForge data folder.

  Every
  fork that meets the milestone 21 rule, checked when this starts, plus
  yuzu's and Ryujinx's last releases under its discontinued exception.
  Each one's config, keys and NAND folders and command line are read
  from its own source, pinned to a release. They are entries in the
  launch and config tables like any emulator, so one that disappears is
  dropped without touching the rest.
- *Keys and firmware: supplied by the user, handled like every BIOS
  file.* Dropped on the BIOS page with anything else, recognized,
  shown in the plan and placed where each installed emulator needs them,
  copied, journaled and undoable as in milestone 20. The limits:
  romforge never downloads, links, ships or derives them, never points
  to a site that hosts them, and never decrypts anything (decryption is
  what Nintendo's case against yuzu was about), except to compress with
  the user's own keys (milestone 23, owner's choice 2026-10-19). So
  recognition reads only what is plain:
  - **Keys** (`prod.keys`, `title.keys`): by format, lines of
    `name = hex` with the known key names. There is no hash list for
    them (they are per console in part, and romforge keeps no key
    values or key hashes), so they show as "Switch keys, recognized by
    format", not "accepted". Placed in `RomForge/Bios/switch/keys/`
    and hard-linked into each emulator's keys folder inside its
    romforge-owned data folder (yuzu family: `keys/prod.keys`; Ryujinx
    family: `system/prod.keys`; checked in source).
  - **Firmware**: a folder or zip of `.nca` files with 32-hex names,
    recognized by that shape (an NCA's contents are encrypted).
    Kept in `RomForge/Bios/switch/firmware/` and placed as each
    emulator stores installed firmware in its NAND, inside its
    romforge-owned data folder (yuzu family: the
    files in `nand/system/Contents/registered/`; Ryujinx family:
    `bis/system/Contents/registered/`, checked in source; Ryujinx's
    `<name>.nca/00` nesting still to confirm). That is copying files, as their own "Install
    firmware" does, with no decryption.
  - The BIOS page shows Switch per emulator as keys yes/no and firmware
    yes/no, with the firmware version when the emulator reports it.
- *Games.* `nsp` and `xci` are hashed as today; they stay unidentified
  until a free Switch DAT source is found (No-Intro's public mirror and
  Redump: to check). Header ID reading is limited to fields stored
  unencrypted, never anything that needs a key. Search and "identified
  by you" work as for any system.
- *Launch:* the fork's command line for one game, fullscreen; a game
  folder with updates and DLC is left to the fork (each installs them
  into its NAND).

## Native compression (milestone 23; decided 2026-10-19, parts built 2026-10-24, Wii RVZ 2026-12-16)

**Built:**
- **RVZ for Wii** (part 1, 2026-12-16): `rvz/wii/` (layout, hashes,
  writer), `rvz/read/wii.rs`, `keys.rs`. Partitions decrypted with the
  user's Wii common key (`common-key.bin` or BootMii's `keys.bin` in
  `Bios/`, or Dolphin's `Wii/keys.bin`), stored without hashes; the hash
  tree is made again per 2 MiB and what differs on the disc kept as
  exceptions. Reading back needs no key (`part_key`), so the scan now
  verifies Wii RVZs too. Convert and Cleanup offer Wii `.iso` images,
  also inside a zip or 7z (the gap that kept such a game from playing);
  without the key they list it as waiting for one. Checked both ways
  against nod 2.0.0-alpha.9 (MIT), not yet Dolphin or a real disc.
- **Z3DS** (part 3): `z3ds/write.rs`, Azahar 2126.2's layout (header,
  metadata items, seekable zstd at level 3 in 256 KiB frames, 32 MiB for
  a CIA). Decrypted files only (`ident::z3ds_form`: NCCH NoCrypto, a CIA's
  TMD content type). The reader now walks every frame (it read only the
  first before) and skips the seek table.
- **WUA from decrypted title folders** (part 4): `wua/write.rs`,
  ZArchive's layout, checked both ways against ZArchive's own tool. A
  folder holding a name of 128 bytes or more stays a folder, and the plan
  says which file (ZArchive's reader, and Cemu's, misread such names; Cemu
  reads them from a folder). The reader gained streaming files and a fix for the
  root's unnamed entry.
- **RVZ for GameCube** (part 1, GameCube only): `rvz/` (format, reader,
  writer, `gc.rs` layout from the header and FST, `junk.rs`). The
  padding's seed is solved as GF(2) equations (two seed bits never reach
  the output); from a block's start a precomputed inverse makes it a
  parity per bit. 256 MiB of padding packs in about 0.4 s. A GameCube RVZ
  is scanned as its image, so it verifies. Not yet checked against
  Dolphin itself (no Dolphin here, and the independent `nodtool` wasn't
  installed): to try with a real disc.
- Convert and Rename & Cleanup choose them (`cleanup/plan/native.rs`)
  and write them (`cleanup/compress.rs`); `zstd` (BSD, libzstd built
  from source like the bundled SQLite, so no new build tool) compresses,
  `ruzstd` reads. `cargo deny`: licences, bans and sources pass; its
  advisories fail only on Tauri's unmaintained GTK 3 and zbus crates, as
  before (CI skips them).

- **NSZ / XCZ** (part 2, built 2026-12-16): `nx/` reads PFS0 and HFS0
  (`pfs.rs`), the user's key files by their shape (`keys.rs`), an NCA's
  header with `header_key` (`nca.rs`: AES-XTS with Nintendo's big-endian
  tweak, `aes` 0.8 from RustCrypto, already in the tree through
  `rarchive`; checked against IEEE 1619's first vector), and writes
  nsz's NCZ (`ncz.rs`: the first 0x4000 bytes as they are, `NCZSECTN`
  and its 0x40-byte sections with plain gaps filled in, then 1 MiB zstd
  blocks in `NCZBLOCK` form, so a reader can seek). An NSP's program and
  public-data NCAs become NCZs, the rest stays (`nsz.rs`); an XCI keeps
  everything before its root HFS0, its partitions in order, `secure`
  rebuilt the same way and the root's length and hash set in the card
  header (`xcz.rs`). Every NCA a game would compress is checked first,
  so a game is never half done; the read-back encrypts each NCZ again and
  compares SHA-256 with the original NCA. **Then not offered** (owner's
  choice, 2026-12-17): no Switch emulator opens NSZ, XCZ or NCZ (Eden
  v0.2.1, Citron, yuzu, Ryujinx, Ryubing 1.4.0, read in their source), so
  Convert never makes them and instead unpacks an NSZ or XCZ it finds
  back to an NSP or XCI, which needs no keys (the NCZ holds its sections'
  keys); each NCA must hash to its content ID. The writer stays in `nx/`
  (the tests make their NSZs with it). Tested on made-up NCAs
  (`tests/cleanup_switch.rs`); not yet run on a real game.

**Open:** WUD / WUX → WUA, *parked*
(owner's choice 2026-12-16) until a WUD or WUX and Cemu keys exist to test
with: no published spec covers a Wii U disc's partition table or content
encryption (wiiubrew documents only the FST), and the tools that read
them (wudecrypt, JWUDTool, wux-rs, Cemu) are AGPL, GPL or MPL; the Korean common key for Wii (no file name for it
is read yet); checking a Wii RVZ with Dolphin and a real disc.

**As decided:**

Every large format whose emulators load a compressed form gets a writer
in the core, like CHD today (the `chd` crate's encoder): no chdman,
DolphinTool, nsz or other program, nothing for the user to download
(rule 7). A new romforge-only format is not made: emulators couldn't
load it, and each system's own format already compresses best. The
same guardrails as CHD: stream to stream, the new file read back and
re-hashed against the DAT before the original goes to the trash,
journaled for undo, and offered by Convert and by Cleanup for the
platforms whose emulators read it (as `chd` is today).

Each writer is written from its published spec, never ported from GPL
code (rule 9: Dolphin and Azahar are GPL); MIT-licensed reference code
(ZArchive, nsz) may be read and ported. Compression: the `zstd` crate
(MIT/Apache).

**Decryption only to compress** (owner's choice 2026-10-19; milestone
22's never-decrypt rule otherwise holds). Some formats only compress
well, or only exist, after decryption: Wii partitions in RVZ, NSZ /
XCZ, and WUD / WUX to WUA. For those three, and nothing else:
- keys come only from the user, dropped on the BIOS page (milestone 20);
  romforge never ships, downloads, links or derives a key, and keeps
  no key values or hashes in its code or data;
- a key is right when the data it decrypts passes the format's own
  check (Wii: the partition's hash tree; Switch: the NCA header's
  magic; Wii U: the TMD's content hashes); otherwise the game is
  reported and left alone, never written half done;
- decrypted bytes exist only in memory and inside the new compressed
  file, never as a loose decrypted file on disk;
- scanning, identification, launch and the BIOS page stay without
  decryption: a game that isn't converted is never decrypted;
- without the keys, Convert still offers what needs none, and says
  which key a game is waiting for.

In this order:

1. **RVZ** (GameCube, Wii), from Dolphin's `docs/WiaAndRvz.md`. Header
   with the ISO size and the disc's first 0x80 bytes (already read, 12.9),
   then groups compressed with zstd, and RVZ's packing of Nintendo's
   junk padding (a PRNG the reader re-creates, so it costs almost
   nothing). GameCube discs are unencrypted: the whole disc goes in
   raw data entries, no key needed. Wii partitions are encrypted; they
   are stored as Dolphin does, decrypted with hashes stripped
   (`wia_part_t`), using the Wii common key the user supplies. Without
   it, Wii discs aren't offered (raw entries would barely shrink).
   Convert and Cleanup then stop skipping GameCube and Wii.
   The re-hash reads the new RVZ back in full, re-creating hashes and
   re-encrypting Wii partitions, and hashes the ISO it gives against the
   DAT. The same reader lets the scan verify RVZs the user already has
   (today *Likely: compressed image*, 12.9); a Wii one needs the common
   key, since reading it back means re-encrypting, not decrypting.
2. **NSZ / XCZ** (Switch, after milestone 22), from nsz's
   `docs/formats.md` (MIT). An NCZ keeps the NCA's first 0x4000 bytes,
   then a table of sections (offset, size, crypto type, key, counter)
   and a zstd stream of the *decrypted* sections. Writing it decrypts
   with the user's `prod.keys` (header key, key area keys) and the
   title key from the game's ticket or `title.keys`. The re-hash
   re-encrypts each NCZ back into its NCA and checks it against the
   original NCA's hash (an NCA's name is the start of its SHA-256), so a
   converted game is provably byte-identical. An XCZ is an XCI whose
   NCAs became NCZs (the XCI's HFS0 partitions rebuilt around them).
   AES-CTR and AES-XTS from the RustCrypto crates (MIT/Apache).
3. **Z3DS** (3DS: `.zcci`, `.zcia`, `.zcxi`, `.z3dsx`), with milestone 24.
   Azahar's format (added in Azahar 2123): the ROM in seekable zstd
   (frames plus a seek table in a final skippable frame, zstd's
   `contrib/seekable_format`). Its header is read from Azahar's source,
   pinned to a release. It compresses the file's bytes as they are, so
   nothing is decrypted; encrypted dumps shrink little, decrypted ones
   by about a third to a half.
4. **WUA** (Wii U), with milestone 25. Cemu's ZArchive (MIT-0): zstd in
   64 KiB blocks with random access, one folder per title named
   `<16-hex title ID>_v<version>`, holding game, update and DLC
   together. It stores decrypted files. From a folder that is already
   decrypted (`code/`, `content/`, `meta/`) it needs no key. From a
   WUD / WUX it decrypts the game partition with the disc key from the
   user's Cemu `keys.txt` (and the Wii U common key, also the user's),
   checks each content against the TMD's hash, and packs the files.
   The re-hash compares each file in the new WUA with the same file
   read from the source. A WUA can't be turned back into the WUD, so
   undo is the original kept in the trash, and the plan says so.

Not planned: PS3 and Xbox 360 (RPCS3 and Xenia load no compressed
image), original Xbox (xiso trims, it doesn't compress), CSO / ZSO
writing (CHD covers PSP and PS2).

## Nintendo 3DS (milestone 24; decided 2026-10-19, built 2026-10-24)

**Built** (checked against Azahar 2126.2's source and 3dbrew):
- Azahar in the launch table (`azahar`, `azahar-qt`, Flathub
  `org.azahar_emu.Azahar`, the `azahar_libretro` core), `-f` full
  screen; its config (`launch/owned/azahar.rs`): XDG folders in
  romforge's config, `Bios/azahar/sysdata/` linked in, `[Data Storage]`
  custom NAND and SD card on the user's own Azahar/Citra/Lime3DS data,
  else `Saves/Nintendo 3DS/`; first start and update check off.
- A CIA is refused by Play until installed (Azahar has no CIA loader; it
  installs one). *(Built 2026-12-16.)* **Install into Azahar** (`-i`,
  `launch/cia.rs`, checked against Azahar 2126.2's `citra_qt.cpp` and
  `am.cpp`): Azahar's installer run with romforge's config, so the title
  lands on the SD card that config names; its exit code (`InstallStatus`
  + 2) said in words; then Play on the CIA starts the installed content 0
  (the TMD's title ID and content ID, `ident::cia_title`). In the CIA's
  details and `emulator install-cia`. Tried with a stand-in Azahar only:
  a real install is open (owner).
- Encrypted games (added 2026-10-24): Azahar removed them (dc1ebb63,
  2025-02-27), so its discontinued predecessors come in under the
  exception above: Lime3DS 2119.1 (`lime3ds`, Flatpak
  `io.github.lime3ds.Lime3DS`, read from lime3ds-archive) and Citra's last
  build (`citra-qt -f -g`, read from citra-mirror/citra), never installed
  by romforge (`discontinued` in the launch table) and passed over for
  Z3DS (`cannot_open`); RetroArch's `citra` core (libretro/citra, built
  nightly) after `azahar`. Their config is Azahar's (`azahar.rs`, one
  table of the three), each reading only its own and older lines' data.
  Both cores keep their system folder in `<saves>/Azahar|Citra/`, so
  `Bios/RetroArch/Azahar|Citra/` is linked in there. Citra's standalone
  uses RetroBIOS's `lime3ds` profile (its `citra` one is the core's).
- `3dsx` and the Z3DS extensions; Z3DS hashed as the file inside
  (`z3ds.rs`, `ruzstd`, MIT); the `(Digital)` No-Intro DATs.
- IDs (`ident/ctr.rs`): the product code from a CCI's first NCCH, a
  CXI, a CIA's first content (when not encrypted), and through Z3DS.
- GameTDB 3DS: cover, full cover, cartridge, by the product code's
  game code.

**Open:** a real Install into Azahar with a real CIA (owner); a
decrypted-dump DAT if one turns up. (Z3DS writing was built with
milestone 23.)

**As decided:**

3DS is a system already (`3ds`, `cia`, `cci`, `cxi`; No-Intro DATs,
"Nintendo 3DS" and "New Nintendo 3DS") but has no emulator, no ID
reading, and no compressed format. It gets:

- *Emulator.* Azahar (Citra's successor, current releases) through the
  launch and config tables and milestone 21's rule; Citra's last release
  under the discontinued exception. Command line, config folder and
  key file location read from Azahar's source, pinned to a release.
- *Formats.* Add `3dsx` and the Z3DS extensions (`zcci`, `zcia`,
  `zcxi`, `z3dsx`) to the systems table; a Z3DS file is hashed as the
  ROM inside it (streaming zstd), so it matches the DAT like a zip
  member.
- *ID reading* (`ident.rs`), from plain header fields only: a CCI's
  NCSD header (magic `NCSD` at 0x100) and the NCCH partition's product
  code (`CTR-P-XXXX`) and program ID. Offsets checked against 3dbrew
  before building. CIA: the TMD's title ID. The product code joins
  No-Intro serials like other cartridges.
- *BIOS page* (milestone 20): Azahar's system files and `aes_keys.txt`
  recognized by format only, placed like Switch keys; never
  downloaded, linked or derived.
- *Compression:* Z3DS (milestone 23, 3).

## Wii U (milestone 25; decided 2026-10-19, built 2026-10-24)

**Built** (checked against Cemu 2.6's and ZArchive's source):
- Formats: `wua`, `wuhb` and `tmd` (an eShop download's `title.tmd`)
  beside `wud`, `wux`, `rpx`; a decrypted folder is its `code/*.rpx`,
  which Cemu starts the folder from (`-g`, as every form). Organize and
  cleanup leave title folders whole (`ident::wup::in_title_folder`); Wii
  U stays one file per game otherwise (not `Folders::Kept`, which would
  make a `.wua`'s folder the game).
- IDs (`ident/wup.rs`): a WUD's product code at 0 (magic at 0x10000), a
  WUX's first sector through its index, a WUA's base title `meta.xml`
  (`wua.rs`, the ZArchive reader), a folder's `meta/meta.xml` beside the
  `.rpx`. The serial is `ARPE01` (game code + maker) when `meta.xml`
  gives the maker, else `ARPE`; Search compares the game code, as for
  GameCube and Wii.
- DATs: No-Intro's "Wii U (Digital)" (eShop CDN files; `title.tmd`
  matches its `tmd.<version>`); libretro's `dat/Nintendo - Wii U.dat`
  (GameTDB's names and codes, no hashes) as a serial list
  (`System::serial_dats`, `Source::SerialDat`), kept apart from the
  `metadat/serial` lists.
- GameTDB Wii U: cover, full cover, 3D box, disc, with a 6-character ID.

**Open:** WUA writing (milestone 23, 4); eShop downloads' `.app` and
`.h3` files (the DAT lists some; hashing them would list hundreds of
files per game); a disc DAT, if Redump publishes one.

**As decided:**

Wii U is a system already (`wud`, `wux`, `rpx`, Cemu in the launch
table, no DATs). It gets:

- *Emulator.* Cemu through the config table and milestone 21's rule;
  its command line (`-g <file> -f`, unverified) and portable folder read
  from its source, pinned to a release.
- *Formats.* Add `wua` to the systems table, and decrypted game folders
  (`code/`, `content/`, `meta/`) as folder games like DOS ones. A WUA is
  read with ZArchive's layout: its title folders give the title ID and
  version without decompressing everything.
- *Identification.* No free Wii U DAT known (Redump's: to check). ID
  reading from plain fields: the WUD's product code (`WUP-P-XXXX`) at the
  start of the disc, a WUX's header (magic `WUX0`), and `meta/meta.xml`
  in folders and WUAs (title ID, product code, names). Offsets checked
  before building. Search and "identified by you" as for any system.
- *BIOS page:* Cemu's `keys.txt` (disc keys) and the Wii U common key
  recognized by format only, placed in Cemu's romforge-owned folder;
  never downloaded or derived. Used by romforge itself only to compress.
- *Compression:* WUA from decrypted folders, and from WUD / WUX with
  the user's keys (milestone 23, 4).

## Manuals (milestone 26; researched and decided 2026-10-19; built 2026-10-20)

A game's manual, read in a Manual tab next to Details or in a window of
its own. Neither downloaded database has manuals (LaunchBox's 33 image
types have none; OpenVGDB only links GameFAQs). Manuals are copyrighted
scans, so they are treated like rule 10's unlicensed data: fetched or
added by the user, never shipped, never in git or fixtures.

Sources, in this order:

1. *Your own files.* A PDF dropped on the Manual tab belongs to that
   game (like BIOS import). "Import my existing setup" also reads ES-DE's
   `downloaded_media/<system>/manuals/<ROM name>.pdf` and LaunchBox's
   `Manuals/<Platform>/`, matched to games the way their art is.
2. *Vimm's Lair Manual Project* (about 6,200 manuals, 28 systems), found
   through Hasheous: `GET hasheous.org/api/v1/Lookup/ByHash/sha1/<sha1>`
   needs no key or account (tried: Super Mario World (USA) gives the
   attribute `VIMMManualId` 4770). The match is by hash, so house rule 8
   holds. The id is stored per game; Enrich asks once per game, requests
   1 s apart.
   - **Download, only on a click.** The tab's "Download manual (Vimm's
     Lair)" button fetches `https://dl.vimm.net/?manualId=<id>&category=pdf&destDPI=<dpi>`
     (the fields of the page's own form), DPI picked in the tab (default
     100; clamped to that manual's `ValidateForm` max — often 100, some
     640). One manual per click, never in bulk or from Enrich:
     `dl.vimm.net/robots.txt` disallows bulk bots. The request uses a
     browser User-Agent and a Referer of their page (their endpoint
     rejects romforge's own UA with HTTP 400). If their FPDF builder
     fails, romforge builds a PDF from their `image.php` page JPEGs;
     if that also fails, the user downloads from their page and drops
     it on the Manual tab.
   - **Fallback: the page in a romforge window.** If the direct download
     fails or is not a PDF, `vimm.net/manual/<id>` opens in a separate
     webview (Tauri's `on_navigation` and `on_download`, both in tauri
     2.12 / wry 0.57 on WebKitGTK). That window has no capability (no
     romforge commands, no files); it may load only `vimm.net` and
     `dl.vimm.net`, other links go to the browser; the user clicks the
     page's own Download pdf. Only downloads from `dl.vimm.net` are kept.
   - **Either way:** saved into staging, kept only if it starts with
     `%PDF`, moved to `Media/<System>/manual/<Title>.pdf`, and recorded
     with source "Vimm's Lair, downloaded by you".
3. *ScreenScraper* (tier 2, with keys): media type `manuel` (PDF, by
   region) from the `jeuInfos` call romforge already makes, by ROM hash.
   Fetched by Enrich only when nothing above gave one, at most one per
   game (ES-DE scrapes manuals the same way).

*Revised 2026-10-20 (owner: "investigate these resources instead of
Vimm"):* archive.org comes first now, Vimm third. Looked at:
- **retrokit-manuals** (archive.org): 46 systems, one zip per system,
  each PDF named `<No-Intro parent title> (<languages>).pdf`, already
  OCR'd. archive.org lists a zip's members as a page and serves one
  member alone, so no whole zip is downloaded.
- **Kirkland's Manual Labor** (videogamemanual.com, mirrored on
  archive.org): one item per manual, titled with the exact No-Intro name;
  archive.org's search API (made for programs) finds it by that name.
  videogamemanual.com's own pages are hand-made per system, so they're
  not read; a link opens the site.
- **GamesDatabase.org:** its terms forbid automated access, so only a
  link. **Scraping-Manual-Assistant** (MIT, last changed 2019) only
  drives a real browser (Selenium) over GamesDatabase.org, so neither
  its approach nor its code is used (rule 7, and that site's terms).

Where it lives:

- `Media/<System>/manual/<Title>.pdf`, with its source in `game_meta`.
  Cleanup puts it in the archive's `romforge/` folder (rule 7), or the
  sidecar folder for CHDs.
- Served by the `art://` scheme (`.pdf` added, same roots check). The CSP
  gains `connect-src art:` and `worker-src 'self' blob:` for pdf.js.

The reader:

- *pdf.js* (`pdfjs-dist` 6.x, Apache-2.0), drawing pages on a canvas, the
  same on every system (no reliance on WebKitGTK's own PDF view).
- *Leafing through:* one page or a two-page spread, arrow keys and
  Page Up/Down, a strip of page thumbnails, zoom, fit to width or height.
  Pages render as they are reached, so a 60 MB scan stays quick. Each
  game remembers its last page.
- *Pop-out:* a `WebviewWindow` labelled `manual-<id>` opens the same
  reader alone, so the manual can stay open beside the game. It needs
  `core:webview:allow-create-webview-window`, and a capability listing
  the `manual-*` windows (art scheme only, no other commands).
- *Tab:* "Manual" right after "Details". With no manual: the Vimm button
  (when Hasheous gave an id) and a drop zone. Components `ManualTab`,
  `ManualReader` and `PageStrip`, each under 400 lines (rule 11).
- CLI: `manual show|add|download|remove <game>`, all logic in the core.

*(Built 2026-10-20, first part.)* `manual.rs`, `library/manuals.rs`,
app `manual.rs`, `ManualTab`, `ManualReader`, `PageStrip`:
- **Kept** in a `manuals` table (migration 39) by system key and title:
  path, source, Vimm id, whether Hasheous was asked, last page. Files at
  `<Media>/<System>/manual/<Title>.pdf` (the art cache's `art/` without a
  RomForge folder). A PDF must start with `%PDF`; adding copies it.
- **Hasheous** asked once per game, by each of its files' SHA1, when the
  Manual tab first opens on a game without a manual (not from Enrich);
  the answer, even none, is kept. Checked 2026-10-20: Super Mario World
  (USA) gives `VIMMManualId` 4770.
- **Vimm's Lair** download only on the button (DPI 50 / 100 / 200 / 300,
  clamped to the page's max), browser User-Agent + Referer; PDF form
  first, else JPEG pages assembled into a PDF. Else the tab says to
  download from their page and drop it on the tab.
- **Reader:** pdf.js 6.4.299 (Apache-2.0), loaded only when a manual is
  opened (the main bundle stays as it was); one page or a spread (cover
  alone, then pairs), fit width or whole page, zoom 50–400%, arrows /
  Page Up/Down / Home / End, a lazily drawn thumbnail strip, the page
  remembered. `art://` serves `.pdf`; the CSP gained `connect-src art:`
  and `worker-src 'self' blob:`. Tried in a dev preview with a generated
  PDF.
- **Reader tools** (owner's request, built 2026-10-20): a page box; search
  (`manualSearch.js`: each page's text from pdf.js, kept per document;
  the pages with a match listed with a snippet, ↑/↓ between them, the
  matching text marked on the page); highlights (pdf.js's text layer over
  each page, `PageView.svelte`: select text, pick one of four colours,
  add a note if wanted); area notes ("Area" mode: drag a box over a
  picture or part of a page, write a note); and the collection
  (`ReaderSide.svelte`: every highlight and note by page, jump, edit the
  note or colour, delete). Marks in `manual_marks` (migration 40), placed
  as fractions of the page so they hold at any zoom. A scan with no text
  layer can't be searched or highlighted (the panel says so); area notes
  work on any page. Tried in a dev preview with a hand-made PDF with text: search,
  a highlight with a note, an area note and the collection all worked;
  a drag that starts in blank space beside the text doesn't select there
  (it does from the text), to check in the app's WebKitGTK.
- **OCR** (owner's request, built 2026-10-20): tesseract.js 7.0.0 and
  tesseract.js-core 7.0.0 (Apache-2.0; their dependencies MIT / Apache)
  recognise a scanned page in the app (`ocr.js`): the page drawn
  unrotated at about 2000 px, Tesseract's own page layout, words below
  55% confidence left out. The words, with their boxes as fractions of
  the page, go into `manual_ocr` (migration 41, by page and language;
  cleared when the manual is replaced or removed), so a page is read once.
  They become a pdf.js text layer, so selecting, highlighting and search
  work as on a PDF with text. The OCR button appears when a shown page
  has no text; with it on, each page is read as it's shown. Search lists
  the scanned pages not read yet and offers to read them all, one at a
  time, with Stop. Language files come from tessdata_fast (Apache-2.0),
  13 languages offered, downloaded when first used into the cache's
  `ocr/` folder, served by `art://`; the worker and engine are the app's
  own files, never a CDN. The CSP gained `script-src 'self'
  'wasm-unsafe-eval'`. Tried in a dev preview on a noisy, skewed scan:
  every word right, the text layer on the printed words, search,
  highlight. Not yet tried in the app's WebKitGTK.
- **archive.org manuals** (built 2026-10-20, `manual/sources.rs`): the
  Manual tab looks up the game by name when it has no manual and lists
  what it finds, best first: retrokit-manuals in the game's language,
  Kirkland's scan, retrokit's other languages. Each has a Download button,
  and only `archive.org/download/` URLs are fetched. A system's retrokit
  folders are in the systems table (`manuals`); a folder's listing is
  cached for a month. Matching is by the name without tags (letters and
  digits only), or the DAT parent's name when the DAT has one. Kirkland's
  scan is matched by the name cut after its region. Vimm's Lair stays as
  the third way. With nothing found, links open archive.org's search,
  VideoGameManual.com and GamesDatabase.org. CLI: `manual find|get`. Tried
  live: Donkey Kong Country (USA) (Rev 2) and A Link to the Past (USA)
  found on both; Dragon Quest III (Japan) found the Japanese one;
  Castlevania - Bloodlines (USA) found nothing. retrokit files it under
  its European parent, and libretro's No-Intro DATs carry no parent
  names (0 of the library's 1,087,131 games).
- **Audit** (owner's request, 2026-12-16; tried in a dev preview with a
  text PDF and a 75 dpi scan, the details pane at 1280x800 and 1920x1080,
  light and dark): text could not be selected at all (the text layer's
  spans lacked pdf.js's `z-index: 1`, so the selecting cover sat over
  them); pages zoomed past the view were cut off on the left and top
  (centred by flex, now by auto margins); scans were drawn blocky, since
  pdf.js turns smoothing off for enlarged pictures (`smooth()` in
  `ocr.js` keeps it on, high quality, for the page and for OCR); the
  canvas is capped at 2^25 pixels, as pdf.js's viewer. A new page opens
  at its top, and a redraw (the panel opened, a zoom) keeps the place.
  The bar is grouped and its either-or choices segmented as the
  library's views. Notes: the selection shows while its note is written,
  the box takes focus (Escape, Ctrl+Enter), stays in view, and clips its
  boxes to the page; a pin can be clicked in Area mode; deleting a mark
  with a note asks; the collection keeps a note being edited when it
  reloads and fits a narrow pane. The empty tab is centred as the other
  tabs.
- **Not yet:** the pop-out window, ScreenScraper manuals, reading ES-DE's
  and LaunchBox's manual folders in "Import my existing setup", Cleanup
  putting the manual in the archive's `romforge/` folder, pad control of
  the reader.

## Jobs, progress and parallel work (2026-10-21, built)

- **Core:** `job.rs` (`Cancel`, a stop flag checked at safe points;
  `Step`, done of total) and `parallel.rs` (`threads`, `stream`,
  `map_ordered`: workers never touch the database; results come back to
  the thread that owns it, in order). Scan reports its files and their
  size on disk before reading any (`Visit::Planned`, `UnitDone`); a
  stopped scan rolls back. Enrich fetches up to four games at once (each
  game's sources in rule 10's order, a system's first game alone so a
  host that says "slow down" says it once; Wikidata stays serial) and
  reports `EnrichEvent::Progress`. Cleanup and Convert write zips and
  CHDs on the Settings `threads`, a chunk at a time, journaled in plan
  order; stopped, the finished games stay journaled and their originals
  go to the trash (`stopped`). Download all DATs fetches one-file DATs on
  several threads and imports in order. `fetch::watching` shows a
  thread's downloads (bytes) and stops them. Opening the library writes
  nothing when it is up to date, so a second connection never waits for
  a running scan.
- **App:** `jobs.rs` (`job-progress` events, `job_cancel`), a queue in
  `jobs.svelte.js`, the footer bar (`JobsBar`) and the queue dialog
  (`JobsDialog`). Tried on a scratch library: Enrich then Refresh queued,
  Remove, Stop mid-Enrich, Refresh starting on its own.
- *(Fixed 2026-12-07:)* a scan's bar moves inside one CHD, hunk by hunk
  (`Visit::Reading`), and Cleanup & rename compresses a CHD's hunks on
  several threads (`cleanup/chd/hunks.rs`). The DAT download's parallel path has
  an offline test (`tests/dat_download.rs`): it takes its sources as a
  list (`download_sources_with`), so the test hands it URLs on a
  stand-in server. Quick edits (Forget, choosing art, favourites,
  settings) run on their own connection (`db.rs` `edit()`), so a long job
  no longer holds them up; beside a scan, refresh or DAT import, which
  hold SQLite's write lock, they queue behind it (`busy:`). Moving the
  RomForge folder waits for every job, as it must.

## Refresh updates its lists (2026-10-21, built)

- `library/lists.rs`: `update_lists` (ScummVM's list when `scummvm
  --version` differs from the one that made it, or it is missing, else
  `--detect` for folders never asked; libretro's ScummVM names and the
  online lists of systems in use once older than `list_age_days`; MAME's
  DAT when `mame -version` differs from the imported one, only with an
  Arcade DAT or a folder scanned for Arcade) and `refresh_with_lists`
  (lists, rescan, then the lists of systems first seen). Stamps are
  `settings` rows (`list:scummvm`, `list:scummvm-roots`,
  `list:scummvm-titles`, `list:checked:<system>`).
- Scans find ScummVM games first (`scummvm::games_under`) and pass over
  them whole (`Visit::InGame`, `ScanReport::in_games`); Scan folder's
  dry run reads the library's own list.
- *(Fixed 2026-12-07:)* online lists are checked with the hacks and
  homebrew DATs of a system that has one in (downloaded once by asking
  for them; `lists::has_extras`), never adding them unasked. A file named by hand inside what turns out to be
  a ScummVM game gives the game that name (by hand), unless ScummVM's
  list or `--detect` names it (`scummvm::names_inside`, `carry_names`).

## Enrich: more from every source (2026-10-23)

A review of Enrich against what its sources send, plus a search for new
sources (licences and keys checked against house rule 10).

**Step 1 (built 2026-10-23).**
- **One rule for which source keeps a field** (`enrich/fields.rs`): libretro,
  then Wikidata/Wikipedia, ScreenScraper, IGDB, OpenVGDB, LaunchBox.
  Every value is stored with its source.
- **libretro:**
  - every metadata file it has: ESRB, serial, origin, rumble, analog, Edge and Famitsu;
  - its `Named_Logos`;
  - another version's thumbnail, in Preferred regions' order, when the game's own is missing.
- **Wikidata:** age ratings (PEGI, ESRB, CERO, USK), release dates by region
  with their precision, and the original title.
- **Wikipedia's summaries** of the article Wikidata links, in a new
  "Descriptions in" setting (else English), credited with CC BY-SA 4.0
  and the link.
- **ScreenScraper:** keeps its text (synopsis in that language, ratings,
  players, dates, genres) and more pictures (whole cover, cartridge or
  disc, marquee), in the game's region, then Preferred regions.
- **IGDB:** summary and genres, a year check for same-named games, images
  up to 1080 px (`t_1080p`).
- **SteamGridDB:** plain styles first, largest first.
- **LaunchBox:** full cover, cartridge or disc, and marquee pictures.
- **Re-asking:** sources asked before `ASK_AGAIN_SINCE` are asked once more,
  so existing libraries get the new fields and kinds.

**Step 2 (built 2026-10-24).** Terms read by hand first:
- **Arcade Database** (adb.arcadeitalia.net, release 6): one `query_mame`
  per set, one connection at a time (`fetch`'s per-host lock): snap,
  title, marquee, flyer, cabinet, genre, players, year, manufacturer,
  series, and arcade-history.com's history with its copyright line.
  Credited "Scraping using Arcade Database by motoschifo". Its manual
  (`query_mame_media`) is asked only when the Manual tab opens.
- **GameTDB**, by the header's game ID (GameCube, Wii, DS): cover,
  full cover, 3D box, disc or cartridge, region from the ID. Its FAQ
  allows use in software with a link to it.
- Both are free and keyless, asked before libretro's thumbnails.
- **Video snaps** (Settings, off by default): the Arcade Database's, else
  ScreenScraper's normalized clip; streamed to `Media/<System>/video/`,
  played from a Blob in Details and on the fullscreen game page.
- **ScreenScraper's `manuel`** is offered in the Manual tab.

**Open:**
- Telling both projects about romforge: the owner sends it.
- Switch serials: not from GameTDB (no title IDs, no licence, milestone
  22); blawar/titledb's names by title ID since 2026-12-17 (metadata
  sources step 4); 3DS's came with milestone 24.
  *(Wii U, 2026-12-16:)* a disc's header has no maker code and GameTDB
  needs it: the serial list's one ID for the title fills it
  (`artsources::wiiu_id`).

**Built 2026-12-22** (GUIDE, Metadata and art): the pictures in a game's
own file, before every source, and xlenore's PlayStation covers by
serial, after the keyed sources. RetroArch's own art downloads are the
same thumbnails romforge fetches, tied to its playlists: nothing to share.

**Maybe:**
- ZXInfo (Spectrum) and OpenRetro (Amiga): keyless, terms to be read;
- RetroAchievements (free account and key, by hash);
- ZXDB for the Spectrum (ODbL, a user download);
- arcade history.xml and catver.ini (no licence, user downloads only).

**No:**
- MobyGames (paid since 2024);
- EmuMovies (videos behind a subscription);
- TheGamesDB (title matching, a small quota);
- RAWG (weak on retro);
- The Cover Project, GameFAQs (no API, bots blocked);
- GiantBomb (API unclear since its 2025 sale).

## Saves (milestone 27; researched 2026-10-25; stages 1 and 2 built 2026-10-25 to 2026-11-16 (xemu's backups 2026-12-16); stages 3 and 4 built for PS1, GameCube, PSP, PS3 and Wii 2026-12-17, the other views open)

A **Saves** page in the sidebar, above DATs, with one tab per system
that has saves. Each tab shows that system's in-game saves (SRAM, memory
cards, save folders; not save states) the way the console showed them.
Built in stages, each usable on its own.

### Stage 1: every save in `Saves/` (first)

Owner's rule: all save files live in `RomForge/Saves/<system key>/`
wherever the emulator allows it. RetroArch (`savefile_directory`) and
Azahar/Lime3DS/Citra (`[Data Storage]`) were pointed there already.

*(Built 2026-10-25: the keys.)* `launch/owned/saves.rs` sets one more
key per emulator on every start, read in each one's source (pinned in
the module):

| Emulator | Saved until now | Now |
|---|---|---|
| DuckStation | `config/duckstation/memcards/` | `[MemoryCards] Directory` |
| PCSX2 | `config/PCSX2/memcards/` | `[Folders] MemoryCards` |
| mGBA | next to the ROM | `[ports.qt] savegamePath` (GB and GBC too) |
| melonDS | next to the ROM | `[Instance0] SaveFilePath` |
| Mednafen | `config/sav/` | `filesys.path_sav` |
| PPSSPP | `config/ppsspp/PSP/SAVEDATA/` | no key on Linux: `SAVEDATA` linked to `Saves/PSP/` |
| Dolphin | `config/GC/<region>/Card A/` | `[Core] GCIFolderAPath`, `MemcardAPath`: `Saves/GameCube/<region>/` for Wii games too |
| Flycast | `config/data/flycast/` | `[config] Dreamcast.VMUPath` (Dreamcast), `Dreamcast.SavePath` (Naomi, Atomiswave) |
| ScummVM | `~/.local/share/scummvm/saves/` | `[scummvm] savepath` |
| MAME | `nvram/` from romforge's working folder | `nvram_directory` |

Nothing is lost by the switch: while the place an emulator saved until
now holds a save (its folder in romforge's config, or for mGBA, melonDS
and Mednafen this game's own save, and for ScummVM and MAME a save folder
named in the user's own settings), that place stays and the key is taken
out. A key set in Emulator Settings is the user's and stays.

**Not yet:**
- Flycast writes a disc without a game ID's VMU in its data folder
  whatever `VMUPath` says (`oslib.cpp`).
- The Dolphin Flatpak gets `host:ro` only; romforge's `--filesystem`
  grant for the RomForge folder is what lets it write `Saves/`. Checked
  2026-11-03 on the real Dolphin Flatpak: a `--filesystem=<folder>` on the
  command line makes the folder writable beside `host:ro`.

*(Built 2026-10-25: gathering.)* `saves/gather.rs`, `saves gather
<emulator> [--apply|--undo]` and "Your saves" on the emulator's tab in
Emulator Settings: the saves in each "saved until now" place above move
to `Saves/<system>/` (Dolphin's keep their region folder; mGBA's and
melonDS's beside the game's file, and Mednafen's, go by the game's system
in the library, and one whose game isn't there stays). A plan first;
each file moved and journaled (`save_gathers`, migration 46; its paths
heal with the folder); one whose place in `Saves/` is taken stays where
it is; refused while the emulator runs; undo puts them back. ScummVM's is
your own save folder, outside RomForge: your own ScummVM no longer finds
them there, and the plan shows where they go. Not gathered: Flycast's
Naomi and Atomiswave flash (named by the ROM file, to match), MAME's
`nvram/` (relative to wherever it last ran).

RPCS3, Cemu, xemu and the 3DS keep their saves inside a data tree
(`dev_hdd0/home/…/savedata/`, `mlc01/usr/save/`, the Xbox HDD image,
`sdmc/`). Those trees already move into RomForge through the
game-data move-in; their saves stay where the tree is and the Saves
page reads them there. User-added emulators are left alone.

**A backup copy of every save that lives elsewhere** (owner's rule):
saves that have to stay outside `Saves/` (the data trees above, the
user's own `dev_hdd0`, MLC or 3DS storage when not moved in, anything an
emulator won't redirect) are copied into
`Saves/<system key>/backup/<emulator>/`, keeping the tree's own layout
below that (`savedata/<title ID>/`, `usr/save/<tid>/`, …), so a backup
can be restored for future use. The copy is made when a game launched by
romforge exits (only the folders that changed, compared by size and
mtime, then SHA1) and on demand from the Saves page. The original is
only ever read. Each copy keeps its earlier versions (the last N, a
setting), so a broken save doesn't overwrite the good one. Restore is a
dry run first, the current save goes to the trash, journaled for undo,
never while that emulator is running.

*(Built 2026-10-25: DOSBox.)* DOSBox Staging and DOSBox-X have no save
folder, so a DOS game that is a program in a folder starts with its
folder mounted as `C:` and `Saves/DOS/<game>/` over it as an overlay
(`-c "mount C <folder>" -c "mount C <overlay> -t overlay" -c C: -c
<program>`; both support it, checked in 0.82.2 and 2026.10.01): the game
sees its files as they are, what it writes lands in the overlay, and
saves already in its folder are still read. A game in an archive, or a
program name with a space, starts as before. An `[autoexec]` of the
user's own that mounts `C:` itself would clash: to see on a real setup.

*(Built 2026-10-25: backups.)* `saves/backup.rs` and
`launch/owned/save_trees.rs`: RPCS3 (`dev_hdd0/home/00000001/savedata/
<title>/`), Cemu (`<mlc>/usr/save/<high>/<low>/`), the 3DS emulators on
your own SD card (`<id0>/<id1>/title/<high>/<low>/data/`) and Dolphin's
Wii NAND (`title/<high>/<low>/data/`), each tree the one romforge's config
points at. Each game's save folder is copied to
`Saves/<system>/backup/<emulator>/<its path>/<UTC time>/` when it differs
from its last copy (files, sizes and SHA1s; mtimes aren't kept by a copy,
so they aren't compared), written as `.part` and renamed when whole; the
last 5 (`backup::KEEP`) are kept. Made after a game romforge started
ends (`Library::record_play`; a failure there doesn't stop the end of
the game) and on demand (`saves backup <emulator>`, "Back up now"); a
copy of a save gone from the emulator is kept and listed. Restore
(`saves restore <emulator> <save> [--version] [--apply|--undo]`, or
"Save backups" on the emulator's tab): a plan first; the save there now
goes to the trash, the copy is written beside it and renamed into place,
journaled (`save_restores`, migration 47); undo puts the replaced one
back (the restored one to the trash). Refused while the emulator runs.

**xemu** *(built 2026-12-16)*: its saves are inside the HDD image
(`xbox_hdd.qcow2`, up to 8 GiB), so `xboxhdd` reads single saves out of
it (qcow2, the fixed partitions, FATX; see "Reading `xbox_hdd.qcow2`"
below) and `saves/backup/xemu.rs` copies each game's `UDATA/<title ID>/`
like the trees above, its name from `TitleMeta.xbx`. *(Restore built
2026-12-17)*: `xboxhdd/qcow2/write.rs` and `xboxhdd/fatx/write.rs` write
the copy into the image (GUIDE has the order and what is refused),
`saves/backup/restore/xemu.rs` journals it like the others. Checked with
`qemu-img check` (clean; a rewritten compressed cluster is a leak) and
`pyfatx` on images it made. **Not yet:** a run on the owner's own xemu
disk.

**One `.srm` per core?** RetroArch's sort-by-core is off, so every core
of a system shares one file per game. That is right when the cores'
formats agree (most cartridge systems) and wrong when they don't: to
check per system (still open; stage 2's list matches by file name, so it
doesn't depend on it) and, where needed, a per-core folder for those
systems only.

*(Checked 2026-12-17, from the libretro forum's save-compatibility tests
and the cores' save names.)* They agree, as one `.srm`, for NES (Mesen,
FCEUmm, Nestopia), SNES (Snes9x, bsnes), Game Boy and Color (Gambatte,
SameBoy; mGBA untested there), GBA (mGBA, VBA-M), Genesis and Master
System (Genesis Plus GX, PicoDrive), N64 (Mupen64Plus-Next, ParaLLEl:
the same packed file of EEPROM, four Controller Paks, SRAM and Flash) and
PS1 (Beetle, SwanStation, PCSX ReARMed: card 1 as a raw 128 KiB `.srm`).
Saturn's cores don't share a name (Beetle's `.bkr`/`.bcr`, Yabause's
`.srm`), so they don't clash. **The Nintendo DS is the one clash:** melonDS
and DeSmuME both write `<game>.srm` and neither reads the other's.
Decided: DeSmuME (the second core) gets its own folder,
`Saves/Nintendo DS/desmume/`, set at its start; melonDS keeps the system
folder. *(Built 2026-12-17: `launch/owned/saves/core_folder.rs`.)* While
the system folder holds the game's save in DeSmuME's format (its
`|-DESMUME SAVE-|` footer) and `desmume/` has none, DeSmuME keeps using
it, so nothing is lost. RTC
games on Game Boy (Pokémon Gold) add the clock differently per core: to
see on real saves.

### Stage 2: the index and a plain list

**Built 2026-11-06 (41d5e0e):** `saves::index` and `Library::list_saves`
walk `Saves/<system>/` read-only and match each save by serial or by
content file name (rule 8: evidence only, else "not matched");
`romforge-cli saves list [--system]` shows them.

**Built 2026-11-16:** the Saves page (`saves::page`,
`Library::saves_page`, `SavesView.svelte`): one tab per system folder in
`Saves/`, each save with its game, linked to the game's row when exactly
one row of that system has the title. A game's Details has the line
(`Library::game_saves`, reading only its system's folder) that opens its
tab. **Not yet:** the cache by path, size and mtime (the page and the
Details line walk `Saves/` each time; to add when a big `Saves/` makes
that slow).

**Built 2026-11-16: save states with the saves.** States moved from
`States/<system>/` to `Saves/<system>/states/` (`saves::states`), so one
folder holds a system's save data. Emulators keep the old folder while it
holds a state; "Move into Saves…" moves them (`saves::states::merge`,
journaled in `save_gathers` as `States`, undo puts them back). Every
standalone emulator with a state-folder key is pointed there
(`launch/owned/saves/states.rs`, each key read in its source); Dolphin has
none and keeps `StateSaves/`. The Saves page became one card per game
(saves and states together) with an inspector beside the cards, a Saves
and a States tab, a state's slot and its screenshot (RetroArch's
`<state>.png`, PPSSPP's `.jpg`).
**Not yet:** screenshots embedded in a state (DuckStation, PCSX2, mGBA,
Flycast) aren't read out; Flycast's `<game>_<n>.state` slots past 0 and
MAME's `<driver>/` folders aren't matched to games; Dolphin's states
stay outside `Saves/`. Mednafen's key was read in the copy OpenEmu
embeds, not in 1.32.1 itself.

A core `saves` module walks `Saves/` (and the data trees above),
read-only, and lists each save: system, emulator, file, size, modified,
and the game it belongs to. Cached by path, size and mtime like the
scan.

**Matching to a game** is strict, like rule 8:
- by serial or title ID, through `dat::serial_key`: PS1 (`BASLUS-00892…`
  in the card's directory), PS2 (`BASLUS-20062` folder), GameCube (the
  GCI's game code and maker, `GALE01`), PSP and PS3 (`ULUS10041`,
  `BLUS…` folders, `PARAM.SFO`), Wii, 3DS and Wii U (title ID folders);
- by the content's file name for RetroArch, mGBA, melonDS and Mednafen
  (`<content stem>.srm` / `.sav`; for discs the `.m3u` or sheet);
- otherwise "not matched", never a guess by title.

A game's Details gets a line ("2 saves, last 3 days ago") that opens its
tab on the Saves page. The plain list is every system's first view and
stays the fallback for formats without their own view.

### Stage 3: each console's own view

The icons, banners and titles come from the save files (the user's own
data). The frame around them is romforge's own artwork in the spirit of
the console: never the console maker's art, fonts or sounds. Easiest
first:

1. **PlayStation** — the Memory Card screen: two cards side by side,
   15 blocks each in a 3 × 5 grid, the save's 16 × 16 icon (1–3 frames,
   4-bit palette) animated, its Shift-JIS title below. Raw 128 KiB
   cards (`.mcd`, `.mcr`, DuckStation's per-game cards). Our own parser
   (directory frames are simple), or `psxmem` (BSD-3-Clause) if it
   reads icons right.
2. **GameCube** — the memory card screen with slots A and B: each GCI's
   64-byte header gives the 96 × 32 banner, the 32 × 32 icon (up to 8
   frames, its own speeds), the two-line comment and the block count.
   Dolphin's GCI folders and `.raw` cards both.
3. **PSP and PS3** — the XMB's Saved Data list: `ICON0.PNG`, `PIC1.PNG`
   as the background, title and details from `PARAM.SFO`. These stay
   plain even when the save data is encrypted.
4. **Dreamcast** — the VMU file manager: 128 KiB VMUs, 32 × 32 icons in
   16 colours, animated.
5. **N64 and Saturn** — their memory managers were text lists: Controller
   Pak notes (`.mpk`, the N64's own character set), Saturn internal and
   cartridge memory (Beetle's `.bkr` / `.bcr`).
6. **Cartridge systems** (NES, SNES, Game Boy, GBA, Genesis, DS): the
   console had no save manager, the save was the cartridge's battery. A
   shelf of the games' cartridge art (GameTDB, libretro) with each save's
   size and date.
7. **3DS and Wii U** — Data Management's list of software, with the
   game's icon from the library (the save holds none).
8. **ScummVM** — its saves carry their own thumbnail and name.
9. **Wii** — Data Management's grid of banners, from `banner.bin` in
   the NAND (plain in Dolphin's NAND; an exported `data.bin` is
   encrypted).
10. **PS2** — the Browser's rotating 3D icons: `icon.sys` (title,
    background colours, lights) and the `.icn` model, animation and
    texture, drawn with WebGL; a flat first frame until then. `ps2mc`
    (MIT, Rust) is new and little used: read it, or write our own from
    the ps2icon description.
11. **Xbox** — later: saves sit inside the qcow2 HDD's FATX partition,
    now readable (`xboxhdd`); the view itself (each save's
    `SaveMeta.xbx` name and `SaveImage.xbx` icon) is still to build.

Each format is its own core module (rule 11), and each view its own
small component.

**Built 2026-12-17 (1 to 3 and 9):** `saves::console` (`ps1`, `gc` and
`gc/raw`, `sfo`, `wii`, `pixels`, `text`), `Library::console_saves`, the
tab's **Console view** (`ConsoleSaves.svelte`, `ConsoleCard.svelte`,
`SaveIcon.svelte`) and `saves cards <system>`. PS1: our own parser, every
card in `Saves/PlayStation/` (raw, and DexDrive/VGS read-only), 3 × 5
blocks with animated icons and Shift-JIS titles. GameCube: GCI folders
and raw cards (read-only), banner, icon frames at their own speeds,
comment. PSP and PS3: `PARAM.SFO` and `ICON0.PNG` (PS3 from RPCS3's tree,
read-only). Wii: `banner.bin` in Dolphin's NAND (read-only). Each linked
to its game by serial or game code only. **Not yet:** 11 (Xbox); PSP and PS3's `PIC1.PNG` background is read
but not drawn (a path outside the art roots for PS3).

**Built 2026-12-17 (4, 5, 6 and 10):** Dreamcast (`saves/console/vmu.rs`):
each 128 KiB VMU in `Saves/Dreamcast/`, its files with their animated
icons (ARGB4444) and both descriptions. N64 (`n64.rs`): the notes of each
`.mpk` and of the four Controller Paks in Mupen64Plus' packed `.srm`, in
the N64's own characters (katakana shown as `·`), matched by game code.
Saturn (`saturn.rs`): Beetle's `.bkr`/`.bcr` and the doubled-byte layout,
each save's name, comment, language and date. PS2 (`ps2.rs`): our own
reader of PCSX2's card files (with or without ECC, the indirect FAT), each
save's `icon.sys` title and the Browser's background colours, exported as
`.psu`; the rotating `.icn` models aren't drawn yet, and copying or
deleting on a PS2 card isn't built. The cartridge systems' shelf (6) is the
tab's **By game** view, which already shows each game's box art with its
saves' sizes and dates. All read-only but the PS2 export.

**Built 2026-12-17 (7, 8 and 10's first frame):** 3DS and Wii U
(`saves/console/titles.rs`, `title_meta.rs`, `library/save_titles.rs`):
each save folder in RomForge's SD card and in Azahar's, Lime3DS's or
Citra's (`title/00040000/<low>/data/`), and in Cemu's mlc
(`usr/save/00050000/<low>/`), by title ID, games only. Named and drawn
from the games' own files, matched by title ID only: a 3DS card image,
CXI or CIA's NCCH program ID and, when the NCCH isn't encrypted, its
ExeFS `icon` (SMDH: English short name, 48 × 48 RGB565 in Morton tiles);
a Wii U WUA's or title folder's `meta/meta.xml` and `iconTex.tga`, and
Cemu's installed titles' `usr/title/…/meta/`. Read-only, exported as
zips. ScummVM (`scummvm.rs`): `Saves/ScummVM/<target>.s##` / `.###`, a
card a game (named by ScummVM's detection, `scummvm_ids`), each slot's
description, date and time, play time and thumbnail from the extended
header (`SVMCR`, at the offset the file's last u32 names) or SCUMM's own
(`SCVM`, `THMB`, `INFO`); other engines' files show their slot and time.
Deleted (to the trash) and exported as they are. PS2 (`ps2/icn.rs`): the
`.icn` that `icon.sys` names for the list, its first shape drawn from the
front with its texture (RLE: below 0xff00 a run, else 0x10000 − code
colours as they are), z-buffered, at 64 px; WebGL and the turning stay
open. Checked against made-up files only: no real 3DS, Wii U, ScummVM
or PS2 icon file was at hand.

### Stage 4: copy, delete, back up

The PS1 screen's Copy, Copy All and Delete, and the same for the other
views: between a system's cards or folders, export one save (`.mcs`,
`.gci`, a folder as a zip), import one into a card. Rule 6's guardrails
apply even though saves aren't ROMs: a dry run, journaled, deletes to the
trash, a card rewritten only after the new one reads back right, and
never while its emulator is running. Save sync (Launcher stage 4)
builds on the same index.

**Built 2026-12-17:** `saves::edit` (plan, `prepare`, `export`) and
`saves::edit::journal` (`save_edits`, migration 56; its paths heal with
the folder), the console view's Copy to, Delete, Export, Import and Undo,
and `saves copy|delete|import|export|undo-edit`. PS1: copy between raw
cards (refused, as the BIOS refuses, when the name is on the target),
delete (blocks marked deleted, 0xA1 to 0xA3, as the BIOS does), `.mcs`
out and in. GameCube: a GCI between region folders or out of a raw
card, delete to the trash, `.gci` out and in (refused when the folder has
that game's save of that name). PSP: delete a folder, export as a zip.
PS3 and Wii: export only (their trees are the emulators'). Refused while
any emulator of the system runs (RetroArch when a core plays it).

**Built 2026-12-17 (second round):** PS2 cards (`ps2/write.rs`): delete
(the save's clusters freed in the FAT, its root entry cleared), `.psu` in
(clusters from the free ones below the allocation end, the root grown
when full), copy between cards, ECC rewritten on 528-byte pages (mymc's
Hamming code). Raw GameCube cards (`gc/write.rs`): a GCI in (free blocks
from after the last allocated, as the IPL does) and delete, written to
the older directory and block map with the update counter bumped and
both checksums. Both through `saves::edit::cards::CardFile`. **Not yet:**
importing a zip into PSP; Xbox.

**Open:**
- Whether Dolphin's whole NAND or only its `title/` folder goes in
  `Saves/Wii/` (the NAND also holds the Wii Menu).
- *(Decided 2026-12-17.)* Per-game memory cards: DuckStation keeps its
  per-title cards (its default); the PS1 view shows every card in
  `Saves/PlayStation/`, shared or per game. PCSX2 keeps its file cards
  (`Mcd001.ps2`): folder cards would change how existing cards load, and
  the PS2 view will read the card files itself.
- *(Decided 2026-12-17.)* Our own parsers: PS1 is built
  (`saves/console/ps1.rs`; the directory is a few fixed frames, and
  `psxmem` adds nothing). `ps2mc` is too new and little used (one
  release, no repository): the PS2 card's file system and `icon.sys`
  get our own module too, from the ps2mc and ps2icon descriptions.
- *(Decided 2026-11-03.)* Dolphin's NAND stays where it is, and only its
  `title/<high>/<low>/data/` save folders are backed up (already so, in
  `launch/owned/save_trees.rs`); the Wii Menu's own files are never copied.
  Nothing of the NAND goes into `Saves/Wii/` itself.
- *(Built 2026-11-03.)* The copies kept of each save is a setting
  (`save_copies`, 1 to 50, default 5): Settings, and `settings --save-copies`.
- **Reading `xbox_hdd.qcow2`** *(built 2026-12-16)*. `xboxhdd/qcow2.rs`
  reads the image read-only (header, L1, one L2 entry per cluster;
  unallocated and zero clusters as zeros; compressed clusters inflated,
  raw deflate or zstd); a backing file, encryption, an external data file
  or extended L2 entries are refused. A raw image is read as is. The data
  partition `E:` is at 0xABE80000 (0x131F00000 bytes; xboxdevwiki), FATX
  in `xboxhdd/fatx.rs`: 4 KiB superblock, FAT of (size / cluster + 1)
  entries, 16-bit below 0xFFF0, rounded to 4 KiB, clusters from 1, 64-byte
  entries. Checked against images made by `pyfatx` (the tool xemu's own
  disk is made with) through `qemu-img convert` with and without `-c`;
  the tests build their own (`xboxhdd/testdisk.rs`), which `pyfatx` reads.
  Not read: the entries' times (the kernel's order and `pyfatx`'s differ).
  Writing back (restore) built 2026-12-17 (above). **Open:** a run on
  the owner's own xemu disk. `pyfatx` 0.0.8 stops listing a folder at a
  deleted entry (its own deletes too), the kernel doesn't.

## uQ desktop integration (uQ Phase 4 slice 9; 2026-11-11, built)

uQ's Phase 4 spec (`docs/superpowers/specs/2026-11-10-uq-phase4-integrations-design.md`
in uQ) gives romforge an activatable launcher provider, the game-mode
window rule, uQ's theme in the app, and AUR packaging. The plan: the
matching and checks in the core (`romforge_core::uq`), a thin bus shell
beside the CLI, the `uq/` folder installed by romforge's own packages,
`uq-tokens` vendored as uQ's README says.

Built (the detail is in GUIDE.md, "On the uQ desktop"):

- **`romforge-provider`**, its own crate and binary (not a CLI
  subcommand, so the CLI stays without D-Bus): `org.romforge.Provider`
  serving `org.uq.Launcher1.Provider`, bus-activated, idle exit after 60 s
  (never while its game runs). Search: up to 20 playable games by name
  from the app's library; Enter: Play, as the app does, one game at a
  time, play time recorded. Unit tests, and a private-bus test (search,
  bad input, a stand-in emulator, no library, bus activation and idle
  exit).
- **`uq/`**: `launcher/romforge.provider` (`Activatable=true`),
  `dbus/org.romforge.Provider.service`,
  `integrations/romforge/rules.toml` (`romforge.emulators`, as the spec's
  3.3), `README.md`. `uqctl integrations check uq/` is clean.
- **uq-tokens 1.0.0** in the app, pinned by `scripts/check-uq-tokens.sh`
  in CI: the window always follows uQ (it has no theme setting); the
  fullscreen mode only with its default theme and the system's colours.
- **Packaging**: `packaging/aur/PKGBUILD` (`romforge`, from source) and
  its `.SRCINFO`; the .deb and .rpm (so `romforge-bin`) carry the
  provider and the `uq/` files; `uq` is an optional dependency of both
  AUR packages.

Still open:

- *(Done 2026-11-19.)* **`uqctl integrations check uq/` in CI** now
  builds uqctl from the uQ tag v0.3.14 (it ran from a bare commit until
  the tag existed) and the check is clean.
- *(Built 2026-12-16.)* **The AppImage** carries the provider as a kit
  (the binary, its libraries and loader) that Settings → uQ search copies
  into the user's data folder with a service file of the user's own;
  started by the bus through the kit's loader, so it runs on an older
  glibc, with `--app=` the AppImage for the ring. CI starts the copy on
  Ubuntu through the bus. Not yet tried on a real uQ desktop.
- *(Built 2026-12-16.)* **Games the provider starts** get a scope of their
  own, `app-romforge-<app id>-<pid>.scope` in `app.slice`, asked of
  systemd over D-Bus (`StartTransientUnit`, no `systemd-run`), named so
  uqd reads the app id; uQ's provider guide now says so (uQ PR). Tested
  against a stand-in systemd only; to check with `systemd-cgls` on a real
  session.
  *(Built 2026-11-19.)* They have the hotkeys and the radial menu too: the
  provider reads the pad and does the chords with the core's `Watcher`
  (the app uses the same one), and draws the ring by running the app as
  `romforge-app --overlay=EMULATOR`, which has no window or library and
  quits when the provider closes its pipe. Without the app installed the
  hotkeys still work and only the ring is missing. Detail in GUIDE.md.
- *(Built 2026-11-19, to try.)* **More emulators in the rules**: mGBA,
  melonDS, xemu, Cemu, MAME and ScummVM are in a second rule,
  `romforge.more-emulators`, so `romforge.emulators` keeps its meaning
  for those who turned it on. uQ's spec (3.3) still lists the seven; a
  proposal to uQ is open.
  *(Checked against upstream sources 2026-11-20.)* The native app IDs of
  both rules, read from each emulator's own code (main branches) and
  the toolkits' rules for an app that sets none (Qt: its desktop file
  name, else the binary's name with the organisation domain reversed in
  front; SDL 2: `SDL_VIDEO_WAYLAND_WMCLASS`, else the binary's name;
  SDL 3 and sdl2-compat: `SDL_HINT_APP_ID`, else `FLATPAK_ID`, else the
  binary's name). Every emulator's native ID is in the patterns (one
  added, Cemu's):

  | Emulator | Native window reports | Where it is set |
  |---|---|---|
  | RetroArch | `com.libretro.RetroArch` (Wayland), `retroarch` (X11) | `gfx/common/wayland_common.h`, `x11_common.c` |
  | DuckStation, PPSSPP, Azahar | as the rule's comment says | (checked before) |
  | Dolphin | `dolphin-emu`, always under X11 | `DolphinQt/Main.cpp` forces `QT_QPA_PLATFORM=xcb`; Qt's X11 class is the application name `dolphin-emu` |
  | PCSX2 | `pcsx2-qt` | no desktop file name or domain set, so the binary's name |
  | RPCS3 | `rpcs3` | the same |
  | mGBA | `io.mgba.mGBA` | `setDesktopFileName` on every Unix build |
  | melonDS | `net.kuribo64.melonDS` | `setDesktopFileName` on every Unix build |
  | Cemu | its binary's name first (`Cemu_release` from a source build, `Cemu_relwithdebinfo` on Flathub, `cemu` where packaged so), then `info.cemu.Cemu` | `wxWlSetAppId`, called only after the main window is shown; `Cemu_release` added to the pattern |
  | xemu | `app.xemu.xemu` (Wayland and X11) | seen running; it names itself |
  | MAME, ScummVM | `mame`, `scummvm` | SDL with no app ID set: the binary's name |

  *(Seen running 2026-11-20.)* The Arch builds, each started with no game
  in a headless gamescope 3.17 and read with `WAYLAND_DEBUG=1` (Wayland)
  and `xprop WM_CLASS` (Xwayland): mGBA (`mgba-qt` 0.10.5) `io.mgba.mGBA`,
  X11 class `mGBA`; melonDS (`melonds-bin` 1.1) `net.kuribo64.melonDS`,
  class `melonDS`; xemu (`xemu-bin` 0.8.139) `app.xemu.xemu` on both;
  Cemu (`cemu-bin` 2.6) `cemu` then `info.cemu.Cemu`, class `Cemu`; MAME
  (0.289) `mame` on both; Dolphin (2609) never connects to Wayland, class
  `dolphin-emu`; ScummVM (2026.4.0, seen 2026-11-21) `scummvm` on both.
  Every one is in the patterns. MAME and ScummVM draw on X11 unless
  `SDL_VIDEODRIVER=wayland` reaches them, and gamescope 3.17 clears that
  variable for the programs it starts, so set it inside (`gamescope --
  env SDL_VIDEODRIVER=wayland …`) when testing there.
  Dolphin's Flatpak runs the same code, so it reports `dolphin-emu` too,
  never `org.DolphinEmu.dolphin-emu`; the pattern already has both. The
  check is of source, not of a running window: a distribution that
  renames a binary (MAME as `mame-sdl`, say) would need its name added.

## oysterAV (2026-11-16, built)

Looks at what romforge downloads and keeps, with oysterAV's `oyst-cli scan
--ndjson` (the contract is oysterAV's `docs/cli/gui-contract.md`, "Apps that
save files"). Built: the setting `scan_downloads` (off by default) that scans each
core and official AppImage before it is put in place and refuses a threat or an
unfinished scan; `romforge-cli oysterav [emulators|games|PATH…]`; the app's
Settings switch; an oysterAV card on the uQ Game library page (`uq_api` 3).
Detail in GUIDE.md ("Emulator settings, cores and installs"). Not built, on
purpose: scanning every ROM as it is imported (a library is thousands of
files; `oysterav games` looks at all of them in one job), and scanning Flathub
installs (Flatpak checks them).

## Malware check on import (2026-11-30, built)

Asked for by the owner, so the "not built on purpose" above is reversed for
imports: the first time a scan, Refresh or BIOS import sees a file, oysterAV
looks at it, or ClamAV (`clamdscan --fdpass`, else `clamscan`) when oysterAV
isn't installed; with neither, romforge says how many files went unchecked.
Clean files are remembered by size and time (`av_checked`), so a library is
looked at once, not on every scan. A flagged file (`av_threats`) is held out
of the library (Settings `scan_imports`: block, the default; warn; off) and
opens Flagged files at once: Quarantine (oysterAV's vault via `oyst-cli
quarantine add`, else `.romforge-quarantine/`), Restore, Delete, Allow;
`romforge-cli threats` is the same. Detail in GUIDE.md ("oysterAV").

*Stalled Refresh (2026-12-06, fixed).* The first Refresh after this came
in sat at "88 of 88 files" for about 20 minutes: every file was new to the
antivirus, all 88 archives (31 GB) went to oysterAV in one run, progress
was only reported when a run ended, Stop wasn't heard until then, and the
verdicts were committed only with the whole scan (a stop or quit threw them
away). Now runs are at most 200 files or 4 GiB, oysterAV's progress lines
move the count and the bar, each run is committed as it ends, and Stop
stops oysterAV's scan (`oyst-cli job cancel`).

*Stalled DAT download (2026-12-06, fixed).* "Downloading DATs" sat at 105
of 264 for many minutes: the count was by source, and one system's TOSEC
source is hundreds of DATs (Commodore C64's alone), each its own commit,
and each commit synced the database to a busy hard disk (btrfs, about half
a second each). Now the count moves within a TOSEC pack and the database
syncs at checkpoints only (`synchronous = NORMAL`). *(Fixed 2026-12-07:)*
Stop no longer waits for the system's TOSEC DATs: it's heard between
them, and a `tosec:done:` marker says when a release is all in, so the
next run goes on with the rest (`library/dats/tosec.rs`).

## Auto-identify (2026-12-06, built)

Asked for by the owner: name unidentified files on their own where many
facts agree. Search's suggestions already weigh name, header title,
serial, size, CRC32, region, NKit and patches; they now also say whether
the header's platform (or, as a hint, the extension) fits. A suggestion
is sure when at least three of those facts agree, one from the file
itself, none contradicts and no other game fits as well; Auto-identify
(Search menu, the foot of Unidentified, `search auto`) names only those,
as "identified by you" with the facts kept (`manual_ids.auto`), never
verified. Forget keeps it from coming back (`proofs_declined`). Since
2026-12-07 it can also run after each Scan folder and Refresh (Settings
`auto_identify`, off by default; `settings --auto-identify`). Detail in
GUIDE.md ("Desktop app").

## RAR, read only (2026-12-07, built)

Two MIT pure-Rust RAR decoders appeared in 2026, so the parked idea is
built. **Decision:** `rarchive` 0.1.1 over `compcol` 0.8.2. rarchive is
a whole reader (RAR 1.5 to 5, solid, volume sets, checksums, a memory
budget, `unsupported()` saying why before decoding). It fits the MSRV
(1.85 against our 1.93), and `cargo deny` passes with the same
`deny.toml`; its dependencies but `aes` and `hmac` were already in the
tree. compcol needs Rust 1.95 and decodes only the compressed streams,
so we'd write and fuzz the container ourselves. rarchive was only tested
on Windows by its author; on Linux it read every fixture right (RAR 5
and 4, stored, LZ, PPMd, solid, `.partN.rar` and `.rNN` sets). 32,000
damaged copies (headers, then only data) under a 2 GB memory cap gave
errors, never a panic, hang or blow-up.

As built: scan, identify, the patch finder, the patcher, ScummVM's
packed games and Cleanup's unpacking read RAR as streams (`rar.rs`;
detail in GUIDE.md). Play on a game in a RAR says to repack it first.
Cleanup & rename repacks it as it does any archive (zip, or a disc's
format), checked against the DAT before the RAR goes to the trash.
Fixtures in `fixtures/rar/` were made once with RARLAB's `rar` 7.23
(RAR 5) and 6.24 (RAR 4, which 7.x no longer writes).

*(Fixed 2026-12-16.)* A volume set is stamped by all its volumes, so a
changed later volume reads the set again (sets scanned before are read
once more after the update). BIOS import (`firmware/walk.rs`) opens RARs
and volume sets on disk, zips and 7z in them too; a RAR inside a zip is
still a plain file.

## Code review follow-ups (2026-10-18)

A full review found about 90 items; all are fixed except one that waits
on someone else:

- **Network.** Redump serves no HTTPS (its server resets TLS), so its DATs
  stay on HTTP until it does.

## Audit follow-ups (2026-11-07)

An audit of every surface fixed its findings in five commits (adef0c2,
b5da32c, 3544f6d, 9238434, 02ccb77) and this one. From
2026-11-17 `main` required the CI checks (core, msrv, app, uQ Settings
page); since 2026-12-28 the same checks run on the maintainer's machine
before a change lands (house rule 2). Left open, each a
choice rather than a fault:

- *(Decided and fixed 2026-11-19.)* **CLI and app** offer the same
  features, the technical ones behind an Advanced fold in the app. The CLI
  got favourites (`favourite`), a game's own emulator (`emulator pick`),
  picking art (`art`), choosing a theme (`themes show|use`), the scan
  preview (`scan --dry-run`), music, hotkeys (`hotkeys`) and the Display,
  Playing and Fullscreen settings (`settings --…`), `saves
  merge-states`/`of`. The app got Refresh [advanced…] (`--no-lists`,
  every folder, `--jobs`, `--rehash`), Scan folder [advanced…] (platform
  or DAT, every file, threads, rehash), undoing any earlier Organize or
  Cleanup batch, DAT files from disk, one platform's DATs and No-Intro's
  list (DATs → Advanced), and your own emulators (Emulator Settings →
  Global → Advanced). Patches beside a game were in the CLI already
  (`patch GAME`). The table is in GUIDE.md ("CLI and app: the same
  features"). Left as they are, each by nature: the manual reader's marks
  and OCR are screen things; `launch --dry-run`, `oysterav PATH` and the
  read-only `games`/`overview`/`report` stay CLI-only, for scripts and uQ.
- *(Measured 2026-11-19, left as it is.)* **Scans** re-read every file's
  row and stored matches on each scan, even for one file
  (`identify/run.rs`). `cargo test --release -p romforge-core --test
  scan_cost -- --ignored --nocapture` times it on generated libraries
  (small files, half of them in a DAT): a rescan with one new file takes
  17 ms at 2,000 files, 105 ms at 10,000 and 454 ms at 40,000. The
  re-reading (the identify step) is about 3 ms, 21 ms and 91 ms of that;
  the rest is the folder walk and stat of every file, which scoping
  wouldn't touch. Who owns a ROM and which copy is the duplicate depend
  on every file, so a narrower pass would still need every file's matches.
  A saving of under 0.1 s on a 40,000-file library doesn't pay for a
  change of behaviour. Look again if a library of 200,000 files or more
  rescans slowly.
- *(Fixed 2026-11-19.)* **Saves gather undo** now also says how many
  files stayed in `Saves/` because their old place was taken, and how many
  were no longer there (CLI and app).

## Real emulator runs (2026-11-17)

A scratch RomForge on a copy of the owner's collection (PS1, PS2, PSP, GBA,
DS, 3DS, N64, GameCube, SNES, Genesis), the emulators installed with
`emulator install --apply` (all eight from Flathub; Dolphin from its own
repository) and the cores with `emulator get-core`. Each game started with
`romforge-cli launch --wait` inside a headless gamescope (`gamescope
--backend headless`, `WAYLAND_DISPLAY` unset so Qt emulators draw there),
screenshotted with `gamescopectl screenshot`, then stopped with `flatpak
kill`. Every run set its keys, ended cleanly and recorded its play time.

| Emulator | Game | Seen at 30 s |
|---|---|---|
| mGBA | Wario Land 4 | intro; `.sav` in `Saves/Game Boy Advance/` |
| melonDS | Super Mario 64 DS | "Touch to start"; top screen black (to check on a display) |
| RetroArch bsnes, Snes9x | Kirby Super Star, Donkey Kong Country | in game, intro |
| RetroArch Genesis Plus GX | Sunset Riders | intro |
| RetroArch Mupen64Plus-Next | Super Mario 64 | title; `.srm` in `Saves/N64/` |
| Azahar | Super Mario 3D Land | title |
| Dolphin | Luigi's Mansion | title |
| PCSX2 | Ratchet & Clank | "requires a BIOS" (none supplied) |
| DuckStation | Vagrant Story | first start: its setup wizard; second: "no BIOS" |

PCSX2, Azahar and Dolphin kept romforge's keys from their first start
(wizard off, `Bios/`, `Saves/`). Found, to fix:

- *(Fixed 2026-11-17.)* **An interrupted import never finished.** Run
  again, it skipped each game already in `Games/` ("already exists": the
  refresh after the batch never ran, so the library didn't know them) and
  left its original in the Source folder (32 here), so launch kept
  starting the Source copy; and each run's `.romforge-staging/batch-N`
  stayed (17 GB). Now Scan folder and `import` first clear what no running
  batch holds (`batch-N/.lock`) and scan the games earlier batches wrote;
  the plan then takes their originals as copies. Tried with a `kill -9`
  mid-import on a scratch library: the next import removed the staging
  folder and five half-written games, and finished.
- *(Fixed 2026-11-18.)* **DuckStation reset romforge's settings on its
  first start**: Flathub's build (0.1-9482) resets every setting unless
  `[Main] SettingsVersion` is 3 (later ones only read it as "set up
  before"); romforge now writes it.
- *(Fixed 2026-11-18.)* **PSP games couldn't start after import**: PSP
  discs stayed out of CHD and so stayed as 7z, which PPSSPP can't open.
  PPSSPP reads CHD from 1.17, so an `.iso` now becomes a DVD CHD of one
  sector per hunk (`createdvd -hs 2048`, which PPSSPP asks for); Convert
  turns PSP games already imported into one.
- *(Fixed 2026-11-18.)* **No BIOS, no warning**: Play's BIOS check needed
  RetroBIOS's list, not downloaded here, so PS1 and PS2 started into the
  emulator's "no BIOS" dialog (counted as play). Without the list, an
  emulator the launch table marks as needing one (DuckStation, PCSX2,
  xemu) with nothing in its `Bios/` folder is now passed over, saying so.
- *(Fixed 2026-11-18.)* **Launch by name** offered DAT titles you don't
  have (a track identical in the Asian and European discs); it now offers
  only the games the library lists, when any of them match.
- *(Fixed 2026-11-18.)* **`emulator get-core`** printed an empty licence
  before the list was fetched (now left out), and its errors, the
  AppImage's and the Flatpak install's started "launch:" (now said as
  they are). **`emulator install`'s dry run** now names the Flatpak, its
  remote and the remote's address.
- *(Fixed 2026-12-07.)* **No progress inside one CHD**: a PS2 import
  printed nothing for an hour in a debug build; a CHD now reports each
  hunk (see "Jobs, progress and parallel work").

## Real emulator runs, the other five (2026-12-07)

Same harness, on a scratch RomForge with stand-in games named by hand
(no real Xbox, Wii U, PS3, Dreamcast or Saturn dumps here), with Emulator
Settings resolution 2, vsync off and FPS shown. Each was closed the way a
user closes it (Return, then `WM_DELETE_WINDOW` through XTest), else it
ended by itself on the stand-in game, so each wrote its own config.

| Emulator | Build | Kept romforge's keys |
|---|---|---|
| Cemu | 2.6 (Arch) | all 3; rewrote `settings.xml` in full on quit; MLC under `config/cemu/data` |
| xemu | 0.8.139 (Arch) | all, plus the BIOS and EEPROM paths; no welcome dialog |
| RPCS3 | Flathub 0.0.43 | all 3 in `config.yml`, `vfs.yml`, no welcome dialog |
| Flycast | Flathub 2.7 | all 5; rewrote `emu.cfg` after "Invalid GDI file" |
| Mednafen | 1.32.1 (Arch) | all 6 in the 23,719-line `mednafen.cfg` it wrote |

None reset a key, so nothing there to fix. Found, to fix:

- *(Fixed 2026-12-07.)* **xemu wrote outside RomForge**: its shader
  cache goes to `$XDG_DATA_HOME/xemu/xemu/` whatever `-config_path`
  says; xemu now gets `XDG_DATA_HOME` in its own config folder.
- *(Fixed 2026-12-07.)* **Play on a PS3 `.pkg`** started RPCS3 into
  "Invalid file or folder": a PKG is an installer. Play now says to
  install it from RPCS3's File menu, as for a 3DS CIA. Installing it
  from romforge (`--installpkg`) would need rule 7 to name it.
- RPCS3 refuses to run when its config is under a temporary folder
  ("should never be run from a temporary location"), so a RomForge
  folder in `/tmp` can't start PS3 games. Seen only on the scratch
  folder; left as it is.

**Flatpak config (settled).** Flatpak emulators take the config folder
romforge gives them: `flatpak run --command=env <id> XDG_CONFIG_HOME=…`
sets it inside the sandbox, after Flatpak's own `~/.var/app` values.
After a Flycast run, `~/.var/app/org.flycast.Flycast` held only the
runtime's caches (Mesa shaders, fontconfig, `ld.so`); `config/` and
`data/` stayed empty. RPCS3's and the 2026-11-17 Flatpaks' runs agree.

**Still the owner's (needs your BIOS files and games).** On the BIOS
page (or `firmware import <folder> --apply`), then `firmware check
--system <name>` until it says ready, then Play a real game and look
past the BIOS screen:

- PlayStation: DuckStation's `scph*.bin` (one region's is enough).
- PlayStation 2: PCSX2's `ps2-0230a-20080220.bin` (or any PS2 BIOS).
- PC-88: quasi88's `n88.rom`, `n88_0.rom` (and the other `n88_*.rom`).
- Sharp X1: RetroBIOS lists no required file for `x1`; check it boots
  with X Millennium's `IPLROM.X1` and without.
- FM-7 and FM Towns: MAME's `fm7.zip` (`fm77av.zip`) and `fmtowns.zip`.
- melonDS's black top screen (2026-11-17): look on a real display.

## Whole-app review (2026-11-18)

A review of every area (core, Tauri shell, front end, provider, CLI)
found about 65 items; they are fixed one area per PR, worst first.

- *(Fixed 2026-11-18.)* **Files that crashed a scan.** A few bytes could
  abort the app or end a scan: an xdelta beside a ROM decoded in memory
  without a size cap (400 windows of 16 MiB in about 7 KB), an RVZ's
  raw-data range whose untrusted group count built a plan of billions of
  entries (324 bytes), and a WUA folder name sliced mid-character. Each is
  now checked (the xdelta capped at 64 MiB like the other formats, RVZ
  ranges bounded by the group table and the image, WUA offsets with
  checked sums), and a panic while reading one file during a scan is that
  file's error instead of the scan's end.

- *(Fixed 2026-11-18.)* **Undo and sessions that could lose saves.**
  Undoing a setup import deleted the memory cards and saves it had copied
  (played on since), and undoing a game-data move deleted RomForge's copy
  (RPCS3, Cemu, xemu, 3DS data used since); both now go to the trash, the
  setup undo naming the files changed since (a size and time noted per
  file at import, schema 48) and refused while the emulator runs. A move
  whose original couldn't go to the trash left the emulator pointing at a
  half-emptied folder: its config now switches to the whole copies before
  any original moves. A gather cut short split saves between `Saves/` and
  the old folder (which the emulator then kept using): it now puts back
  what it moved, and a finished gather keeps the emulator on `Saves/`
  even with a taken file left behind (`.romforge-saves-gathered`). A
  Flatpak game "ended" when its sandbox did, before the emulator inside
  had saved; it now waits for the emulator's own processes. And the core
  refuses a second game of an emulator already running, whichever of the
  app, the launcher and the CLI started the first.

- *(Fixed 2026-11-18.)* **Moving the RomForge folder unguarded.** A
  move during a long job queued behind it while holding the lock every
  quick edit, network read and play-time save takes, so they all hung
  until the job ended; a database or theme download kept the folder it
  looked up before the move and recreated it there; and nothing stopped a
  move under a running game. The app's move now only tries its locks for
  two seconds and names the job or download in the way; folder downloads
  look up their place under the move's lock; and the core refuses a move
  while any emulator it knows or the user added runs (the CLI's `home
  move` too); the app also while its own game is starting or running,
  and starts none until the move is done.

- *(Fixed 2026-11-18.)* **Enrich that wouldn't stop or let go.** Stop
  was seen only between systems' art: once Enrich reached Wikidata, the
  descriptions, the pictures or the downloaded databases it ran to the end
  while holding the library. Each now stops at its next batch or game. A
  source that timed out or failed was asked again for every game (only a
  rate limit or a refused key stopped it), with no deadline on
  ScreenScraper's, IGDB's and SteamGridDB's answers; now each answer has
  90 s and 32 MB, and three unreachable answers in a row leave the source
  alone for the run. libretro's metadata took the first record of a CRC32
  that several share (another game's fields, and its thumbnails by that
  name); now a shared CRC names no game, and `crc:size` is tried first.
  Wikipedia's descriptions came one request a second per game; now 20 per
  request. A Wikidata "unknown value" for a series or the work an edition
  is of broke its whole 40-game query on every run; it is skipped.

- *(Fixed 2026-11-18.)* **The window acting on the wrong thing, and slow
  big lists.** Rename & Cleanup and Convert reopened on the last plan
  (other games, or the other mode) with Apply live while the new one
  loaded, so Convert could run with no dry run shown; the plan is now
  cleared, Apply waits, and a late answer is dropped. An emulator's tab
  kept the last tab's game-data, saves, backup and all-settings panels,
  so Move could move another emulator's data; each tab now has its own.
  The art picker could save one game's candidates as another's, a game's
  settings could be saved into the next game, and Details showed the new
  game with the last one's details (Patch… and Apply… acting on them);
  each now waits for its own answer. Faster: the library is sorted once
  per change (not per letter typed, the filter a moment after the last
  letter), a folded game's versions are looked up by group (not the
  whole library per picked game after Ctrl+A), a sort reads each value
  once, fullscreen search and the fullscreen lists work out each title
  once, and a DAT's games are drawn as they scroll into view (MAME's
  40,000). Also: two quick Nexts play the track named, the theme check
  never overlaps itself or runs during a game, a manual page being read
  isn't read twice, and Read all stops when the manual closes.

- *(Fixed 2026-11-18.)* **Slow scans and naming in bulk.** A scan was
  one transaction: Stop or an error threw away all the hashing done, and
  every other write waited (then failed as "database is locked") for the
  whole scan. Each file's rows now go in once it is read, committed every
  two seconds; a file hashed but not looked up yet is `pending` (schema
  49) and looked up by the next identify. Files had no index by content,
  so import plans and Search read the whole table per lookup (and plans
  looked even with no copy in Games/); now `files(sha1, size)` is indexed
  and the plan only looks when there is one. "Name as suggested" worked
  out the whole library again per row (2,000 rows, 2,000 passes); it now
  names them all in one transaction and works it out once.

- *(Fixed 2026-11-18.)* **Scans that wouldn't stop, and work done
  twice.** Stop was seen only between files, so a 50 GB image (read
  first: largest first) ran to its end; now the readers check it between
  chunks, CHD hunks and archive members, and a file cut short is dropped
  and read again next time. A database error left every worker hashing
  the rest of the library; it now stops them. An archive with nothing to
  hash had no row to keep its stamp, so each scan read it again; it now
  has one in `scan_stamps` (schema 50), dropped when the DATs change or
  the romforge version does. Cue-sheet fitting asked one query per track
  per file beside each unknown sheet; it now works out each folder or
  archive once.

- *(Fixed 2026-11-22.)* **Games still in their zip or 7z, identified
  there.** A SCUMM (LucasArts, Humongous), SCI (Sierra) or Beneath a
  Steel Sky game in an archive stayed a row per data file: ScummVM's list
  leaves those engines out and its `--detect` only looks at folders. Now
  such an archive (or a folder `--detect` hasn't named) is recognised by
  its engine's files (`scummvm/engines.rs`) and is one ScummVM game,
  titled by the index file's game id where libretro's names know it.
  And a compressed disc image inside an archive (WBFS, RVZ, CISO, CSO)
  gave no ID, since its header was read only from a plain file; the
  member's first MiB is now read for it too. *(Fixed 2026-12-07:)* an
  SCI game, or a SCUMM game numbered by `.lfl` rooms, still in its
  archive is named by ScummVM's `--detect` on its engine's index and
  resource files alone, copied out to a scratch folder under staging and
  deleted after, asked once per archive (`scummvm/probe.rs`,
  `list:scummvm-probed`). *(Fixed 2026-12-16:)* a Wii game in an archive,
  identified but not playable from there, is now offered by Convert and
  Cleanup as an RVZ (with the user's Wii common key, milestone 23).

- *(Fixed 2026-12-16.)* **Fullscreen review: every theme, layout and
  Play.** Each built-in theme was tried in every layout and colour scheme
  at 16:10, 16:9 and 4:3 and at 130% text. The hero row along the bottom
  let a long overview run over the strip (the details now keep to their
  space, three lines of overview, in the wheel and hero rows too), and a
  game's page let its buttons run off a 16:10 screen (they wrap now). A
  game whose main copy can't play (Missing, Incomplete) while another
  version can had no Play in either mode: rows now carry `can_play`
  (`view/platforms.rs`) and Play leaves the pick to `play_choice`. Play's
  "Always run" box is "Don't ask again" in both modes. New built-in
  themes: High Contrast, Paperback and Arcade Night; Famicom, Mega Drive
  and Game Boy colour the bookshelf, and Game Boy's green tint reaches
  the fanart and the shelves.
- *(Fixed 2026-12-21.)* **Themes and layouts review.** Every built-in
  theme in every layout and scheme at 16:10. Arcade Night, High Contrast,
  Game Boy and Paperback drew their focus ring on the picked game even
  with the platforms focused (two rings): their rings now sit under
  `[data-fs-focus]`. The layouts' own focus and selected styles outweighed
  a theme's (Paperback's list kept its filled bar, not its underline;
  Game Boy's and High Contrast's thicker rings lost to the plain one
  while focused); they are now `:where()`-weak. Game Boy's tint missed
  the logos; High Contrast's ring missed the wheel and the game page's
  buttons (`data-fs-selected` on the focused one now); the wheel clipped
  the sides of every ring. The bookshelf's details had under 8vh above
  54vh of shelf and fitting them hid every line: the shelf is at most
  46vh now, the details at least 16vh. Turning the wheel redrew its
  drop-shadowed logos every frame (top/left tweens): about 1 s of raster
  per 30 moves, ~0.12 s now with transforms; the bookshelf ~0.5 s to
  ~0.14 s with a layer per box.
- Play on a ScummVM game still in its zip (2026-12-16, built): both modes
  ask Unpack here (`cleanup::unpack_plan`, `How::Unpack`: in place, the
  folder named as the archive), Unpack to cache (`cleanup/cached.rs`: a
  copy marked with the archive's size and time, launched while it
  matches) or Rename & Cleanup on that row (`app/src/unpack.js`).
  Settings' `unpack_cache` (auto, keep, days + `unpack_cache_days`):
  `cleanup::sweep_cache_in` at start and before each copy; launch touches
  the copy's mark for "days".

## RetroAchievements (milestone 28; asked for and built 2026-12-17)

Asked for by the owner: sign in, track play time, achievements and
leaderboards, an Achievements page beside BIOS and DATs, every valid game
played from romforge counted, toasts on unlocks with a chosen position,
and hiding achievements not yet earned. Built as `cheevos` (core), the
Achievements page and `romforge-cli achievements`; detail in GUIDE.md
("RetroAchievements").

- Decided: two credentials. The password only buys the Connect token
  (what the emulators sign in with) and is never kept; the Web API key
  reads the site for the page. Hardcore off by default.
- Decided: romforge writes the account into the six emulators that speak
  to RetroAchievements on every launch (RetroArch, DuckStation, PCSX2,
  PPSSPP, Dolphin, Flycast; keys read from each one's source). The others
  can't; their systems earn through RetroArch.
- Decided: romforge's own toast shows after the game, from the site's
  recent unlocks; during play the emulator's pop-up is the one you see.
- Library links: console hash lists (`API_GetGameList`, `h=1`) against
  files' MD5, plus Wikidata P11393 for disc games. Systems carry their
  RetroAchievements console id (`systems.rs`, `.ra(N)`).
- Open: not yet run against a real account or real emulators;
  DuckStation's token encryption follows its source but is untested on
  a real install. Disc hashes (RetroAchievements hashes CDs its own way)
  are not computed, so disc games link only through Wikidata. Dolphin
  and Flycast pop-up positions aren't settable. No in-game overlay of
  romforge's own.

## Dashboard (2026-12-17, built)

Asked for by the owner: a visual breakdown of the library (games,
platforms with and without their BIOS, saves, storage, games left to
convert) and a card of trusted, popular retro gaming news by RSS. Built
as the app's Dashboard screen and `dashboard` / `news` in the CLI; detail
in GUIDE.md ("Dashboard"). Still open: not yet run against the owner's
own library or the live feeds from their machine (the cloud container
can't reach the sites); feeds of the owner's own choosing (only the
checked list for now).

## More metadata sources (researched and decided 2026-12-17)

Research doc: https://claude.ai/artifact/9bUAPUHoCU89zjPCfrWZw9 (owner asked
for all seven steps). redump.org and DAT-o-MATIC were read from the owner's
machine; the cloud can't reach them.

**Findings.** DAT-o-MATIC lists 297 DATs, libretro's No-Intro mirror 91,
about a month behind (its copies carry libretro's build date). DAT-o-MATIC's
download page is now a terms gate, so romforge keeps taking No-Intro from
libretro and never clicks through the terms; hand imports still work.
Redump has 26 systems romforge didn't use, and extras: SBI (PS1, PC, Mac),
cues, GDI (Dreamcast and the Naomi family) and PS3 keys.

**Steps, in order:**
1. *(built 2026-12-17)* The table: No-Intro's Wii (Digital) (`.wad`),
   PS3 (PSN), PSP (PSX2PSP), ZX Spectrum +3 (`.ipf`) and Videopac+ from
   libretro's mirror; Redump's `qis` (Playdia), `pc-88`, `pc-98`, `x68k`,
   `palm`, `naomi2` and `vflash` (on V.Smile), with the disc extensions
   those systems lacked; new rows Arduboy (`arduous`), J2ME (`freej2me`),
   Pocket PC (Redump `ppc`) and Pippin (Redump `pippin`). Left out: the
   Xbox 360 No-Intro DATs (STFS packages with no extension, which the
   scanner never hashes), Zeebo (multi-file packages, no emulator), and
   PSP UMD Video/Music and Xbox 360 Title Updates (not games).
2. *(built 2026-12-17)* Redump's extras (`discfix.rs`, `dat extras`, DATs
   → Advanced → Disc files from Redump): cue and GDI sheets for loose
   tracks (renamed to the files on disk), SBI beside LibCrypt PS1 games,
   `.dkey` beside PS3 ISOs; one undoable batch. Convert takes Redump's cue
   for tracks without one. Packs: flat zips named by DAT game, no ETag or
   length (checked on the owner's machine). *Open:* decrypting PS3 ISOs in
   Convert (the region table's ends are documented nowhere; wants a real
   disc to test against), and SBI files following a game Cleanup renames.
3. *(built 2026-12-17)* MAME software lists (11.5 above): 49 systems'
   lists in the table (`softlists`); Enrich fills publisher, date, serial
   and native title by SHA1 for one-ROM games (`enrich/softlist.rs`,
   source `mame`, Wikidata's place); Microvision's list is its DAT (the
   DAT parser reads `<softwarelist>`). *Open:* parent/clone links for
   1G1R and cartridge hardware (PCB, save type) in Details; multi-ROM
   carts (NES, SNES splits) can't match a whole file.
4. *(built 2026-12-17)* Switch metadata from blawar/titledb (MIT) by
   title ID (`nx/titledb.rs`): `dat download` for Switch stores its names
   as serials, so Search suggests a name for an NSP by its ticket's title
   ID; Enrich fills description, publisher, genres, players, date and the
   Japanese name, and the eShop's icon, banner and a screenshot. *Open:*
   an XCI gives no title ID yet (its secure partition's ticket-less NCAs
   would need the header key), so XCIs are suggested by name only.
5. *(built 2026-12-17)* PCSX2's GameIndex (GPL-3.0, fetched at run time;
   PS2 native titles and compatibility) and DuckStation's gamedb (CC
   BY-NC-ND 4.0: a user download, `ExtDb::DuckStation`; PS1 developer,
   publisher, date, genre, players, analog/rumble, native title,
   compatibility), by serial (`serialdb.rs`). Details shows the
   compatibility as Emulation. *Open:* DuckStation's `libcrypt` flag and
   PCSX2's per-game fixes aren't used (romforge's own PCSX2/DuckStation
   settings could follow them).
6. *(built 2026-12-17)* Hasheous by SHA1 (`enrich/hasheous.rs`), for
   DAT-verified games still missing a publisher or year: publisher, date,
   description (not its AI text), Wikipedia. Checked on the owner's
   machine: the lookup needs no key, but its IGDB proxy (the game's full
   IGDB record) needs a registered client key, so "IGDB data without a
   key" is only the IDs. *Open:* its logo (`/api/v1/images/<id>`) as
   art; using its IGDB, RetroAchievements and LaunchBox IDs to make those
   lookups exact; naming files no DAT knows (its DATs include TOSEC,
   WHDLoad, PureDOSDAT) as Search suggestions.

## Identification by format (asked for and built 2026-12-21)

Asked: "top tier accuracy when identifying ROMs by their format". The
copier-header table already had every header skipper No-Intro's DATs use
(iNES, FDS, Lynx, A7800) and the others (N64 byte orders, SMD, SNES/PCE
copier headers); the gaps were formats that hold the DAT's image but
were never hashed as it.

**Built:**
- `plain.rs`: CSO (v1, maxcso v2), ZSO, GCZ and ECM read back as the
  image they were made from, as a stream; the scan hashes that image
  (as it already did for RVZ and Z3DS), so they are *matched*, not
  *Likely: compressed image*. One that doesn't decode is hashed as it is.
  Cleanup's `open_part` reads them the same way: CSO/ZSO and ECM'd
  tracks become CHDs, GCZ an RVZ. `cso`/`zso` added to PS2's extensions,
  `gcz` to Wii's; `Game.bin.ecm` counts as a `.bin`.
- `plain/ecc.rs`: a raw CD sector's EDC and ECC rebuilt (ECMA-130, XA).
  Checked bit for bit on 30,467 Form 1 and 1,533 Form 2 sectors of the
  owner's Vagrant Story (USA) CHD.
- `headers.rs`: trimmed DS (`nds-trim`) and 3DS (`3ds-trim`) cards are
  hashed a second time filled with `0xFF` to the card size their header
  gives. Checked on the owner's Super Mario 64 DS (Europe) cut to its
  data plus RSA signature: the filled hash is the whole card's SHA1.
  Patches apply to the whole card.
- Cleanup: a matched RVZ or Z3DS file is "already" that format by its
  own extension too (a DAT names the plain `.iso`/`.3ds`).

**Open:**
- Mode 1 sectors (ECM type 1) aren't yet checked on a real disc (no
  Mode 1 disc in the owner's library); they share the ECC code with the
  checked Mode 2 ones.
- A whole disc as one `.bin` with a multi-track cue (chdman's default
  `extractcd`) could be split at its cue's INDEX points and each track
  hashed as Redump's; Organize would then have to move the bin and cue
  as one.
- A CSO/GCZ/ECM inside a zip or 7z gives only its ID (no seeking there).
- Not lossless, so never verifiable: WBFS, Wii CISO, NKit, PBP; trimmed
  GBA (filled with `0x00` or `0xFF`, no header says which or how far).
- WIA, and RVZ with bzip2/LZMA, aren't read (Dolphin writes zstd RVZ).

## A game's files as one game (asked for and built 2026-12-21)

Asked: "make sure romforge can correctly display, sort and recognise
multiple files that all relate to a single rom, e.g. .bin and .cue or
ScummVM files". Already there: a matched disc's cue and tracks are one
game (the DAT lists them together), unknown cue/GDI sheets join their
tracks, ScummVM and DOS folders and archives are one row each, import
writes `.m3u` playlists and Play starts them.

**Built:**
- Scan: `.toc`, `.mdf`, `.m3u`, `.ccd`, `.sub`, `.mds`, `.sbi`, `.lsd`
  read on every platform (`.mdf` images weren't hashed at all, `.m3u`
  only for PC-88). A playlist's lines go in `sheet_files`; cdrdao TOC
  sheets are parsed (`FILE`/`DATAFILE`).
- Library: companions join the file of the same name, a playlist its
  discs (`view/discsets.rs`); a multi-disc release is one game, its other
  discs under **Other discs** (`Category::Disc`) instead of Other regions.
- Launch never starts a companion.

**Open:**
- Organize and cleanup move a game's DAT files only: a `.sbi` or the
  user's own `.m3u` stays behind in the old folder (the `.sbi` should
  follow the disc, renamed after it, CHD too).
- Launch doesn't start from `.ccd`/`.mds`/`.toc` (DuckStation and
  Beetle read some; which emulator reads which not checked).
- No external tools (house rule 7): CloneCD and Alcohol images aren't
  converted to CHD (chdman reads cue, toc, gdi, nrg, iso). A native
  `.ccd` -> `.cue` writer would let them convert.
- Unknown discs named "(Disc N)" with no playlist stay one row each.

## Screen filters over every emulator (asked for and built 2026-12-22)

romforge's own looks (tube television, handheld screen, light scan lines,
sharp pixels), the same whatever the emulator, off until turned on (GUIDE,
Screen filters). One ReShade FX file of romforge's own, read by gamescope in
Game Mode and by vkBasalt elsewhere. Tried over mGBA (through Zink) and
RetroArch (Vulkan) with vkBasalt 0.3.2.10 on a software Vulkan driver.

Open:

- Not tried yet: gamescope and a real Steam Deck (its way in was read in
  gamescope's source, and its own shader compiler takes the filters), a real graphics card's speed, Flatpak emulators, and
  a filter with frame generation at once.
- The handhelds' colours are hunterk's and Pokefan531's public domain
  figures. Newer instrument readings (Handheld-Color-Space-Project) follow
  a GBA SP's and DS Lite's greys far better, but state no licence: ask
  their author before shipping anything made from them (house rule 10).
- Arcade games' screens that stand on their side (no lines until known);
  PAL games' 288 lines; a strength setting; the in-game ring.

## Frame generation with lsfg-vk (asked for and built 2026-12-22)

Asked: romforge crashes with the Decky LSFG-VK plugin on; make lsfg-vk an
optional feature, with its settings in the app and the fullscreen mode.

**Built:** romforge's own windows keep lsfg-vk (and the plugin's Zink
switch) out; frame generation, motion detail and performance mode per
game, emulator or everywhere, changeable while a game plays; the Flatpak
layer installed from Flathub on request (GUIDE, Frame generation).

**Open:**
- Not tried with the real lsfg-vk or on a Deck. The crash itself wasn't
  reproduced: with a stand-in layer and Zink on, the released app loads
  the layer into its window and this build doesn't.
- The in-game ring has no frame generation action yet.
- OpenGL-only emulators could go through Zink.
- lsfg-vk's pacing and HDR options aren't offered.

## Every distribution and Linux handheld (asked for 2026-12-21, built)

The owner: not just the Steam Deck, but every Linux distribution, with
the Deck and other Linux handhelds in mind.

Built:

- Pads: Dolphin and RPCS3 get Steam Input's virtual pad wherever it is
  (any handheld or desktop under Steam), Dolphin under the SDL name Steam
  gives it (`SteamVirtualGamepadInfo`, slot 0). Cemu, the yuzu line and
  Ryujinx too wherever Steam's first virtual pad has the version and
  evdev name their GUIDs were built from (researched from SDL's and
  yuzu's source: the GUIDs are Steam's virtual pad's, not the Deck's).
- An .rpm (Fedora, openSUSE) beside the .deb in each release; its
  libraries required by file name.
- Steam found in `~/.steam/debian-installation` and the Snap's folder;
  RetroArch cores in Debian's multiarch folder for any CPU; the Flatpak
  looks in `/usr/games` and can read `/media` and `/mnt`.

Still open (needs hardware, or a decision):

- Not tried on a non-Deck handheld: the SDL name Steam reports there
  (Bazzite presents most handhelds' pads as a DualSense).
- Ryujinx's CRC zeroing is inferred from EmuDeck's id, not read in its
  source (its repositories weren't reachable).
- A Steam Input template for other controller types (`controller_ps5`,
  Xbox) with the hotkeys on back paddles, where a handheld has them.
- No aarch64 builds (ARM handhelds); no update check inside the .rpm.

## Guides and a game's achievements (asked for and built 2026-12-22)

A Guide tab for the owner's own files, an Achievements tab for each game,
and RetroAchievements' guides on that tab and the Achievements page; how
they work is in GUIDE.md ("Guides", "RetroAchievements").

Sources looked at (coverage measured on the owner's 84 games):

- *RetroAchievements' guides wiki*: used. About 320 games, listed by the
  site's game ID (12 of the 84). No licence stated, so fetched by each
  user and never shipped (rule 10).
- *StrategyWiki*: text CC BY-SA 4.0, 22 of the 84 by Wikidata's P9075, but
  its robots.txt bars `/w/` (its API) and it answered a script with 403:
  not without asking its owners. Many of its guides are unfinished.
- *GameFAQs*: the authors keep the copyright and allow hosting there only:
  a link at most (P4769, 60 of the 84).
- *Scans of printed guides* (archive.org): copyrighted, and some were taken
  down at Nintendo's request: not used. Of its strategy guides collection
  (3,773 items) 31 have a licence set, none believable for a game of the
  84; the GameFAQs dumps there state none. A search opens in the browser.
- *Wikibooks* (owner's choice, 2026-12-22): used. CC BY-SA 4.0. Its
  robots.txt allows `/wiki/` pages, not its API. 69 books on console games
  were looked through; `guide/wikibooks/books.tsv` lists the usable ones
  (9 of the 84 games), and its own "completed" labels aren't reliable.
  Left out: books citing outside FAQs nothing shows may be copied (Medal of
  Honor: Frontline, Mario Adventure, Infiltrator II), and pictures hosted
  on Wikibooks itself (fair use).

Still open:

- Republishing RetroAchievements' guides (a mirror, or shipped copies)
  needs its members' or the site's permission.
- StrategyWiki in the reader, if its owners agree.
- Highlights, notes and OCR in a PDF guide, as manuals have.
- Not tried with a real account, nor in WebKitGTK.

## The window by game pad (asked for and built 2026-12-22)

Asked: "make sure that window mode of romforge can be fully navigated via
any recognized gamepad". Before, a pad moved the library's list and the
focus inside a dialog, and nothing else.

**Built:** `app/src/pad/` (GUIDE has how it works): focus by place on
screen everywhere, own drop-down list, keyboard, questions and file picker
(`browse.rs`) in place of the ones a pad can't use, several games picked
with Y, the right stick scrolling, manuals marked with a box, the pad bar;
Steam's silent virtual pad no longer mutes the real one. Checked in
Chromium with simulated presses and made-up data: from every control each
direction was pressed, and every page, Settings tab, Details tab, toolbar
menu and eleven dialogs reached all their controls.

**Open:**
- Not yet tried with a real pad, nor in WebKitGTK; an emulator's own tab
  in Emulator Settings and the dialogs that need real files (BIOS import,
  scan preview, flagged files, unpacking) weren't opened in the check.
- Dragging files in and closing the window need a mouse or the desktop
  (every drop has a button beside it).
- The keyboard has no uQ hand-over, as the fullscreen search has.

## Quality of life from other launchers' users (asked for 2026-12-22)

The owner asked what LaunchBox, RetroDECK and EmuDeck users ask for that
romforge lacks. Twenty ideas came out of their forums, feature boards and
issue lists, each checked against the code; the owner picked six to build
first.

*(Built 2026-12-22.)* The window's lists (Favourites, Recently played,
Most played, Never played, Hidden) beside the filter, favourites set from
the window; a game's menu on a right click or a pad's Select (Play,
favourite, hide, Show in folder, Copy its path); hiding a game or a whole
platform, in both modes and the CLI (`hide`); the triggers jumping by
letter in both modes, and typing a title in the window's list; Random
game in both. The detail is in GUIDE.md ("Desktop app").

*(Built 2026-12-22.)* Updating the emulators romforge installed: the
Emulators list says which are behind and has Update and Update all
(GUIDE.md, "Emulators by platform"). Not run against GitHub, Flathub or a
real Flatpak installation (none is reachable from where it was built):
the pieces are tested with made-up release lists and files.

Still open: none of it was tried on a real pad or in WebKitGTK (run in
Chromium with a simulated pad); Show in folder was not run against a real
file manager, and does nothing in Game Mode, which has none; uQ's launcher
and `games` still list hidden games.

The owner then asked for the other fourteen (2026-12-22), built in
batches.

*(Built 2026-12-22.)* Titles sorted without "The", "A" and "An", and
more sorts in the fullscreen mode (Platform, Most played, Last played);
a game marked as playing, finished or dropped, with a list for each;
words left out of the filter ("soccer -fifa").

*(Built 2026-12-22.)* Collections of your own, and a search saved as
one; filters in the fullscreen mode (genre, players, region; a game's
genre and players now ride on its row); Find a setting in Settings (it
reads the tabs themselves, so nothing lists the settings twice).

*(Built 2026-12-22.)* A game's facts edited by hand: one set by hand is
the user's, and Enrich never replaces it (that is the choice of what
Enrich replaces: per fact, by setting it; no separate list of locked
fields). The screenshots you took, on the game's Details (RetroArch's
only: no other emulator is pointed at `Screenshots/` yet; not on the
fullscreen mode's game page).

*(Built 2026-12-22.)* The console's language set once for every
emulator that keeps it in its config (not the Switch emulators yet: their
key wasn't read from source). Resume where you left off reaches Flycast
and mGBA beside RetroArch (per game in RetroArch, as before; DuckStation
and PCSX2 keep a resume state but only load it when asked, PPSSPP only
loads). Player 1's controller: RetroArch's reserved device, so RetroArch
only; the standalone emulators map controllers in files of their own.

*(Built 2026-12-22.)* A copy of `Saves/` in a second folder
(`saves::mirror`): out after every game, in only when asked, never a
delete, a file only replaced by a newer one; the folder is a settings row
of its own (`saves_copy_dir`), not part of `Settings`. Chosen games as
Steam entries of their own (`steam::games`): marked per game, Steam's
list made to match in one step, each entry starting romforge with
`--play=`, which quits with the game. Not tried against a real Steam.

*(Built 2026-12-22.)* Bezels: a plain frame of romforge's own, drawn in
code per picture shape and screen size (`launch::bezel`), shown by
RetroArch as an overlay through the system's `--appendconfig` file. No
pack is shipped or downloaded: none found is CC0, and the Bezel Project's
has no licence. Seen in a real RetroArch (1.18, software GL) at 1920x1080
and 1280x800: the opening met the picture to the pixel. Not built: frames
for the standalone emulators (no overlay layer; a .fx pass could draw
one), per-system artwork, and downloading someone else's pack.

Shaders are romforge's own filters, below.

## Later ideas (parked, do not build yet)

- Online lookups for files that stay unknown: RetroAchievements hashes
  (the Web API key, milestone 28, could now name them), ScreenScraper (keys); Hasheous needs neither, see
  milestone 11.
- Redump update check without re-downloading (Redump has no version index).
- The regions seed from remustwo for 1G1R (clone lists: 12.2).
- From ES-DE, LaunchBox Big Box, RetroDECK and EmuDeck users (reviewed
  2026-12-16; Random game, jumping by letter and Never played were built
  2026-12-22, above): a platform's own look (background art and colour per platform, as
  ES-DE's and Big Box's system views); the platform's intro video on
  the carousel; custom collections beside Favourites; an
  Unfinished list; a second screen for the marquee (Big Box's marquee
  view, ES-DE's dual screen); themes asking for the screen's shape
  (ES-DE's aspect-ratio variants) beyond `data-fs-aspect`.
