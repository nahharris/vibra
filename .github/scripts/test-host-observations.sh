#!/usr/bin/env bash
# Synthetic libtest output, including a nested executable and CRLF.
set -euo pipefail
log="$(mktemp)"
trap 'rm -f "$log"' EXIT
select_output() { bash .github/scripts/host-observations.sh "$log" "$1"; }
printf '%s\r\n' \
    'running 4 tests' \
    'test identity::sample ... ok' \
    'test other::sample ... ok' \
    'test identity::ignored ... ignored' \
    'test identity::empty ... ok' \
    'successes:' \
    '---- identity::sample stdout ----' \
    'running 1 test' \
    'verified sample on target' \
    'test result: ok. 1 passed' \
    '---- other::sample stdout ----' \
    'unrelated observation' \
    '---- identity::ignored stdout ----' \
    'ignored observation' \
    'successes:' > "$log"
for selector in identity::sample identity::; do
    result="$(select_output "$selector")"
    grep -Fx 'test identity::sample ... ok' <<< "$result"
    grep -Fx 'verified sample on target' <<< "$result"
    if grep -F 'observation' <<< "$result"; then exit 1; fi
done
for selector in identity::missing identity::ignored identity::empty identity::sam; do
    if select_output "$selector"; then exit 1; fi
done
