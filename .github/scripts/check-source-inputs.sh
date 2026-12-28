#!/usr/bin/env bash
# Named test readers outside the Cargo graph. An omitted crate suite must
# still enforce the invariants it checks in other crates' source files.
set -euo pipefail
packages=()
tests=()
workspace_readers() {
    packages+=(-p vibra-workspace)
    tests+=(run::atk_observation_single_writer run::one_public_type_is_named_launch
        build_identity::reachability_is_one_function_of_the_checked_program)
}
if [[ ${1:-} == workspace ]]; then
    workspace_readers
else
    read -ra names <<< "${PACKAGES:?}"
    check_fs=false
    for name in "${names[@]}"; do
        case $name in
            vibra-actors)
                workspace_readers
                packages+=(-p vibra-host)
                tests+=(launch::atk_launch_sequence_single) ;;
            vibra-host|vibra-fs-scope) check_fs=true ;;
            vibra-nexus-bridge)
                packages+=(-p vibra-nexus-bridge)
                tests+=(hygiene::one_entry_path hygiene::no_error_variant_flag_is_left) ;;
        esac
    done
    if [[ $check_fs == true ]]; then
        packages+=(-p vibra-fs-scope)
        tests+=(audit::every_audit_row_names_tests_that_exist
            children::every_child_starts_through_start_child)
    fi
fi
if (( ${#tests[@]} == 0 )); then exit 0; fi
log="$RUNNER_TEMP/source-inputs.log"
cargo test --locked --offline "${packages[@]}" --all-features --test it -- \
    --exact --color never "${tests[@]}" | tee "$log"
for test in "${tests[@]}"; do
    grep -Fx "test $test ... ok" "$log" || {
        echo "Missing passing source reader $test" >&2
        exit 1
    }
done
