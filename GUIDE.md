# romforge guide

Everything the [README](README.md) leaves out: the command-line tool, how
romforge identifies and moves files, every part of the desktop app, the
theme format, and how to build it. [PLAN.md](PLAN.md) has the milestones
and what is still open.

- [Command line: quick start](#command-line-quick-start)
- [How identification works](#how-identification-works)
- [Organize](#organize-dry-run-apply-undo) · [Metadata and art](#metadata-and-art) · [Launch](#launch) · [Emulators](#emulator-settings-cores-and-installs)
- [The RomForge folder](#the-romforge-folder) · [BIOS files](#bios-files) · [Manuals](#manuals) · [Guides](#guides)
- [DOS, ScummVM and Japanese computers](#dos-scummvm-and-japanese-computers) · [Arcade](#arcade-mame-and-fbneo) · [Patches](#patches-translations-and-hacks)
- [Cleanup and rename](#cleanup-and-rename-dry-run-apply-undo) · [CLI and app: the same features](#cli-and-app-the-same-features)
- [Desktop app](#desktop-app) · [Fullscreen themes](#fullscreen-themes) · [Community themes](#community-themes) · [Steam, the Steam Deck and other handhelds](#steam-the-steam-deck-and-other-handhelds)
- [On the uQ desktop](#on-the-uq-desktop) · [Packages and building](#packages-and-building) · [Source layout](#source-layout) · [Licences and credits](#licences-and-credits)

Scanning and identifying only read your files. Only the apply commands
write: `organize apply` moves and renames them; `cleanup apply`, `import
--apply` and `convert --apply` repack them; `patch --apply` writes a
patched copy and `firmware import --apply` copies BIOS files. Each shows
its plan first (without `--apply`) and is journaled for undo.

## Command line: quick start

This runs against the synthetic fixtures in the repo (no real ROMs) and
identifies them end to end:

```bash
export ROMFORGE_DB=/tmp/romforge-demo.db
cargo run -p romforge-cli -- dat import fixtures/dats/*.dat
cargo run -p romforge-cli -- scan fixtures/
cargo run -p romforge-cli -- report
cargo run -p romforge-cli -- report --dat 7 --missing
```

`scan` prints one line per file or archive member:

```
matched       roms/nes/Test NES (iNES).nes [ines]  Test NES (iNES)
matched       roms/archives/Mixed.7z#Test MD.md  Test MD
candidate     roms/gb/CRC Only.gb  CRC Only
duplicate     roms/gb/Test GB.gb  Test GB
unknown       roms/unknown.bin
scanned 17 entries (19.8 KiB) in …/fixtures: 14 matched, 1 candidate, 1 unknown, 0 wrong_system, 1 duplicate, 0 manual, 0 sheet; skipped 14 non-ROM files (.dat 8, .xdelta 2, .mkv 1, .nfo 1, .txt 1, .url 1); skipped 1 symlinked folder
```

Only files whose extension some system uses (the `extensions` column in
`crates/romforge-core/src/systems/table.rs`) are hashed, plus `.zip`/`.7z`/`.rar`; the
same rule applies to archive members, so a `.url` or `.nfo` in a zip is
skipped. `--all-files` hashes everything. The folder you name may be a
symlink, but symlinked folders inside it are never followed. Files and
archives are hashed on one thread per CPU (at most 8), largest first; a
single solid `.7z` is still read as one stream. `-j 1` hashes one file at a
time, kinder to a spinning disk. Long scans show progress on stderr; `-q`
keeps it quiet. A file that can't be read is listed with its error and the
scan goes on; so does one that trips a fault in one of romforge's readers
("romforge couldn't read it: …"), which is read again next scan. Sizes
and counts inside a file (an RVZ's ranges, a WUA's offsets, an xdelta's
windows) are checked before anything is allocated for them.

On your own collection, get DATs first, then scan a folder.

```bash
romforge-cli dat download SNES PlayStation    # or --all for every system
romforge-cli dat recognise ~/roms             # which systems a folder's files are for
romforge-cli dat download --mine              # only the systems your scanned files are for
```

`dat recognise` (the app's **Download DATs for my systems**) tells a
file's system without hashing it or needing a DAT (`recognise.rs`): by
its game header (`ident.rs`: a checksum, magic or boot file) or a copier
header's magic (`headers.rs`), else an extension only one system uses
(`.sfc`, `.gba`), else, for an extension many share (`.bin`, `.iso`,
`.cue`), a size-only copier header, a folder named after one of them
(`PSX/`, `Sega Saturn/`: its key, name, DAT, Redump, LaunchBox or BIOS
names) or the system the folder was scanned for. Only a file whose
extension is shared has its first bytes read (1 MiB at most); zip
members are read the same way, 7z and RAR members by name. What nothing
singles out stays unrecognised (it is never given a default system), and
the DATs for all systems cover it. A recognised system only picks which
DATs to download: it is never a match. Refresh's online lists use the
same recognition for "the systems you have files for".

`dat unused` lists the systems whose DATs are in but that none of your
files are for, and `dat remove KEY… | --unused` (DATs → Advanced →
**Remove DATs for systems I have no games for**) removes their DATs,
serial and clone lists; `dat download` brings them back.

Downloading again asks first. Each DAT, serial list and clone list's
server validator (its `ETag`, else `Last-Modified`) is kept in
`settings` as `http:<url>` and sent back as `If-None-Match` /
`If-Modified-Since` while what it downloaded is still in the library; a
304 counts as "already imported" and nothing is fetched or parsed
(`fetch/fresh.rs`, `library/fresh.rs`). Enrich's libretro metadata files
(`metadat/<field>/<system>.dat`, libretro's own DATs) are kept the same
way in the cache folder's `metadat/` (`enrich/metacache.rs`), so a run
reads unchanged ones from disk. The folder can be deleted at any time.

The library keeps DATs as rows, not files. ROM hashes are bytes
(`roms.crc32_bin`, `md5_bin`, `sha1_bin`: read back with
`lower(hex(…))`, looked up with `unhex(?)`), and a ROM named after its
game and more (`Game (USA).sfc`) keeps only `char(1)` and the rest in
`roms.packed_name` (read with `db::rom_name!`), migrations 54 and 55: on
every No-Intro DAT plus FBNeo and MAME 2003-Plus (369,000 ROMs) the
library went from 85 MB to 65 MB. When removed or replaced DATs leave a
quarter of the database free (and at least 4 MB), the batch that freed
it ends with a `VACUUM`.

Cartridge systems (`[no-intro]` in `dat systems`) get No-Intro DATs from
[libretro-database](https://github.com/libretro/libretro-database)'s mirror,
because DAT-o-MATIC only hands DATs out through its download form. Disc
systems (`[redump]`) get Redump's game and BIOS DATs from redump.org. Home
computers (`[tosec]`) get TOSEC's DATs from the latest pack on
[tosecdev.org](https://www.tosecdev.org) (one ~100 MB download, skipped once
that release is imported; one system's share can be hundreds of DATs, so
the app's progress counts them inside the pack: "105 of 264 DATs; TOSEC
Commodore C64: 120 of 480"). Stop is heard between those DATs: the ones in
stay, and the next run goes on with the rest without reading the done ones
again. A release counts as in only once all its DATs for a system are (a
`tosec:done:<system>:<name>` row in `settings` holding the release's URL,
emptied when a run starts). The database syncs to disk at checkpoints, not
on every commit (`synchronous = NORMAL` with WAL: a crash loses nothing, a
power cut at most the last commits), so the commit per DAT stays cheap on a
hard disk. `--extras` adds libretro's ROM hack and homebrew
DATs (`[hacks]`, `[homebrew]`). Run it again to update; an unchanged DAT is
left alone. Downloads are spaced
out per site and never saved to disk; the DAT ends up in the database.

DATs you downloaded yourself import too, as `.dat` or as a zip of one or
many (read in memory): `romforge-cli dat import ~/Downloads/No-Intro*.zip`.
`romforge-cli dat check` compares imported No-Intro DATs with DAT-o-MATIC's
latest versions.

Use `--system NES` (keys: `romforge-cli dat systems`) or `--dat ID` to say
what a folder should contain; without it, every DAT is tried. Without
`--db` or `ROMFORGE_DB` the database is the RomForge folder's (once `home
create` made one), else `$XDG_DATA_HOME/romforge/romforge.db`
(`~/.local/share/romforge/romforge.db`).

`scan --dry-run` shows what a scan would find (each game's status, and which
are new) on a throwaway copy of the library and keeps nothing, as the app's
Scan folder [dry run] does.

While no DAT is imported, `scan` (as the app's Scan folder) offers to
download them first at a terminal: the DATs of the systems recognised in
the folder, or every system's when none is; in a script or
with `-q` it only says so on stderr. Files scanned without DATs are
identified once DATs are imported, without a rescan.

Rescans are incremental: a file whose size and modification time haven't
changed since it was hashed keeps its hashes (`--rehash` reads everything
again). A scan writes each file (an archive with all its members) once it
is read, committed every two seconds, so a scan that is stopped or fails
keeps the files it finished; they are looked up in the DATs by the next
scan (or any identify), and the file it was reading is read again. Stop
is seen inside a file too (between chunks of a big image, a CHD's hunks
and an archive's members), and a database error stops the hashing at
once. The bar moves inside a CHD as its hunks are read (`ChdOut::Hunk`,
`Visit::Reading`, about every hundredth of the file), not only when the
whole disc is done. Cleanup & rename writes a CHD with its hunks
compressed on several threads (chd 0.4's `HunkCompressor`, one per CPU up
to 8, `cleanup/chd/hunks.rs`), stored in order. An archive with nothing to hash in it is remembered by its size and
time (`scan_stamps`), so the next scan doesn't read it again, unless the
DATs changed since (it may be an arcade set now), it holds a patch, or
another romforge version read it. Files are found by content through an
index on their SHA1 and size. `romforge-cli games` lists games the way the app does;
`games --json` (`--platform`, `--status all|verified|incomplete|unidentified`,
`--search`, `--sort`, `--desc`, `--limit`, `--offset`) prints
`{total, games[]}` and `browse` the same with positional choices (for a fixed command line), `overview [--json]` the totals, platforms, recent
additions, BIOS and DATs still missing. Both only read; uQ's Settings page
for romforge runs them.

## How identification works

- Every file, and every member of a `.zip` or `.7z`, is hashed as a stream
  (CRC32, MD5, SHA1). Archives are never unpacked to disk. A member's
  first bytes are read for the game's own ID as a plain file's are,
  including a compressed disc image's header (a `.wbfs`, `.rvz`, `.ciso`
  or `.cso` in a zip or 7z gives its game's ID and platform).
- A `.rar` (RAR 1.5 to 5) is read the same way, only read (nobody may
  write RAR: RARLAB's licence). It is decoded on a thread of its own and
  each wanted member handed over through a small channel (`rar.rs`); a
  solid archive's other members are decoded and dropped. A volume set
  (`Game.part1.rar`, or `Game.rar` with `.r00`) is read from its first
  volume, the others passed over; it is stamped by every volume (sizes
  added, the latest time: `Stamp::of_set`), so a change to any of them
  reads the set again on the next scan. An encrypted RAR, or a member the
  reader can't decode, is that file's error with the reason; a member
  that fails its checksum is an error, never a short member. Patches,
  ScummVM games and Cleanup's sources can be in a RAR too. Play on a
  game in a RAR says to repack it (no emulator reads RAR), and Cleanup
  & rename repacks it into a zip (or the disc's format), checked against
  the DAT before the RAR goes to the trash.
- A `.chd` is read as its tracks: each CD track is rebuilt as the Redump
  `.bin` it came from and hashed as a member; a DVD CHD as one `.iso`.
- A Z3DS file (Azahar's compressed 3DS games: `.zcci`, `.zcia`, `.zcxi`,
  `.z3dsx`) is hashed as the file it holds, its zstd stream read straight
  through, so it matches the DAT like a zip member.
- A compressed image that gives back the very image it was made from is
  hashed as that image, so it matches the DAT's plain `.iso` or `.bin`
  (`plain.rs`): PSP and PS2 CSO (v1 deflate, maxcso's v2 deflate or LZ4)
  and ZSO (LZ4), Dolphin's GCZ (GameCube and Wii), a GameCube or Wii RVZ
  (zstd), and an ECM'd CD track (`Game (Track 1).bin.ecm`: each sector's
  sync, EDC and ECC rebuilt, the whole image checked against the EDC the
  file ends with). Cleanup reads them as that image too, so a CSO or an
  ECM'd track can become a CHD and a GCZ an RVZ. One that doesn't decode
  (a cut file, another compression) is hashed as the file it is, and its
  header still gives its ID. WBFS, Wii CISO, NKit and PBP drop parts of
  the disc, so they give only their ID and size (see Search below).
- Wii U: every form Cemu loads is scanned: a disc (`.wud`, or `.wux`, its
  deduplicated form), a `.wua` archive, a `.wuhb`, a decrypted title
  folder by its `code/<name>.rpx`, an eShop download by its `title.tmd`.
  WUX and WUA are read in place, never unpacked. Only the eShop
  downloads' TMDs have a DAT with hashes (No-Intro's "Wii U (Digital)",
  partial); there is none of discs, so a disc, WUA or folder is named in
  Search by the product code its header or `meta/meta.xml` gives, from
  libretro's Wii U list (from GameTDB), as "identified by you", never
  verified. Organize and Rename & Cleanup leave a title folder (and an
  eShop download) as it is: Cemu reads the whole folder.
- If a copier header or another byte order is found, the data is hashed a
  second time in the DAT's form. The one table is in
  `crates/romforge-core/src/headers.rs`: iNES/NES 2.0 (16 bytes,
  `NES\x1A`), FDS (16, `FDS\x1A`), Lynx (64, only with `LYNX` magic),
  Atari 7800 (128, `ATARI7800` at offset 1), N64 `.v64`/`.n64` byte orders
  (hashed as `.z64`), Super Magic Drive `.smd` interleave, SNES and PC
  Engine copier headers (512, when `size % 1024 == 512`), and trimmed
  Nintendo DS and 3DS cards (the unused end, all `0xFF`, cut off): a DS
  header whose logo and header CRCs hold gives the chip size (128 KiB <<
  byte 0x14) and the end of its data (0x80); a 3DS card image (NCSD)
  gives its size and its partitions'. A file at least as long as its
  data and shorter than its card is hashed filled back with `0xFF` to
  the card's size, as No-Intro lists it.
- **matched**: size + SHA1, or size + MD5 when the DAT has no SHA1.
- **candidate**: only size + CRC32 agree, because the DAT has nothing
  stronger. A stronger hash that disagrees rules the ROM out.
- **wrong system**: no hit in the folder's scope, but a real hit outside
  it: another system's DAT, or (for a folder scoped to one DAT) another DAT
  of the same system.
- **duplicate**: matched ROMs that another copy already provides. The copy
  that holds more of the game in one archive or folder keeps them; ties go
  by path order. Empty files match nothing.
- **manual**: no hash match in scope, but you named it in Search
  ("identified by you", or "translation / hack of X"); never verified.
- **sheet**: a cue (or GDI) sheet that matches no hash but names exactly a
  game's tracks, all matched beside it (a rewritten sheet).
- **unknown**: nothing. Search suggests what it may be (see below).

A game is **have** when all its data ROMs are matched. Cue sheets are text
that tools rewrite freely, so a disc whose tracks all match but whose `.cue`
differs from the DAT's is still have, marked `cue differs` in
`report --dat`.

When no hash matches, Search **suggests** what a file may be, each with its
evidence (name, header title, size, CRC32, the serial in its own header or
boot files, region, a BPS/UPS/IPS patch beside it, an RVZ/CSO/NKit image's
ID and size) and a band that is never counted as verified: *Patch of it
(proven)*, *Likely: CRC match*, *Likely: compressed image*, *Likely:
modified copy*, *Suggested: name match*, *Possible: similar name*. Names
are read as No-Intro, Redump, TOSEC or GoodTools (`names.rs`) and compared
with numeral vetoes ("Street Fighter II" never suggests "III";
`titles.rs`). A file whose name says translation or hack is offered as one
("translation of Dragon Quest III (Japan)"), shown with its base game's art.

One hash may belong to many games; every hit is kept. A DAT's source path,
SHA-256, import time and `<clrmamepro header=…>` hint are recorded.
Importing a new version of a DAT (same name, same source) replaces the old
one. Importing many DATs at once (a zip, `dat download`) re-identifies the
library once at the end, not after every DAT.

## Organize (dry run, apply, undo)

```bash
romforge-cli organize plan --from ~/roms --dest ~/roms-sorted --1g1r -v   # changes nothing
romforge-cli organize apply --from ~/roms --dest ~/roms-sorted --1g1r
romforge-cli organize undo                                  # latest batch
romforge-cli organize history
```

Only files under `--from` move (it is required, so a plan never reaches
other folders you scanned). Matched files go to `<dest>/<system>/<DAT name>` (archives keep their
`.zip`/`.7z`, loose files their extension; multi-file discs get a folder).
Nothing is overwritten, and a file that changed since it was moved is left
where it is by undo. Archives are moved whole, never split. A loose disc
moves only as a complete set, or with its own cue sheet listing exactly its
tracks (then every name is kept so the sheet still works). `--1g1r` keeps
one version per title: a release over a beta/proto, then `--regions` order
(default `USA,World,Europe,Japan`), then the highest revision. Titles that
are one game under other names ("Aero Fighters" in the USA is "Sonic
Wings" in Japan) count as one, from Retool's clone lists (BSD-3-Clause),
which `dat download` fetches with each system's DATs. `--system
KEY` narrows it down. `-v` shows why each file stays. A move across drives
is a copy checked byte for byte, keeping the file's times, then a delete.

## Metadata and art

```bash
romforge-cli enrich --art boxart,snap
romforge-cli info "Super Mario World"
```

For the games you have, in house rule 10's order (each source fills only
what the ones before it left; `enrich::fields` keeps the order):

0. The game's own file (`gamefile.rs`), with no network: the icon and
   background (`ICON0.PNG`, `PIC1.PNG`) of a PSP disc or PBP and of a
   PlayStation 3 disc image, a DS card's icon, a 3DS or Wii U game's icon
   (when it isn't encrypted), and the banner of a GameCube disc
   (`opening.bnr`), kept as icon and fanart. ISO, CSO, ZSO, GCZ, RVZ, Z3DS,
   DVD CHD and zip are read in place, passing over the blocks before the
   picture where the format can; a 7z or RAR member up to 256 MB is
   unpacked in memory. Looked at once per game (Refresh looks again); a
   file on a drive that is away is looked at next time. Change art offers
   it too, to go back to it. Not read: Wii discs (encrypted), PS3 PKGs.

1. [libretro-database](https://github.com/libretro/libretro-database), by
   DAT name, else by CRC32 with size, else CRC32 alone (never a CRC its
   files give two games, nor ROMs that point to two: house rule 8): genre, developer, publisher, franchise, release date,
   players, ESRB, serial, origin, rumble and analog support, Edge and
   Famitsu scores; and [thumbnails.libretro.com](https://thumbnails.libretro.com):
   box art, title screen, snap and clear logo (another version's picture,
   best of your Preferred regions first, when the game's own is missing).
2. Wikidata (CC0), and Wikipedia (CC BY-SA 4.0) through the article
   Wikidata links: see below. For arcade sets (which Wikidata doesn't
   list) the [Arcade Database](https://adb.arcadeitalia.net) by
   motoschifo, by set name: snap, title, marquee, flyer and cabinet, genre,
   players, year, manufacturer, series, and the history from
   arcade-history.com (shown with its copyright line); it takes one
   request at a time, which romforge keeps to. For GameCube, Wii, Wii U,
   DS and 3DS games, [GameTDB](https://www.gametdb.com), by the ID in the game's
   header: covers larger than libretro's, the whole cover, the 3D box and
   the disc or cartridge label (3DS: no 3D box; Wii U: GameTDB names files by game code and
   maker, `ARPE01`, which a WUA's or title folder's `meta.xml` gives; for a
   disc, whose header has no maker, or a game with no header read, the
   title's one ID in libretro's Wii U serial list, when it agrees with the
   header's code). Both are free, without a key, and come
   before libretro's thumbnails. In the same place, MAME's
   [software lists](https://github.com/mamedev/mame/tree/master/hash)
   (CC0, the systems table's `softlists`), by the SHA1 and size of a game
   of one ROM (a list's entry of several ROMs can't be one file of
   yours): publisher, release date (`release`, else `year`), serial and
   the native title (`alt_title`, only in another script). The lists are
   fetched like libretro's metadata files and indexed in
   `$ROMFORGE_CACHE/softlists.sqlite`, rebuilt for a list when it changes.
   For a system with no other DAT (Microvision), `dat download` imports
   its list as the DAT, each software named by its title.
   For PlayStation 2 games, PCSX2's
   [GameIndex.yaml](https://github.com/PCSX2/pcsx2/blob/master/bin/resources/GameIndex.yaml)
   (GPL-3.0; fetched from PCSX2's repository at run time, never shipped),
   by the game's serial (its DAT's, its header's, or the one you named it
   by): the native title of a Japanese game (`name` where it has a
   `name-en`) and PCSX2's compatibility (`compat` 1-6, shown in Details as
   Emulation). Indexed in `$ROMFORGE_CACHE/pcsx2.sqlite`, asked about at
   most once a day and downloaded again only when it changed
   (`serialdb.rs`; its YAML is read by a small reader of the block style
   both emulators' files use, `serialdb/yaml.rs`).
   For Switch games, [blawar/titledb](https://github.com/blawar/titledb)
   (MIT): the eShop's listing by the title ID an NSP's ticket gives
   (`nx/titledb.rs`, `enrich/titledb.rs`): description, publisher,
   genres, players, release date, the Japanese name (when the game has a
   Western one too), and the eShop's icon, banner (hero) and first
   screenshot, which come before libretro's thumbnails. The regional
   files `US.en`, `GB.en` and `JP.ja` (best name first; about 90 MB of
   JSON each, 26 MB as sent) are not kept: only an index of the
   applications (title IDs ending `000`) in
   `$ROMFORGE_CACHE/titledb.sqlite`, each file asked about at most once a
   day and downloaded again only when its ETag changed. Of several
   listings under one ID (a demo, a "Nintendo Switch 2 Edition"), the
   full game's first release is kept. Switch has no DAT, so `dat
   download` for Switch stores the names as its serials (source
   `titledb`): Search then suggests a name for an NSP by its title ID,
   never verified; Enrich takes the title ID from the files you named,
   else titledb's one ID for that name.
   Then, for a game a DAT verified that still has no publisher or
   release year, [Hasheous](https://hasheous.org) (free, no key), asked by
   the SHA1 of the game's first ROM, one request per game (its POST of
   several hashes means "all of these"): publisher, release date, a
   description (never its AI-written one) and the Wikipedia article, in
   IGDB's place. Answers, "not found" too, are kept 30 days in
   `$ROMFORGE_CACHE/hasheous.sqlite` (`enrich/hasheous.rs`); the first
   failure other than "not found" stops it for the run.
3. With keys, ScreenScraper (by the ROM's hashes), then SteamGridDB and
   IGDB (by title). Each answer has 90 seconds and 32 MB at most. A source
   that rate-limits or refuses its key isn't asked again in the run; nor
   is one down three times in a row (no connection, no answer in time, a
   server error), and the error says so (`enrich::Sources`).
   Then, for PlayStation and PlayStation 2, xlenore's
   [psx-covers](https://github.com/xlenore/psx-covers) and
   [ps2-covers](https://github.com/xlenore/ps2-covers): the cover and a 3D
   box by the game's serial (its DAT's or its disc's; four letters and
   five digits, nothing else), no key needed. They have no licence, so
   they are fetched per game and never shipped, and only fill what every
   source above left empty (`artsources/pscovers.rs`).
4. The databases you downloaded: OpenVGDB, then LaunchBox, then
   DuckStation's (PlayStation, by serial).

With Settings → "Download video snaps" (off by default; 2–30 MB each),
Enrich also fetches a short gameplay clip: the Arcade Database's for
arcade sets, ScreenScraper's (with its keys) for the rest. It plays in
Details (click it) and, muted, behind a game on the fullscreen mode's
game page once the focus rests there.

Details names where each field came from. Art goes into the RomForge
folder's `Media/<System>/<kind>/` when there is one, else under
`$ROMFORGE_CACHE/art` (default `~/.cache/romforge`); a second run asks for
nothing new, except what a newer romforge learnt to ask for
(`enrich::ASK_AGAIN_SINCE`). `--refresh` fetches again.

## Launch

```bash
romforge-cli emulator list --all
romforge-cli launch "Super Mario World" --dry-run
romforge-cli launch "Silent Hill" -e duckstation
romforge-cli emulator default                      # each platform's emulator
romforge-cli emulator default SNES retroarch:bsnes # pick one (--clear: the recommendation)
romforge-cli emulator add bsnes --system SNES --program bsnes --args "--fullscreen {rom}"
```

RetroArch (on `PATH`, the Flatpak, or Steam's; below) with the system's first installed core,
else a known standalone emulator (DuckStation, PCSX2, Dolphin, PPSSPP,
Flycast, mGBA, melonDS, xemu, RPCS3, Mednafen, Cemu, Azahar, Lime3DS, Citra, Eden, Citron,
Ryujinx, yuzu, DOSBox Staging, DOSBox-X, ScummVM, MAME; `PATH`, Flatpak or AppImage). A Flatpak emulator is given
the game's folder for that run (`--filesystem`), since it may see only
your home folder, and the RomForge folder too when romforge sets the
emulator up from it (its config there) or passes it its BIOS folder
(`-rompath`, `--extrapath`, …: only when `Bios/<emulator>/` holds a file,
so an empty one never overrides the emulator's own paths). An emulator you
add gets `{bios}` as `Bios/<its name>/`.

**Steam's RetroArch** (app 1118310, `steamapps/common/RetroArch/` in any
library `libraryfolders.vdf` lists) is RetroArch's last choice, after
`PATH`, the Flatpak and `~/Applications`. It is built for Steam Linux
Runtime 3.0 ("sniper", app 1628350), so romforge starts it in that
container with the runtime's `run` script, as Valve documents for running
outside Steam (`SteamLinuxRuntime_sniper/run -- retroarch -L <core> <game>`;
`steam::apps`, `launch/steam_ra.rs`). The container shares the home
folder; the game's folder, the RomForge folder and RetroArch's own are
shared for the run through `STEAM_COMPAT_MOUNTS` (added to any you set).
Its `/usr` is the runtime's, so cores from the host's `/usr/lib/libretro`
aren't offered to it; Steam's cores (`RetroArch/cores/`, its DLC) and
`~/.config/retroarch/cores` are, and Steam's cores are offered to any
other RetroArch too. Steam needn't be running: RetroArch only logs that
its Steam features (mist) didn't start. Without the runtime, a game that
only RetroArch could start says to install it from Steam
(`steam://install/1628350`) or to install RetroArch from Flathub. Not yet
checked on a real Steam install.
Each known emulator is started straight into the game and set to quit
when the game ends, so quitting brings you back to romforge, windowed or
fullscreen: DuckStation and PCSX2 in batch mode, Dolphin in batch mode,
RPCS3 with no GUI, PPSSPP with its pause menu's Exit and Escape quitting,
RetroArch's Close Content quitting, MAME past its game-info screen, a DOS
program closing DOSBox when it ends. Their own "are you sure?" prompts
are turned off in romforge's copy of their settings. Windowed passes each
emulator's own windowed flag, since most remember fullscreen from
before. Azahar has no such mode: stopping a game from its own menu goes
back to its game list, so quit with romforge's Quit, Stop, or by closing
its window.
**Each platform has an emulator by default** (Emulator Settings → Global,
**Emulator for each platform**; `emulator default`): romforge's
recommendation is the first one installed in the order above (an emulator
you added, the platform's standalone emulators best first, then RetroArch's
cores best first), so whatever is installed, there is one; with nothing
installed it names what Install for my games would get. Pick another and
Play uses it (kept in `settings` as `platform_emulator:<system>`); if it
is uninstalled, or can't start a game (an archive, a missing BIOS), the
recommendation starts it and the launch says why yours was passed over. A
game's own pick (the fullscreen mode's Emulator menu, `emulator pick`)
comes before the platform's (`launch/default.rs`).
Emulators you add come first. A ROM in a zip/7z goes to RetroArch as the
archive; standalone emulators only get archives if they read them
(`--archives`), since romforge never extracts. A disc starts from its sheet.
A 3DS CIA (`.cia`, `.zcia`) is an installer: the 3DS emulators install it
onto their SD card rather than starting it. **Install into Azahar** (in a
CIA's details, or `romforge-cli emulator install-cia <game or file>
--apply`) runs Azahar's own installer (`-i <file>`) with romforge's Azahar
setup, so the game goes onto the SD card romforge's Azahar uses (yours,
when romforge points at your Azahar, Lime3DS or Citra data; else
`Saves/Nintendo 3DS/sdmc/`). Azahar installs decrypted CIAs only; its
exit code says why one failed (encrypted, invalid, unreadable). Play on
the CIA then starts the installed program, found from the CIA's TMD (its
title ID and content 0) at Azahar's own place for it
(`sdmc/Nintendo 3DS/<0…>/<0…>/title/<high>/<low>/content/<id>.app`).
Until then Play refuses the CIA and says to install it; an update or DLC
CIA is installed but never started. A CIA inside an archive must be
unpacked first. Cartridge dumps (`.3ds`, `.cci`, `.cxi`, `.3dsx`) start. A PS3 `.pkg` is an installer too: RPCS3 boots a disc or a
game folder, so Play says to install it from RPCS3's File menu. Azahar (current) plays decrypted games only, and is the
only one that reads Z3DS (`.zcci`…). No Switch emulator reads NSZ or XCZ
(checked in Eden's, Citron's, yuzu's, Ryujinx's and Ryubing's source), so
Play refuses them; an NSP or XCI starts with `-g <file>` in Eden, Citron
and yuzu, and with `-r <its folder> --hide-updates <file>` in Ryujinx
(Ryubing 1.4.0; Ryujinx's last build takes the same). Encrypted dumps, the ones No-Intro's
DATs match, play in its discontinued predecessors, Lime3DS 2119.1 and
Citra's last build, and in RetroArch's Citra core (libretro's, still
built), with `aes_keys.txt` (and `boot9.bin`, `seeddb.bin` for some
games) on the BIOS page; romforge never downloads those two programs, it
uses yours (PATH, Flatpak or AppImage). A decrypted dump doesn't match
No-Intro by hash; Search names it by the product code in its header
(`CTR-P-AREE`), as "identified by you", never verified.

**A game with several versions.** Play on a game whose group has two or
more playable versions (other regions, revisions, editions, translations,
hacks) lists each, its main one first, with its own Play button and an
"Don't ask again" box, unticked to start. Ticked, the version played is kept
(`user_games`, key `always_run`, under the group's key, by the version's
title, so a rescan keeps it) and the next Play starts it without asking;
if it has gone from the library, Play asks again. A version picked on its
own in the list, or a game with one playable version, starts as it is.
Details → Versions shows the kept one with "Ask each time"; the
fullscreen mode asks in a menu with the same box, and North → Version to
play… asks again. The
core decides (`play_choice`), so the desktop, fullscreen and CLI agree:

```bash
romforge-cli always-run show "Super Mario World (USA)"
romforge-cli always-run set "Super Mario World (USA)" 2
romforge-cli always-run clear "Super Mario World (USA)"
romforge-cli always-run list
```

## Emulator settings, cores and installs

```bash
romforge-cli emulator settings                         # global and per-emulator values
romforge-cli emulator set global fullscreen false
romforge-cli emulator set duckstation program /opt/DuckStation.AppImage
romforge-cli emulator cores --refresh                  # the cores romforge's platforms use
romforge-cli emulator get-core snes9x                  # into RomForge/Emulators/cores/
romforge-cli emulator remove-core snes9x --yes
romforge-cli emulator install duckstation [--apply]    # from Flathub
romforge-cli emulator install rpcs3 --appimage --apply  # its official AppImage
romforge-cli emulator install --all [--apply]          # every emulator not installed
romforge-cli emulator install --games [--apply] [--yes] # what your identified games need
romforge-cli emulator update [NAME] [--apply]           # newer releases of the installed ones
romforge-cli emulator install-cia "Game (USA)" [--apply] # a 3DS CIA into Azahar
romforge-cli emulator import-setup pcsx2 [--apply | --undo]
romforge-cli emulator move-data rpcs3 [--apply | --undo]
romforge-cli emulator set global renderer vulkan        # every emulator, in its own words
romforge-cli emulator config duckstation               # All settings: every key in romforge's copy
romforge-cli emulator config duckstation --set 'duckstation/settings.ini:[Audio]Backend=SDL'
romforge-cli emulator config duckstation --undo
romforge-cli emulator config mame --write-defaults     # MAME's -createconfig, then list
romforge-cli emulator game-settings PlayStation "Some Game" vsync false
```

**Emulator Settings** (toolbar) has a Global tab for every emulator at
once (fullscreen, game pad hotkeys) and a tab per installed emulator,
which takes the global value unless it sets its own, plus its own
**Program**, extra arguments and config settings. The picture settings
(renderer, internal resolution, VSync, show frame rate, aspect ratio,
widescreen hack, a DS or 3DS game's screen layout) reach every emulator
that has them, each written into romforge's copy of its config in that
emulator's own words (Dolphin's `True`, Flycast's `yes`, PCSX2's
renderer `14` for Vulkan, RPCS3's `Video/Renderer`, Cemu's
`<Graphic><api>`); an emulator without a value (Dolphin has no automatic
renderer) only offers the ones it has, and one left unset gets its own
default back. The keys were read from each emulator's source, and checked
on the installed emulators (each kept them through its own quit).
**Console language** sets the language each emulated console says it has
(RetroArch, Dolphin for the GameCube, PPSSPP, Flycast, melonDS, RPCS3 and
Cemu; a PlayStation's or an Xbox's is in its BIOS, the Wii's and the 3DS's
in their system files, so those keep their own). **Resume where you left
off** saves a state when a game closes and loads it when it starts again,
in RetroArch, Flycast and mGBA; a game's Settings tab sets it for one game
in RetroArch. **Player 1's controller** (RetroArch's tab, or one game's
Settings) names the controller that plays as player 1 whenever it is
connected; `romforge-cli pads` lists the ones connected. Started from
Steam, every controller is Steam's own, so the order is Steam's to set.
**Frame around the picture** (RetroArch's tab, or one game's Settings;
`emulator set retroarch bezel true`) fills the bars beside a 4:3 or
handheld picture on a wide screen with a plain dark frame, a bezel.
romforge draws it itself, for the system's shape and your screen's size
(`Emulators/config/retroarch/bezels/`), and RetroArch shows it as an
overlay; nothing is downloaded. Consoles are held at 4:3 while it is on,
handhelds keep their core's shape, and systems with a wide or changing
picture (arcade, DS, PSP) get none. The screen's size is the first
connected display's; `ROMFORGE_SCREEN=2560x1440` says otherwise. With
integer scaling on, the picture is smaller than the frame's opening. For
the systems that get a frame, romforge's is the overlay: it is named in
the system's own file, which RetroArch reads after `retroarch.cfg`, so
an `input_overlay` set under All settings shows on the other systems
only. A
Flatpak emulator uses the same copy: it starts as `flatpak run
--command=env <id> XDG_CONFIG_HOME=… <program>`, which sets the folders
inside the sandbox over Flatpak's `~/.var/app/<id>/` ones, where only the
runtime's caches (Mesa shaders, fontconfig) are left. xemu's shader cache
follows `XDG_DATA_HOME`, so it goes to `data/` in romforge's folder for
xemu. DOSBox Staging, DOSBox-X, ScummVM and MAME
also run from romforge's copy of their one settings file, which starts as
a copy of yours (your MAME rompath, your ScummVM games) the first time.
**All settings**, at the end of each tab, lists every key in romforge's
copy of the emulator's config as the emulator names it (`[Section]Key`
in an INI file), with a toggle, a number or text, and lets you change any
of them or add one by its exact name. The keys romforge sets itself
(folders, BIOS files, hotkeys, the settings above) are locked, with why.
Changes are written when saved there, journaled with the old value, so
**Undo last change** takes the last save back; they are refused while the
emulator runs (it would write its own over them on exit). An emulator
writes its file the first time romforge starts it; most write every
setting then, MAME only on **Write MAME's defaults** (`-createconfig`),
and the rest (Dolphin, melonDS, mGBA, xemu, ScummVM, DOSBox-X) only the
ones changed, so add others by name. **Settings for this game** (a game's
Settings tab) sets RetroArch's and DuckStation's settings for one game:
RetroArch gets a game override (`config/<core>/<game>.cfg` in romforge's
copy, which `rgui_config_directory` points at; it wins over the rest),
DuckStation `gamesettings/<serial>.ini` (the serial from the disc, as
scanned: `SLUS_007.07` is `SLUS-00707`). Import my existing setup also
copies RetroArch's own overrides, and its saves and states into romforge's
folder for each platform (by the game each is named after, or the core
folder RetroArch sorted it into; one whose platform can't be told stays
where it is). RetroArch's tab lists its cores: where
each is installed, its licence (non-commercial ones are flagged and asked
about), and what the libretro buildbot has; a download goes into
`RomForge/Emulators/cores/`, which romforge looks in first; **Download
all missing** gets every core your platforms use in one go (`romforge-cli
emulator get-core --all`, `--yes` to include the non-commercial ones).

**Emulators by platform** (the Global tab) lists every emulator romforge
knows, grouped by the platforms it plays (RetroArch first, for its
cores), each with a line on what it is and its latest release: from its
own GitHub releases where romforge downloads its AppImage, else from
Flathub's listing of its Flatpak (`flathub.org/api/v2/appstream/<id>`),
kept in `emulator-versions.json` with the downloaded lists and fetched
again once a day or on **Check latest versions**; a discontinued one
shows its last release. The ones not installed have their install
buttons there. **Install all** installs every one not installed, and
**Install for my games** only what the library's identified games need
that nothing installed plays (an emulator you added, one of the
platform's standalone emulators, or RetroArch with one of its cores
count): the platform's first standalone emulator romforge can install
(Play tries those first), else RetroArch, when missing, and its best
core the buildbot has. Each comes from where its own button gets it (an
official AppImage first, else its Flatpak), the whole list is shown
before anything is installed, with what is left out and why
(discontinued, no Flatpak or AppImage, no `flatpak`, no RomForge
folder), non-commercial cores are asked about, and it runs as one job,
one that fails said and the rest going on (`obtain/all.rs`,
`obtain/catalog.rs`, `obtain/versions.rs`).

An installed emulator that is behind its latest release says **update
available** there and has an **Update** button, and **Update all** does
every one as one job (`romforge-cli emulator update [NAME] [--apply]`;
`obtain/update.rs`). It covers what romforge installs. An official
AppImage in `RomForge/Emulators/` is behind when the latest release's
file (its name, and its size, as Flycast's has the same name in every
release) isn't there: Update downloads it as Install does, checked the
same way, and the one it replaces moves to `Emulators/old/`, in place of
the one kept there before, so there is one step back (move it up a
folder, and the newer one away, to use it again). A Flatpak is behind
when `flatpak remote-ls --updates` lists it, in your own installation or
the system's (asked each time the list opens; it needs the network), and
Update runs `flatpak update` for it there; the system's may ask for your
password. An emulator from your distribution, or a program you set
yourself, is your package manager's and yours to update; RetroArch's
cores have their own updates on its tab.
romforge prefers each emulator's official build. An official Flatpak is
one from where its developers publish it: Flathub for those that publish
there themselves (verified on Flathub), Dolphin's own repository
(`flatpak.dolphin-emu.org`) for Dolphin. Flathub's Dolphin, RPCS3, mGBA
and Flycast are made by others: one you already have is used when
nothing official is installed, and its tab says so and recommends the
official build, which romforge then uses first. For RPCS3, mGBA and
Flycast the Emulators page offers their own AppImages from their GitHub
releases (checked against the SHA-256 GitHub publishes, or the size it
gives where a release has none), marked recommended, with Flathub's
build as the alternative; Flathub's RPCS3 asks on every start whether to
run an unofficial build. An emulator whose
developers make no Linux build falls back to the Linux build most used,
always marked as not official on its tab and when installing: MAME makes
only Windows builds, so a MAME of your own (your distribution's) comes
first, then Flathub's (over a million installs). Mednafen publishes only
source code and has no Flatpak: it comes from your distribution. romforge tells where an
installed Flatpak came from by reading Flatpak's own files. A program on
your `PATH`, or one you pick as an emulator's **Program**, is used as it
is. An emulator that isn't installed can be installed from its official
source with one click (a Flatpak into your own installation with
`flatpak install --user`, no password; an AppImage into
`RomForge/Emulators/`, which romforge looks in). **Import my existing
setup** copies what an emulator keeps in its usual folders (memory cards,
saves, controller mappings, settings) into romforge's copy for it; undo
takes it back: the copies go to `.romforge-trash/setup-import-<id>/`,
never deleted, since the emulator may have saved to them since (undo
names the ones changed since the import), and settings files it replaced
come back. **Your game data** (on the tabs of RPCS3, Cemu, xemu,
Azahar, Lime3DS and Citra): romforge points these at your own data where
it is (RPCS3's `dev_hdd0`…, Cemu's MLC, xemu's disk and EEPROM, the 3DS
NAND and SD card); **Move into RomForge** moves it in instead, after a
plan (what, how much, whether it fits; never over files already there).
Every file is copied and checked first; the emulator's setup uses
RomForge's copy from then on, and only then do the originals go to the
RomForge trash (one that can't stays where it was, and the move says so).
Undo puts them back until the trash is emptied, and RomForge's copy,
which the emulator has played on since, goes to
`.romforge-trash/move-<id>-undone/` rather than being deleted. Moving, undoing and
importing a setup are refused while the emulator is running (romforge's
or one you started yourself: found by its program, AppImage or Flatpak).
romforge never ships an emulator or a core.

**oysterAV and ClamAV.** romforge looks for malware with oysterAV
(`oyst-cli scan --ndjson`) when it is installed, else with ClamAV
(`clamdscan --fdpass --multiscan`, the daemon looking at several files at
once, falling back to `clamscan` when the daemon isn't running: much
slower, since it loads ClamAV's signatures again on every run and looks
at one file at a time, so running `clamd` is worth it); with neither,
nothing is checked and romforge says so.

*Imports.* The first time a scan, Refresh or BIOS import sees a file (or
sees it changed), the antivirus looks at it once the folder has been read
(progress: "checking for malware: n of m files", the bar following it). A
file found clean is remembered by its size and modification time
(`av_checked`) and not looked at again. A library's first check can take a
while (oysterAV runs ClamAV file by file: about 20 minutes for 90 archives
of 31 GB), so the files go to the antivirus in runs of at most 4 GiB or
128 KiB of paths on the command line (about a thousand files, so
`clamscan` loads its signatures as few times as it can); oysterAV's own progress lines move the count within a run, each
run's verdicts are committed as it ends (the scan's write lock is let go
between runs), and Stop asks oysterAV to stop (`oyst-cli job cancel`, the
run ended 20 s later if it hasn't) and keeps what was already looked at,
so the next scan asks only about the rest. What happens to a flagged one is Settings → Online sources →
**Check new games and BIOS files for malware** (`romforge-cli settings
--scan-imports block|warn|off`): **block** (the default) holds it out of
the library (and out of a BIOS import, the rest of the drop going ahead)
until you choose; **warn** lets it in and says so; **off** looks at
nothing. A file that couldn't be checked (the antivirus failed) is let in
and looked at again next time. A scan's dry run doesn't check. Files over
ClamAV's own size limits are passed over by ClamAV.

*Flagged files* open as soon as a job finds any (also Settings →
Flagged files…; `romforge-cli threats [--all] [--json]`). For each:
**Quarantine** (`threats quarantine ID`) moves it out of reach, into
oysterAV's vault (`oyst-cli quarantine add PATH --confirm`) when oysterAV
is installed, else into the RomForge folder's `.romforge-quarantine/`
(beside the database without one), read-only; **Restore** puts it back,
held again; **Delete** (from quarantine only) removes it for good; **Allow**
lets a false alarm in at the next scan of its folder. A scan itself never
moves, renames or deletes a flagged file.

*Downloads.* With **Check downloads for malware** on
(`romforge-cli settings --scan-downloads true`; off by default), each core,
each official AppImage, each manual and each guide saved for reading
offline is scanned after it is downloaded and verified and before it is
kept. A threat, or a scan that could not finish (no antivirus, its engine
down), removes romforge's own download and says why; nothing is kept
unchecked while the setting is on. When oysterAV is busy with another job
romforge asks again every 5 s for about five minutes. Flathub installs are
Flatpak's own business and are not scanned. `romforge-cli oysterav
[emulators|games|PATH…] [--ndjson]` looks at what is already there (the
RomForge folder's `Emulators/` and `Games/`, the Library folder, or a
path), whatever the settings say; it prints `start`, one `scanned` per
place (state `clean`, `threat` or `error`, the files and threat names) and
`done`, and exits 1 on a threat; it only looks.
`ROMFORGE_OYST_CLI`, `ROMFORGE_CLAMDSCAN` and `ROMFORGE_CLAMSCAN` point at
other programs (empty: not installed), for tests. `cargo test` and `cargo run`
in the source tree start with all three empty (`.cargo/config.toml`), so a
development run never reaches the real scanner unless you name it.

## The RomForge folder

Everything romforge keeps can live in one portable folder, always named
`RomForge`, inside a folder you pick:

```
RomForge/
  romforge.db                the library
  Games/<System>/<Title>.zip cartridges (art and details inside, in romforge/)
  Games/<System>/<Title>.chd discs, with a folder of the same name beside it
  Media/<System>/<kind>/     art (manual/ for manuals, guide/ for your guides)
  Databases/                 OpenVGDB, LaunchBox, DuckStation, ScummVM's list (made or downloaded by you)
  Emulators/                 AppImages you put there; cores/ (downloaded cores)
  Emulators/config/<emu>/    romforge's own copy of each emulator's config
  Bios/                      BIOS files (Bios/RetroArch/ is RetroArch's system folder)
  Saves/<System>/            in-game saves: SRAM, memory cards, save folders
  Saves/<System>/states/     save states
  Screenshots/<System>/
  Themes/<id>/               your fullscreen themes
  .romforge                  the marker: this folder is a RomForge folder
  .romforge-staging/  .romforge-trash/  .romforge-quarantine/
```

Every emulator romforge starts is pointed at `Saves/<System>/` where it
lets itself be: RetroArch, DuckStation, PCSX2, mGBA, melonDS, Mednafen,
Dolphin's GameCube cards (`Saves/GameCube/<region>/`, Wii games' too),
Flycast, ScummVM, MAME and the 3DS emulators; PPSSPP has no setting for
it, so its `PSP/SAVEDATA` is a link to `Saves/PSP/`. An emulator whose
old save place still holds a save (or, for mGBA, melonDS and Mednafen,
the game being started) keeps saving there, so nothing goes missing; a
save folder you set in Emulator Settings stays yours. RPCS3, Cemu, xemu
and Dolphin's Wii NAND keep saves inside their own data.

Saves made before that, in an emulator's old places, move in when you
ask (Emulator Settings → the emulator → Your saves, or the command
below): a plan first, never over a file already in `Saves/`, journaled,
refused while the emulator runs, and undone with `--undo`. All of them
move or none: one that fails puts back those already moved. Once
gathered, the emulator uses `Saves/` even if a save stayed behind
(its place in `Saves/` was taken), so its saves are never split between
two folders; undo points it back.

```bash
romforge-cli saves gather duckstation           # the plan
romforge-cli saves gather duckstation --apply   # moves them
romforge-cli saves gather duckstation --undo    # puts them back
```

On the Nintendo DS, melonDS and DeSmuME both name a save `<game>.srm` and
can't read each other's, so DeSmuME saves in `Saves/Nintendo DS/desmume/`
(melonDS keeps the system folder). A game whose DeSmuME save is already in
the system folder keeps using it there.

A DOS game in a folder starts with `Saves/DOS/<game>/` mounted over its
folder as a DOSBox overlay: what the game writes lands there, and its own
folder is never written.

RPCS3, Cemu, the 3DS emulators (when they use your own SD card) and
Dolphin's Wii NAND keep saves in their own data, so romforge copies each
game's save folder into `Saves/<system>/backup/<emulator>/` after every
game, when it changed, keeping the last five copies (Settings → Display
→ Copies of each save changes how many). xemu's saves are inside its
hard disk image (`xbox_hdd.qcow2`, or a raw image), so romforge reads each
game's folder out of it, `E:\UDATA\<title ID>\` with its name from
`TitleMeta.xbx`, into `Saves/Xbox/backup/xemu/UDATA/<title ID>/` the same
way. The image is only read (`xboxhdd`: qcow2 with plain, zero and
deflate- or zstd-compressed clusters, the Xbox's fixed partition offsets,
FATX with 16- and 32-bit FATs), never while xemu runs; an image with a
backing file, encryption or extended L2 entries is refused. A restore
writes into the image: the game's folder there now is copied out to the
trash, the copy is written into free clusters and read back, then linked
in place of the old folder in one entry write, and only then is the old
one freed (a crash before that leaves lost space, never a half-written
folder). New qcow2 clusters get their refcount first, then their data,
then the L2 entry; a compressed cluster rewritten is leaked (`qemu-img
check -r leaks` frees it). Writing is refused for an image with
snapshots, one not closed cleanly (dirty or corrupt flag) or with
refcounts other than 16 bits. Undo writes the replaced folder back, or
takes the restored one out when it replaced none.

**A copy of your saves in a second folder** (Settings → Display, or
`saves-copy --to FOLDER`): for a folder Syncthing or a cloud drive keeps
in step with your other computers, or another disk. romforge only copies
files; it talks to no service. After every game, and on **Copy now**
(`saves-copy --apply`), each file in `Saves/` that is new or newer than
the folder's is copied there (states and the backup copies too). The
other way only when asked: **Bring in newer saves…** (`saves-copy --pull`,
then `--apply`) lists the files in the folder that are newer than yours
and copies them in. Nothing is deleted on either side, a save is only
replaced by a newer one (two written within two seconds of each other
count as the same time: yours then goes out and the folder's never comes
in), and half-written files (`.part`, Syncthing's
temporary ones) are left alone.

```bash
romforge-cli saves backup rpcs3                    # copy the changed ones now
romforge-cli saves backups rpcs3                   # each save and its copies
romforge-cli saves restore rpcs3 savedata/BLUS30443-SAVE00          # the plan
romforge-cli saves restore rpcs3 savedata/BLUS30443-SAVE00 --apply  # the one there now to the trash
romforge-cli saves restore rpcs3 --undo
```

Everything in `Saves/` can be listed, each save with its game when its
serial or file name points at exactly one (read-only):

```bash
romforge-cli saves list
romforge-cli saves list --system PlayStation
```

Save states live beside the saves, in `Saves/<System>/states/`.
RetroArch (`savestate_directory`), DuckStation (`[Folders] SaveStates`),
PCSX2 (`[Folders] Savestates`), mGBA (`savestatePath`), melonDS
(`SavestatePath`), Mednafen (`filesys.path_state`), Flycast
(`Dreamcast.SavestatePath`) and MAME (`state_directory`) are pointed there
on every start, and PPSSPP's `PSP/PPSSPP_STATE` is linked to it. Dolphin
has no key, so its states stay in its own `StateSaves/`. As with saves, an
emulator whose old place still holds a state keeps writing there. Before
0.18 states went to `States/<System>/`: while that holds a state,
emulators keep using it, and the Saves page offers **Move into Saves…**
(a plan first, never over a file there, journaled, with undo).

In the app, **Saves** in the sidebar has one tab per system and one card
per game: its box art (in its box's shape; the file type when nothing
matched it), how many saves and states it has, and how long ago the
newest changed, newest first. Files matched to no game share a card when
they're named after the same content. Picking a card opens an inspector
beside the cards with a **Saves** tab (each file, size, time, how it was
matched) and a **States** tab (each slot, with the screenshot the
emulator wrote beside it when there is one). A game's Details shows a
**Saves** line ("1 save, 2 states, last 3 days ago") that opens its card.
Copies in `backup/` aren't listed.

Several systems also have their console's own view, the tab's **Console
view** (the cards of games are **By game**), drawn from the save files
themselves (titles, icons and banners are your data; the frame is
romforge's, never the console maker's art):

- **PlayStation:** every memory card in `Saves/PlayStation/` (raw
  128 KiB `.mcd`, `.mcr`, `.srm`; DexDrive `.gme` and VGS `.vgs`/`.mem`
  read-only), as the Memory Card screen's 15 blocks in a 3 × 5 grid, each
  save's icon animated (1 to 3 frames, 16 colours) and its Shift-JIS
  title (`saves/console/ps1.rs`, our own parser, not `psxmem`).
- **GameCube:** each region folder of GCIs (`Saves/GameCube/USA/`) and
  each raw card (`MemoryCardA.USA.raw`): banner, animated
  icon, the two-line comment, blocks (`saves/console/gc.rs`, `gc/raw.rs`;
  RGB5A3 and CI8 in `pixels.rs`).
- **PSP and PS3:** the XMB's Saved Data list from each folder's
  `PARAM.SFO` and `ICON0.PNG` (`saves/console/sfo.rs`); PSP's are
  `Saves/PSP/`, PS3's are RPCS3's `savedata/` (read-only here).
- **Wii:** Data Management's banners, from `banner.bin` in Dolphin's NAND
  (`saves/console/wii.rs`; read-only here).
- **PlayStation 2:** each PCSX2 card file (`Mcd001.ps2`, with or without
  ECC), each save's `icon.sys` title on the Browser's background colours
  and its 3D icon's first pose, drawn from the front
  (`saves/console/ps2.rs`, `ps2/icn.rs`); saves copied, deleted, exported
  and imported as `.psu`.
- **Dreamcast:** each VMU (`vmu_save_A1.bin`), its files with their
  animated icons and descriptions (`saves/console/vmu.rs`).
- **N64 and Saturn:** text lists, as their managers were: the notes of
  each Controller Pak (`.mpk`, and the four inside Mupen64Plus' `.srm`;
  `n64.rs`), and each save in Saturn backup memory (`.bkr`, `.bcr`;
  `saturn.rs`).
- **3DS and Wii U:** Data Management's list: each save folder in the SD
  card (RomForge's, or Azahar's, Lime3DS's or Citra's) and in Cemu's
  `mlc01/usr/save/`, by title ID, with the game's name and icon read from
  your game's own files (a decrypted `.3ds`/`.cci`/`.cxi`/`.cia`'s SMDH; a
  Wii U WUA's or title folder's `meta/`); read-only, exported as a zip
  (`saves/console/titles.rs`, `title_meta.rs`).
- **ScummVM:** its Load dialog: a card a game in `Saves/ScummVM/`, each
  slot's description, date, play time and screenshot
  (`saves/console/scummvm.rs`); deleted and exported as the file it is.

A save is linked to its game only by its serial, game code or title ID
(rule 8). There, **Copy to** another card (GCI folder), **Delete…**,
**Export…** (`.mcs`, `.psu`, `.gci`, a zip of the folder), **Import
into…** (`.mcs` onto a PS1 card, `.psu` onto a PS2 card, `.gci` onto a
raw card or into a folder)
and **Undo** (`saves/edit.rs`): a plan first; only cards and folders in
`Saves/` change, never while an emulator of the system runs; a PS1
delete marks the save's blocks deleted, as the BIOS does; a card is
written beside itself, read back and compared before it replaces the
old one, which goes to the trash with anything deleted (a PS2 card's ECC
is written again; a raw GameCube card's older directory and block map
take the change, with both checksums); each change is
journaled (`save_edits`) for undo. A PS1 copy is refused, as the BIOS
refuses it, when a save of the same name is on the target card; a GCI
when the folder has the same game's save of that name.

```bash
romforge-cli saves cards PlayStation
romforge-cli saves copy PlayStation ~/RomForge/Saves/PlayStation/a.mcd 0 ~/RomForge/Saves/PlayStation/b.mcd   # the plan; --apply
romforge-cli saves delete GameCube ~/RomForge/Saves/GameCube/USA 01-GALE-SuperSmashBros.gci --apply
romforge-cli saves export ~/RomForge/Saves/PlayStation/a.mcd 0 ~/ff7.mcs
romforge-cli saves import PlayStation ~/ff7.mcs ~/RomForge/Saves/PlayStation/b.mcd --apply
romforge-cli saves undo-edit PlayStation
```

```bash
romforge-cli home create ~        # creates ~/RomForge; an existing library moves in
romforge-cli home show
romforge-cli import ~/roms/incoming          # scans it, shows the plan, changes nothing
romforge-cli import ~/roms/incoming --apply  # moves its identified games into Games/
romforge-cli cleanup undo                    # puts the last import back
romforge-cli home move /mnt/big              # the whole folder moves (paths follow)
romforge-cli settings --regions "USA, Europe, Japan"
```

The desktop app asks where to create it on first run. Moving or backing up
the folder takes the whole library with it; `~/.config/romforge/location`
says where it is (`ROMFORGE_HOME` overrides). Scanning still only reads:
**Scan folder** scans a folder, and only **Rename & Cleanup** (an import
into `Games/` here) moves anything. Only verified games and games you named move;
unidentified files stay where they are until Search identifies them.
Originals go to `RomForge/.romforge-trash/<batch>/` (unless Keep originals)
until you undo; another copy outside of a game already in `Games/` goes
there too. Refresh also scans `Games/`. An import is a cleanup into
`Games/`, so everything below applies to it too.

An import cut short (the app closed, the process killed) is finished by the
next one: Scan folder and `import` first remove its `.romforge-staging/batch-N`
folder and the `.romforge-part` of the game it was writing, then scan the
games it did put in `Games/`, so the plan finds them already there and
takes their originals as copies (by size and SHA1) instead of skipping them
with "already exists" (`Library::recover_imports`, `cleanup/recover.rs`). A
running batch holds `batch-N/.lock`, so nothing it is using is touched.

Every version of a game is kept: regions, revisions, translations, hacks.
The library lists one row per game (grouped by the clone lists, the DAT's
parent game, else the title without tags; translations and hacks with
their base game), showing the original release from the first of your
**Preferred regions** (Settings; default USA, World, Europe, Japan), never
a translation or hack. ▸ expands it to its other versions under headings
that fold on their own: **Other discs** (the other discs of a multi-disc
release, which Redump lists as games of their own: the first disc is the
row, so the game is listed once), **Other regions**, **Editions** (special editions,
re-releases, demos and betas), **Translations**, **Hacks**, and
**Patches** (the patch files a scan found, as Translations and Hacks). A
game you have translations or hacks of but not its original is listed by
the best of them (by the same region order), which stands in for the
original: Play, Details and "Don't ask again" work on that ROM, and with
several, Play asks which, as for any game with versions. One you have
only patch files of is still listed by its original, marked *not in your
library*; a patch file for no game you
have is listed under the DAT game its readme names (or on its own). Its
Details offer **Apply…** when you have the game it is for. `romforge-cli
games` prints the same tree. Move the folder from Settings (**Move…**) or by hand: when
romforge opens it in a new place it rewrites the paths it stores. A move
is refused while an emulator romforge knows is running (RetroArch and
the ones added with `emulator add` included: their saves, settings and
games are in the folder, `launch::none_running`), and in the app while a
game runs or starts (no Play starts during a move), a long job or a
download into the folder (databases, themes) runs: it tries for two
seconds, then names what is busy, rather than waiting behind a scan while
every quick edit waits behind it (`db::alone`). Downloads into the folder
look up where it is only once they hold the lock a move takes
(`db::in_folder`), so a move never lands in the middle of one. With a
RomForge folder, Organize hands over to Import (its earlier batches can
still be undone).

### Reset romforge

Settings → Reset → **Reset romforge…** (`romforge-cli reset`) wipes the
parts you pick, each on its own (`reset.rs`, `library/reset.rs`):
**settings** (the owner's rows of `settings`, emulator settings and the
theme; romforge's bookkeeping, such as download validators, stays),
the **library** list (scanned folders and their files; the files stay),
**games** (the files in `Games/`, and what the library lists under it),
**DATs** (with the serial and clone lists and the libretro metadat
cache), downloaded **databases** (`Databases/`), **metadata** (what
Enrich and the Wikidata and manual lookups keep, and `Media/`, with the
copies of guides you added; manual
notes stay), **BIOS** files (`Bios/`), **saves** (`Saves/`, `States/`,
`Screenshots/`) and downloaded **emulators** (`Emulators/`). `Bios/`,
`Saves/` and `Emulators/` keep their folders, which emulators expect.
Nothing is picked to begin with; the dialog shows what each part holds,
marks the ones nothing can download again, and needs RESET typed before
it runs (the CLI lists them unless `--yes`). Files are deleted, not
trashed. The RomForge folder and the database file always stay; the
window reloads afterwards.

## BIOS files

```bash
romforge-cli firmware download                 # RetroBIOS's list of what each emulator loads
romforge-cli firmware check [--system "PlayStation"] [--core duckstation] [--all]
romforge-cli firmware import ~/bios ~/bios.zip  # the plan: what goes where
romforge-cli firmware import ~/bios --apply     # copies; never replaces a file
romforge-cli firmware find [--apply]            # BIOS files already on this computer
romforge-cli firmware library [--apply]         # BIOS files among your scanned games
romforge-cli firmware undo --yes                # takes the last import back
romforge-cli firmware install-ps3 [--apply]     # Bios/rpcs3/PS3UPDAT.PUP into RPCS3
```

The **BIOS** page (at the foot of the platform list) shows, per system,
the files its emulators load, from [RetroBIOS](https://abdess.github.io/retrobios)'s
list (MIT; only the list is fetched, never a BIOS file), against what is in
`RomForge/Bios/`: `Bios/RetroArch/` for RetroArch's cores, `Bios/<emulator>/`
for the others. A file is *accepted* when its size and SHA1 or MD5 are
ones the emulator's code accepts; that says the emulator takes it, not
that it is a verified dump. A file the emulator's profile lists with no
hash borrows the hashes other profiles give a file of its name (or an
alias of either) for the same system: a dump matching one is *accepted*,
any other only *present*. With a size, it also borrows, for a dump of its
own name only, the hashes other profiles give files of another name at
that size for the same system (melonDS's `bios7.bin`, which DeSmuME knows
as `biosnds7.rom`), except files some profile lists beside it as another
file (a GBA BIOS, where an emulator loads both) and, for a regional file,
those of other regions (`firmware/known.rs`, `FileReq::accepts_named`).
A file a profile lists more than once (one entry per accepted version) is
one line. Each system is a card with its platform icon: how many BIOS
files its emulators load and in how many places, how many of those places
hold a file now, how many an import plan on screen would fill with a file
matched by its hash, and how many emulators are ready. A card opens a
dialog of every file: where it is now (at its place, or where the plan has
it), where it goes, and how it matched (hash, or name only; `biosCards.js`).
Drop folders, files, zips, 7z or RARs on the page (or `firmware
import`; a RAR volume set is read from its first volume): each file is matched by its contents and copied where every
emulator that wants it looks (where two dropped files are accepted at one
place, the one of that place's name goes there); a file whose name fits but whose hash isn't
known is placed only when you tick it (`--also NAME`; the page's **Select all**, overall
or per system, or `--all-names`, ticks every such file that has an empty place to fill;
two ticked for one place fill it once, the first, and the plan's count says so), and stays *placed
by you* on the page, never "accepted". Such a file is offered only where
its own folders point when they name an emulator (`Cemu/keys.txt` for
Cemu, not Azahar) or one of sibling folders (`GC/JAP/IPL.bin` for the
`JAP` places, not `EUR` or `USA`; `firmware/fit.rs`), and never for a
place a dropped file matched by its contents fills. The Switch's keys and firmware have no hash to match (romforge keeps no
key values or hashes), so they are told by their format (`firmware/switch.rs`)
and shown as recognised: a `prod.keys` or `title.keys` by its lines (key
names the emulators read; `<rights ID> = <key>`), whatever the file is
called, and a firmware as a folder or zip of 20 or more NCAs named by
their content ID, one a `.cnmt.nca`. They go where each emulator's launch
links them in, whatever path RetroBIOS's list gives: the yuzu line's
`keys/` and `nand/system/Contents/registered/`, Ryujinx's `system/` and
`bis/system/Contents/registered/<id>.nca/00`. A firmware never goes into a
folder holding another version, and a second version in one drop is
skipped. The firmware folder (RetroBIOS's `type: directory` entry) counts
as present when it holds files; RetroBIOS's `<firmware>.zip` entries, what
you install from, are not files and are left out.
A BIOS zip (MAME-style, `neogeo.zip`)
is checked by its members, as RetroBIOS lists them by size and SHA1/MD5:
*accepted* when it holds them all, *incomplete* (with what it lacks) when
some; a dropped zip that holds them all is placed whole, whatever its name.
One named like a machine's set but holding other members is offered, as a
name-only file. The plan lists the files by system (PlayStation, Saturn,
Game Boy Advance…), in the order of the page's platform list: each file
under the systems whose emulators load it (`ImportFile::systems`), the
files no emulator loads apart at the end.
Importing right after the plan reads each file only once more, to copy
it: the plan's hashes are kept for that drop while no file under it
changes size or modification time (`firmware/import.rs`, `LAST_READ`).
The antivirus's part of the plan shows as its own progress ("Checking
for malware").

romforge keeps every BIOS file in `RomForge/Bios/`. **Find BIOS on this
computer** (on the page, or `firmware find`) looks in the usual places
only (RetroArch's system folder, EmuDeck's `~/Emulation/bios`, RetroDECK's
`~/retrodeck/bios`, DuckStation's and PCSX2's `bios/`, the 3DS emulators'
`sysdata/`, Cemu's keys, Dolphin's `GC/`; native and Flatpak) and shows an
import plan as for a drop. The Setting **Leave BIOS files where they are**
(Rename & Cleanup tab, on by default) copies them; off, each original goes
to the RomForge trash once its copy is checked (undo puts it back; Empty
trash deletes it). A platform whose emulator Play would use lacks a
required file shows a **BIOS** badge in the library's platform list.

Each emulator is pointed at its folder when it starts: RetroArch's system
folder; DuckStation, PCSX2, mGBA, Mednafen, melonDS and xemu through
romforge's config of theirs; Flycast by `FLYCAST_BIOS_PATH`; Dolphin's and
Cemu's files (`keys.txt`, `otp.bin`, `seeprom.bin`) symlinked into their
data folder (the one copy stays in `Bios/`; a hard link or a copy where a
symlink can't be made); Azahar's, Lime3DS's and Citra's `sysdata/` files (`keys.txt` or
`aes_keys.txt`, `boot9.bin`, `shared_font.bin`, `seeddb.bin`, `otp.bin`)
linked into their data folder, and their NAND and SD card set to your own
data of that emulator or an older one (Azahar reads Lime3DS's and Citra's,
Lime3DS Citra's; XDG or Flatpak) so installed titles and saves stay where
they are, else to `Saves/Nintendo 3DS/` (with `Bios/<emulator>/nand/…`
linked in, never into yours); the Azahar and Citra cores' files
(`Bios/RetroArch/Azahar/`, `Citra/`) linked into `Saves/Nintendo 3DS/`,
where those cores keep their system folder; Eden, Citron and yuzu, which
have no data-folder flag, by `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and
`XDG_CACHE_HOME` set to their RomForge folder, with `Bios/<emulator>/keys/`
linked in as their `keys/` and a `qt-config.ini` (asks nothing on start)
whose NAND and SD card are your own of that emulator or an older one of
its line (Eden reads Citron's and yuzu's) where they are, else
`Saves/Nintendo Switch/` (with `Bios/<emulator>/nand/…`, the firmware,
linked in, never into yours); Ryujinx by `-r`, its folder holding
`Bios/ryujinx/` (`system/` keys, `bis/` firmware) linked in and its
saves (`bis/user`) in `Saves/Nintendo Switch/Ryujinx/`; MAME's machines by `-rompath` (FM-7 and FM Towns need their
machine's set, `fm7.zip`, `fmtowns.zip`, in `Bios/mame/`); ScummVM by
`--extrapath`; DOSBox Staging's MT-32, Sound Canvas and SoundFont folders,
and DOSBox-X's MT-32 folder, by their settings on the command line. An
emulator is *ready* when every file it can't run without is accepted or
present; files only some games load don't decide it: a sub-system's
(Satellaview, DSi, as the systems table names them) and a cartridge
chip's (bsnes's `*.program.rom`), shown as "only Satellaview games",
"only games with that chip".

**Play checks first.** Before starting a game, romforge checks the core or
emulator it would use the same way. One that isn't ready is passed over
for the platform's next one (a core that runs without the file, with its
own high-level BIOS, still starts); if none is, Play starts nothing and
says which file is missing and that the BIOS page takes it. The status
line says what was passed over, and `launch --dry-run` lists it. Without
RetroBIOS's list, or for an emulator it has no profile of, only an
emulator that can't start a game without a BIOS (DuckStation, PCSX2,
xemu) is held back, when its folder in `Bios/` has no file.

**BIOS files among your games.** A scanned file that matches a BIOS file
in RetroBIOS's list (size and SHA1 or MD5, for a platform other than
arcade) shows in Unidentified as a **BIOS file** for its platform instead
of unknown, with **Import to BIOS…**, which opens its plan on the BIOS
page. **From your library** on the BIOS page (or `firmware library`) plans all of them at once.
A file a Redump BIOS DAT verifies stays verified.

## Manuals

```bash
romforge-cli manual show "Super Metroid"       # yours, or whether Vimm's Lair has one
romforge-cli manual find "Super Metroid"       # archive.org's scans, numbered
romforge-cli manual get "Super Metroid" --pick 2
romforge-cli manual download "Super Metroid" --dpi 150   # Vimm's Lair's scan
romforge-cli manual add "Super Metroid" ~/manual.pdf
romforge-cli manual remove "Super Metroid" --yes
```

A game's **Manual** tab finds its manual: a PDF of yours (picked or
dropped on the tab), archive.org's scans under the game's name
(retrokit-manuals, Kirkland's Manual Labor), ScreenScraper's (seen by
Enrich, with its keys), the Arcade Database's for an arcade set (asked
when the tab opens), or Vimm's Lair's scan, found through Hasheous by the
game's hash. Each is downloaded only when you
click it, and kept as `Media/<System>/manual/<Title>.pdf` (the art cache
without a RomForge folder). Manuals are copyrighted scans; romforge ships
none. The reader (pdf.js) shows a page or a spread, fit to width or page,
with zoom, thumbnails, search, and highlights and notes kept for the game.
A scanned manual can be read by OCR (Tesseract, in the app); a language's
file is downloaded from Tesseract's `tessdata_fast` when first used, into
`~/.cache/romforge/ocr/`, and what it reads is kept for search.

## Guides

```bash
romforge-cli guide add "Super Metroid" ~/walkthrough.txt
romforge-cli guide list "Super Metroid"
romforge-cli guide remove "Super Metroid" --pick 1 --yes
romforge-cli guide find "Chrono Trigger"       # Wikibooks', numbered
romforge-cli guide download "Chrono Trigger" --pick 1
```

A game's **Guide** tab keeps guides of your own: PDF, plain text, Markdown
or HTML files, several if you like, picked or dropped on the tab. romforge
keeps a copy in `Media/<System>/guide/` (the art cache without a RomForge
folder) and remembers where you stopped in each. PDFs open in the manual
reader; the others in a text reader with the guide's contents, search and
text size. Plain text may be UTF-8, UTF-16 or Windows-1252. HTML and
Markdown are sanitized first (DOMPurify): no scripts, styles, forms or
frames, and pictures the file links to aren't loaded (a link stands in);
save the page as a PDF to keep them.

**Wikibooks' guides** can be downloaded there too, for about thirty
well-known games (Chrono Trigger, Final Fantasy IV, VI and VII, most Zelda
and Mario games…): the ones on [Wikibooks](https://en.wikibooks.org) that
were looked through and found usable, each with what it covers. A download
joins the book's chapters into one HTML file with its pictures, kept like
your own guides and read offline. It takes about a second for each chapter,
as Wikibooks is asked for one page at a time. The text is under CC BY-SA
4.0; the copy names its source, its contributors and the licence. Only
Wikimedia Commons' pictures are taken, as the others on Wikibooks may not
be free to copy.

**Find more** (on the tab, when it has a guide) also opens a search for the
game on GameFAQs, VGMaps or archive.org in your browser. romforge doesn't
download from those: their guides and maps are their authors' and
publishers'. A file you save from one can be dropped on the tab.

RetroAchievements' guides are on the **Achievements** tab; see
[RetroAchievements](#retroachievements).

## DOS, ScummVM and Japanese computers

```bash
romforge-cli dat download DOS          # TOSEC's PC disks + libretro's DOS.dat
romforge-cli search name f:12 --system DOS --title "Commander Keen 1 (1990)"
romforge-cli scummvm read              # ScummVM's own game list, from your ScummVM
romforge-cli scummvm import list.dat   # or one you saved: scummvm --dump-all-detection-entries
romforge-cli scummvm name ~/roms/KQ5 kq5   # a folder neither names, by hand
```

DOS and ScummVM games are folders of many files, so a folder is one game:

- **DOS.** libretro's `DOS.dat` knows a game only by its program's size
  and CRC32, so a hit is a suggestion ("Likely: CRC match" in Search),
  never a match. Once you confirm it, the folder around the program (or
  the zip it is in) is the game, and the other files in it join its row.
  A program loose in a scanned folder isn't taken as a folder game: put
  each game in its own folder. Import packs the whole folder into
  `Games/DOS/<Title>.zip`; the folder goes to the trash in one piece. Play
  uses the `dosbox_pure` core (zip or image as is), else DOSBox Staging or
  DOSBox-X with the game's program. TOSEC disk images still verify by
  hash as before. Enrich takes genre, year and developer from `DOS.dat`
  (by the program's CRC32, whatever you named it) and box art from
  libretro.
- **ScummVM.** romforge asks the installed ScummVM (on `PATH` or the
  Flatpak) for its detection list once (Settings → **Read ScummVM's
  list**; Scan folder, `romforge-cli scan` and Refresh read it by
  themselves first when it is missing or another ScummVM made it, so its
  games come out as one game each, not a row per data file) and keeps it
  in `Databases/`; it is ScummVM's data (GPL), made
  on your machine and never shipped. A folder is a game when every file
  an entry lists is in it with that size and the MD5 of its first (or
  last) bytes, as ScummVM decides; such a game is "identified by
  ScummVM's list", never verified. The list leaves out the engines with
  their own detection (SCUMM: LucasArts and Humongous; SCI: Sierra; Beneath
  a Steel Sky; interactive fiction), so the same button also asks
  ScummVM itself (`--detect --recursive`) about every scanned folder
  (a newly scanned one right after its scan);
  what it names is remembered with a fingerprint of the folder's files.
  Games are titled by libretro's `ScummVM.dat` name for their game id
  (with the version), which brings its box art, description, developer
  and publisher. Import copies the folder to `Games/ScummVM/<Title>/` with
  a `<id>.scummvm` file for RetroArch's core; Play uses the `scummvm` core
  or ScummVM itself (`--auto-detect`).
  A game still in the zip or 7z it came in is found by the list too (only
  the archive's index and the few bytes the MD5s cover are read, nothing is
  unpacked) and shows as one game, its files no longer listed as unknown.
  ScummVM can't play from an archive, so Play (desktop or fullscreen)
  first asks how to unpack it: **Unpack here** (a folder beside the
  archive, named as it is; journaled, the archive kept or trashed as
  Rename & Cleanup's setting says, so Undo puts it back), **Unpack to
  cache** (a copy under the cache's `scummvm/` folder, marked with the
  archive's size and time; the archive stays, and Play starts the copy
  until the archive changes) or **Rename & Cleanup** on that game alone
  (into its folder, as the whole job does; each file read back and
  checked, the archive to the trash for undo; in place, beside the
  archive). Settings' **Unpack cache** says which copies go, checked when
  romforge starts and before each new copy: automatically (the default)
  a copy whose archive is gone or changed; never; or those, and any copy
  not played for a number of days. ScummVM's
  own `--detect` only looks at folders, so a game of the engines its list
  leaves out is recognised by its engine's files, in a zip or 7z or a
  folder `--detect` hasn't named: SCUMM by its index file (`<id>.000`,
  `.la0` or `.he0` beside its data file, whose first 8 bytes must be a
  SCUMM block; or numbered `.lfl` rooms), SCI by `resource.map` and its
  volumes (`resmap`/`ressci` for SCI32), Beneath a Steel Sky by `sky.dnr`
  and `sky.dsk`. Only names, sizes and those 8 bytes are read. It is one
  game, titled by libretro's name for the game id the index file gives
  (`tentacle.000`: Day of the Tentacle) when there is one, else by the
  archive's or folder's name; import unpacks it as above, and ScummVM's
  `--detect` names the folder after. Files the list names are left to the
  list. An SCI game, or a SCUMM game numbered by `.lfl` rooms, in an
  archive (whose files say the engine, not the game) is named by ScummVM
  straight away: only its engine's index and resource files (at most
  256 MiB; not its music, speech or videos) are copied to
  `<staging>/scummvm-probe-<pid>/`, `--detect` is asked about that
  folder, and the folder is deleted (`scummvm/probe.rs`). Each archive
  is asked once, known by its member list (`list:scummvm-probed`), and
  what ScummVM names is kept with `--detect`'s other names.
- **ScummVM by hand.** A folder or archive neither names is named with
  its ScummVM game id: `romforge-cli scummvm name <place> <id>
  [--title T]` or Settings → ScummVM games → **Name a folder…** (title:
  libretro's name for the id unless given). It is kept with `--detect`'s
  names by fingerprint (`scummvm_ids.by_you`), so it follows the folder,
  and shows as identified by you, never detected; Forget, or `scummvm
  forget <place>`, takes it back. A file you named before its folder
  turned out to be a ScummVM game gives that game its name the same way,
  unless ScummVM's list or `--detect` names it.
- **Disk sets.** When every disk of a set ("Disk 1 of 4", "Disc 2") is
  imported, a `<Set>.m3u` lists them next to the files, and Play starts
  the playlist so the emulator can swap disks. Undo sets it aside with the rest. The floppy
  computers' cores open a set's disks themselves and read no zips, so for
  PC-88, PC-98, X1 and FM-7 a set is kept unzipped in
  `Games/<System>/<Set>/` with the playlist its core reads: `.m3u` for
  quasi88 (PC-88), `.cmd` for np2kai (PC-98), none for X1 and FM-7 (swap
  disks from the emulator's menu). A single disk is still one zip.
- **Japanese computers.** PC-88 gets the `quasi88` core, PC-98 more disk
  formats and libretro's own PC-98 DAT, Sharp X1 the `x1` core; FM-7
  (TOSEC) and FM Towns start in MAME (`mame-fm7`, `mame-fmtowns`; MAME
  needs those machines' own ROMs).

## Arcade: MAME and FBNeo

```bash
romforge-cli dat mame                          # your MAME's own list (mame -listxml)
romforge-cli dat download "MAME 2003-Plus" FBNeo
romforge-cli launch "Metal Slug" -e mame       # mame -rompath <folder> mslug
```

A set only runs in the emulator version its DAT belongs to, so there are
three arcade systems: **Arcade** (current MAME: the DAT is your installed
MAME's own `-listxml`, read on your machine, SHA1 for every ROM and disk;
**Read MAME's list** in the DATs view), **MAME 2003-Plus** (libretro's
per-ROM XML, for the `mame2003_plus` core) and **FBNeo** (FBNeo's DAT, for
the `fbneo` core). Arcade ROMs have no telling extensions: every member of
a zip or 7z named after a set is hashed (importing an arcade DAT marks
those zips to be read again). Merged, split and non-merged sets all work: a
game counts when all its ROMs are found, in its own zip, its parent's or
its BIOS's; MAME's devices aren't games, and `nodump` and optional ROMs
don't count. A disk (CHD in a folder named after the set) is matched by the
SHA1 the CHD keeps in its header, without decompressing: a CHD whose
header SHA1 is an imported DAT's disk (the scan knows them all) is one
row of the size and data SHA1 its header gives, never decompressed (a
hard disk of many GiB took minutes); any other CHD is read as its tracks.

FBNeo's DAT has only CRC32 per ROM, which never counts as a match (rule 8):
an FBNeo ROM is verified when the file's size and CRC32 fit it and its
SHA1 fits the same ROM in a MAME DAT you have; otherwise it stays a
suggestion. The list shows each set by its DAT's description ("Metal Slug -
Super Vehicle-001"; the set name in Details), clones grouped under their
parent. Import copies the zips whole under their own names (sets are found
by name) into `Games/<System>/`, the parent's and BIOS's zips once, CHD
folders along; nothing is repacked. A set two arcade systems' DATs verify
(the same zip fits MAME's and MAME 2003-Plus's) is imported once, into the
system Settings → Rename & Cleanup → "Arcade sets that fit several
systems" names (`settings --arcade-first "MAME 2003-Plus"`, key
`arcade_first`; by default the systems table's order: Arcade, MAME
2003-Plus, FBNeo): its rows are planned in that order, and once one has
taken the set's own zip the other's row is covered by it
(`cleanup/plan/arcade.rs`). Picking the other row in Import puts it there
instead. Play starts a set by its name: MAME with `-rompath` and the set,
a RetroArch core with the set's zip. A clone in a merged set has no zip of
its own, so the core is given `<set>.zip` beside its parent's, a file that
need not exist: the MAME and FBNeo cores take the set's name from the path
and find its ROMs in the parent's zip (`launch/merged.rs`). Box art comes from libretro's MAME and FBNeo thumbnails, by
description; genre, year, players, manufacturer and the history from the
Arcade Database at Enrich (see "Metadata and art").

## Patches: translations and hacks

```bash
romforge-cli patch "Mother 3"                                   # patches found for it; where to look
romforge-cli patch "Mother 3" ~/Downloads/mother3_1.3.zip       # what it would do
romforge-cli patch "Mother 3" ~/Downloads/mother3_1.3.zip --tag "English v1.3" --apply
```

Apply a translation or hack you downloaded to a game you have: romforge
makes a **new copy** and never touches the original. It doesn't download
patches itself (romhacking.net is read-only, its archive is private, and
no site offers an API): Details → **Patch…** gives search links to
romhacking.net and Romhack Plaza, offers the patches found for the game,
or takes one you pick: IPS, BPS, UPS, PPF or xdelta (DJW, FGK and LZMA
compression too), or a zip or 7z holding one (its readme is kept with
the copy).

- **Patches join their game.** A scan lists the patch files it finds
  (loose, or each patch in a zip or 7z; one of several in an archive is
  kept as `archive.zip#member.ips`) under the game they are for: a BPS or
  UPS by the ROM it was made from (size and CRC32), an xdelta by the file
  it names, any patch by a game's file of the same name beside it, by its
  name or its readme's title, or by the game its readme names. Whether it
  is a translation or a hack is read from its name and readme (you can
  change it). Details → **Patch…** shows them, ready to apply.
- **Patched ROMs are named on their own.** A ROM no DAT knows, which a
  patch beside it (same name, or a BPS/UPS's target size and CRC32) turns
  your verified copy of its game into exactly, is named "<Game>
  [Translation: <tag>]" (or Hack) in the game's group with no click:
  named by romforge, never verified. Forget it and it stays unknown.
  Discs too (`patcher/naming_disc.rs`): an unknown track or image beside
  a paired PPF, of the size of one of your verified loose tracks, or the
  file an xdelta names as its target. The patch is applied in passing and
  the result only hashed (`patch::patched_sha1`), so the disc is read
  once and nothing is written; a verified track kept in a CHD or archive
  isn't tried.

- **Cartridges** are patched in memory, in the form the patch wants: BPS
  and UPS say it (their source's size and CRC32; one made for another
  revision is refused, naming what it wants), an IPS goes on the DAT's
  form (no copier header) unless its name says headered; a header taken
  off goes back on. Written as a zip like any import. In a game of several
  ROMs, a BPS or UPS goes on the one it was made from, others on the one
  they are named after, else (said in a note) the biggest; the rest come
  through under the DAT's names. A ROM over 64 MiB is refused by its size
  before it is read (in-memory patching stops there; discs use the file
  path below), and so is a patch whose result would pass 64 MiB (an
  xdelta says its size only window by window, so it stops when it gets
  there).
- **Discs** (xdelta, PPF) are patched on the track they were made from,
  streamed, the other tracks kept, and written as a CHD: the track an
  xdelta names, else the first that takes it (a PPF's check block and an
  xdelta's checksums refuse the others). A CHD is unpacked first, with a
  cue sheet from its own track list so pregaps stay right.
- The copy goes into `Games/<System>/` as "<Game> [Translation: <tag>]"
  (or Hack; `:` becomes `-` in the file name), lists as a version of the
  game, says which patch made it, and is "identified by you", never
  verified, unless a hack DAT lists it. `cleanup undo` sets it aside in the trash.

## Cleanup and rename (dry run, apply, undo)

```bash
romforge-cli cleanup plan -v      # changes nothing
romforge-cli cleanup apply
romforge-cli cleanup undo         # latest batch, or --batch N
romforge-cli cleanup history
romforge-cli cleanup empty-trash --older-than 30          # shows what would go
romforge-cli cleanup empty-trash --older-than 30 --yes    # deletes it for good
```

Every game in the Source folder that is verified by hash (or identified by
you, as a game or as a translation / hack of one) becomes one file named by its DAT, in `<Library>/<system>/` (the
Source when no Library is set): a zip for cartridges, holding the ROMs and
a `romforge/` folder with the art and `<name>.romforge.md`; a CHD for discs
(`.bin` tracks or one `.iso`), with the art and details in a folder of the
same name next to it (a PSP `.iso` too, one sector per hunk, as PPSSPP
1.17 and later read it). Disc platforms whose emulators don't read CHD get
the compressed format they do read, written by romforge itself (no
DolphinTool or Azahar needed): an **RVZ** for a GameCube or Wii image
(zstd 5, 128 KiB chunks, padding packed as its PRNG seeds, as Dolphin
makes it; a Wii image, also one inside a zip or 7z, only with your own
Wii common key, see below),
a **Z3DS** for a decrypted 3DS game (`.zcci`, `.zcxi`, `.zcia`,
`.z3dsx`: zstd's seekable format, as Azahar makes it; an encrypted game
stays, since Azahar plays decrypted games only), a **WUA** for a decrypted
Wii U title folder (Cemu's archive; the whole folder goes to the trash,
and undo brings it back, but a WUA can't be turned back into a folder
by itself; a folder with a file name over 127 bytes stays a folder, since
Cemu can't read such a name from a WUA, and the plan says which), an
**NSP** for a Switch NSZ and an **XCI** for an XCZ: no Switch emulator
reads nsz's formats (checked in Eden's, Citron's, yuzu's, Ryujinx's and
Ryubing's source), so they are unpacked, never made. Each NCZ becomes its
NCA again (`nx/ncz.rs`: decompressed and encrypted again with the
section keys the NCZ itself holds, so no keys of yours are needed) and
must hash to the content ID it is named by; the other files are copied,
and an XCI keeps its card header and other partitions. An NSP or XCI
stays as it is. Xbox images stay as they are. ROM data is streamed from the old file or zip; only
7z members, and big zip members packed other than stored or deflated, are
unpacked, into the staging folder. Each
new file is read back and every ROM re-hashed against the DAT before
anything else happens (a folder game, which no DAT hashes, is checked
against its own files as they were read), and nothing is ever
overwritten. Without Keep originals, the old
files (and other verified copies in Source) then move to `.romforge-trash/`
next to them, but only when everything in them was repacked; an archive
holding anything else stays, as do originals that another game not in
the batch still needs (an arcade BIOS or parent set). `undo` takes the
newest batch back: its new files go to the trash (`undo-<batch>/`, until
the trash is emptied) and the originals return. Batches are undone newest
first, and none before an emptied batch can be. Refresh never scans `.romforge-trash`. **Empty trash** (in
the Import / Cleanup dialog, or `cleanup empty-trash`) deletes those
originals for good, all of them or only batches older than N days; those
batches can't be undone after, and their new files stay.

Every zip romforge writes is deterministic: no clock (1980-01-01), the same
permissions and compression for every member, members in lower-case name
order. The same game always gives the same bytes, wherever it came from,
so a re-check or a sync compares exactly.

A scan lists the files it skipped for their extension, by kind (`.txt 5,
.nfo 3, …`), so a format romforge doesn't know is visible.

### Disc files from Redump

```bash
romforge-cli dat extras            # lists what your verified discs lack
romforge-cli dat extras --write    # writes it beside them (cleanup undo takes it away)
```

Besides its DATs, Redump serves one zip per system of small files named
exactly as the DAT's games: cue sheets, GDI sheets (Dreamcast, Naomi,
Naomi 2, Triforce, Chihiro), LibCrypt SBI files (PlayStation) and disc
keys (PS3). `dat extras` (DATs → Advanced → **Disc files from Redump**)
fetches the packs for the systems you have verified Redump games of into
the cache folder's `redump/` (a few MB, fetched again after 14 days or
with `--refresh`; redump.org sends no length, so a pack counts once it
opens as a zip) and lists, per game:
- a **cue sheet** (or a **GDI sheet** for the Dreamcast family) when its
  tracks are loose files in one folder and no sheet there lists them. The
  sheet names the tracks as they are on disk, so a renamed set works;
- an **SBI** file beside each disc image (a CHD, else the cue sheet,
  else the cue sheet the fix above writes): a LibCrypt-protected game,
  mostly PAL, fails its check without `<image>.sbi`;
- a **`.dkey`** beside a PS3 `.iso`: the disc key as hex, which
  decrypting tools and loaders read. romforge doesn't decrypt PS3 images
  itself.

`--write` writes them, never over a file, as one cleanup batch, so `cleanup
undo` (or Undo in the Import / Cleanup history) removes them. Convert
uses a kept cue sheet too: a disc of several tracks with no sheet beside
it gets its pregaps from Redump's.

## CLI and app: the same features

Both are shells over `romforge-core`, and what one can do the other can,
with the more technical parts of the app behind an **Advanced** fold. (Not
carried over, because they only make sense on a screen: the fullscreen
mode itself, the manual reader's marks and OCR, the Jobs queue and the
tray; and not carried over to the app because they are for scripts: `games`,
`browse`, `overview`, `report`, `info`, `launch --dry-run` and `oysterav`.)

| What | CLI | App |
|---|---|---|
| Scan's dry run | `scan --dry-run` | Scan folder [dry run] |
| Scan for one platform or DAT, every file, threads, rehash | `scan --system/--dat/--all-files/--jobs/--rehash` | Scan folder [advanced…] |
| Refresh without the online lists, of every folder ever scanned, threads, rehash | `refresh --no-lists/--jobs/--rehash` (the CLI always rescans every folder) | Refresh [advanced…] |
| Undo any earlier batch | `organize undo --batch N`, `cleanup undo --batch N` | Advanced: earlier batches, on Organize and in the Rename & Cleanup dialog |
| Favourites and play time | `favourite add/remove/list` | a game's menu and the lists beside the filter; the fullscreen mode |
| Playing, finished, dropped | `status [GAME [STATUS]]` | a game's menu, the Playing, Finished and Dropped lists; fullscreen Select |
| A game's facts by hand | `fact GAME [FIELD [VALUE \| --clear]]` | Details → Edit facts… |
| A game as its own Steam entry | `steam-games list/add/remove/sync [--dry-run]` | a game's menu → Add to Steam; Settings → Steam → Update Steam's list… |
| A copy of your saves in a second folder | `saves-copy [--to FOLDER \| --off] [--pull] [--apply]` | Settings → Display → A copy of your saves in a second folder |
| Your screenshots of a game | `screenshots GAME` | Details → Your screenshots |
| A frame (bezel) around the picture | `emulator set retroarch bezel true` | Emulator Settings → RetroArch → Frame around the picture |
| Console language, resume, player 1's controller | `emulator set global language ja`, `emulator set global auto_state true`, `pads` and `emulator set retroarch player1 "054c:0ce6 DualSense"` | Emulator Settings → Global, and RetroArch's tab |
| Collections and saved searches | `collection list/add/remove/search/delete` | the lists' drop-down, a game's menu; fullscreen platforms and Select → Collections |
| Hidden games and platforms | `hide list/add/remove`, `hide platform KEY [--show]` | a game's menu, the sidebar's, the Hidden list; fullscreen Select and Start → Hidden games |
| The version Play always runs for a game with several | `always-run show/set/clear/list` | Play's "Don't ask again" box; Details → Versions; fullscreen North → Version to play… |
| The emulator a game always uses | `emulator pick GAME [NAME \| --clear]` | the fullscreen mode's Emulator menu |
| The emulator a platform's games use | `emulator default [SYSTEM [NAME \| --clear]]` | Emulator Settings → Global, Emulator for each platform |
| Picking a game's art | `art GAME KIND [--pick N]` | Details → the art picker |
| The fullscreen theme | `themes show`, `themes use ID …` | Settings → Display → Themes |
| Hotkeys and the radial menu | `hotkeys [EMULATOR…]` | Emulator Settings → Hotkeys |
| Display, Playing and Fullscreen settings, music, bookshelf | `settings --language/--while-playing/--music-dir/--shelf-…` | Settings |
| Moving old save states into `Saves/` | `saves merge-states [--apply \| --undo]`, `saves of GAME` | Saves |
| RetroAchievements: sign in, sync, a game's set and leaderboards, options | `achievements`, `achievements sign-in/sign-out/sync/game ID/options` | Achievements; Details → Achievements |
| RetroAchievements' guides | `achievements guides GAME [--read N]` | Details → Achievements; Achievements → Guide |
| Guides of your own | `guide list/add/remove` | Details → Guide |
| DAT files from disk, one platform's DATs, No-Intro's list | `dat import`, `dat download KEY`, `dat check` | DATs → Advanced |
| Only your systems' DATs | `dat recognise [DIR]`, `dat download --mine` | DATs → Download DATs for my systems |
| Removing the DATs of systems you have no games for | `dat unused`, `dat remove KEY… \| --unused` | DATs → Advanced → Remove DATs for systems I have no games for |
| Updates for installed emulators | `emulator update [NAME] [--apply]` | Emulator Settings → Global, Emulators by platform: Update, Update all |
| An emulator of your own | `emulator add` / `emulator remove` | Emulator Settings → Global → Advanced |
| Files the antivirus flagged | `threats`, `threats quarantine/restore/delete/allow ID` | Flagged files (opens after a scan finds any; Settings → Online sources) |
| The library at a glance, retro news | `dashboard [--json]`, `news [--list \| --feeds IDS \| --refresh]` | Dashboard (its layout only in the app) |

The app's Refresh rescans the folders Settings names; the CLI's `refresh`
every folder ever scanned, which the app has as Advanced → "Every folder
ever scanned". Patches found beside a game were already in both (`patch GAME`
lists them).

Files deleted, moved or renamed outside romforge are forgotten
(`Library::forget_gone`) when the app opens, after every scan and Refresh
(in every folder ever scanned, not only the ones rescanned), and when
Details finds one missing; Details never lists them meanwhile. So are
their patches, missing pictures (Enrich fetches those again) and a scanned
folder that was deleted. A missing file counts as gone only when its drive
is there: under `/run/media`, `/media` or `/mnt` with nothing mounted, on
an `/etc/fstab` drive that isn't mounted, or (in the Flatpak) in a folder
the sandbox can't see, it is kept, and Details says it can't be reached. A
game's metadata and the title you gave it stay for when it is found again.

## Desktop app

Needs Rust 1.93 or newer (as for the CLI), Node 22 and the
[Tauri Linux dependencies](https://tauri.app/start/prerequisites/)
(`webkit2gtk-4.1`), and libudev for game pads (`libudev-dev` on Debian and
Ubuntu, `systemd-libs` on Arch). On Ubuntu that is `libwebkit2gtk-4.1-dev
libayatana-appindicator3-dev librsvg2-dev libudev-dev`. It uses the same
database as the CLI. The layout follows tinyMediaManager: a toolbar,
platforms down the left, one row per game with columns for what has been
gathered (identified, metadata, box art, title screen, snap), and a detail
panel with Details, Manual, Guide, Achievements, Development, Series,
Versions, Links and Settings tabs.

While the window opens, a start screen (romforge's icon, "Opening your
library…") covers it until the library's list has come the first time,
then fades. It is plain HTML and CSS in `app/index.html`, so it shows
before any script runs; `starting.js` takes it away, also when the list
fails to load (the error then shows on the status line as usual).

The toolbar:

- **Refresh** rescans the folders Settings names (Source and Library) and
  the RomForge folder's Games, not folders you scanned once; greyed out
  until there is one. First it brings the lists games are named by up to
  date: ScummVM's detection list and MAME's own DAT when the installed
  ScummVM or MAME changed (or the list is missing; MAME only once you have
  Arcade), and the DATs, serials and clone lists of the systems you have
  files for once they are older than Settings → **Online lists on
  Refresh** (every 7, 14 or 30 days, the default, or never); a system's
  hacks and homebrew DATs too once you have downloaded them (`dat
  download --extras`), never unasked. A system the scan finds for the first time
  gets its lists in the same Refresh. A system's hacks and homebrew DATs
  are kept up to date the same way once you have downloaded them (`dat
  download --extras`), never fetched unasked. ScummVM games are found before
  hashing, so their data files aren't hashed one by one
  (`romforge-cli refresh --no-lists` only rescans).
- **Scan folder ▾** scans any folder you pick without making it a setting,
  except the very first folder you scan while no Source is set, which
  becomes your Source. **Scan folder [dry run]** reads the folder on a
  throwaway copy of the library and lists what it holds (verified,
  candidate, unknown; what's new), then scans it for real or not as you
  say.
  While no DAT is imported, Scan folder first looks at what the folder
  holds and offers to download the DATs of the systems it recognises
  there (all systems' when it recognises none, as **Download DATs for all
  systems** on the DATs page does), since without one every file stays
  unidentified; either way the scan goes ahead after. **Download DATs for
  my systems** on the DATs page does the same for your scanned files (or,
  before any scan, a folder you pick).
- **Rename & Cleanup** shows the plan first (Undo and Empty trash are
  there too). **Rename & Cleanup [apply now]** on the ▾ menu does the
  whole job at once: every identified game renamed by its DAT, repacked
  (zip, or CHD for discs) and moved into RomForge (or the Library), or
  replaced in place, as Settings says.
- **Convert** compresses identified disc images where they are, under
  their own names: CHD, or RVZ (GameCube, and Wii with your Wii common
  key), Z3DS (decrypted 3DS) or WUA (Wii U title folders), and unpacks
  Switch NSZ/XCZ to NSP/XCI, never Xbox. It
  shows what it would do
  first, every new file is read back and checked against the original, and
  the originals go as Settings says (to the trash, or kept). A disc made of
  Redump track files is named after the game, without its `(Track 1)`; a
  disc the DAT lists under two names gets one CHD and loses its original
  as usual.
  `romforge-cli convert [--apply]`. A GameCube or Wii RVZ is also
  scanned as the image it holds, so it verifies against Redump (a Wii
  one needs no key for that: the RVZ keeps each partition's title key).

**Wii discs in RVZ.** A Wii partition only shrinks decrypted, so RVZ
keeps it decrypted and without its hashes (Dolphin's
`docs/WiaAndRvz.md`). To write one, romforge needs the Wii common key,
and only from your own files: `common-key.bin` (16 bytes) or BootMii's
`keys.bin` (its OTP's common key at 0x114) anywhere in `Bios/`, or the
`Wii/keys.bin` Dolphin keeps from a NAND backup (`rvz/wii.rs`,
`keys.rs`). romforge ships, downloads, links and derives no key and keeps
no key or hash of one. A key is right only when the partition's first
sector passes its own hash check; otherwise the game is reported and
nothing is written. Decrypted bytes only exist in memory and inside the
new RVZ. Each 64 sectors (2 MiB) are decrypted, their hash tree (H0, H1,
H2) made again, and any 20 bytes on the disc that differ (a bad hash, a
padding byte) kept as an exception, so the disc comes back byte for byte;
reading back re-encrypts with the title key each `wia_part_t` holds. The
layout follows Dolphin's and nod's: raw ranges around the partitions, each
partition's header its own range, its data split at the FST's end rounded
up to 2 MiB. Without the key, Convert lists the game as waiting for it. A
Korean-key disc waits for that key (no file for it is read yet). Checked
against nod (MIT), an independent RVZ reader and writer: nod reads
romforge's Wii and GameCube RVZs back to the same image, and romforge
reads nod's; not yet against Dolphin itself or a real disc.
- **Search**, **Enrich**, **Settings** (in tabs: Folders, Rename &
  Cleanup, Display, Sources, Steam, Credits; **Find a setting** beside
  the tabs looks in every tab's headings and text, and a result opens
  its tab at that setting), **Emulator Settings** (see
  [Emulators](#emulator-settings-cores-and-installs)), **Play**. Play shows a splash
  until the emulator is up; then romforge goes to the system tray
  (Settings → **While a game plays**: tray, minimise, or keep open). Its
  tray menu has **Show romforge** and **Stop**; when the game ends,
  romforge comes back by itself. For a Flatpak the game has ended when
  the emulator inside its sandbox has, not just the sandbox, so its saves
  are written before the backup after it runs. A game of an emulator
  that is already running (from the app, uQ's launcher or the CLI, or
  started by you) is refused: romforge writes its settings before each
  game and would change them under the running one.
- **Fullscreen** (or F11) switches to the fullscreen mode, for a game pad
  and a TV: the platforms along the top (left/right), that platform's
  games as large box art below with the focused game's facts beside
  them, and a game's own page (A opens it, A again plays). Start opens
  the menu (Search, Random game, sort, art, Hidden games, Back to
  desktop, Quit; Sort goes through Title, Year, Platform, Most played
  and Last played; Filters… cuts every platform's games down by genre,
  by number of players and by region, each choice with how many games
  it has, until cleared or romforge is closed; the counts under the
  platforms stay the whole library's), Select more for a game (its status, and Hide this
  game, are there),
  North (Y) its options; the shoulders page, and the triggers jump to
  the next or the previous letter (the year, when sorted by year), which
  shows large for a moment; in Recently played and Most played, and
  along a shelf, they go to the ends. A help
  bar shows the buttons (or keys: Enter, Esc, Tab, Space, O, PgUp/PgDn,
  Home/End). A key held down only goes on moving, as a pad's held
  direction does (Enter kept down doesn't open a game and then start it),
  and a key pressed with Ctrl, Alt or the logo key is left to the desktop.
  With a mouse, what it is over answers (a menu's focus follows it) and a
  click never leaves a second focus ring behind.
  `romforge-app --fullscreen`, or Settings → **Start in the fullscreen
  mode**, opens it straight away. Start → **Theme** (or Settings →
  Display → **Fullscreen theme**) picks its look: SNES UK (the default,
  light or dark with the system), Famicom, Mega Drive, Game Boy, High
  Contrast (black, kind to OLED screens, or white; bold type and a thick
  focus ringed in the background's colour), Paperback (warm paper or ink,
  serif titles, a hero row by default) or Arcade Night (neon on near-black,
  a wheel by default, glow and scanlines as options), each with its
  colours, layouts, a text size and the
  theme's own options. Changes apply at once and are kept.
- **A game pad in the window**: everything in the window works from a pad
  too. The d-pad or left stick moves a thick ring to the nearest thing
  that way (toolbar, sidebar, list, Details, any page or dialog), A
  presses it, B goes back, the right stick scrolls. LB/RB turn tabs, or
  the platforms from the list; LT/RT go to the first and last, and in
  the games to the next and the previous letter (or year or platform, as
  the list is sorted); Start opens Settings, Select Emulator Settings. On
  a game A plays, Y picks several, X shows its versions and Select opens
  its menu; Select on a platform in the sidebar offers to hide it. A drop-down, a text field, a question or a file
  picker opens romforge's own, made for the pad (X deletes and Y is a
  space on its keyboard; X goes up a folder in the picker). In a manual,
  LB/RB turn the page and A puts a box on it to highlight the text or note
  the area in it. A bar at the bottom names the buttons; it goes when the
  mouse or a key is used. While a game runs the pad is the game's, until
  you bring romforge's window forward yourself.

  How (`app/src/padnav.js`, `app/src/pad/`): the focus goes by where
  things are on screen (`spatial.js`), so a new button needs nothing. A
  part that wants a press for itself listens for the `pad` event its
  element hears first and calls `preventDefault()`; `data-pad-skip` leaves
  out what only a mouse can use and something else does too,
  `data-pad-first` is where a dialog starts, `data-pad-back` its way out
  when a click beside it isn't. Ask and pick files through `dialogs.js`,
  never the dialog plugin directly: the system's windows can't be used
  with a pad.
- **Hotkeys** on the pad while a game runs, the same for every emulator
  (romforge reads them itself; the emulators' own pad hotkeys are off):
  Select+Start held for a moment quits (`QUIT_HOLD`, so a slip or a game's own use of the two doesn't), Select+R1 saves a state, Select+L1 loads it, L3+R3
  opens the emulator's menu, Select+R2 held fast-forwards and Select+L2
  held rewinds. Hold L3 for two seconds and a ring of the one-shot
  actions shows over the game, each with an icon (quit, save, load, the
  menu, pause, reset, screenshot and mute; the last four have no chord and are the ring's alone, `RING_ONLY` in
  `hotkeys.rs`): point at one
  with the right stick and let go of L3 (or press A; B cancels). The ring
  dims what romforge can't do itself in that emulator. Quit works for
  every emulator (romforge asks it to quit). RetroArch gets the rest over
  its command port. For the others romforge presses the emulator's own
  keyboard hotkeys on a virtual keyboard of its own (`/dev/uinput`, a
  device named "romforge hotkeys", made the first time a game needs it):
  DuckStation and PCSX2 get every action (their `[Hotkeys]` written with
  their defaults, F keys where they have none; PCSX2 has no rewind), and
  Dolphin, PPSSPP, mGBA, melonDS, Flycast, Azahar/Lime3DS/Citra, RPCS3,
  Cemu, xemu, MAME, Eden/Citron/yuzu, Mednafen, ScummVM and DOSBox
  whatever they have a key for (`launch/controls/keys/tables.rs` lists
  them, read in each one's source). Where one has the action but no key
  for it, romforge binds one in its copy of that emulator's config on
  every start (`keys/config.rs`): Dolphin's reset and mute, PPSSPP's menu,
  states, reset, screenshot and mute, melonDS's fast forward, pause and
  reset, Flycast's states and pause, Azahar's fast forward, mGBA's mute.
  In PPSSPP that also takes the pause menu off L2 (half of the rewind
  chord) and puts L and R on the pad's shoulder buttons, which its own
  default misses. Flycast opens its menu on Select, so a Select chord there
  closes it again first. Screenshots go to `Screenshots/<platform>/`
  from DuckStation, PCSX2, mGBA, Mednafen, MAME and ScummVM too; the
  others keep them in their own folder.
  RPCS3's save state ends the game, so it is left out; xemu's states are
  a snapshot named `romforge` on its F5 (`[general.snapshots.shortcuts]`,
  set where you haven't bound F5); MAME's go to slot 1; Flycast's fast
  forward is a toggle, as Azahar's and Eden's are, pressed again when the
  chord is let go. A key is a
  place on the keyboard, so on a layout that moves letters (AZERTY) the
  Ctrl+letter ones may miss; F keys and Tab don't move. The ring's pick
  waits a quarter second for the ring's window to go, so the game has the
  focus. `/dev/uinput` is root's unless a udev rule gives it
  to you. romforge's own packages (AUR, `.deb`) install one
  (`packaging/udev/70-romforge-uinput.rules`: the user at the seat,
  through logind's `uaccess`, as Steam's `60-steam-input.rules` does) and
  load the `uinput` module at boot (`romforge-uinput.conf` in
  `modules-load.d`); it counts from the next login. Steam installs the
  same rule, so SteamOS and the handheld distributions that ship Steam
  (Bazzite, ChimeraOS) have it already. With the AppImage or the Flatpak
  and no Steam, copy those two files to `/etc/udev/rules.d/` and
  `/etc/modules-load.d/` as root and log in again; a distribution without
  logind (no `uaccess`) needs its own rule, such as `MODE="0660",
  GROUP="input"` with you in that group. Without it DuckStation and PCSX2 fall
  back to their own pad bindings for the chords (which the ring can't
  reach) and the rest to quit only, and the Hotkeys tab says so.
  `ROMFORGE_UINPUT` points at another device path (empty: none). Rewind
  needs turning on: Emulator Settings → Rewind for RetroArch, the
  emulator's own settings for DuckStation, mGBA, PPSSPP (a step back a
  press there) and Mednafen. Ryujinx only quits, and so do MAME's FM-7 and
  FM Towns, where the keys go to the computer. Emulator Settings
  → **Hotkeys** lists them and what each installed emulator gets, and the
  Global tab's **Game pad hotkeys** turns them off. For RetroArch the
  hotkeys go over its network command port, which RetroArch 1.22 opens on
  every network interface with no password: while a game runs, another
  machine on your network could send it commands (quit, load a state).
  romforge asks for this machine only (`network_cmd_bind_address`), which
  newer RetroArch builds honour; on a network you don't trust, turn the
  hotkeys off or block UDP to it in your firewall. The ring draws over a
  fullscreen game where the desktop has layer-shell (KDE Plasma, wlroots)
  and `gtk-layer-shell` is installed; elsewhere it shows as a window of
  its own, which takes the focus while it is up.

Long jobs (scans, Refresh, Enrich, Rename & Cleanup, Convert, DAT and
database downloads, naming in bulk, patching, installs) wait their turn
behind the one running. The bar at the foot of the window shows how far
the whole queue is; click it for the job running now (its own bar, and
**Stop**, which halts it at the next safe point and keeps what is done)
and the ones waiting (**Remove**). Play and quick edits never wait.
Settings → **Threads for long jobs** sets how many files are hashed and
games repacked at once (automatic: one per CPU, at most 8; 1 for a slow
spinning disk); downloads use up to four, each website at its own pace
(`romforge-cli settings --threads N`).

Search, Enrich, Rename & Cleanup and Convert work on the games selected
in the list (Refresh and Scan folder work on folders). Their ▾ menus
also reach the whole library with nothing selected: **Search all
unidentified** queues every file no hash or name identified; **Enrich
all** fetches for the identified games with neither metadata nor art yet,
and **Enrich all (Full)** fetches again for every game, replacing what is
there; **Rename & Cleanup all…** shows the plan for every identified game
before anything moves. Click picks one game, Ctrl+click adds or drops one, Shift+click
picks a run; Shift with the arrows, Home, End, Page Up or Page Down
extends it, and Ctrl with them moves without picking (Ctrl+Space then
adds or drops). In the picture views the arrows go to the picture beside,
above or below; in the list, up and down. The keyboard's focus goes with
the selection. The toolbar's ▾ menus open with the down arrow and are
moved through with the arrows (Escape closes one, the focus back on its
▾); Left and Right go along any row of tabs. **Ctrl+A** selects everything listed (the platform and
filter in view), **Ctrl+Shift+A** nothing, **Ctrl+I** the others. A game
whose versions are folded takes them along. The foot of the list says how
many are selected.

**All games** and each platform list only games (verified, named by you,
translations and hacks, and the like); **Unidentified** collects
everything not matched yet, whatever its platform: unknown files, CRC32-only
candidates, files matched on another platform, and patches paired with no
game. **Search them one by one…** at its foot works through them.

Beside the filter, a drop-down cuts a platform's games (or All games)
down to a list: **Favourites**, **Recently played** (the latest first),
**Most played** (the longest first), **Never played**, **Playing**,
**Finished**, **Dropped** or **Hidden** (`app/src/lists.js`; a game's
play time is its own and its versions'). A favourite has a ★ before its
name, and a game marked playing, finished or dropped says so after it.
The filter takes words to leave out: `soccer -fifa` lists the titles
with "soccer" and without "fifa" (a hyphen inside a word is plain text).
Titles are sorted, and jumped to by letter, without a leading "The", "A"
or "An", in both modes.

**Edit facts…** under a game's facts (Details) sets its year, genre,
players, developer, publisher, series or overview by hand. What you set
is marked "yours" and kept in `game_meta` from the source `user`, which
ranks before every other (`enrich/own.rs`): Enrich fills and refreshes
the rest and never replaces it. Emptied, or with **Let Enrich fill it**,
the fact is Enrich's again. `romforge-cli fact GAME [FIELD [VALUE |
--clear]]`. Details also shows **Your screenshots**: the pictures in
`Screenshots/<System>/` named after the game's file, as RetroArch names
them (`<file>-<date>-<time>.png`), newest first; `romforge-cli
screenshots GAME` lists them.

**Collections** are lists of your own, under the built-in ones in the
same drop-down. **New collection…** asks for a name; a game's menu then
has **Add to** (or **Take out of**) each one. With a filter typed, **Save
this filter as a collection…** keeps it as a saved search: a collection
that holds whatever titles the filter finds, now and later (under a
name of its own: not that of a collection you put games in). The foot of a
collection's list has **Delete this collection** (its games stay). In the
fullscreen mode each collection with games is a platform after Most
played, and Select → Collections… puts the game in focus in one or takes
it out. Kept in `user_games` (`user_games/collections.rs`): a collection
as a row with no system, a game in it under `in:<name>`.
`romforge-cli collection list|add NAME GAME|remove NAME GAME|search NAME
FILTER|delete NAME`. The die beside it picks a game at
random from the ones listed. Typing on the list goes to the first game
whose title starts with what was typed (letters within a second of each
other make one word; else the first with a word starting so).

A right click on a game (or the Menu key, Shift+F10, or a pad's Select)
opens its menu: **Play**, **Add to favourites**, **Mark as playing**,
**finished** or **dropped** (again takes the mark away; kept in
`user_games` as the favourites are; `romforge-cli status [GAME
[playing|finished|dropped|none]]`), **Hide from the lists**,
**Show in folder** (your file manager, with the file picked; an archive's
member shows the archive) and **Copy its path**. A hidden game leaves
every list, the sidebar's counts and the fullscreen mode, and shows only
under Hidden, where its menu brings it back; its files, saves and details
stay as they are, and the toolbar's "all" jobs (Enrich all, Rename &
Cleanup all) still take it. A right click on a platform in the sidebar
hides the whole platform; the Hidden list names the hidden platforms at
its foot, each with a button to show it again. Both are kept per game
(system key and title) in `user_games` beside the favourites, a platform
as a row with no title (`user_games.rs`); uQ's launcher still finds a
hidden game by name. `romforge-cli hide list|add GAME|remove GAME`,
`hide platform KEY [--show]`.

The sidebar shows each platform's icon (its name under it, wrapped, in
bold), fetched once into the cache; Settings → Display picks **Platform
logos** (the default, on a light tile), or **Controller icons** or
**System icons** from RetroArch's own icon sets. A logo is the real one
where it can be: the Commons file the systems table names (where
Wikidata has none, or several), else the first of the platform's
Wikidata items that has one. Where Commons has none, the platform's
Simple Icons mark (CC0, the maker's or the product's mark, in its brand
colour, from a pinned release) stands in, as the table's `mark` names
it; where neither has one, romforge's own line glyph (arcade cabinet,
computer, PC tower, console, handheld or tablet;
`crates/romforge-core/assets/platform-glyphs/`, CC0, drawn in code in
the style of uQ's icons). Controller icons cover fewer platforms: the
rest show romforge's own icon in the same style where it has one
(`crates/romforge-core/assets/platform-icons/`), else their system icon.
A platform without any keeps a coloured badge. When the table's icons or
logos change, the kept ones are fetched again.
DATs, BIOS and Organize are at the foot of the platform list.

**Search** (toolbar, or `romforge-cli search queue|find|name|forget|wikidata`)
goes through what needs you, one game at a time: files no hash identified
(pick a DAT title it resembles, or give your own title and platform, e.g.
for a translation) and games Wikidata couldn't match on its own. Like
tinyMediaManager's search window: the title box starts with the file's own
name, cleaned; pick where to search (DAT titles offline, or Wikidata) and on
which platform, compare results by year, platform and fit with box art
and the DAT's ROMs against your file, and choose what to fetch for the game
once you take one. Part of a title is enough when you type it ("zelda",
"super mario wor"; `titles/typed.rs`), and what you typed comes before what
the file itself points at. **Any that fits the file** looks on the
platforms its header or extension points to, **Every platform**
(`--system '*'`) on all of them; Wikidata gives video games only. A game
matched by hash can't be renamed, so for it only Wikidata is offered. In
the title box Down goes to the results; there the arrows pick one and
Enter takes it. Skipped games come round again after the last. Titles you
pick show as "identified by you" and are never counted as verified.

**Search ▾ Name as suggested…** takes the selected files' suggestions at
once: you see each file with its suggestion and tick which to take (only a
name match or better can be ticked). A file whose name says it is a
translation or hack ("(English v1.01)", "English v2.00", "(English)") is
named as one of its game. All the names go in together and the library
is worked out once at the end; a file that can't be named that way says
why and the others are still named. `romforge-cli search accept ROW...`
does the same. Suggestions also follow the other names a game goes by: with the
LaunchBox database downloaded, "Takeshi's Challenge" leads to the DAT's
"Takeshi no Chousenjou (Japan)", asked only when no DAT title is alike.
An unknown cue, GDI or cdrdao TOC sheet and the tracks it names are one
row. A disc's companions beside it join the row of the file with the same
name (`disc/sheets.rs` `COMPANIONS`: CloneCD's `.ccd` and `.sub` with its
`.img`, Alcohol's `.mds` with its `.mdf`, a LibCrypt `.sbi` or `.lsd` with
the disc), whether that file is identified or not; Play still starts the
image. An `.m3u` playlist (its lines read at scan into `sheet_files`)
joins an identified game's first listed disc, so Play starts the
playlist, or else takes the unknown discs it lists into its own row
(`view/discsets.rs`). The scan reads `.toc`, `.mdf`, `.m3u` and those
companions on every platform (`disc::DISC_PARTS`). An unknown
file shows the platform its extension points to ("SNES?") as a hint, never
a match.

**Search ▾ Auto-identify…** (or *Auto-identify…* at the foot of the
Unidentified list, which takes every file there) names a file only when
its suggestion is sure (`suggest/sure.rs`): at least three facts agree
(the title, the header's title, the platform its header names, the serial
in its header or boot files, its size, a CRC32, the region, an NKit
image's CRC, a patch beside it), at least one of them read from the file
itself rather than its name, nothing contradicts (a header title,
platform, region or size that differs rules it out; a different file name
only where its bytes prove it: CRC32, a compressed image's ID or a
patch), and no other game fits as well. You see the list first, each file
with the facts that agree or why it is left. A file named so is
"identified by you", never verified; Details says **Named by romforge,
Auto-identify** with its facts, and Forget undoes it and keeps it from
being named so again. `romforge-cli search auto [ROW...] [--dry-run]`
does the same. With Settings → Display "Auto-identify after Scan folder
and Refresh" (`settings --auto-identify true`, key `auto_identify`, off
by default) it runs once at the end of each Scan folder, `scan` and
Refresh (`Library::auto_identify_after_scan`); the count is the report's
`auto_named` (a Refresh's last folder), shown in the status line.

**Enrich** also asks Wikidata (free, no account) for developer, publisher,
country, director, composer, the series in order, age ratings (PEGI, ESRB,
CERO, USK), release dates by region, the original title, and IDs that make
the Links tab point at each game's own MobyGames, RetroAchievements,
Wikipedia, IGDB and HowLongToBeat page.

**Steam and GOG badges.** A game that can be bought on PC today gets a
Steam or GOG badge in the list (beside its name; in the picture views, a
corner of its picture), and Details shows each store page under its
name and in the Links tab. The game itself counts when its Wikidata item
has a Steam application ID (P1733) or GOG application ID (P2725): a PC
port is the same item. So do its remakes, remasters and editions, items
of their own that Enrich finds per 40 games
(`wikidata/stores.rs`): those "based on" it (P144), whose statement's
"subject has role" (P2868) says remake (Q4393107) or remaster
(Q65963104); its "derivative works" (P4969) and "editions" (P629); and
items that only "follow" it (P155/P156) when their title says remaster,
remake, HD or edition (sequels follow too). One linked by the first three
with no role or telling title is a "new version" (Oddworld: New 'n'
Tasty!). They are kept as one `pc_releases` field (JSON); an ID the
game's own item shares with one of them (Day of the Tentacle carries its
Remastered's) is shown as that one's. A badge's tooltip says which:
"Steam: the original, remake". Run Enrich again to badge games enriched
before.

The overview comes from the
summary of the game's Wikipedia article, the one Wikidata links (never a
title search), in Settings' "Descriptions in" language when that Wikipedia
has it, else English; Details credits it ("from Wikipedia (CC BY-SA
4.0)", with a link to the article). The articles' intros are asked for 20
at a time (the Action API's `prop=extracts`), following redirects. Stop
works in every step of Enrich: the Wikidata queries, the descriptions, the
pictures and the downloaded databases each stop at their next batch or
game and keep what they saved.

With keys in Settings, Enrich also fills what libretro lacks from
ScreenScraper, then SteamGridDB, then IGDB, each asked once per game:
pictures (fanart, logo, icon, 3D box, the box's spine, back and whole
cover, the cartridge or disc, the arcade marquee, and any missing box art
or screenshots), and ScreenScraper's synopsis (in the language set),
ratings, players, dates and genres, IGDB's summary and genres. ScreenScraper's
pictures come in the game's own region first, then Preferred regions'.
SteamGridDB's grids are never used as box art (they are Steam capsules),
its plain heroes come before blurred ones, largest first, IGDB images come
up to 1080 pixels high, and IGDB tells same-named games apart by release
year.

**View** (beside the filter): the library as a **List**, or as pictures
only (no titles; hover for the name) of **Box art**, **3D box** (box art
where there is no 3D box) or **Banner** (the fanart, every banner the same
wide shape, the game's logo over it). Every box cell
is the same size, and each box is drawn at its platform's and region's
true shape (SNES and Famicom boxes lie down, Genesis and DVD cases stand
up, jewel cases slightly wide, hinge included; one table, `systems::BOX_SIZES`, gives both `box_aspect` and `box_size`), all the
same height on one baseline; a scan of another shape fits inside it
whole, never cropped. Cards keep the
list's order, sort (a sort bar above them) and fold-out versions; pictures
load from disk as they scroll into view. The view is remembered.

**Details** opens with the box art and, under it, the fanart (click the
fanart to pick another: a popup lists every fanart libretro, the LaunchBox
database and the keyed sources have for the game, previewed small; your
pick is kept even when Enrich refreshes). Beside them, like an
encyclopedia's infobox, a compact card with the logo and one row per
fact; in a narrow panel it comes under the art. Facts are pictures where
they can be: a genre icon each (its name on hover), age ratings as
badges (ESRB, PEGI, USK, CERO), Edge and Famitsu scores, region flags for the edition, the community rating as stars, and
the developer's and publisher's logos once Enrich has fetched them. Then
the overview and Media (3D box, box back, box spine, whole cover,
cartridge or disc, marquee, title screen, in-game, icon). Every image
keeps its own aspect ratio and is never blown up; hovering gives its size
in pixels and its source, and a click opens it full size (small
screenshots scaled by whole steps, pixels kept sharp). Kinds with no art
are hidden; Settings → "Show empty media boxes" shows a box for each.

**Game databases** (DATs view, or `romforge-cli databases`): OpenVGDB and
the LaunchBox Games Database are free to download but published without a
licence, so romforge doesn't include them. One click fetches them from their
makers onto your computer (LaunchBox is about 110 MB, updated daily), and
Enrich then uses them only to fill what libretro and Wikidata leave empty:
overviews, studios, genres, release dates, players, community ratings,
Wikipedia and video links, and LaunchBox's 3D boxes, spines, backs, logos
and fanart. DuckStation's game database (`gamedb.yaml`, CC BY-NC-ND 4.0,
which forbids passing it on; about 3 MB) is the third: by a PlayStation
game's serial (its Redump DAT's, its header's, or the one you named it by),
developer, publisher, release date, genre, players, analog and rumble, the
native title, and DuckStation's compatibility rating (Details: Emulation).
It is indexed by serial in `Databases/duckstation.sqlite` (`serialdb.rs`).
Details shows where an overview came from.

```bash
romforge-cli databases list                     # what is downloaded, and when
romforge-cli databases download launchbox       # or openvgdb, duckstation
romforge-cli databases import openvgdb ~/Downloads/openvgdb.zip   # one you downloaded
romforge-cli databases remove launchbox --yes
```

**Manual** finds, keeps and reads the game's manual; see [Manuals](#manuals).
**Guide** keeps and reads guides of your own ([Guides](#guides)), and
**Achievements** lists the game's achievements and RetroAchievements' guides
([RetroAchievements](#retroachievements)).

**Development** groups what is known into Studios, Credits, Release and
Identification (status, DATs, Wikidata item), leaving out anything empty.
Studios and people Wikidata names are cards with the studio's logo or the
person's photo from Wikimedia Commons (a studio never shows a photo: a
company's main picture on Wikidata is its headquarters or a product, so
one without a logo shows its initials) (fetched by Enrich as small
thumbnails, kept with the art; each links to its Commons page for its
author and licence, and the card to the Wikidata item).

**Series** lists each title once, with badges for the platforms you have it
on: the numbered entries (Wikidata's series order) apart from the other
games, or, without a series, the libretro franchise; games you have open
with a click.

**Versions** lists every version of the game in your library (other
regions, editions, translations, hacks, patch files) under the same
headings as the list, as a list or as box art, 3D boxes or banners.

**Links** separates the game's own pages (from Wikidata IDs) from plain
site searches. libretro's `???` for an unknown value is hidden, and
"Nintendo ???" shows as "Nintendo (unconfirmed)".

**Sorting**: every list sorts by its column headings (click again to
reverse): the games (title, platform, release year, status; a game's
versions sort the same way under their headings), the series, the DATs and
their games, Organize's moves and Import's games. Each list remembers its
sort. `romforge-cli games --sort year --desc` does the same.

Big libraries stay quick: the list is rebuilt only when something it
shows changed (a fingerprint of those tables, checked after each write),
kept on disk beside the database (`romforge.db-view.json`) for the next
start, and sent to the window only when it changed; pictures load from
disk as they come into view. The picture views (Box art, 3D box, Banner)
load thumbnails at the size they draw, made on first view and kept in
`~/.cache/romforge/thumbs` (JPEG, or PNG for pictures with see-through
parts; made again when a picture changes, and safe to delete); Details
shows the full pictures. A few worker threads answer `art://` (half the
cores, two to four), newest request first, so the pictures now in view
come before those scrolled past. The fullscreen mode draws fanart, a
game's page and attract mode from thumbnails at the window's height
(`screenSrc` in `lib.js`), loads the focused game's fanart and details
only once the focus rests (150 ms), asks for one thumbnail size per game
in each layout (the focused one's, so moving the focus doesn't fetch it
again), shadows flat box art with `box-shadow` (a `drop-shadow` filter
only for 3D boxes), keeps the fanart on a layer of its own, and leaves
the desktop page underneath undrawn while it is open. The wheel turns
its logos by `transform` alone (their places and sizes stay put, so no
drop-shadow is drawn again while they move) and the bookshelf's boxes
each sit on a layer of their own as one slides out.

The toolbar shows romforge's wordmark, pixel lettering drawn as SVG
(`app/src/Wordmark.svelte`); the app's icon is "ROM" on an anvil, 32×32
pixel art (`app/src-tauri/icons/romforge.svg`; render the bundle's PNGs
from it with `rsvg-convert`).

**Settings** (toolbar, or `romforge-cli settings`): a **Source** folder of
unprocessed ROMs, an optional **Library** folder that Rename & Cleanup
sorts processed games into, what Rename & Cleanup does with the
originals (**Move, then trash originals**, the default; **Move and keep
originals**, which needs a Library or the RomForge folder; **Replace
originals**: renamed and repacked where each game is, the original to the
trash, `--in-place true`), and the
**staging** folder (default `~/.cache/romforge/staging`). Refresh scans the Source and Library.
Source and Library can't be inside one another, and staging stays outside
both.

```bash
romforge-cli settings --source ~/roms/incoming --library ~/roms/library --keep-originals true
romforge-cli refresh
```

```bash
cd app && npm install && npm run tauri dev
```

`npm run tauri build -- --no-bundle` builds `target/release/romforge-app`.

### Dashboard

**Dashboard**, at the top of the sidebar, is the library at a glance
(`dashboard::Dashboard`, from `Library::dashboard`; `romforge-cli
dashboard [--json]`), drawn like an old game's status screen in the
colours of the theme picked for romforge (Settings → Display → Themes:
the scheme's `--fs-*` variables become the desktop's, and the scoreboard
takes the theme's darkest colour with the first of its colours that reads
on it; the default theme following the system keeps the desktop's and
uQ's colours). It only reads, and is counted again each time it opens.

On top, the scoreboard (centred): games, platforms, unidentified files,
saves and states, platforms missing a BIOS file, and the scanned files'
size; a score opens its screen. Under it, **Retro news** as a ticker (see
below). Then a grid of cards:

- **Platforms**: games per platform, verified and the rest, or the space
  each takes (all versions), as block bars in each maker's colour; a row
  opens that platform.
- **BIOS check** (`dashboard::bios_split`), a tile per platform: for the
  emulator Play would use (the first installed), ✕ missing (the sidebar's
  badge), ✓ in place (it needs files and has every required one), – none
  needed, ? no emulator yet or can't tell (RetroBIOS has no profile).
  Without a RomForge folder or RetroBIOS's list it says it isn't checked.
- **Disk space**: the RomForge folder's folders and the cache, largest
  first (`du::files_under`), and its drive as a 20-block meter.
- **Save files**: the Saves page's tabs added up.
- **Left to convert** (`dashboard::conversions`): Convert's own plan
  counted by format (CD/DVD → CHD, RVZ, Z3DS, WUA) with the size of the
  files now, and how many it would skip; "Plan Convert" opens that plan.
- **New arrivals**: the newest games with their platform's badge.

**Edit layout** adds and removes cards (and the news banner), moves them
by dragging their title bar (the card follows the pointer, the others
slide aside, a dashed outline shows where it will land, and the page
scrolls near its edges), with ◀ ▶, or with the arrow keys on the ⠿
handle, and resizes them from their
corner or with their buttons, in whole columns and rows of a four-column
grid (fewer columns in a narrow window). Each card has a least and most
size (`dashboard::layout::CARDS`); the default layout fills the grid with
no holes, and the grid packs densely so moved cards fill gaps where they
fit. The layout is the setting `dashboard_layout` (JSON); Reset layout
goes back to the default.

Retro news (`news`): the newest headlines of a few retro gaming sites,
from their own RSS or Atom feeds (`news::FEEDS`: Time Extension, Retro
Dodo, RetroRGB, Retronauts and the Video Game History Foundation on by
default; Retro Game Corps off, as it posts rarely). Each was checked to
be posting in December 2026. The feeds are read only while the Dashboard
is open, at most once an hour (↻ reads them sooner), and kept in
the cache folder's `news/` with the pictures of the newest twelve; a feed
that fails keeps its last headlines. Links and pictures off the site's
own domain are dropped (pictures may also come from WordPress's
`wp.com`), http links become https, and a headline opens in the browser.
The banner scrolls the headlines past like a ticker, stops while the
pointer or focus is on it, and stands still (scrolled by hand) for
reduced motion.
**Feeds** turns sites on and off (setting `news_feeds`; `romforge-cli
news --list`, `--feeds ID,…`, `--refresh`); with none on, nothing is
fetched.

## Fullscreen themes

A theme is data, never code: a folder with `theme.json` and `theme.css`
(and any pictures and fonts it uses), in `RomForge/Themes/<id>/` (or
`themes/<id>/` beside the library's database without a RomForge folder;
Settings → Display opens it). The folder's name is the theme's id.
Settings → Display lists a refused theme with the reason. While the
fullscreen mode is open, an edited theme reloads within a second.

```json
{
  "api": 1, "id": "mine", "name": "Mine", "author": "you", "licence": "CC0-1.0",
  "layout": "grid", "layouts": ["list"], "fallback": "title",
  "schemes": { "light": { "--fs-bg": "#eee" }, "dark": { "--fs-bg": "#111" } },
  "options": [{ "key": "corners", "label": "Card corners", "choices": [
    { "value": "round", "label": "Round", "vars": { "--fs-radius": "1vh" } },
    { "value": "square", "label": "Square", "vars": { "--fs-radius": "0" } }
  ] }]
}
```

- `layout`: `grid`, `list`, `cover-flow`, `wheel`, `shelves`, `hero`,
  `hero-bottom` or `bookshelf` (`layouts`: the others it allows). Cover flow is one row of
  box art turned in 3D; the wheel, the games' logos turning down the right;
  shelves, rows of the platform's games played lately, its favourites and
  all of them; the hero rows, a strip of small tiles along the top with
  the game's details under it (`hero-bottom`: along the bottom, the
  details over it). The wheel and hero rows show the game's fanart behind
  them whatever the details say. The bookshelf stands the games' boxes
  side by side on wooden shelves, spines out, each at its real size
  (`systems::box_size`: listed sizes, else worked out from its shape),
  with its spine art or one drawn in its platform's colour. Settings →
  Display (or Start → Bookshelf there) picks one endless shelf each or a
  bookcase of shelves of 30 (down goes to the next shelf, and moving on
  from a shelf's end goes on to the next's start), their order (name,
  release date either way, most played), All games' platforms on a shelf
  each or all mixed, and a favourites shelf at the top and a recently
  played one under it, and the game's details above the shelves or
  beside them, on the left or the right (the shelves then shorter, 15 to
  a bookcase shelf). The shelves hold the platform picked along the
  top, its favourites and recently played shelves its own. The focused
  box slides out, Accept takes it off the shelf in 3D (left and right
  turn it a quarter at a time to its spine, back and other side, its back
  art else one drawn from its screenshots and overview), and Accept again
  opens the game's page;
  `fallback`: what a game with no art shows, `title` or `platform` (its
  platform's icon).
- `schemes`: colour schemes, each a set of variables; with both `light`
  and `dark`, the system's choice is followed unless one is picked.
- `options`: each choice sets variables and the root attribute
  `data-fs-opt-<key>="<value>"` for the CSS to match.

**Theme API 1.** Variables (set by schemes and options, or in the CSS):
`--fs-bg`, `--fs-bg-2` (the background's glow), `--fs-panel`, `--fs-text`,
`--fs-muted`, `--fs-accent`, `--fs-accent-text`, `--fs-line`, `--fs-focus`,
`--fs-warn`, `--fs-shadow`, `--fs-scrim`, `--fs-radius`, `--fs-card-ratio`,
`--fs-font`, `--fs-title-font`, `--fs-gap`; for cover flow,
`--fs-flow-angle` (the side covers' turn, `55deg`), `--fs-flow-depth` (how
far back they stand, `14vh`), `--fs-flow-spread` (their step, `0.42` of a
cover), `--fs-flow-dim` (their brightness, `0.7`) and
`--fs-flow-perspective` (`110vh`); `--fs-wheel-curve` (how far the wheel's
far logos move out, `1.2vw`) and `--fs-hero-opacity` (the fanart's in the
wheel and hero rows, `0.5`); `--fs-shelf-wood` and `--fs-shelf-back` (the
bookshelf's board and back panel); `--fs-shelf-plate` and
`--fs-shelf-plate-text` (the shelves' brass name plates, `#e8cf8a` and
`#3a2a10`), `--fs-shelf-text` (the empty bookcase's words, `#f3e6d2`),
`--fs-shelf-spine` (a box's colour when its platform has none, `#5c5c6a`);
`--fs-overview-lines` (the overview's lines, `6`; `2` under cover flow) and
`--fs-backdrop-opacity` (`0.18`). `--fs-scale` is the user's text size and
only romforge sets it. Hooks: the root `[data-fs-root]` (in the CSS,
`:scope`) with `data-fs-screen` (`home`, `game`), `data-fs-layout`,
`data-fs-shelf-details` (`left`, `right`: the bookshelf's details beside
it), `data-fs-aspect` (`wide`, `standard`, `tall`), `data-fs-theme`,
`data-fs-scheme` and `data-fs-opt-*`; inside it `data-fs-wordmark`,
`data-fs-carousel`, `data-fs-platform`, `data-fs-grid`, `data-fs-list`,
`data-fs-flow`, `data-fs-wheel` and its logos' `data-fs-logo`,
`data-fs-tiles`, `data-fs-shelves` and its rows' `data-fs-shelf` (`recent`,
`fav`, `all`), `data-fs-bookshelf` and its boxes' `data-fs-spine`,
`data-fs-box` (a box off the shelf) and its faces' `data-fs-face` (`front`,
`back`, `spine`), `data-fs-card` (a game's box art: grid, cover flow,
shelves and hero rows), `data-fs-row`, `data-fs-selected`,
`data-fs-art="missing"`, `data-fs-title`, `data-fs-info` and in it
`data-fs-detail` (`logo`, `platform`, `released`, `edition`, `genre`,
`players`, `modes`, `developer`, `publisher`, `rating`, `community`,
`played`, `derived`, `stores` (with each store's `data-fs-store`:
`steam`, `gog`), `overview`; `backdrop` is the root's fanart),
`data-fs-button`, `data-fs-menu`, `data-fs-help` and `data-fs-focus` (where
the focus is); `data-fs-fav` (a favourite's star), `data-fs-search`,
`data-fs-keyboard` and `data-fs-key` (the search screen; `data-fs-keyboard-kind`
is `romforge` or `uq`, `data-fs-uq-keyboard` the line shown while uQ's is up),
`data-fs-playing` (a game running), `data-fs-attract`
and `data-fs-screensaver`. The splashes outside the mode carry
`data-fs-splash` (`start`, `exit`) and `data-fs-platform`. Class names are
not part of the API and change.

`data-fs-selected` marks the game picked in each layout (and the game
screen's focused button) whether or not the focus is there; a ring for
the focus goes under `[data-fs-focus]`, e.g. `[data-fs-focus]
[data-fs-card][data-fs-selected]`, or the picked game keeps a ring while
the platforms have the focus. The layouts' own selected and focus styles
are no stronger than two attributes, so a theme's rule on two hooks
(`[data-fs-row][data-fs-selected]`) wins over them (it is scoped and comes later).

The CSS is served wrapped in `@scope ([data-fs-root])`, so it styles the
fullscreen mode only, under a policy that loads nothing from outside
romforge. Refused: `@import`, URLs with a scheme or `//`, a `url()` out of
the theme's folder, escapes, unbalanced braces, more than 256 KB of CSS
or 8 MB in all, variables not named `--fs-…`.

### Extras in the fullscreen mode

- **Details of the game in focus** (Settings → Display, or Start →
  Details there): the logo (else the title), platform, release date,
  genre, players, modes, developer, publisher, age rating, community
  rating, region and edition, what a hack or translation was made from,
  play time, Steam and GOG (each store's mark, and "remake" or
  "remaster" when it sells one of those; the game's own page shows them
  too), the overview, and its fanart dimmed behind the home screen;
  each on or off, the same in every layout. Publisher, modes, age rating,
  region and the fanart start off. The setting keeps the details turned
  off as well (`-name`), so one added in a later version, such as Steam
  and GOG, shows by its default rather than as off.
- **Favourites, Recently played, Most played:** X (or F) toggles a game's
  favourite; play time comes from the games romforge started (runs over
  10 s). These are kept per game in the library (`user_games`), apart from
  what Enrich gathers, so a refresh never touches them. A game
  unfavourited while Favourites is shown stays there (☆) until another
  platform is picked, so neither the focus nor the platform jumps away.
  Shelves and the bookshelf leave out the row that would repeat the
  platform picked (no Favourites row on Favourites, no Recently played
  row on Recently or Most played).
- **Search:** Start → Search, or `/` on a keyboard. The d-pad moves over
  the on-screen keys, A types, Y a space, B deletes (and leaves when the
  line is empty), Start (or down off the last row) goes to the results.
  Every word must be in a title; titles starting with what you typed come
  first, and it says so when no title has them. On a keyboard the letters
  type, Backspace deletes, Enter, Tab or down goes to the results
  (before anything is typed the arrows move over the on-screen keys and
  Enter types the one lit, for a remote), and Escape goes from the results back to typing,
  else out of the search. The results are two columns: left and right
  along them, up and down a row (up off the first row back to the keys).
  B on a result's page goes back to the search, as it was.
- **uQ's on-screen keyboard** (`romforge_core::uq::osk`): on
  [uQ](https://github.com/asafelobotomy/uq) with its controller service
  (`uqpad`), the search opens uQ's keyboard instead of its own when uQ
  says the controller drives it over romforge (`osk_in_games` in
  `uqpad`'s `status`), or when the search was opened by pointer or touch
  (a tap on the query line brings it up too). uQ types into romforge as a
  real keyboard does, without taking the focus; its Start is Enter (the
  results), its B closes it (to the results, or out of the search when
  nothing was found). romforge asks `$XDG_RUNTIME_DIR/uq/uqpad.sock` for
  `status` and runs `uqctl osk show|hide`; `ROMFORGE_UQCTL` points
  elsewhere (empty: none). Without uQ, or with a uQ whose controller
  stands back for romforge, the search keeps romforge's keyboard.
- **The pad and the focus:** romforge reads the pads itself, so it hears
  them while another window has the focus; those presses are ignored
  (both modes) until romforge is in front again. Started by Steam, only
  Steam's virtual pad is read. With Steam merely running beside romforge
  the physical pads are read too, since Steam's virtual pad may stay
  silent then; a press heard from both counts once.
- **A game running:** looking at romforge while a game started from the
  fullscreen mode runs shows the game, its emulator and how long it has
  run, with **Stop** (A, then Yes): the emulator is asked to save and
  quit first, as the desktop's Stop does.
- **Mouse and touch:** everything is also a click: the help bar's buttons
  do what they name, and a click beside a menu closes it. The shoulders
  jump five items in a long menu; Start closes a menu as B does. The help
  bar stays readable over a menu and a box taken off the shelf.
- **Attract mode and screensaver** (Settings → Display; off by default):
  after 3, 5 or 10 minutes untouched, games are shown in turn with their
  fanart or box art (typing a search counts as use); 10 or 30 minutes
  after that the screen dims and stops changing pictures. Any button, key
  or click wakes it, landing on the game it showed, with any menu closed. `ROMFORGE_ATTRACT_SECONDS`
  overrides the time (for trying a theme).
- **Music** (Settings → Display): a folder of yours (MP3, Ogg, Opus, FLAC,
  M4A, WAV, and the folders in it) played while the fullscreen mode is
  open, shuffled unless turned off, paused while a game runs. Start →
  Music skips, pauses and sets the volume.
- **The emulator for a game:** its page's **Emulator…** (or Y → Emulator…)
  lists the installed ones for its platform; the pick is kept for that
  game, and if it can't start the game romforge's own choice is used.
- **Splashes:** the startup splash and a short "Back from …" one when a
  game ends (with the time played) carry the platform's colour.

### Community themes

Themes others made are in [romforge-themes](https://github.com/asafelobotomy/romforge-themes).
**Settings → Display → Get themes…** (or Start → Theme → **Get themes** in
the fullscreen mode) lists them with a preview, author, version, size and
licence; nothing is downloaded until you accept its licence. romforge
fetches each file the index lists, checks its size and SHA-256, checks the
whole theme as it checks yours, and only then puts it in your themes folder
(an older download is replaced; a failed one leaves it as it was). A
newer version in the index shows as **Update**. A theme of yours with the
same name is never touched, and **Remove** removes downloaded themes only.

```bash
romforge-cli themes list                              # yours, downloaded, built in
romforge-cli themes show                              # the pick the fullscreen mode applies
romforge-cli themes use famicom --scheme dark --text-size 115 --option KEY=VALUE
romforge-cli themes available                         # the index, and what you have
romforge-cli themes install neon-arcade --accept-licence
romforge-cli themes remove neon-arcade
romforge-cli themes index ~/romforge-themes [--check] # write / check its themes.json
```

The index is `themes.json` at the repository's root: each theme's id, name,
version, author, licence (and its URL), description, preview, and every
file's path, size and SHA-256, under `themes/<id>/`. `romforge-cli themes
index` writes it from the folders, refusing any theme romforge would refuse
(its CI runs it with `--check`). `ROMFORGE_THEMES_INDEX` points romforge at
another index: a URL, a `themes.json`, or a checkout's folder.

## Steam, the Steam Deck and other handhelds

romforge goes into Steam as one non-Steam game, started with
`--fullscreen`: games are picked inside romforge, which starts each
emulator as its own child (gamescope, Steam's Game Mode, loses windows a
launcher hands off). **Settings → Steam** shows what it would write first:

- the entry in `userdata/<account>/config/shortcuts.vdf` (your other
  shortcuts kept as they are; the file is backed up to
  `shortcuts.vdf.romforge-backup` at each change, and as it was before
  romforge first changed it to `shortcuts.vdf.romforge-original`), named
  romforge, starting the AppImage
  when romforge runs as one, else `romforge-app`;
- its art in `config/grid/` (portrait and wide capsules, hero, logo, icon),
  romforge's own;
- the **romforge (Deck)** template in `controller_base/templates/`: an Xbox
  pad (romforge reads the pad itself), the right trackpad as mouse, L4
  Select+Start (quit), R4 L3 (held: the ring of hotkeys), L5 Select, R5
  Start. Pick it in romforge's controller settings in Steam.

Steam rewrites its list of shortcuts when it closes, so nothing is written
while it runs. Moving romforge (a new AppImage) and adding it again moves
the one entry; **Remove from Steam** takes the entry, its art and the
template out again.

**Games in Steam.** A game can have a Steam entry of its own beside
romforge's: **Add to Steam** in the game's menu marks it (`steam-games add
GAME`), and Settings → Steam → **Update Steam's list…** (`steam-games sync`,
Steam closed) makes Steam's list match the marked games, shown first: new
ones added with the game's box art, background and logo, ones no longer
marked taken out with their art, every other shortcut kept as it is. A
game's entry starts romforge with `--fullscreen --play=<system>:<title>`
(spaces as `%20`): the game starts at once, in the version "Always run"
keeps, and romforge quits when it ends, so Steam is back at its library.
If the game never got going, romforge stays, so what went wrong can be
read. With romforge already open, the game starts in that window.

```bash
romforge-cli steam status
romforge-cli steam add --dry-run   # what it would write
romforge-cli steam add [--user ACCOUNT]
romforge-cli steam remove
```

`ROMFORGE_STEAM_ROOT` points romforge at another Steam folder (tests).

Steam running is seen in `/proc` (a `steam` or `steamwebhelper`
process) or by Steam's command pipe having a reader (`~/.steam/steam.pipe`,
the Flatpak Steam's under `~/.var/app/com.valvesoftware.Steam`): it is
opened for writing without waiting, which fails when no one reads it, and
nothing is written. Inside romforge's Flatpak `/proc` shows only the
sandbox, so the pipe is what sees Steam there; `--filesystem=home` doesn't
reach other apps' `~/.var/app` folders, so the manifest also grants
`~/.var/app/com.valvesoftware.Steam`. Checked against a real Flatpak Steam
(2026-12): the `steam` process holds the pipe open for reading while it
runs, and both signs go within 0.1 s of Steam stopping; the pipe gets its
reader a few seconds after Steam starts, so from the Flatpak a Steam that
has only just started can look stopped. `steam.pid` and `registry.vdf`'s
`SteamPID` are not used: both stay behind after Steam stops, and the
Flatpak Steam's pid is its sandbox's (on the host, another process's).

What the shortcut starts (`steam/start.rs`): in romforge's Flatpak,
`/usr/bin/flatpak` with `run <FLATPAK_ID> --fullscreen` (Steam can't
start a program inside the sandbox); as an AppImage, `$APPIMAGE`; else the
app.

**Game Mode and the Flatpak's emulators.** gamescope gives a window the
focus by its Steam app id, which it reads from the process's cgroup
(`app-steam-app<id>-<pid>.scope`) or from an ancestor named `reaper` with
`SteamLaunch AppId=<id>` in its arguments (`src/Utils/Process.cpp`,
`steamcompmgr.cpp`). The AppImage and native installs start emulators as
their own children, below Steam's reaper. An emulator the Flatpak starts
through `flatpak-spawn --host` is a child of `flatpak-session-helper`,
with neither, so romforge's own window would keep the focus. So when
Steam started romforge (`SteamGameId`, for a non-Steam shortcut the
64-bit game id with the app id in its upper half, else `SteamAppId`),
`host::wrap_game` starts the game's emulator on the host as
`<app-path>/libexec/romforge/reaper SteamLaunch AppId=<id> -- emulator…`
(`app-path` from `/.flatpak-info`). That reaper is a shell script the
Flatpak ships (in its manifest): the kernel names a script's process
after the script, it stays the emulator's parent, passes on TERM, INT,
HUP, QUIT, USR1 and USR2 and exits with the emulator's status. A cgroup
scope wouldn't do: a Flatpak emulator's `flatpak run` moves itself into
its own `app-flatpak-…` scope, while the reaper stays its ancestor. The
release build (`packaging/flatpak/release-test.sh`) runs the reaper from inside the sandbox through
`flatpak-spawn --host` and checks the process name and arguments
gamescope reads.

**Game Mode's window.** gamescope's own Wayland socket has no
`wl_subcompositor`, and a GTK window there draws nothing; its Xwayland
shows it. So at start-up, when the session is gamescope's
(`WAYLAND_DISPLAY` is `gamescope-*` or `GAMESCOPE_WAYLAND_DISPLAY` is set)
and there is an X display, the app sets `GDK_BACKEND=x11` unless it is
set already (`romforge_core::gamescope`, which the overlay's choice below
uses too).

**The AppImage's environment.** The AppImage's runtime (sharun) points
romforge at the drivers and plugins inside it through the environment:
`LIBGL_DRIVERS_PATH`, `VK_DRIVER_FILES`, `__EGL_VENDOR_LIBRARY_DIRS`,
`GBM_BACKENDS_PATH`, `GIO_MODULE_DIR`, `GTK_PATH`, `GST_PLUGIN_*`,
`OPENSSL_CONF`, its `bin` first on `PATH` and more (`SHARUN_PRINTENV=1`
lists them). An emulator that inherited them loaded romforge's Mesa,
built for other libraries, or, in its Flatpak, looked for a driver at a
path its sandbox doesn't have (`flatpak run` drops `VK_*` and `__EGL_*`
but keeps `LIBGL_DRIVERS_PATH`), and closed at once behind the splash; a
Vulkan one could still start. So every program romforge starts
(`host::wrap`, `host::wrap_game`, `host/appimage.rs`) gets the
environment without them: `PATH` and `XDG_DATA_DIRS` lose the
AppImage's folders, any other variable naming a path in it goes, and so
do the runtime's own (`APPDIR`, `APPIMAGE`, `SHARUN_DIR`, …). What the
command sets itself is kept, and Steam's variables (`LD_PRELOAD`,
`SteamGameId`) aren't touched.

**A pad without setting one up.** Several emulators' own default for
the first pad is the keyboard, so in Game Mode (no keyboard) a game
couldn't be played. romforge fills in the first pad's bindings where the
user has set none (`launch/controls/pads.rs`, `owned::Fill`: a key the
file lacks, one Qt still marks `\default=true`, or melonDS's `-1`):

| Emulator | Its default | romforge's |
|---|---|---|
| DuckStation, PCSX2 | keyboard; their setup wizard (off) maps a pad | `[Pad1]` for `SDL-0`, their automapper's gamepad bindings |
| Azahar, Lime3DS | keyboard | `api:controller,maptype:all`: any pad, Xbox positions |
| melonDS | nothing (`-1`) | SDL joystick numbers of an Xbox layout (Steam's virtual pad); D-pad on hat 0 or the left stick |
| PPSSPP, Flycast, mGBA, xemu, MAME, ScummVM | a gamepad already (SDL's) | nothing |
| RetroArch | its autoconfig profiles (the Flatpak's and Steam's have Steam's virtual pad) | nothing |
| Dolphin, RPCS3, Cemu, Eden/Citron/yuzu, Ryujinx | keyboard | wherever Steam Input's virtual pad is (a Steam Deck, any other handheld or a desktop under Steam), that pad (below); elsewhere nothing yet, as their bindings name the pad itself |

Citra's last build has no `maptype`, so it isn't given one.

Under Steam Input, on any Linux machine (a ROG Ally or Legion Go under
Bazzite, ChimeraOS or SteamOS, a desktop in Big Picture), games see one
virtual pad: vendor 28de, product 11ff, evdev name `Microsoft X-Box 360
pad 0`, which romforge looks for in `/proc/bus/input/devices`. There
RPCS3 gets its evdev handler on that name, and Dolphin its SDL device
under the name Steam gives SDL: `name` in `[slot 0]` of the file the
`SteamVirtualGamepadInfo` variable names (SDL's
`SDL_steam_virtual_gamepad.c`), such as `PS5 Controller` where Bazzite
presents a handheld's pad as a DualSense. Without that file Dolphin is
left alone (except on a Deck).

Cemu, the yuzu line and Ryujinx name the pad by SDL GUID, and the GUIDs
EmuDeck took on the Deck are Steam's virtual pad's, not the Deck's: SDL
builds a GUID from the evdev device alone (bus, vendor, product, version
and, since SDL 2.26, a CRC-16 of the evdev name; SDL2's
`linux/SDL_sysjoystick.c`), never from Steam's file. Cemu's
`030079f6de280000ff11000001000000` is bus 3, the CRC of `Microsoft
X-Box 360 pad 0` (f679), 28de, 11ff, version 1; yuzu zeroes the CRC
(`sdl_driver.cpp` `GetGUID`), and so does Ryujinx's id. A test rebuilds
them from those values. So these three get Steam's pad on any machine
whose first virtual pad in `/proc/bus/input/devices` has exactly
`Version=0001` and that name; Ryujinx's shown name is Steam's (`PS5
Controller (0)`).

On a Steam Deck (DMI vendor Valve, product Jupiter or Galileo), Steam
running or not, all five
whose bindings name the pad get the Deck's controller as Steam Input
presents it (`launch/controls/pads/deck.rs`): Dolphin's GameCube pad and
Wii Remote with Nunchuk on `SDL/0/Steam Deck Controller`, RPCS3's evdev
handler on `Microsoft X-Box 360 pad 0`, Cemu's `controller0.xml` (SDL
`0_030079f6de280000ff11000001000000`), the yuzu line's `player_0_*` (SDL
GUID `03000000de280000ff11000001000000`) and Ryujinx's Player1 (SDL3
`0-00000003-28de-0000-ff11-000001000000`). These names, GUIDs and
bindings are the ones EmuDeck ships for the Deck (its `configs/`). A
device and its bindings are written together, only while the device is
still the emulator's keyboard default; Cemu's file only when there is
none, Ryujinx's Player1 only once Ryujinx has written its `Config.json`
(its first start is still on the keyboard).

**On the Deck and other distributions.** EmuDeck's AppImages are in
`~/Applications`, where romforge looks; Flatpak emulators from Discover
are found as Flatpaks. Steam's RetroArch (`steamapps/common/RetroArch`)
is started in Steam's Linux runtime when Steam has it ([Launch](#launch)).
Steam is found in `~/.local/share/Steam`, `~/.steam/steam`,
`~/.steam/debian-installation` (Debian's and Ubuntu's package), the
Flatpak's folder and the Snap's (`~/snap/steam/common/.local/share/Steam`).
RetroArch cores are looked for in `/usr/lib/libretro` (Arch),
`/usr/lib64/libretro` (Fedora, openSUSE) and Debian's multiarch folder for
the machine (`/usr/lib/x86_64-linux-gnu/libretro`, or `aarch64-…` on ARM).
The Flatpak looks for host programs in `/usr/games` too (Debian's MAME,
ScummVM and Mednafen), and can read disks mounted under `/run/media`
(SteamOS, Bazzite, Fedora, Arch), `/media` (Debian, Ubuntu, Mint) and
`/mnt`. The in-game hotkeys' virtual keyboard needs `/dev/uinput` to be
writable: the .deb, .rpm and AUR packages install romforge's own udev
rule for it, Steam's rules give it too (`steam-devices`), and handheld
distributions have them already; for the Flatpak and the AppImage without
Steam, see [Desktop app](#desktop-app).

### Screen filters

**Screen filter** lays one look over the picture of every emulator, so the
same game looks the same in RetroArch, DuckStation or mGBA. It is off until
you turn it on, for every emulator, one emulator or one game: in Emulator
Settings and a game's Settings tab, in the fullscreen mode under **Start →
Screen filter…**, a game's options, and **Y** while a game plays.

| Choice | What it draws |
|---|---|
| **Automatic** | *Tube television* for consoles and home computers that had one, *Handheld screen* for handhelds, nothing for newer systems. |
| **Tube television** | Scan lines (wider where the picture is bright), a faint red, green and blue mask, a slight softness across and a Trinitron's colours. |
| **Handheld screen** | The gaps between the screen's own pixels and their red, green and blue stripes; Game Boy Advance, DS and PSP games also get their screen's colours. |
| **Light scan lines** | Only faint lines. |
| **Sharp pixels** | The system's own pixels with clean edges, for a picture the emulator smooths or can't scale by a whole number. |

The number of lines and pixels comes from one table of the systems' screens
(`systems/screens.rs`). Lines too fine for your display to draw (480-line
consoles on a Steam Deck's 800) are left out rather than drawn unevenly.

What draws it:

- **Steam's Game Mode** (gamescope) draws it itself: nothing to install,
  Steam's menus stay clear of it, and a change shows at once. romforge
  names its effect in gamescope's `GAMESCOPE_RESHADE_EFFECT`, and puts back
  what was there (Decky's Reshadeck's, say) when the game ends.
- **Elsewhere** it needs [vkBasalt](https://github.com/DadSchoorse/vkBasalt),
  a package most distributions have (`vkbasalt`); for Flatpak emulators,
  romforge installs Flathub's
  `org.freedesktop.Platform.VulkanLayer.vkBasalt` when you press the button.
  A change applies from the game's next start. Each emulator gets a config
  of romforge's own in `$XDG_CONFIG_HOME/romforge/filters/`; your
  `vkBasalt.conf` isn't touched. vkBasalt's own key (Home) turns the filter
  off and on while you play. A renderer left unset becomes Vulkan, and an
  emulator that draws with OpenGL (melonDS, mGBA, Mednafen, DOSBox, ScummVM)
  goes through Mesa's Zink; NVIDIA's own OpenGL can't, so there those start
  without a filter and say why.

```bash
romforge-cli emulator filters [--install]      # what is there, what is missing
romforge-cli emulator set global filter auto   # off, auto, crt, lcd, scanlines, sharp
```

Good to know:

- The filter sees the finished picture, so an emulator's menus and messages
  get it too (*Sharp pixels* makes those blocky), and it takes the game to
  be in the middle of the window, as large as its shape allows. A shader
  you set in RetroArch yourself comes first: use one or the other.
- DS and 3DS games are drawn as the two screens one above the other, the
  emulators' usual layout.
- Arcade games get the mask and colours without lines on Automatic: romforge
  doesn't know which cabinets stood their screen on its side.
- Game Boy Color games keep the emulator's colours, as RetroArch's Gambatte
  corrects them already.
- `romforge-cli launch` in Game Mode shows the filter with `--wait` only:
  it has to take it away again.

### Frame generation (lsfg-vk)

romforge can turn on [lsfg-vk](https://lsfg-vk.dev) 2 for the games it
starts: Lossless Scaling's frame generation as a Vulkan layer, the one the
**Decky LSFG-VK** plugin installs on a Steam Deck. romforge ships neither;
it needs, and says when it's missing:

- lsfg-vk 2's layer (`VkLayer_LSFGVK_frame_generation.json`), from the
  plugin or lsfg-vk.dev; version 1 isn't used;
- Lossless Scaling from Steam with its `lsfg-vk` branch picked (Properties
  → Game Versions & Betas), for `lsfg-vk.dll`;
- for Flatpak emulators, Flathub's
  `org.freedesktop.Platform.VulkanLayer.lsfgvk` for their runtime, which
  romforge installs when you press the button.

The settings are **Frame generation** (off, 2×, 3×, 4×), **motion detail**
(lsfg-vk's flow scale) and **performance mode**, for every emulator, one
emulator or one game: in Emulator Settings and a game's Settings tab, in
the fullscreen mode under **Start → Frame generation…**, a game's options,
and **Y** while a game plays, where a change applies at once. Unset, lsfg-vk decides itself, as the plugin has it.
From the command line:

```bash
romforge-cli emulator framegen [--install]     # what is there, what is missing
romforge-cli emulator set global framegen 2    # off, 2, 3, 4
romforge-cli emulator set global framegen_flow 0.8
romforge-cli emulator set global framegen_fast true
```

When it's on, the emulator starts with `LSFGVK_CONFIG` naming romforge's
own `$XDG_CONFIG_HOME/romforge/lsfg-vk/<emulator>.toml` (your `conf.toml`
is only read, for its `dll` and `allow_fp16`), and `ENABLE_GAMESCOPE_WSI=0`
in Game Mode. A renderer left unset becomes Vulkan; one set to something
else, an emulator without Vulkan (melonDS, mGBA, Mednafen, DOSBox,
ScummVM) or a missing piece starts the game without frame generation and
says why. A change reaches a running game only when it started with frame
generation on.

lsfg-vk's layer loads into every Vulkan program, and the plugin picks by
Steam app id, which romforge's own window shares with its games. romforge
therefore sets `DISABLE_LSFGVK=1` (and version 1's `DISABLE_LSFG`) for
itself at start-up and drops the plugin's Zink variables, which would draw
its window through Vulkan (`framegen/own.rs`). Emulators get all of them
back as they were.

## On the uQ desktop

romforge's side of uQ's Phase 4 integrations. Everything here is inert
without uQ, and none of it touches a ROM. What each installed file does is
in [uq/README.md](uq/README.md).

**Games in look=see>do_.** `romforge-provider` (`crates/romforge-provider`) is
a session-bus service that owns `org.romforge.Provider` and serves
`org.uq.Launcher1.Provider` at `/org/uq/Launcher1`. It is a program of its
own, not a `romforge-cli` subcommand, so the CLI stays free of D-Bus and an
async runtime. `uq/launcher/romforge.provider` says `Activatable=true` and
`uq/dbus/org.romforge.Provider.service` lets the bus start it: uQ starts it
when its launcher opens, and it exits after 60 s without a call
(`ROMFORGE_PROVIDER_IDLE_SECS`, 1-3600, for tests), never while a game it
started runs. It has no prefix, so uQ asks it for every query of two
characters or more.

- `Search(s) → a(sssssd)`: it opens the library the app does
  (`romforge_core::db_path()`: `$ROMFORGE_DB`, else the RomForge folder's,
  else the old default) beside the app's connections (`open_beside`: no
  catch-up identify), and only if it exists. `Library::launcher_search`
  (`uq/launcher.rs`) matches the query against the list the app shows:
  only rows Play may start (identified, not a ScummVM game still packed,
  not unmatched), by their clean name (`search_title` of the arcade label
  or the title). Whole name 1.0, its start 0.9, a word's start 0.8,
  anywhere 0.65, every word starting some word 0.55; a version not its
  group's main row 0.02 lower; ties to the shorter name. At most 20 rows:
  the row id, the clean name, the platform and version tags (regions,
  revision, status, disc, translation, hack) as the subtitle, the box art
  as the icon when it is a file there (else `romforge`), `["play"]`.
- `Activate(s id, s action)`: `play` or `""` (Enter). The id must be a
  playable row of the current list (`Library::launcher_game`); then it is
  `Library::launch_row` and `launch::Session::start`, as the app's Play:
  the game's own emulator if one is set, romforge's config written first,
  one game at a time, the play time recorded when it ends. A failure is
  `org.freedesktop.DBus.Error.Failed` and also a desktop notification,
  as is a game that ends within seconds without being asked (uQ shows
  only that romforge failed). Game pad hotkeys and the radial menu need
  the app, so they work only for games the app starts.
- Input: queries over 256 bytes, with control characters or nothing to
  match get no rows; an id that isn't `g:`/`m:`/`f:`, is over 512 bytes,
  holds a control character or isn't an offered row is `InvalidArgs`, as
  is any other action. Nothing from the bus reaches a shell or a path.
- Scope: the bus started the provider, so a game it starts would run in
  the bus's cgroup (`dbus.service`). Right after the start it asks
  systemd's user manager, on the same bus, for a scope of the game's own
  (`StartTransientUnit` with its pid, `scope.rs`; no `systemd-run`):
  `app-romforge-<app id>-<pid>.scope` in `app.slice`, the app id the
  emulator's Flatpak id, else its name (`romforge_core::uq::scope`), the
  name uQ reads an app from. A failed call is ROMFORGE-008 on stderr and
  the game plays on where it was.

**Without a package (the AppImage).** Settings → uQ search (and
`romforge-cli uq-search add`) writes the provider as the user's own files
(`romforge_core::uq::user_provider`): a copy in
`~/.local/share/romforge/provider/`, `uq/launcher/romforge.provider` and
`dbus-1/services/org.romforge.Provider.service` under the data folder,
both marked as romforge's, never next to a package's. The AppImage carries
the provider as a kit, `$APPDIR/romforge-provider/` (`app.conf`): the
binary and `lib/`, every library it loads with the loader, from the build,
so the copy runs on a glibc older than Arch's after the AppImage is gone.
The service file starts the copy as `lib/ld-linux-x86-64.so.2
--library-path lib romforge-provider --app=$APPIMAGE`; the library path
is the provider's only, not its games'. The app brings the copy up to date
when it starts if the AppImage's provider changed or the AppImage moved.
`packaging/flatpak/release-test.sh` starts the copy that way on Ubuntu, through the bus.

**Hotkeys and the radial menu for those games.** The chords' logic is the
core's `hotkeys::Watcher` (`hotkeys/watch.rs`): fed the pad's events and the
game running, it does each chord (`launch::controls`) and returns the radial
menu's events for whoever draws it. The app feeds it its own pad listener;
`romforge-provider` feeds it a `controller::listen` of its own, started the
first time a game starts with the hotkeys on (Emulator Settings, read when
the game starts; the provider links the core's `controller` feature, so it
needs libudev like the app). The ring is drawn by the app, run by the
provider as `romforge-app --overlay=EMULATOR` (`app/src-tauri/src/companion.rs`):
no main window, no library, only the overlay window and the commands it may
call. It is sent the ring's events as one JSON `HotkeyEvent` per line on its
standard input and quits when that closes, which the provider does when the
game ends. The app is found as `--app=PATH` (the AppImage's service file
names the AppImage), else `$ROMFORGE_APP`, else `romforge-app` or
`romforge` beside the provider, else on `PATH`; without it the game and its
chords work and only the ring is missing (said on stderr). Where there is
no layer-shell the ring is a small (600 px) window in the middle of the
screen with an opaque backdrop, not a fullscreen one, except in gamescope
(below). In gamescope's own Wayland socket (no `wl_subcompositor`) a GTK
window draws nothing, so the provider starts the overlay with
`GDK_BACKEND=x11` there (its `WAYLAND_DISPLAY` is `gamescope-*` and there
is an X display); `ROMFORGE_OVERLAY_BACKEND=x11|wayland` overrides it.
gamescope draws only its focused window and ones marked as an external
overlay, so the ring window is given `GAMESCOPE_EXTERNAL_OVERLAY` = 1
there (`overlay.rs`), as MangoHud's `mangoapp` is. gamescope draws an
external overlay with its transparency, unscaled and at the screen's
top-left corner whatever the window's position, so there the ring is a
transparent window the size of the screen at 0,0, like the layer-shell
one: the game shows around the ring and keeps the focus. Seen in
gamescope 3.17.0 nested on Hyprland (2026-11-21), beside `mangoapp`'s
HUD. gamescope's X screen (and Wayland output) is the game's resolution
(`-w`/`-h`), while it draws the overlay in the output's pixels, which are
more when the game is upscaled (`-w 1280 -h 720` on a 1080p screen); a
window the X screen's size put the ring up and to the left of the middle.
gamescope publishes its output size nowhere a client can read (its
screenshots are the game's size too), so the overlay works it out:
`ROMFORGE_OVERLAY_SIZE=WIDTHxHEIGHT` when set; else gamescope's own
`-W`/`-H`, read from its command line (the nearest ancestor process named
`gamescope`); else, when gamescope has `-w`/`-h`, the connected screen's
preferred mode (`/sys/class/drm`), which gamescope takes on its own and
fills when fullscreen; else the X screen's size, which is the output's
without `-w`/`-h`. The window is sized to it, at 0,0. gamescope 3.17
nested gives its programs `GAMESCOPE_WAYLAND_DISPLAY` and no
`WAYLAND_DISPLAY`; either one says the session is gamescope's. To check this, look
at the screen (or `grim`): `gamescopectl screenshot` never includes
external overlays, at any screenshot type, which is why earlier headless
tests reported the ring as never drawn. The ring floats over the game
where the compositor has layer-shell (KWin, wlroots).

**The game-mode rule.** `uq/integrations/romforge/rules.toml` holds two
`[[window_rule]]`s: `romforge.emulators` (the app IDs of RetroArch,
DuckStation, PPSSPP, Dolphin, PCSX2, RPCS3 and Azahar) and
`romforge.more-emulators` (mGBA, melonDS, xemu, Cemu, MAME and ScummVM,
each by its native and its Flatpak app ID) go to the workspace
`name:game`, full screen. The second is a rule of its own because uQ
remembers what a user turned on by id, so the first keeps its meaning.
uqd renders each only once the user turns it on (uQ Settings → Window
rules → Rules from apps). Each also carries a `[window_rule.workspace_look]`
(master layout, gaps 0, animations off) that uqd derives into one
workspace rule for `game` while a rule is on; the user's own layout or
workspace rule for that workspace wins. An older uQ refuses the whole
file over the unknown key, so this ships with the uQ release that reads it.

**uQ's theme.** The app vendors `uq-tokens` 1.1.0 in
`app/src/vendor/uq-tokens/` (`uq-tokens.js` as uQ ships it,
`uq-tokens.css` with romforge's own colours as the fallbacks), pinned in
`uq/native.toml` and checked by `scripts/check-uq-native.sh`. The `uq_tokens` command returns `$XDG_STATE_HOME/uq/theme/tokens.json`
(64 KiB at most; `romforge_core::uq::tokens`), and a `notify` watch on
`$XDG_STATE_HOME/uq` (uQ swaps `theme/` whole) emits `uq-tokens-changed`;
`uq.svelte.js` hands both to `watchTokens`, which checks every value and
sets `--uq-*` and `data-uq-variant` on `<html>`, or clears them. Which
setting it follows:

- the window has no theme setting (it follows the system's light or
  dark, and on uQ that is uQ), so `app.css` maps `--bg`, `--panel`,
  `--line`, `--text`, `--muted`, `--accent`, `--accent-bg`,
  `--accent-text`, `--ok`, `--warn`, `--bad` and the UI font onto uQ's
  whenever `data-uq-variant` is set;
- the fullscreen mode's themes keep their own colours, except the default
  theme (SNES UK) with Colours "With the system" (`themes::Applied`'s
  `desktop`): there uQ's variant picks light or dark and `uqtheme.js` maps
  its `--fs-*` colours onto uQ's. The theme's options still apply.

Any value uQ's file leaves out or gets wrong falls back to romforge's own
colour. Without uQ (or with a broken file) nothing changes.

## RetroAchievements

The Achievements page (beside BIOS and DATs) and `romforge-cli achievements`
show your RetroAchievements account: profile, points and rank, every game
you have played with its progress, award and play time, recent unlocks,
awards, and the games of your library that have a set, with what is left
to earn. A game opens to its whole set (All, Earned, Not earned) and your
leaderboard entries.

**In a game's Details.** The Achievements tab lists all of the game's
achievements, unlocked (with when) and locked, with your leaderboard
entries. It opens from what was kept, and asks again when you have played
the game since.

**Guides.** RetroAchievements' members write guides on a public wiki
([RetroAchievements/guides](https://github.com/RetroAchievements/guides/wiki)).
romforge reads its lists once a week (at a sync, or when the tab opens;
`cheevos_cache`), finds each game's guides by the site's game ID, and shows
them inside romforge: from the game's Achievements tab, and with **Guide**
on the Achievements page ("With a guide" filters for them), or
`achievements guides GAME [--read N]`. A guide is downloaded when you open
it and asked for again after a week; **Save offline** also keeps all its
pictures (`retroachievements/guides/` in the cache folder). Pictures come
only from RetroAchievements, GitHub and Imgur; for any other host a link
stands in. The guides are their authors', credited in each as they wrote
it, and the wiki states no licence, so romforge ships none.

**Signing in.** Two things, both optional but each needed for its half:

- *Password, for your emulators.* Sent once to RetroAchievements
  (`dorequest.php`, `login2`) for the sign-in token the emulators use;
  romforge keeps the token, never the password. The CLI reads it from a
  prompt or `--password-stdin`.
- *Web API key, for the page.* From retroachievements.org, Settings,
  Authentication. It reads your profile, games, unlocks, play time and
  leaderboards (`API_GetUserSummary`, `API_GetUserCompletionProgress`,
  `API_GetGameInfoAndUserProgress`, `API_GetUserGameLeaderboards`,
  `API_GetUserAwards`, `API_GetUserRecentAchievements`, `API_GetGameList`).

Both are kept in the database's settings (`cheevos_user`, `cheevos_token`,
`cheevos_web_key`), never printed in logs. Sign out forgets them and signs
the emulators out too.

**Every game played from romforge counts.** Each time a game starts,
romforge writes the account into the emulator it owns (as it writes every
other setting), so the emulator signs in and unlocks go to the site:

| Emulator | Where | Keys |
|---|---|---|
| RetroArch (every core) | `retroarch.cfg` | `cheevos_enable`, `cheevos_username`, `cheevos_token`, `cheevos_hardcore_mode_enable`, `cheevos_appearance_anchor`, `cheevos_unlock_sound_enable`, `cheevos_visibility_*` |
| DuckStation | `settings.ini` `[Cheevos]` | `Enabled`, `Username`, `Token` (encrypted with the machine id, as DuckStation does), `ChallengeMode`, `Notifications`, `NotificationLocation`, `SoundEffects` |
| PCSX2 | `inis/PCSX2.ini` `[Achievements]`, token in `inis/secrets.ini` | `Enabled`, `Username`, `Token`, `ChallengeMode`, `Notifications`, `NotificationPosition`, `SoundEffects` |
| PPSSPP | `ppsspp.ini` `[Achievements]`, token in `PSP/SYSTEM/ppsspp_retroachievements.dat` | `AchievementsEnable`, `AchievementsUserName`, `AchievementsChallengeMode`, `AchievementsUnlockedPos`, `AchievementsSoundEffects` |
| Dolphin | `Config/RetroAchievements.ini` `[Achievements]` | `Enabled`, `Username`, `ApiToken`, `HardcoreEnabled`, `SoundFeedback` |
| Flycast | `emu.cfg` `[achievements]` | `Enabled`, `UserName`, `Token`, `HardcoreMode` |

The other emulators romforge runs (mGBA, melonDS, Mednafen, Azahar,
xemu, RPCS3, Cemu, MAME, ScummVM, DOSBox) don't speak to
RetroAchievements; play those systems through RetroArch to earn
achievements. An emulator of your own (`emulator add`) isn't touched.

**Options** (Options on the page; `achievements options`): sign my
emulators in (on), hardcore mode (off: unlocks count double, but save
states, rewind and cheats are off), pop-ups when you earn one (on), where
pop-ups appear (six corners and edges; Dolphin and Flycast keep their own
place), a sound on unlocks (on), and hiding achievements you haven't
earned (off; their title and description stay hidden on the page until
earned, with Show to peek).

**Toasts.** The emulator shows its own pop-up while you play; back in
romforge, a toast for each achievement earned in that game appears where
the options put pop-ups (`API_GetUserRecentAchievements` for the game's
length).

**Your library.** Sync also fetches, once a week, the hash lists of the
consoles you have games for, and matches your files' MD5 (whole, or with
the header stripped) against them, the way the emulators identify a game;
disc games match through Wikidata's RetroAchievements id instead. The page
caches what it fetched (`cheevos_cache`) so it opens offline, and pictures
(icons, badges) are kept in the cache folder.

## Packages and building

Each [release](https://github.com/asafelobotomy/romforge/releases) has:

- a `PKGBUILD` for `romforge-bin` (Arch, Manjaro; build it with
  `makepkg -si`), with the emulators as optional dependencies, and the
  `romforge_<version>_amd64.deb` it is made from (the app,
  `romforge-cli`, `romforge-provider` and the `uq/` files), which also
  installs on Debian, Ubuntu and Mint;
- `romforge-<version>-1.x86_64.rpm` (Fedora, openSUSE), with the same
  files; it requires the WebKitGTK, GTK and tray libraries by file name,
  so each distribution's own package fits;
- `romforge.flatpak` and `romforge-x86_64.AppImage`, for any other
  distribution and for immutable ones (SteamOS, Bazzite, Silverblue);
- `romforge-cli-<version>-x86_64-linux.tar.gz`: the CLI alone;
- `SHA256SUMS`.

A release is made by bumping the version (the same in `Cargo.toml`,
`tauri.conf.json`, `app/package.json` and `packaging/aur/PKGBUILD`, with a
`<release>` in the metainfo; `scripts/check.sh` names a missed one) and
merging it to main, then running `scripts/uq-release publish romforge` in a checkout of
[uQ](https://github.com/asafelobotomy/uq) beside this one (its
`docs/local-releases.md`). GitHub Actions is not used: that runs
`scripts/check.sh`, builds every file above in containers on this machine
(`scripts/release.conf`, `scripts/build-assets.sh`), starts the Flatpak
and the AppImage, and only then tags the commit `vX.Y.Z`, makes the
GitHub release and pushes both AUR packages. `check` or `build` instead
of `publish` stop before anything is public.

To build the packages yourself: `cd app && npm ci && npx tauri build`
(they land in `target/release/bundle/`). `tauri build` builds
`romforge-cli` and `romforge-provider` first; the .deb and the .rpm carry
both and the `uq/` files. The Flatpak and the AppImage are built from
`packaging/flatpak/` and `packaging/appimage/`.

`packaging/aur/PKGBUILD` is the AUR's `romforge`, built from a release's
source tarball: `tauri build --no-bundle`, then the app, `romforge-cli`,
`romforge-provider`, a desktop entry, the icons and the `uq/` files, with
`uq` among the optional dependencies. Its `pkgver` is set by hand with the
version (then `makepkg --printsrcinfo > .SRCINFO`). Its `sha256sums` is
the tag's source tarball's, which only exists once the release does:
`uq-release publish` then sets it in the PKGBUILD and `.SRCINFO` here and
commits that to main (`packaging: X.Y.Z checksum`).

## Source layout

- `crates/romforge-core` — all logic (library): `scan`, `hash`, `identify`,
  `dat`, `fetch`, `organize`, `cleanup`, `enrich`, `disc`, `plain` (CSO,
  ZSO, GCZ and ECM read back as their images), `launch`, `view`,
  `search`, `suggest`, `names`, `titles`, `ident`, `patch`, `wikidata`,
  `extdb`, `artsources`, `home` (the RomForge folder), `layout` (every
  file and folder name romforge writes, and the XDG folders), `scummvm`, `patcher` (patched
  copies), `vcdiff` (xdelta's extras), `settings` (`settings::key`: every
  key of the `settings` table), `report`, `db` (schema
  and migrations), `library` (the `Library` methods the shells call),
  `job` and `parallel` (long jobs: progress, stop, threads), `thumbs`
  (picture-view thumbnails), `firmware` (BIOS files), `manual` (manuals
  and OCR words), `guide` (your own guides), `emusettings` (Emulator Settings), `obtain` (cores and
  Flathub installs), `oysterav` and `av` (looking for malware in downloads and
  imports with oysterAV or ClamAV, and flagged files), `controller` and `hotkeys` (game pads and the hotkey
  chords), `music`, `themes`, `user_games` (favourites, the emulator
  picked per game), `framegen` (lsfg-vk), `filters` (the
  screen filters: one shader, `filters/screen.fx`), `steam`, `uq` (uQ's launcher search and theme
  tokens); one table of systems (`systems/table.rs`),
  one of copier headers and byte orders (`headers.rs`), one of game ID
  readers (`ident.rs`), and the one place a file's system is told from
  those without a DAT (`recognise.rs`), one of hotkeys (`hotkeys.rs`), `saves` (gathering,
  backups and the index of `Saves/`, milestone 27)
- Shared names, so nothing is written twice:
  - emulators and what romforge can do with each (`abilities`: import a
    setup, move game data, gather saves, back them up) are rows of
    `launch/table.rs`; `tests/emulator_names.rs` fails on a name in a
    `match` or Emulator Settings' rows that isn't one of them;
  - each emulator's config files are `launch/owned/files.rs`, read by the
    config writers and Emulator Settings alike;
  - where each emulator saved before `Saves/` is
    `launch/owned/saves/old.rs`, read by the switch and by gathering;
  - a system key outside the systems table is written `key!("GameCube")`
    (`systems/checked.rs`): a key not in the table stops the build.
- `crates/romforge-cli` — thin CLI
- `crates/romforge-provider` — thin D-Bus shell: romforge's games in uQ's
  launcher (`romforge_core::uq` holds its matching and checks)
- `uq/` — the files uQ reads (launcher provider, its D-Bus service, the
  game-mode rule); `packaging/aur/` — the AUR's source PKGBUILD
- `app/` — Tauri 2 + Svelte shell
- `fixtures/` — tiny generated test files and DATs. Regenerate with
  `cargo test -p romforge-core --test fixtures -- --ignored regenerate`.

## Licences and credits

MIT (see [LICENSE](LICENSE)). The systems table is adapted from
[remustwo](https://github.com/asafelobotomy/remustwo) (MIT). The DJW and
FGK decoders in `vcdiff.rs` are ported from
[xdelta3](https://github.com/jmacd/xdelta) (Copyright Joshua MacDonald,
[Apache-2.0](http://www.apache.org/licenses/LICENSE-2.0)). RAR is read
with [rarchive](https://crates.io/crates/rarchive) (MIT). The app bundles
[pdf.js](https://github.com/mozilla/pdf.js) (`pdfjs-dist`, Mozilla,
Apache-2.0) for the manual reader, and
[tesseract.js](https://github.com/naptha/tesseract.js) and
`tesseract.js-core` (Apache-2.0; Tesseract itself is Apache-2.0) for OCR;
Tesseract's language files (`tessdata_fast`, Apache-2.0) are downloaded
when used, never shipped. Guides are drawn with
[marked](https://github.com/markedjs/marked) (MIT) and
[DOMPurify](https://github.com/cure53/DOMPurify) (Apache-2.0 or MPL-2.0;
used under Apache-2.0). The genre icons
in Details and the sidebar's All games and Unidentified icons
(`app/src/gameIcons.js`) are from
[game-icons.net](https://game-icons.net) by Lorc, Delapouite, Skoll and Sbed,
licensed [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), with
their background removed and recoloured; the app lists them under
Settings → Credits. The sidebar's controller and system icons are
[RetroArch's assets](https://github.com/libretro/retroarch-assets) (the
libretro team and contributors,
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), and its
platform logos come from Wikimedia Commons through Wikidata (each under
its own Commons terms; many are trademarks), else from
[Simple Icons](https://simpleicons.org)
([CC0](https://creativecommons.org/publicdomain/zero/1.0/); the marks
are their owners' trademarks); all downloaded by the app, never shipped.
The Steam and GOG badges (`app/src/StoreBadges.svelte`) are Simple
Icons' marks too (CC0, release 16.41.0), trademarks of Valve and CD
PROJEKT, shown only to say where a game is sold.
romforge's own platform glyphs, for platforms with neither, are CC0.
The Handheld screen filter's colours for Game Boy Advance, DS and PSP are
figures from hunterk's and Pokefan531's LCD colour shaders in
[slang-shaders](https://github.com/libretro/slang-shaders) (public domain);
the filters are otherwise romforge's own. Arcade games' pictures, videos, facts and manuals:
scraping using the [Arcade Database](https://adb.arcadeitalia.net) by
motoschifo, with its history text © arcade-history.com; GameCube, Wii,
Wii U, DS and 3DS covers and labels from [GameTDB](https://www.gametdb.com); both
fetched per game, never shipped. romforge's own platform icons, in flatui's style for
platforms flatui lacks, are MIT like the rest, except ScummVM's: PC,
Tandy VIS, Sega Lindbergh and ScummVM drawn by hand (their SVG sources
beside them); the others generated with OpenAI's GPT Image
(`gpt-image-2.5-flare`), with three of RetroArch's flatui icons as the
style reference, and touched up by hand. The ScummVM icon is the
exception to MIT: its label carries the
[ScummVM Team](https://www.scummvm.org)'s logo, under the
[GPL](https://www.gnu.org/licenses/gpl-3.0.html).
