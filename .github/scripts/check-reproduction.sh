#!/usr/bin/env bash
# The compiler and runtime are staged before this step. Check the on-disk
# products in isolation, then require an observation from each launch.
set -euo pipefail
installation=${1:?expected a staged Vibra installation}
log="$RUNNER_TEMP/reproduction.log"
case "$RUNNER_OS" in
    Windows)
        triple=x86_64-pc-windows-msvc
        pwsh -NoProfile -NonInteractive -File .github/scripts/offline.ps1 \
            -Installation "$installation" | tee "$log"
        grep -F "Outbound block active for " "$log"
        grep -F "Offline comparison identity " "$log"
        grep -F "COFF stamp " "$log" | grep -F " within ["
        grep -F "certificate bytes = 0" "$log"
        grep -F "reproducible link entries = 1" "$log"
        ;;
    Linux|macOS)
        if [[ "$RUNNER_OS" == Linux ]]; then
            triple=x86_64-unknown-linux-gnu
        else
            triple=aarch64-apple-darwin
        fi
        bash .github/scripts/offline.sh "$installation" | tee "$log"
        grep -F "offline control: " "$log"
        grep -F "Driver order: " "$log"
        if [[ "$RUNNER_OS" == Linux ]]; then
            grep -F "CC sysroot " "$log"
            grep -F "ELF build IDs " "$log" | grep -F "ordered libraries"
        else
            grep -F "Mach-O UUID " "$log" | grep -F " CDHash "
            grep -F "Mach-O linker signature " "$log"
            grep -F "Mach-O ordered libraries " "$log"
        fi
        ;;
    *) echo "No reproduction checks for $RUNNER_OS" >&2; exit 1 ;;
esac
grep -F "fixed project and installation digests " "$log"
grep -F "executable identical, " "$log"
grep -F "manifest identical, " "$log"
for copy in 0 1; do
    grep -F "standalone $copy $triple sha256:" "$log" | grep -F "exit 7, empty streams"
done
grep -F "archive refusal: @tool.incompatibleArtifact, no output, identical after repair" "$log"
grep -F "two_clean_offline_builds_from_different_paths_are_byte_identical $triple: both exited 7" "$log"
