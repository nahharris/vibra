#!/usr/bin/env bash
# The ordinary corpus uses the development archive. Exercise the optimized
# bridge and the actual contents of the installed package separately.
set -euo pipefail
archive=libvibra_nexus_bridge.a
exe=
if [[ "$RUNNER_OS" == Windows ]]; then
    archive=vibra_nexus_bridge.lib
    exe=.exe
fi
triple=$(rustc -vV | sed -n 's/^host: //p')
candidate=dist/installed
runner=vibra-conformance$exe
system="$candidate/vibra-toolchain/$triple/$archive"
harness=target/nexus-harness/release/$archive
dev=target/nexus-harness/debug/$archive
log="$RUNNER_TEMP/optimized-corpus.log"

echo "candidate $GITHUB_RUN_ID attempt $GITHUB_RUN_ATTEMPT $ImageOS $ImageVersion"
git log -1 --format='checkout %H parents %P tree %T'
rustc -vV
hash_inputs() {
    if [[ "$RUNNER_OS" == macOS ]]; then
        shasum -a 256 "$@"
    else
        sha256sum "$@"
    fi
}

if [[ "${1:-}" == development ]]; then
    echo "development candidate $triple at $GITHUB_SHA"
    cli=target/debug/vibra$exe
    installed="target/debug/vibra-toolchain/$triple/$archive"
    cmp "target/nexus-system/debug/$archive" "$installed"
    hash_inputs "$cli" "$installed" "$dev"
    exit 0
fi

# Build each archive independently. Only the harness enables counters.
# The installer comparison has already established the system archive.
cmp "target/nexus-system/release/$archive" "$system"
cargo build --locked --offline --release -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo build --locked --offline -p vibra-conformance --bin vibra-conformance
for features in default harness; do
    flags=()
    if [[ "$features" == harness ]]; then flags=(--features harness); fi
    misuse="$RUNNER_TEMP/bridge-$features.log"
    cargo test --locked --offline --release -p vibra-nexus-bridge ${flags[@]+"${flags[@]}"} --test it -- misuse:: --show-output | tee "$misuse"
    grep -F 'test misuse::random_misuse_never_panics_and_leaves_the_context_consistent ... ok' "$misuse"
    grep -F 'test misuse::a_misused_host_transfer_is_a_defect_that_reaches_no_driver ... ok' "$misuse"
done

# Public build cases resolve the CLI relative to the runner. The test
# linker resolves the harness in the workspace's debug directory. Stage
# an isolated copy of the package and restore that lookup after this run.
stage=$(mktemp -d "$RUNNER_TEMP/candidate.XXXXXXXX")
cp -R "$candidate/." "$stage/"
cp "target/debug/$runner" "$stage/"
cmp "$candidate/vibra$exe" "$stage/vibra$exe"
cmp "$system" "$stage/vibra-toolchain/$triple/$archive"
test ! -e "$dev.before-candidate"
if [[ -f "$dev" ]]; then
    mv "$dev" "$dev.before-candidate"
    trap 'mv -f "$dev.before-candidate" "$dev"' EXIT
else
    mkdir -p "$(dirname "$dev")"
    trap 'rm -f "$dev"' EXIT
fi
cp "$harness" "$dev"
cmp "$dev" "$harness"
echo "optimized candidate $triple at $GITHUB_SHA"
hash_inputs "$stage/vibra$exe" "$system" "$dev" "$stage/$runner"
"$stage/$runner" --root conformance/cases --target "$triple" --no-cache | tee "$log"
cmp "$dev" "$harness"
cmp "$candidate/vibra$exe" "$stage/vibra$exe"
cmp "$system" "$stage/vibra-toolchain/$triple/$archive"
grep -Fx 'conformance total: 1940 passed, 0 failed, 0 unknown, 0 unavailable' "$log"
grep -Fx 'nativeV1 conformance: 11 passed, 0 failed, 0 unknown, 0 unavailable' "$log"
matches='527 matched, 0 pending, 0 unavailable, 0 failed, 0 unknown'
grep -Fx "execution $triple interpreterV2: interpreter: $matches" "$log"
grep -Fx "execution $triple nativeV1: native: $matches" "$log"
grep -Fx "stepper: $matches" "$log"
for executor in stepper native; do
    grep -Fx "quotas of $executor: agree in every match, 472 yielded at one" "$log"
done
