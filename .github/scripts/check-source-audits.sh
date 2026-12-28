#!/usr/bin/env bash
# These readers inspect sources outside their own crate, including test names
# registered in coverage inventories. No installed CLI or native archive needed.
set -euo pipefail
filters=(
    run_command::only_caller_of_the_system_launch
    architecture_boundary:: ambient_reads:: name_profile:: test_root_callers::
    coverage::m1:: coverage::m2:: coverage::m3:: coverage::m4::
    coverage::gaps::item_13_is_itemised
    coverage::gaps::every_test_of_the_remainder_list_is_a_row_or_has_a_home
    coverage::gaps::each_defensive_form_names_a_test
)
log="$RUNNER_TEMP/source-audits.log"
cargo test --locked --offline -p vibra-conformance -p vibra-cli --all-features \
    --test it -- "${filters[@]}" | tee "$log"
for filter in "${filters[@]}"; do
    if ! grep -F "test $filter" "$log" | grep -F ' ... ok'; then
        echo "No passing source audit for $filter" >&2
        exit 1
    fi
done
