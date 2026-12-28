#!/usr/bin/env bash
# Run Cargo separately for each feature set. Copy its static library before
# the next invocation replaces the same top-level filename. Cargo can then
# share unchanged dependency builds with the CLI, tests and corpus runner.
set -euo pipefail
case "$RUNNER_OS" in
    Windows) archive=vibra_nexus_bridge.lib ;;
    Linux|macOS) archive=libvibra_nexus_bridge.a ;;
    *) echo "Unsupported runtime host $RUNNER_OS" >&2; exit 1 ;;
esac
case "$1" in
    system) features=() ;;
    harness) features=(--features harness) ;;
    *) echo "Unknown launcher profile $1" >&2; exit 1 ;;
esac
cargo build --locked --offline -p vibra-nexus-bridge "${features[@]}" --target-dir target
stage="target/nexus-$1/debug"
mkdir -p "$stage"
test -s "target/debug/$archive"
cp "target/debug/$archive" "$stage/$archive"
cmp "target/debug/$archive" "$stage/$archive"
