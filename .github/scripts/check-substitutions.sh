#!/usr/bin/env bash
# Each host must reject the substituted tool and accept its original again.
# A Cargo filter that selects zero tests normally exits successfully.
set -euo pipefail
log="$RUNNER_TEMP/tool-substitution.log"
case "$RUNNER_OS" in
    Windows)
        probe=discovery::substituted_windows_tools_are_refused_before_linking
        markers=("Windows SDK substitution" "Windows compiler substitution")
        ;;
    Linux)
        probe=profile::scripts::changing_the_first_linux_driver_cannot_replace_the_pinned_compiler
        markers=("Linux discovery order")
        ;;
    macOS)
        probe=profile::scripts::a_different_macos_sdk_is_refused_with_the_original_driver_and_pins
        markers=("macOS SDK substitution")
        ;;
    *) echo "No tool substitution probe for $RUNNER_OS" >&2; exit 1 ;;
esac
if (( $# )); then
    # In CI the same probe already ran in this job's workspace suite.
    bash .github/scripts/host-observations.sh "$1" "$probe" > "$log"
else
    cargo test --locked --offline -p vibra-build --all-features --test it -- \
        --exact "$probe" --show-output | tee "$log"
fi
grep -F "test $probe ... ok" "$log"
for marker in "${markers[@]}"; do
    grep -F "$marker: " "$log" | grep -F " refused, " | grep -F " restored"
done
