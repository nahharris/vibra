#!/usr/bin/env bash
# Build the exact package that the release workflow will publish. Nothing
# in this script creates a tag, release or network connection.
set -euo pipefail
tag="${1:?expected a version tag}"
python=python3
extension=.tar.gz
if [[ "$RUNNER_OS" == Windows ]]; then
    python=python
    extension=.zip
fi
triple=$(rustc -vV | sed -n 's/^host: //p')
cargo build --locked --offline --release -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline --release -p vibra-cli -p vibra-build --bin vibra --bin vibra-install
"$python" -B crates/vibra-build/bundle.py "$tag"
asset="vibra-$tag-$triple$extension"
"$python" -B crates/vibra-build/check_package.py "dist/$asset" --install dist/installed
echo "ASSET=$asset" >> "$GITHUB_ENV"
