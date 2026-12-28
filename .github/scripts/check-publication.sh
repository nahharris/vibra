#!/usr/bin/env bash
# The workspace run prints all per-volume observations, including NOT RUN.
set -euo pipefail
log="$RUNNER_TEMP/host-tests.log"
echo "image $ImageOS $ImageVersion"
for group in contention crash faults guards reader retirement writer; do
    grep -F "test system::publication::tests::${group}::" "$log" | grep -F ' ... ok'
done
for test in \
    system::publication::tests::writer::a_substituted_coordination_file_is_left_as_it_arrived \
    system::publication::tests::writer::a_substituted_output_root_is_neither_written_nor_removed \
    system::publication::tests::guards::acquiring_the_manifest_hold_rechecks_the_verified_executable \
    retire::atk_retire_same_directory \
    pair::version_refusals_precede_the_link_and_recover \
    pair::pinned_pair; do
    grep -F "test $test ... ok" "$log"
done
bash .github/scripts/host-observations.sh "$log" pair::pinned_pair | grep -F 'verified system pair '
