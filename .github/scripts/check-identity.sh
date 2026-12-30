#!/usr/bin/env bash
# Separate the test names and child observations from Rust's suite totals.
set -euo pipefail
log="$RUNNER_TEMP/identity-audit.log"
if (( $# )); then
    bash .github/scripts/host-observations.sh "$1" 'identity::' > "$log"
else
    cargo test --locked --offline -p vibra-build --all-features --test it -- \
        identity:: --show-output | tee "$log"
fi
tests=(
    a_source_change_moves_the_semantic_identity_and_the_artifact_hash
    a_policy_change_is_visible_separately_from_both
    adding_only_the_approval_changes_the_revision_and_semantic_identity
    an_abi_bump_moves_only_the_artifact_identity
    compare_the_installed_versions_with_independent_host_reports
    a_recursive_group_and_resolved_choice_are_in_the_pair
    a_dependency_edit_reaches_the_entry_witness
)
if [[ "$RUNNER_OS" == Linux ]]; then
    tests+=(a_linker_flag_change_moves_only_the_artifact_identity)
    grep -F "ELF flags baseline " "$log"
fi
for name in "${tests[@]}"; do
    grep -F "test identity::$name ... ok" "$log"
    grep -F "verified $name on " "$log"
done
for key in sdk compiler linker; do
    grep -F "independent $key " "$log"
done
grep -F "rejected and restored linker pin on " "$log"
grep -F "unchanged ABI links on " "$log"
grep -F "runtime ABI " "$log" | grep -F "restored exit 0"
grep -F "policy exit 0, empty streams" "$log"
grep -F "policy exit 3, empty streams" "$log"
grep -F "choice changed block, caller and entry witnesses" "$log" | grep -F "ping and pong unchanged"
grep -F "dependency baseline exit 0, empty streams" "$log"
grep -F "dependency reached exit 7, empty streams" "$log"
grep -F "dependency unimported exit 0, empty streams" "$log"
grep -F "approval sha256:" "$log" | grep -F "added alone, both exits 0"
grep -F "linked with [" "$log" | grep -F "kind = @archive profile = @system" | sort -u
grep -F "foreign origins refused and restored, both swaps and damaged files rejected" "$log"
grep -F "two distinct generations, identical executable and manifest" "$log"
grep -E '^sample [^ ]+ semantic sha256:' "$log"
for exit_code in 0 7; do
    for sidecar in false true; do
        grep -F "relocated exit $exit_code foreign sidecar $sidecar" "$log"
    done
done
