<p align="center">
  <img src="app/src-tauri/icons/romforge.svg" alt="" width="112" height="112">
</p>

<h1 align="center">romforge</h1>

<p align="center">
  <strong>Your retro game collection, identified, tidied and ready to play.</strong><br>
  A Linux desktop app (and command-line tool) for ROM collections: it finds
  out exactly what each file is, gives it the right name and art, and starts
  it in the right emulator, from the desk or the sofa with a game pad.
</p>

<p align="center">
  <a href="https://github.com/asafelobotomy/romforge/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/asafelobotomy/romforge?label=release"></a>
  <img alt="Linux" src="https://img.shields.io/badge/platform-Linux-informational">
  <a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-green"></a>
</p>

<p align="center">
  <a href="https://ko-fi.com/U5R225QZH3"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Support me on Ko-fi"></a>
</p>

<p align="center">
  <img src="docs/screenshots/dashboard.webp" alt="romforge's Dashboard: games, platforms, saves, BIOS and disk space at a glance" width="900">
</p>

---

## What it does

| | |
|---|---|
| 🔍 **Identifies every game** | Checks each file against No-Intro, Redump, TOSEC, MAME and ScummVM lists by its fingerprint, not its name, even inside zips, 7z, RAR and CHDs. Only an exact match counts as verified. |
| 🗂️ **Tidies your collection** | Renames and repacks games into one clean folder (zip for cartridges, CHD for discs), with every step previewed first and one-click undo. |
| 🖼️ **Fills in the details** | Box art, screenshots, fanart, logos, descriptions, developers, series and release dates from free open sources. Optional keys add more. |
| 🕹️ **Plays them** | Starts each game in RetroArch or the right standalone emulator (DuckStation, PCSX2, Dolphin, PPSSPP, ScummVM, MAME and more), with its saves and BIOS kept in one place. |
| 📺 **Feels like a console** | A fullscreen mode for the TV, driven by a game pad, with themes and hotkeys that work the same in every emulator. Optional screen filters (tube television, handheld screen) that look the same in every emulator, and frame generation with [lsfg-vk](https://lsfg-vk.dev). |
| 🌐 **Translations and hacks** | Patches a game you own into a translated or hacked copy, never touching the original. |

**Your files are safe.** Scanning only reads. The first time a scan or BIOS import sees a file, [oysterAV](https://github.com/asafelobotomy/oysterAV) looks at it (ClamAV when oysterAV isn't installed); a flagged file is held out of the library and shown to you at once, to quarantine or allow (Settings; `romforge-cli threats`). Downloaded emulators and cores can be checked too (off by default). Nothing is moved, renamed
or repacked until you've seen the plan and said yes, and every change can
be undone.

## Screenshots

Every screen of the app, with a sample library (the box art here is placeholder art).

| | |
|---|---|
| [![The library, with a game's details](docs/screenshots/library.webp)](docs/screenshots/library.webp)<br>**Library**: every game, checked against the lists, with its details | [![The library as box art](docs/screenshots/boxart.webp)](docs/screenshots/boxart.webp)<br>**Box art**: the same library as covers (also 3D boxes and banners) |
| [![The fullscreen mode](docs/screenshots/fullscreen.webp)](docs/screenshots/fullscreen.webp)<br>**Fullscreen**: for the TV and a game pad | [![The Dashboard](docs/screenshots/dashboard.webp)](docs/screenshots/dashboard.webp)<br>**Dashboard**: your collection at a glance |
| [![The Saves page](docs/screenshots/saves.webp)](docs/screenshots/saves.webp)<br>**Saves**: in-game saves and states, by platform | [![The Achievements page](docs/screenshots/achievements.webp)](docs/screenshots/achievements.webp)<br>**Achievements**: your RetroAchievements progress |
| [![The DATs page](docs/screenshots/dats.webp)](docs/screenshots/dats.webp)<br>**DATs**: the No-Intro, Redump and TOSEC lists games are checked against | [![The BIOS page](docs/screenshots/bios.webp)](docs/screenshots/bios.webp)<br>**BIOS**: which files each emulator needs, and whether yours fit |
| [![The Organize page](docs/screenshots/organize.webp)](docs/screenshots/organize.webp)<br>**Organize**: import games into the RomForge folder, with undo | [![Settings](docs/screenshots/settings.webp)](docs/screenshots/settings.webp)<br>**Settings**: folders, naming, themes, sources and more |
| [![Emulator Settings](docs/screenshots/emulators.webp)](docs/screenshots/emulators.webp)<br>**Emulator Settings**: one set of options and hotkeys for every emulator | |

## Install

romforge is packaged for Arch Linux on the AUR: `romforge` (built from
source, [`packaging/aur/PKGBUILD`](packaging/aur/PKGBUILD)) or
`romforge-bin` (the release build). On uQ, Bindle installs it for you.

On other distributions each release also has:

- `romforge_<version>_amd64.deb` (Debian, Ubuntu, Mint, Pop!_OS) and
  `romforge-<version>-1.x86_64.rpm` (Fedora, openSUSE): install it with your package manager.
- `romforge.flatpak` (Flathub's GNOME runtime): `flatpak install --user romforge.flatpak`.
  It finds the emulators, RetroArch cores and the antivirus installed on your system and
  starts them outside the sandbox (`flatpak-spawn --host`), and it shares your RomForge
  folder and settings with a packaged install. `packaging/flatpak/` holds the manifest.
- `romforge-x86_64.AppImage`: one file that runs on any x86_64 distribution (built on Arch
  with every library it needs). Make it executable and run it. `packaging/appimage/` holds
  the build.

Both are built for every release, which goes out only when each opens a window and follows
a uQ theme change.

Install **RetroArch** (with a few cores) and any standalone emulators you
like; romforge finds them on its own, Flatpaks too.

## Getting started

1. **Open romforge.** On first run it offers to make a `RomForge` folder:
   one portable place for your library, games, art, saves and BIOS files.
2. **Get the game lists.** In **DATs**, download the lists for your
   systems (one click per system, or all of them).
3. **Scan a folder** of ROMs. Each game shows as *verified*, a *candidate*,
   or *unknown*, and nothing is changed.
4. **Search** helps name what wasn't recognised; **Enrich** fetches art
   and details for the games you pick.
5. **Rename & Cleanup** shows its plan, then moves your verified games
   into the RomForge folder, neatly named. Undo puts everything back.
6. **Play.** Pick a game and press **Play**, or press **Fullscreen** (F11)
   and pick up a pad.

## Playing with a game pad

The window works from a pad as well as from a mouse: a bar at the bottom
says what each button does. For the sofa there is the fullscreen mode.

The fullscreen mode lays your platforms along the top and their games
below as large box art. **A** opens a game, **A** again plays it,
**X** makes it a favourite, **Start** opens the menu (with **Search**, an
on-screen keyboard for the pad, uQ's own keyboard on the uQ desktop, and
**Music**). **Favourites**, **Recently
played** and **Most played** sit beside All games. While a game runs,
romforge goes to the tray and comes back when it ends.

In Settings → Display you can also turn on an **attract mode** (your games
shown in turn when the pad is left alone, then a screensaver), choose a
folder of your own **music** to play in the fullscreen mode (paused while
you play), and on a game's page pick the **emulator** that game uses.

These hotkeys work in every supported emulator:

| Hold | Press | Does |
|---|---|---|
| Select | Start (held a moment) | Quit the game |
| Select | R1 / L1 | Save / load a state |
| Select | R2 / L2 (held) | Fast forward / rewind |
| L3 | R3 | The emulator's menu |
| L3 for 2 seconds | right stick | A ring over the game: quit, save, load, the menu, pause, reset, screenshot and mute |

Quit works everywhere. RetroArch and DuckStation do everything, the other
emulators whatever they have a key for: Emulator Settings → Hotkeys lists it
for each one you have.

## On a Steam Deck or another Linux handheld

On a Steam Deck, or a ROG Ally, Legion Go, MSI Claw or other handheld
running SteamOS, Bazzite or ChimeraOS, use the **AppImage**: put
`romforge-x86_64.AppImage` in `~/Applications` (Desktop Mode), make it
executable and open it. The Flatpak runs too.
Your SD card (`/run/media/…`) and EmuDeck's
`~/Emulation` folders can be scanned like any other; EmuDeck's emulators
in `~/Applications` and Flatpak emulators from Discover are found on their
own. RetroArch from Steam works too, once Steam has installed "Steam
Linux Runtime 3.0 (sniper)"; RetroArch from Discover needs nothing
else.

**Settings → Steam → Add to Steam…** then puts romforge in your Steam
library (in Desktop Mode, Exit Steam from its tray icon first): back in
Game Mode it opens in the fullscreen mode, with its own art, and starts
your games itself. Dolphin, RPCS3, Cemu, the Switch emulators and
Ryujinx get Steam's controller on any handheld.
A **romforge (Deck)** controller template comes with it; on a Deck, pick
it once in romforge's controller settings in Steam. It maps the back
buttons: L4 quits a game, R4 held opens the ring of hotkeys. On other
handhelds the hotkeys work from the face buttons and sticks (above). The
fullscreen search has its own keyboard for the pad; elsewhere, Steam + X
brings up Steam's.

## Themes

Pick the fullscreen look from **Start → Theme** or **Settings → Display**:
**SNES UK** (the default, light or dark), **Famicom**, **Mega Drive**,
**Game Boy**, **High Contrast** (pure black or white, bold type, a thick
focus), **Paperback** (serif titles, art first) or **Arcade Night** (neon,
optional scanlines), each with its layouts, a text size and its own
options. **Get themes…** downloads more made by the community, from
[romforge-themes](https://github.com/asafelobotomy/romforge-themes), each
with its licence shown first. You can make your own from a colour file and
a stylesheet; see the [guide](GUIDE.md#fullscreen-themes).

## On the uQ desktop

On [uQ](https://github.com/asafelobotomy/uq), type a game's name in
look=see>do_ and press Enter to play it; romforge doesn't need to be open.
romforge's window takes uQ's colours (the fullscreen mode too, with its
default theme and the system's colours). uQ Settings → Window rules →
**Rules from apps** can open the emulators full screen on a `game`
workspace. See [uq/README.md](uq/README.md).

## Where the data comes from

romforge uses free, open sources first: [libretro](https://github.com/libretro/libretro-database)
and its thumbnails, [Wikidata](https://www.wikidata.org), and the No-Intro,
Redump and TOSEC lists. Keys for ScreenScraper, SteamGridDB and IGDB are
optional extras, never required. ROMs, BIOS files and game lists are never
included or downloaded for you: bring your own.

## More

- **[The guide](GUIDE.md)**: the command-line tool, how identification
  works, every screen of the app, themes, and building from source.
- **[The plan](PLAN.md)**: what's built and what's next.
- **[Support romforge on Ko-fi](https://ko-fi.com/U5R225QZH3)** if it's
  useful to you.

## Licence

romforge is [MIT](LICENSE). It uses icons from [game-icons.net](https://game-icons.net)
(CC BY 3.0) and [RetroArch's assets](https://github.com/libretro/retroarch-assets)
(CC BY 4.0); the [guide](GUIDE.md#licences-and-credits) has the full credits.
