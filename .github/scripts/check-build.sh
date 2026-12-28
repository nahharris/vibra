#!/usr/bin/env bash
# A renamed test filter or missing native host must never stand in for coverage.
set -euo pipefail
log="$RUNNER_TEMP/build-cli.log"
if [[ "$RUNNER_OS" == Windows ]]; then
    python crates/vibra-build/package_archive.py target/nexus-system/debug target/debug/deps
    if [[ "$GITHUB_REF" == refs/heads/main ]]; then
        trap 'mv target/debug/deps/vibra-toolchain "$RUNNER_TEMP/finished-test-toolchain"' EXIT
    fi
fi
if [[ "$RUNNER_OS" == Linux ]]; then
    cargo test --locked --offline -p vibra-cli -p vibra-schema --all-features \
        --all-targets -- --show-output | tee "$log"
    cargo test --locked --offline -p vibra-cli -p vibra-schema --all-features --doc
else
    cargo test --locked --offline -p vibra-cli --all-features --lib --test it -- \
        build:: build_refusals:: installed_build:: standalone:: --show-output | tee "$log"
fi
for group in build::dispatch build::driver build_refusals installed_build standalone; do
    grep -F "test ${group}::" "$log" | grep -F " ... ok"
done
grep -F "test build::dispatch::only_build_requests_the_native_service ... ok" "$log"
grep -F "test standalone::standalone_interpreter_commands_need_no_installed_toolchain ... ok" "$log"
for entry in @app @other; do
    grep -F "verified selected $entry on " "$log"
done
for state in @current @stale; do
    grep -F "verified build approval $state on " "$log"
done
for code in 0 7; do
    grep -E "^relocated [^ ]+ exit $code, empty streams" "$log"
done
grep -F "relocated inferred binary on " "$log" | grep -F "exit 0, empty streams"
grep -F "manifest independence " "$log" | grep -F "absent, correct, swapped, corrupt, restored: exit 7"
grep -F "verified nativeBuildSize and outputBytes on " "$log"
if [[ "$RUNNER_OS" == Linux ]]; then
    python3 -I -B .github/scripts/no-linker.py
fi
