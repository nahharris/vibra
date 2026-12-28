#!/usr/bin/env bash
# The public command uses only its sibling system archive and pin.
set -euo pipefail
cargo build --locked --offline -p vibra-cli --bin vibra --bin vibra-dev
python=python3
if [[ "$RUNNER_OS" == Windows ]]; then python=python; fi
"$python" crates/vibra-build/package_archive.py target/nexus-system/debug target/debug
# Integration tests execute in-process, beside the test executable.
"$python" crates/vibra-build/package_archive.py target/nexus-system/debug target/debug/deps
