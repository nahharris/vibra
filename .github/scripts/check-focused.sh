#!/usr/bin/env bash
# Run after the planner has validated the merge parents and affected crates.
set -euo pipefail
read -ra names <<< "${PACKAGES:?}"
args=()
for name in "${names[@]}"; do args+=(-p "$name"); done
common=(--locked --offline "${args[@]}" --all-features)

filters=
if [[ ${#names[@]} == 1 ]] &&
    path=$(git diff --no-renames --name-only HEAD^1 HEAD --) &&
    [[ $path =~ ^crates/${names[0]}/tests/it/[a-z0-9_]+\.rs$ ]]; then
    filters=$(CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo run --quiet --locked --offline --manifest-path .github/ci-tests/Cargo.toml \
        -- "${names[0]}" "$path")
fi

controls=()
if [[ $PACKAGES == vibra-conformance ]]; then
    controls=(
        architecture_boundary::the_cli_does_not_depend_on_codegen_for_run_or_test
        architecture_boundary::interpreter_commands_cannot_select_the_build_driver
    )
    # Exact names always belong to one module. Only reviewed in-process
    # readers can run without the CLI and runtime. Empty filters run the
    # entire crate, including the installed command inventory.
    case "${filters%%::*}" in
        ambient_reads|architecture_boundary|diagnostic_registry|effect_rows|\
        engine_reads|engine_writes|host_testing_feature|index_integrity|\
        name_profile|rules_directory|spec_examples|test_root_callers)
            echo "In-process conformance tests only" >> "$GITHUB_STEP_SUMMARY"
            ;;
        *)
            bash .github/scripts/build-runtime.sh system
            bash .github/scripts/install-cli.sh
            bash .github/scripts/build-runtime.sh harness
            controls+=(coverage::gaps::atk_native_gaps_complete_and_true)
            ;;
    esac
fi
log="$RUNNER_TEMP/exact-tests.log"
if [[ -n $filters ]]; then
    read -ra tests <<< "$filters"
    tests+=("${controls[@]}")
    echo "Exact integration tests for $PACKAGES: ${tests[*]}" | tee -a "$GITHUB_STEP_SUMMARY"
    cargo clippy "${common[@]}" --test it -- -D warnings
    # A single lowering case cannot amortize optimizing the whole compiler.
    # Per-package overrides still optimize the interpreter and runtime.
    if [[ $PACKAGES == vibra-lower && ${#tests[@]} == 1 ]]; then
        export CARGO_PROFILE_TEST_OPT_LEVEL=0
        echo "Single lowering test: compile at level 0" >> "$GITHUB_STEP_SUMMARY"
    fi
    cargo test "${common[@]}" --test it -- --exact --color never "${tests[@]}" | tee "$log"
else
    echo "All test targets for $PACKAGES" | tee -a "$GITHUB_STEP_SUMMARY"
    cargo clippy "${common[@]}" --all-targets -- -D warnings
    tests=("${controls[@]}")
    cargo test "${common[@]}" --all-targets -- --color never | tee "$log"
fi
for test in "${tests[@]}"; do
    grep -Fxq "test $test ... ok" "$log" || {
        echo "Missing passing result for $test" >&2
        exit 1
    }
done
