// Frame generation (lsfg-vk) and the screen filter in the fullscreen
// mode's menus: Start → Frame generation or Screen filter for every game, a
// game's options for that game, and while a game plays, where a change shows
// at once (the filter's in Steam's Game Mode). What the settings are comes
// from the core (framegen_view, filter_view). Pure but for `io`, so it is
// tested in Node.

import { invoke } from "@tauri-apps/api/core";

// The two, by their setting: the core's commands, the layer each installs
// for Flatpaks, and what they are called.
export const picture = {
  framegen: { view: "framegen_view", set: "set_framegen", install: "install_framegen", layer: "lsfg-vk", name: "Frame generation", ready: "lsfg-vk and Lossless Scaling are installed" },
  filter: { view: "filter_view", set: "set_filter", install: "install_filters", layer: "vkBasalt", name: "Screen filter", ready: "vkBasalt is installed" },
};

const callsOf = (what) => ({
  what,
  view: (game) => invoke(what.view, { game }),
  set: (game, keyName, value) => invoke(what.set, { game, keyName, value }),
  install: () => invoke(what.install),
});
const calls = callsOf(picture.framegen);
const filterCalls = callsOf(picture.filter);

const next = (list, v) => list[(list.indexOf(v) + 1) % list.length];

// A setting's values in the order pressing goes through them, "" for not
// set; for every game, that is the default, not offered twice.
const values = (s, game) => ["", ...(s.kind === "bool" ? ["true", "false"] : s.choices.map(([v]) => v).filter((v) => game || !s.default || v !== s.default))];
function shown(s, v, game) {
  if (v) return s.kind === "bool" ? (v === "true" ? "On" : "Off") : (s.choices.find(([c]) => c === v)?.[1] ?? v);
  if (game) return "As in Emulator Settings";
  return { framegen: "Left to lsfg-vk", framegen_flow: "100%", framegen_fast: "Off" }[s.key] ?? s.choices?.find(([c]) => c === s.default)?.[1] ?? "Not set";
}

// The menu for `game` ({ system, title, name }) or, with none, every game.
// Pressing a setting goes to its next value and keeps it; what is missing
// is listed first, with the one step romforge can do itself.
export function framegenMenu(view, game = null, index = null, io = calls) {
  const { layer, name } = io.what ?? picture.framegen;
  const key = game ? { system: game.system, title: game.title } : null;
  const mine = game ? view.game : view.global;
  const items = view.status.missing.map((label) => ({ label, run: () => framegenMenu(view, game, index, io) }));
  if (view.status.can_install) {
    items.push({
      label: `Install ${layer} for Flatpak emulators`,
      run: () => {
        const holder = { title: `Installing ${layer} from Flathub…`, index: 0, items: [{ label: "This can take a while", run: () => holder }] };
        const done = io.install().then(() => io.view(key));
        holder.next = done.then(
          (v) => framegenMenu(v, game, null, io),
          (e) => ({ title: `${layer} wasn't installed`, index: 0, items: [{ label: String(e).replace(/^install: /, ""), run: () => undefined }] }),
        );
        return holder;
      },
    });
  }
  const first = items.length;
  view.settings.forEach((s, i) => {
    items.push({
      label: `${s.label.replace(/^Frame generation: (.)/, (_, c) => c.toUpperCase())}: ${shown(s, mine[s.key] ?? "", game)}`,
      run: () => {
        const v = next(values(s, game), mine[s.key] ?? "");
        const changed = { ...mine, [s.key]: v };
        io.set(key, s.key, v || null).catch(() => {});
        return framegenMenu({ ...view, [game ? "game" : "global"]: changed }, game, first + i, io);
      },
    });
  });
  return { title: game ? `${game.name}: ${name.toLowerCase()}` : name, index: index ?? (view.status.can_install ? first - 1 : first), items };
}

// A menu that goes on to another by itself (`next`, after an install)
// does, if it is still the one open.
export function followMenu(m, open, show) {
  m?.next?.then((n) => open()?.next === m.next && show(n));
  return m;
}

// The menu, once the core has said what is there.
export const openFramegen = (game = null, io = calls) =>
  io.view(game ? { system: game.system, title: game.title } : null).then((v) => framegenMenu(v, game, null, io));
export const openFilter = (game = null, io = filterCalls) => openFramegen(game, io);

// The menus' way to both: for a game, else the one being played, else
// every game. `later(title, wait, load)` shows a menu once it is fetched.
export function pictureActs(later, playing) {
  const now = () => playing() && { system: playing().system, title: playing().game, name: playing().game };
  return {
    framegen: (g = now()) => later("Frame generation", "Looking…", () => openFramegen(g)),
    filter: (g = now()) => later("Screen filter", "Looking…", () => openFilter(g)),
  };
}

// While a game plays, one button for both.
export const pictureMenu = (act) => ({
  title: "This game's picture",
  index: 0,
  items: [
    { label: "Screen filter…", run: () => act.filter() },
    { label: "Frame generation…", run: () => act.framegen() },
  ],
});
