#!/usr/bin/env bash
# Linux host job, after the two independent runtime archives are built.
set -euo pipefail
test "$RUNNER_OS" = Linux
echo "image $ImageOS $ImageVersion"
uname -srmo
/usr/bin/strace --version
cargo tree --locked --offline -p vibra-host --depth 1 | grep -F 'getrandom v'

# The hosted libc can answer a zero-length probe without a syscall. Build
# the dependency's file fallback in a separate test-only system archive.
RUSTFLAGS="$RUSTFLAGS --cfg getrandom_test_linux_fallback" \
    cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/random-fallback
fallback="$PWD/target/random-fallback/debug/libvibra_nexus_bridge.a"
sha256sum target/nexus-system/debug/libvibra_nexus_bridge.a "$fallback"

log="$RUNNER_TEMP/random-streams.log"
probe=authority_startup::a_random_source_never_supplies_a_missing_stream
VIBRA_TEST_FALLBACK_ARCHIVE="$fallback" \
cargo test --locked --offline -p vibra-build --all-features --test it -- \
    --exact "$probe" --show-output | tee "$log"
grep -F "test $probe ... ok" "$log"

# Each of the twelve ordinary launches is followed by three fallback trials.
# Require one observation for every combination and no descriptor below 3.
test "$(grep -c '^fallback ' "$log")" -eq 36
for provider in IoStdin IoStdout IoStderr; do
    for closed in false true; do
        for optional in false true; do
            status=0
            if [[ "$closed" == true ]]; then
                status=103
                if [[ "$optional" == true ]]; then status=5; fi
            fi
            for error in normal ENOSYS EPERM; do
                prefix="fallback $error $provider closed=$closed optional=$optional"
                grep -E "^$prefix fd=([3-9]|[1-9][0-9]+) status=Some\\($status\\)$" "$log"
            done
        done
    done
done

log="$RUNNER_TEMP/random-reservations.log"
cargo test --locked --offline -p vibra-host --all-features --lib -- \
    system::random::tests:: | tee "$log"
for name in no_spare_descriptor_preserves_prior_reservations \
            only_missing_streams_are_reserved_until_the_probe_finishes \
            a_failed_reservation_releases_the_other_handles; do
    grep -F "test system::random::tests::$name ... ok" "$log"
done
