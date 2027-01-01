#!/usr/bin/env bash
# Every check, cheapest first. Before anything reaches main, uQ's `scripts/uq-release check romforge`
# runs it in a clean Arch container with everything it needs (scripts/release.conf), then the uQ
# Settings page's tests and uqctl's check of uq/.
set -euxo pipefail
cd "$(dirname "$0")/.."

# One version everywhere it is written.
v=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
jq -es --arg v "$v" 'all(.[]; .version == $v)' app/package.json app/package-lock.json app/src-tauri/tauri.conf.json
grep -qx "pkgver=$v" packaging/aur/PKGBUILD
grep -q "<release version=\"$v\"" packaging/dev.romforge.app.metainfo.xml

cargo fmt --all --check
# uQ's kits (uq/native.toml) are the pinned releases, and the logged problem codes match uq/diag/romforge.toml.
scripts/check-uq-native.sh
# Every source file is within 400 lines of code (uQ's uq-loc).
scripts/check-loc.sh
# The .deb (and so romforge-bin) and the .rpm ship every uQ file the source package installs.
missing=0
while read -r f; do
    for kind in deb rpm; do
        jq -e --arg f "../../$f" --arg k "$kind" '.bundle.linux[$k].files | any(.[]; . == $f)' \
            app/src-tauri/tauri.conf.json >/dev/null ||
            { echo "$f is missing from bundle.linux.$kind.files in tauri.conf.json"; missing=1; }
    done
done < <(find uq -type f ! -name README.md ! -name native.toml | sort)
[ "$missing" = 0 ]
# Licences (house rule 9), bans, sources and advisories (deny.toml).
cargo deny check

# The app embeds the built web UI, so that comes first.
(cd app && npm ci && npm run build && node --test "test/*.test.mjs")
# --locked: a Cargo.lock that doesn't fit Cargo.toml fails here.
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace

# Quick start from the guide.
quick=$(mktemp -d)
export ROMFORGE_DB=$quick/quickstart.db
cargo run -q --locked -p romforge-cli -- dat import fixtures/dats/*.dat
cargo run -q --locked -p romforge-cli -- scan fixtures/ | tee "$quick/scan.txt"
grep -q '^matched .*Test NES' "$quick/scan.txt"
unset ROMFORGE_DB
rm -rf "$quick"

# The oldest Rust Cargo.toml says it builds with.
msrv=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
rustup toolchain install "$msrv" --profile minimal
cargo "+$msrv" check --locked --all-targets

# The real window opens fast, rests while idle, and quits (uQ's uq-speed). WebKit goes on compiling
# the page's scripts for a while after it shows.
(cd app && npx tauri build --no-bundle)
python3 scripts/check-uq-speed.py --settle 20 -- target/release/romforge-app
