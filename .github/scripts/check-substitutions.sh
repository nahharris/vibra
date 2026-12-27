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
    *) echo "No tool substitution probe for $RUNNER_OS" >&2; exit 1 ;;
esac
cargo test --locked --offline -p vibra-build --all-features --test it -- \
    --exact "$probe" --show-output | tee "$log"
grep -F "test $probe ... ok" "$log"
for marker in "${markers[@]}"; do
    grep -F "$marker: " "$log" | grep -F " refused, " | grep -F " restored"
done
