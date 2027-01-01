#!/usr/bin/env bash
# The release files besides the Flatpak and the AppImage: build-assets.sh VERSION OUT_DIR (called by
# uQ's scripts/uq-release, on Ubuntu 22.04: its glibc is older than every target's). The .deb, the
# .rpm, the command line on its own, and the AUR's PKGBUILD for romforge-bin, made from the .deb.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$1 out=$2
(cd app && npm ci && npx tauri build) # builds the web UI, romforge-cli and romforge-provider first
deb=romforge_${version}_amd64.deb
cp "target/release/bundle/deb/$deb" "target/release/bundle/rpm/romforge-$version-1.x86_64.rpm" "$out/"
tar -czf "$out/romforge-cli-$version-x86_64-linux.tar.gz" -C target/release romforge-cli -C "$PWD" LICENSE README.md GUIDE.md
sum() { sha256sum "$1" | cut -d' ' -f1; }
cat >"$out/PKGBUILD" <<PKG
# Maintainer: asafelobotomy <https://github.com/asafelobotomy>
pkgname=romforge-bin
pkgver=$version
pkgrel=1
pkgdesc="Identify, tidy and play your ROM collection"
arch=('x86_64')
url="https://github.com/asafelobotomy/romforge"
license=('MIT')
depends=('webkit2gtk-4.1' 'gtk3' 'glib2' 'libsoup3' 'cairo' 'gdk-pixbuf2' 'dbus'
         'hicolor-icon-theme' 'glibc' 'libgcc' 'systemd-libs' 'libayatana-appindicator')
optdepends=('retroarch: play games (with its cores)'
            'libretro-scummvm: ScummVM games in RetroArch'
            'scummvm: ScummVM games, and naming them'
            'mame: Arcade, FM-7 and FM Towns games'
            'flatpak: DOSBox Staging or DOSBox-X from Flathub'
            'gtk-layer-shell: the radial menu over a fullscreen game'
            'gst-plugins-good: music in the fullscreen mode (MP3, FLAC, WAV)'
            'gst-libav: music in M4A/AAC'
            'uq: your games in look=see>do_ on uQ, its game-mode window rule and its theme')
provides=("romforge=$version")
conflicts=('romforge')
source=("\$pkgname-\$pkgver.deb::https://github.com/asafelobotomy/romforge/releases/download/v\$pkgver/romforge_\${pkgver}_amd64.deb"
        "LICENSE-\$pkgver::https://raw.githubusercontent.com/asafelobotomy/romforge/v\$pkgver/LICENSE")
sha256sums=('$(sum "$out/$deb")'
            '$(sum LICENSE)')

conflicts+=('oysterav<0.5.0' 'uq<0.3.86')  # uq-compat: from uQ's compat/family.toml

package() {
  bsdtar -xf data.tar.* -C "\$pkgdir"
  install -Dm644 "LICENSE-\$pkgver" "\$pkgdir/usr/share/licenses/\$pkgname/LICENSE"
}
PKG
