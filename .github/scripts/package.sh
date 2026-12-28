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
if "$python" -B crates/vibra-build/bundle.py v0.0.0 --output "$RUNNER_TEMP/wrong-version" 2>"$RUNNER_TEMP/wrong-version.log"; then
    echo "accepted a package tag for the wrong release" >&2
    exit 1
fi
grep -F "package tag 'v0.0.0' disagrees with toolchain 0.0.3" "$RUNNER_TEMP/wrong-version.log"
"$python" -B crates/vibra-build/bundle.py "$tag"
asset="vibra-$tag-$triple$extension"
"$python" -B crates/vibra-build/check_package.py "dist/$asset" --install dist/installed
echo "ASSET=$asset" >> "$GITHUB_ENV"
