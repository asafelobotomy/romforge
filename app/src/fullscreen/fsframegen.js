// Frame generation (lsfg-vk) in the fullscreen mode's menus: Start →
// Frame generation for every game, a game's options for that game, and
// while a game plays, where a change shows at once. What the settings are
// comes from the core (framegen_view). Pure but for `io`, so it is tested
// in Node.

import { invoke } from "@tauri-apps/api/core";

const calls = {
  view: (game) => invoke("framegen_view", { game }),
  set: (game, keyName, value) => invoke("set_framegen", { game, keyName, value }),
  install: () => invoke("install_framegen"),
};

const next = (list, v) => list[(list.indexOf(v) + 1) % list.length];

// A setting's values in the order pressing goes through them, "" for not set.
const values = (s) => ["", ...(s.kind === "bool" ? ["true", "false"] : s.choices.map(([v]) => v))];
function shown(s, v, game) {
  if (v) return s.kind === "bool" ? (v === "true" ? "On" : "Off") : (s.choices.find(([c]) => c === v)?.[1] ?? v);
  if (game) return "As in Emulator Settings";
  return { framegen: "Left to lsfg-vk", framegen_flow: "100%", framegen_fast: "Off" }[s.key] ?? "Not set";
}

// The menu for `game` ({ system, title, name }) or, with none, every game.
// Pressing a setting goes to its next value and keeps it; what is missing
// is listed first, with the one step romforge can do itself.
export function framegenMenu(view, game = null, index = null, io = calls) {
  const key = game ? { system: game.system, title: game.title } : null;
  const mine = game ? view.game : view.global;
  const items = view.status.missing.map((label) => ({ label, run: () => framegenMenu(view, game, index, io) }));
  if (view.status.can_install) {
    items.push({
      label: "Install lsfg-vk for Flatpak emulators",
      run: () => {
        const holder = { title: "Installing lsfg-vk from Flathub…", index: 0, items: [{ label: "This can take a while", run: () => holder }] };
        const done = io.install().then(() => io.view(key));
        holder.next = done.then(
          (v) => framegenMenu(v, game, null, io),
          (e) => ({ title: "lsfg-vk wasn't installed", index: 0, items: [{ label: String(e).replace(/^install: /, ""), run: () => undefined }] }),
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
        const v = next(values(s), mine[s.key] ?? "");
        const changed = { ...mine, [s.key]: v };
        io.set(key, s.key, v || null).catch(() => {});
        return framegenMenu({ ...view, [game ? "game" : "global"]: changed }, game, first + i, io);
      },
    });
  });
  return { title: game ? `${game.name}: frame generation` : "Frame generation", index: index ?? (view.status.can_install ? first - 1 : first), items };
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
