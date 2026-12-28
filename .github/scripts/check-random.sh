#!/usr/bin/env bash
# Linux host job, after the two independent runtime archives are built.
set -euo pipefail
test "$RUNNER_OS" = Linux
echo "image $ImageOS $ImageVersion"
uname -srmo
/usr/bin/strace --version
cargo tree --locked --offline -p vibra-host --depth 1 | grep -F 'getrandom v'

log="$RUNNER_TEMP/random-streams.log"
probe=authority_startup::a_random_source_never_supplies_a_missing_stream
cargo test --locked --offline -p vibra-build --all-features --test it -- \
    --exact "$probe" --show-output | tee "$log"
grep -F "test $probe ... ok" "$log"

# Each of the twelve ordinary launches is followed by two fallback trials.
# Require one observation for every combination and no descriptor below 3.
test "$(grep -c '^fallback ' "$log")" -eq 24
for provider in IoStdin IoStdout IoStderr; do
    for closed in false true; do
        for optional in false true; do
            status=0
            if [[ "$closed" == true ]]; then
                status=103
                if [[ "$optional" == true ]]; then status=5; fi
            fi
            for error in ENOSYS EPERM; do
                prefix="fallback $error $provider closed=$closed optional=$optional"
                grep -E "^$prefix fd=([3-9]|[1-9][0-9]+) status=Some\\($status\\)$" "$log"
            done
        done
    done
done
