# Step 77 evidence: Corpus cache

Step of v0.0.3 M1, [guide 77](../steps/77.md), tooling. A rerun of the
corpus observes again only the cases whose inputs or executors changed.
Keys hash file contents, never modification times. A hit replays the
stored observation through the same comparison, so a stale expectation
still fails. CI sets `VIBRA_CONFORMANCE_NO_CACHE=1`.

| Field | Value |
| --- | --- |
| Integration base | `origin/v0.0.3/m1` at `f0aa0283` (merged; includes steps 44, 46, 57 and 76) |
| Branch | `m1/77-corpus-cache` |
| Tested commit | `fd87a64d` after the last merge; evidence and the landed row follow |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Toolchain | rustc 1.96.1 (`31fca3adb`), pinned by `rust-toolchain.toml` |
| Archives (SHA-256) | system `34E8F0C0D58B26CB72CF12CA2CFF694A378CFD3A869829916F9DE39168720ACB`, harness `8C96F1D26556C28622E9563363F64E4DFFBBD442C4743DC8FED62DC76D4F3537` |

## What the cache holds

Entries live under `target/conformance-cache/`, one file per (case key,
executor key, executor, quota). A complete observation is stored; a
handler failure or an interrupted run is not. `--no-cache` and
`VIBRA_CONFORMANCE_NO_CACHE` bypass the cache.

The case key hashes every file under the case directory except declared
expectation snapshots, the `[expect]` table of `case.toml`, the case's
row in the rule index, its profile and operation, and the quota. Snapshot
files and `[expect]` stay out of the key so that editing an expectation
still hits and then fails the comparison.

The executor key hashes the current binary, the SHA-256 of the system and
harness archives, every file under `stdlib/`, the contents of
`rust-toolchain.toml`, and the host target.

Host tests: `cache::keys_hash_contents_and_ignore_modification_times`,
`cache::a_second_run_hits_and_one_edited_case_misses_alone`,
`cache::a_corrupted_entry_is_a_miss`,
`cache::a_stale_expectation_fails_on_a_cache_hit`.

## Acceptance runs

Commands used `.\target\debug\vibra-conformance.exe --root conformance/cases`
from the worktree root, after a release-equivalent debug build of the
runner. Each temporary edit of a corpus file was restored afterwards;
`git diff -- conformance` was empty.

### Cold run

Cache directory removed, then the runner. Exit 0.

```text
interpreter: 484 matched, 0 pending, 0 unavailable, 0 failed
stepper: 345 matched, 0 pending, 139 unavailable, 0 failed
native: 345 matched, 0 pending, 139 unavailable, 0 failed
conformance total: 1886 passed, 0 failed, 0 unknown, 0 unavailable
cache runner: 0 hits, 1886 misses
cache interpreter: 0 hits, 492 misses
cache stepper: 0 hits, 968 misses
cache native: 0 hits, 968 misses
```

### Warm rerun

No change. Exit 0. Same counts and verdicts as the cold run; every
observation was a hit.

```text
interpreter: 484 matched, 0 pending, 0 unavailable, 0 failed
stepper: 345 matched, 0 pending, 139 unavailable, 0 failed
native: 345 matched, 0 pending, 139 unavailable, 0 failed
conformance total: 1886 passed, 0 failed, 0 unknown, 0 unavailable
cache runner: 1886 hits, 0 misses
cache interpreter: 492 hits, 0 misses
cache stepper: 968 hits, 0 misses
cache native: 968 hits, 0 misses
```

### One case edited

A trailing newline was appended to
`conformance/cases/SRC-READER/V2-SRC-READER-character/input.vibon`.
Exit 0. Only the runner missed that one case; the differential executors
do not observe a `reader` case.

```text
conformance total: 1886 passed, 0 failed, 0 unknown, 0 unavailable
cache runner: 1885 hits, 1 misses
cache interpreter: 492 hits, 0 misses
cache stepper: 968 hits, 0 misses
cache native: 968 hits, 0 misses
```

### Corrupted entry

One cache file was overwritten with `{truncated`. Exit 0. The truncated
entry counted as a miss and was observed again.

```text
conformance total: 1886 passed, 0 failed, 0 unknown, 0 unavailable
cache runner: 1885 hits, 1 misses
cache interpreter: 492 hits, 0 misses
cache stepper: 968 hits, 0 misses
cache native: 968 hits, 0 misses
```

### Stale expectation on a hit

`V2-SRC-READER-vibon-literals` had `verdict = "accepted"` changed to
`verdict = "refuted"`. Exit 1. The runner reported 1886 hits and 0
misses, and the case failed the comparison.

```text
FAIL V2-SRC-READER-vibon-literals: verdict mismatch: expected refuted, got accepted
conformance total: 1885 passed, 1 failed, 0 unknown, 0 unavailable
cache runner: 1886 hits, 0 misses
```

## Verification on the merged head

`affected.ps1` against `origin/v0.0.3/m1` after merging `f0aa0283`:

| Command | Exit |
| --- | --- |
| archive-system | 0 |
| archive-harness | 0 |
| test | 0 |
| corpus | 0 |
| fmt | 0 |
| clippy | 0 |

Host tests of the affected crates: 4060 passed, 0 failed, 6 ignored.
`vibra-conformance` integration tests: 318 passed, 0 failed, 1 ignored.

Linux clippy (`x86_64-unknown-linux-gnu`, `-D warnings`): exit 0.
`cargo doc --workspace --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings`: exit 0.

Corpus on that run: 1886 passed, 0 failed, 0 unknown, 0 unavailable;
interpreter 484 matched; stepper 345 matched, 139 unavailable, 0 failed;
native the same.
