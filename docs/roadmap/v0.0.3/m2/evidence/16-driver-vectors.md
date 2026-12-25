# 16 Driver vectors

M2 · X3-20 · [guide](../steps/16.md) · [handoff](../../handoff.md)

## What the checks establish

In `crates/vibra-host/tests/it/vectors.rs`, `driver_vectors` starts from
the chapter 06 example in `world::w`. Each system run gets a fresh tree,
fixed arguments and variables and in-memory streams. Only the directory
selector changes from the virtual root to the sandbox. No process launch
or native parity cell is claimed here. Steps 05–07 own launch evidence.

The 79 rows comprise 56 shared, 22 system-only and one world-only.
Each operation needs a success, a unique provider and an exhausted
invocation budget. Every provider needs a witness. The test checks replies,
receipt presence, event count before and after commit, all host event fields,
stream bytes and file write effects. Canonical argument and result encoders
are shared with the broker. The test checks their inputs and event placement,
leaving codec correctness to the trace vectors. A refused short text window
is followed by a successful read on the same grant.

The scripted clock and seed 42 have exact answers. Real wall readings fall
between samples of the process clock, monotonic readings never decrease and
random bytes have the requested length. These checks trust the host clock
and entropy source. They establish neither clock accuracy nor randomness quality.

## Differences and limits

- Only the system can represent an unrepresentable component (six operations),
  multiple links or OS write denial (two writes each), non-Unicode arguments
  or variables, two failing input reads and broken or partial writes on four
  output operations. If a privileged process can still open a read-only file
  for writing, the permission row prints NOT RUN and supplies no evidence.
- Only the world can position the monotonic clock one increment from overflow.
  There is no portable way to exhaust the real clocks or disable the process
  random source through SystemInputs. The suite does not force those outages.
- Neither driver offers a portable fixture for an arbitrary filesystem I/O
  failure or uncertain submission. See `system::fs::each_adapter_error_has_its_case`
  for the adapter mapping and `broker::atk_counter_refund_unknown` for a
  scripted unknown outcome. Neither counts as a real outage. Native aliases,
  reparse points and symlinks depend on the volume and privileges. See
  `fs::on_disk::atk_fs_alias_name` and `fs::on_disk::symlink_leaf`.
- The virtual tree has no OS permission bits, aliases or links. No new
  fault-injection fields were added to the closed world document.

Under 03 Narrowing, Brands and Scope policies and 07 Required coverage
10–11, `system_grants` checks forged, foreign and released tokens, a
broader restriction under a rebased prefix, and siblings sharing a partially
spent parent budget. `system_handles` uses the existing `held_open` probe
on the acquired root and both intermediate directories after successful and
failed reads, then confirms release. This checks the actual paths in use.

## Verification

Windows x86-64 at `95ebd848f50095898eba6d77c55e019172c1195d`, based on
`91730329d0b0869991b548bdd33a139182809697`. No driver discrepancy observed.

- `cargo test --locked --offline -p vibra-host --test it vectors:: -- --nocapture`
  exited 0 with 3 passed, 0 failed, 0 ignored, 377 filtered and no NOT RUN.
- `cargo clippy --locked --offline -p vibra-host --test it --all-features -- -D warnings`
  exited 0.
- `cargo fmt --all --check` exited 0.

Full verification including Linux and macOS is pending on the step draft PR.
The inventory is unchanged. All 527 parity rows match on the stepper and
Windows and remain pending on Linux and macOS. Of 411 capability rows,
4 have a Windows gap and all 411 have Linux and macOS gaps.

## Results on the other platforms

The suite of `vibra-host` passed on Windows, Linux and macOS in the
[run of the standing branch](https://github.com/nahharris/vibra/actions/runs/51782324259).
