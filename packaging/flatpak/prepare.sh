#!/usr/bin/env bash
# romforge: the workspace lock and the app front end lock.
export CARGO_LOCKS="Cargo.lock" NODE_LOCK="app/package-lock.json"
exec "$(dirname "$0")/prepare-sources.sh"
