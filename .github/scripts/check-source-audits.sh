#!/usr/bin/env bash
# These readers inspect sources outside their own crate, including test names
# registered in coverage inventories. No installed CLI or native archive needed.
set -euo pipefail
coverage=(
    coverage::m1:: coverage::m2:: coverage::m3:: coverage::m4::
    coverage::gaps::item_13_is_itemised
    coverage::gaps::every_test_of_the_remainder_list_is_a_row_or_has_a_home
    coverage::gaps::each_defensive_form_names_a_test
)
if [[ ${1:-} == readers ]]; then
    read -ra names <<< "$PACKAGES"
    packages=()
    filters=()
    for name in "${names[@]}"; do
        packages+=(-p "$name")
        case "$name" in
            vibra-cli)
                filters+=(check::the_readme_shows_the_checked_example inventory:: reference::) ;;
            vibra-conformance)
                filters+=("${coverage[@]}" diagnostic_registry::
                    spec_examples::every_fenced_block_of_the_specification_is_read
                    build_manifest::the_chapter_shows_the_first_manifest_and_its_digest) ;;
            vibra-schema)
                filters+=(approve_payload::the_chapter_states_each_record) ;;
            vibra-syntax)
                filters+=(examples::every_vibra_example_of_the_source_chapter_parses_with_no_diagnostic
                    types::the_admissibility_table_is_the_chapters_grammar) ;;
            vibra-workspace)
                filters+=(present::atk_approve_design_limits_shown) ;;
            *) echo "No documentation checks for $name" >&2; exit 1 ;;
        esac
    done
    test "${#filters[@]}" -gt 0
elif [[ ${1:-} == fixtures ]]; then
    packages=(-p vibra-conformance -p vibra-cli -p vibra-fmt)
    filters=(
        manifest::manifest_the_profile_of_the_operation_in_the_whole_corpus
        corpus::every_corpus_input_formats_idempotently_and_keeps_its_tokens
        fmt::canonical_sources_are_reported_unchanged
        "${coverage[@]}"
    )
elif (( $# == 0 )); then
    packages=(-p vibra-conformance -p vibra-cli)
    filters=(
        run_command::only_caller_of_the_system_launch
        architecture_boundary:: ambient_reads:: name_profile:: test_root_callers::
        "${coverage[@]}"
    )
else
    exit 1
fi
log="$RUNNER_TEMP/source-audits.log"
cargo test --locked --offline "${packages[@]}" --all-features \
    --test it -- "${filters[@]}" | tee "$log"
for filter in "${filters[@]}"; do
    if ! grep -F "test $filter" "$log" | grep -F ' ... ok'; then
        echo "No passing source audit for $filter" >&2
        exit 1
    fi
done
