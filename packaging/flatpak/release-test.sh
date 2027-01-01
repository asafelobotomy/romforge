#!/usr/bin/env bash
# romforge's own tests of the installed Flatpak and the AppImage: release-test.sh APP_ID APPIMAGE
# (called by uQ's scripts/uq-release on Ubuntu, in a session bus, after smoke.sh).
set -euo pipefail
app=$1 appimage=$2

# The reaper Game Mode sees emulators by. As host.rs wrap_game starts a game from Steam: from inside
# the sandbox, the reaper at the Flatpak's app-path, on the host. gamescope wants a parent named
# reaper with SteamLaunch AppId=<id> in its arguments.
cat >"$HOME/reaper-check.sh" <<'IN'
app=$(sed -n 's/^app-path=//p' /.flatpak-info)
exec flatpak-spawn --host "$app/libexec/romforge/reaper" SteamLaunch AppId=3123456789 -- \
  sh -c 'echo "$(cat /proc/$PPID/comm) $(tr "\0" " " < /proc/$PPID/cmdline)"; exit 3'
IN
status=0
out=$(flatpak run --command=sh "$app" "$HOME/reaper-check.sh") || status=$?
rm -f "$HOME/reaper-check.sh"
echo "$out (exit $status)"
case "$out" in reaper\ /bin/sh\ */libexec/romforge/reaper\ SteamLaunch\ AppId=3123456789\ --\ sh\ *) ;; *) exit 1 ;; esac
[ "$status" = 3 ]

# The provider kit as Settings → uQ search copies it (romforge_core::uq::user_provider): out of the
# AppImage, into a data folder, started by a session bus with the kit's own loader on this older
# glibc, and answering a search (no library here, so no rows).
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$work" && "$appimage" --appimage-extract >/dev/null)
p=$work/data/romforge/provider
mkdir -p "$p" "$work/data/dbus-1/services"
cp -R "$work/squashfs-root/romforge-provider/." "$p/"
printf '[D-BUS Service]\nName=org.romforge.Provider\nExec=%s\n' \
    "$p/lib/ld-linux-x86-64.so.2 --library-path $p/lib $p/romforge-provider" \
    >"$work/data/dbus-1/services/org.romforge.Provider.service"
XDG_DATA_HOME=$work/data dbus-run-session -- dbus-send --session --print-reply \
    --dest=org.romforge.Provider /org/uq/Launcher1 org.uq.Launcher1.Provider.Search \
    string:zelda | tee "$work/reply.txt"
grep -q 'array \[' "$work/reply.txt"
