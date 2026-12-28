#!/usr/bin/env bash
# Verified lower PR only. Share one checkout, cache and target directory per OS.
set -euo pipefail
read -ra names <<< "${PACKAGES:?}"
args=()
for name in "${names[@]}"; do args+=(-p "$name"); done
has() { [[ " $PACKAGES " == *" $1 "* ]]; }

cargo clippy --locked --offline "${args[@]}" --all-features --all-targets -- -D warnings
if has vibra-build || has vibra-cli || has vibra-conformance; then
    bash .github/scripts/build-runtime.sh system
fi
if has vibra-cli || has vibra-conformance; then
    bash .github/scripts/install-cli.sh
fi
if has vibra-build || has vibra-conformance; then
    bash .github/scripts/build-runtime.sh harness
fi

# Keep the installed CLI isolated from testing features of other workspace crates.
ordinary=()
for name in "${names[@]}"; do
    case "$name" in
        vibra-cli|vibra-conformance)
            cargo test --locked --offline -p "$name" --all-features --all-targets ;;
        *) ordinary+=(-p "$name") ;;
    esac
done
if (( ${#ordinary[@]} )); then
    cargo test --locked --offline "${ordinary[@]}" --all-features --all-targets
fi
if [[ "$RUNNER_OS" == Linux ]]; then
    bash .github/scripts/check-source-inputs.sh
    bash .github/scripts/check-source-audits.sh
fi
