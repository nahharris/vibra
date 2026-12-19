# Step 01 evidence: M4 obligations

Evidence step of v0.0.3 M1, [guide 01](../steps/01.md). It adds no language
behavior. It checks the [M4 follow-up](https://github.com/nahharris/vibra/pull/450)
(`c3bb8b20`, merged to `main` as `d21e3953`) against the integration base,
audits [C1](../../contracts.md#c1-inventory), registers the inherited counts
and states what the inventories measure today.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `cadecb24`, which has `d21e3953` and `c3bb8b20` as ancestors |
| Branch | `m1/01-m4-obligations` |
| Tested SHA | `ec0e3488`, and `dc2c2137` after formatting (see the [handback](#verification-and-handback)) |
| Spec sections | 06 Tail calls, Entry outcome, Registry versioning, `@auditTrace.v2`; 07 the code registry, the refusal table, Required coverage item 13, Differential execution; 04 Build products |
| Decisions | C1, C2a, C2b of the [review queue](../../contracts.md#decision-round) |

## The M4 follow-up on the base

Each ruling of the follow-up, where it is stated and what holds it. Every
row was read on the base, not taken from the commit message.

| Ruling | Specification on the base | Code | Test |
| --- | --- | --- | --- |
| `@tool.buildFileFailed`, no location | 07 code registry (`@error`) and refusal table: "a file or directory of a build that cannot be read or written" | `vibra-diagnostics` registry `ToolBuildFileFailed`; `BuildError::diagnostic` now answers a code for every error, `Io` included; `differential::build_failure` always prefixes the code | `vibra-build` `refusal.rs` (`file_failure`, `a_defect_of_the_toolchain_is_no_refusal`); `diagnostic_registry` counts `tool` 11; registry `REGISTERED_CODES` 121; `coverage/m4.rs` `HOST_CODES` lists the code with its host tests |
| Q6 / C2b: a failed release is one uncoded line after the ending's and changes no status | 06 Entry outcome: "the failure is one line in the tool's log"; a diagnostic is "its code, its message, and its location" (06), the release line is no diagnostic | `vibra-host` `ReleaseFailure` writes `releasing <leaf> failed: <reason>`; `vibra-nexus-bridge` `launch` writes it after the ending | `launch::a_failed_release_is_a_line_after_the_endings_and_changes_no_status` checks order, the two leaves in reverse acquisition order and the status at a return (7) and a trap (1001). This step adds the assertion that the line carries no code, with a red check below |
| Q23: an executable case is one whose program the check accepts | 07 Differential execution: "case whose program the check accepts, however its run ends" | `parity::is_executable_case` | `differential::atk_parity_inventory_complete`, `executable_case_membership_is_independent_of_expected_result` |
| Q24: a local dependency hashes what the snapshot captured | 04 Build products: "the files the snapshot captured for it, its project file and the modules of its library target" | `vibra-workspace` build identity | `build_identity::q24_each_library_hashes_its_captured_tree_only` |
| Q25: required symbols include what startup performs | 06 Registry versioning: "the host operations of the members reachable from its entry and those its startup plan performs" | `identity::build::required_symbols` | `build_identity::symbols_include_the_operations_startup_performs` |
| A-16: `redaction` is `@none` when no profile is applied | 06 `@auditTrace.v2` field table | `vibra-host` `trace::NO_REDACTION`, used by the launcher and `vibra-workspace` `run` | the trace fixtures of `vibra-host` `tests/it/trace.rs` and `vibra-conformance` `differential.rs` hold `redaction: @none` |
| B-12: no pending cleanup | 07 item 13: "A pending `ensures … else` or widening prevents a tail transfer" | `native-gaps.tsv` has no `pendingCleanup` row | `coverage::gaps::item_13_is_itemised` binds `ITEM_13` to the item word for word |

A startup failure's `message` stays free text outside the comparison (Q1),
as C2 asks to confirm before step 59 asserts its fixture.

Nothing of the follow-up is outstanding on the base, so nothing is
coordinated with M4.

### Reboxing: a continuation that remains for step 54

C2a holds on the base. 06 Tail calls says that "reboxing the `Self`
positions of the result of a member dispatched through an interface value,
whether it is called or its plan is awaited" is work after the return, so
such a call or `await` is not in tail position. Nothing measures it today:

- 07 item 13 names a pending `ensures … else` and widening, not reboxing, so
  the gap inventory has no row for it. `tailCallInterfaceMember` and
  `pendingWidening` are the nearest rows, both gaps of v0.0.3-m1.
- No interface value reaches native code yet (`Expr::WidenToInterface` and
  `non-static contract call` are gaps), so no case can show it.

It is a remaining continuation of [step 54](../steps/54.md), whose acceptance
compares a call and an `await` with and without reboxing. Steps
[31](../steps/31.md) (a non-tail rebox) and [56](../steps/56.md) (a pending
rebox inhibiting replacement) reach it first. Whether item 13 should name it
is an [open question](#open-questions).

## The inherited counts

The [handoff](../../handoff.md#accounting) gives 425 capability rows at M4
exit and 424 after the follow-up. Recounted from `conformance/native-gaps.tsv`
at the follow-up's parent `c3bb8b20^` and on the base:

| Kind | Windows supported | Windows gap, `c3bb8b20^` | Windows gap, base |
| --- | ---: | ---: | ---: |
| `form` | 27 | 23 | 23 |
| `intrinsic` | 2 | 240 | 240 |
| `hostOperation` | 11 | 6 | 6 |
| `interface` | 17 | 0 | 0 |
| `provider` | 17 | 0 | 0 |
| `operation` | 1 | 2 | 2 |
| `command` | 0 | 1 | 1 |
| `coverage` | 10 | 10 | 9 |
| `suite` | 0 | 20 | 20 |
| `nativeRow` | 0 | 38 | 38 |
| total | 85 | 340 | 339 |

| Owner | `c3bb8b20^` | Base |
| --- | ---: | ---: |
| v0.0.3-m1 | 336 | 335 |
| v0.0.3-m2 | 88 | 88 |
| v0.0.3-m3 | 1 | 1 |
| rows | 425 | 424 |

The one row removed is `coverage pendingCleanup`, a Windows gap of
v0.0.3-m1. Every row on the base has six fields and every Linux and macOS
cell is `gap`. The three Windows gaps of v0.0.3-m2 are `nonTailRecursion`,
`memoryHostEvent` and the suite `the_output_path_may_contain_spaces_and_non_ascii`.

The 335 rows of v0.0.3-m1 by kind are those of the
[inherited gap ownership](../README.md#inherited-gap-ownership) table:
`form` 23, `intrinsic` 240, `nativeRow` 38, `hostOperation` 6, `coverage` 7,
`operation` 2, `suite` 19.

`docs/roadmap/v0.0.2/m4/exit.md` still says 425 rows in its exit clause row
and "340 of its 425 rows" under "What is not claimed", while its gap
inventory tables give the base's 424. Both sentences describe the run at
the freeze commit `9c2e6510`, before the follow-up. This step leaves the M4
record unchanged and asks the integrator (see [open questions](#open-questions)).

The parity inventory on the base has 361 rows. 19 are `matched` on the
stepper and on Windows, 342 are `pending v0.0.3-m1` in both columns, and all
361 are `pending v0.0.3-m2` on Linux and macOS. The executable cases and
the capability rows are different denominators; neither is a target.

## C1: the inventory encoding

The reader (`parity.rs`, `parse_gap_row`) keeps the two TSV files and their
headers. Before this step it accepted an empty sixth field on a row with no
gap but also accepted an owner there, and the audit assumed every row has a
gap (`row.owner.expect("every row has a gap")`), which would panic on the
first completed row. This step makes the owner present exactly when a cell
is a gap and gives each C1 check a negative control.

| Check | Control | Test | State |
| --- | --- | --- | --- |
| round trip | every row of the file, written back from what the reader read, is the file's line; a completed row keeps its empty sixth field after the tab | `coverage::gaps::a_completed_row_round_trips_with_an_empty_owner` | added |
| missing column | a completed row without the tab is refused at its line: "a row has six tab-separated fields, not 5" | the same, and `the_reader_refuses_a_malformed_row` | added |
| ownerless gap | a gap row without an owner, and with an unknown owner, is refused at its line | `every_gap_has_an_owner`, `the_reader_refuses_a_malformed_row` | existed |
| spurious owner on a completed row | each of the three owners on a completed row is refused at its line | `a_completed_row_round_trips_with_an_empty_owner`, `the_reader_refuses_a_malformed_row` | added (reader and test) |
| Windows-only transition to M2 | a Windows-supported row left with v0.0.3-m1, a Windows gap given to v0.0.3-m2 that is none of the three, one of the three given back to v0.0.3-m1, and a supported row given back to v0.0.3-m1 are each reported alone; the promoted row with v0.0.3-m2 is clean | `the_owner_moves_to_m2_with_the_windows_cell` | added |
| pending parity cell needs its owner | `pending`, `pending ` and `pending a b` are refused; a slice case pending under the wrong owner is `WrongOwner` | `differential::atk_parity_inventory_complete` | existed |
| omitted case | a parity inventory without `V2-RUNTIME-run-nonzero`, and without its first row, reports `MissingExecutable` for that case alone; a gone case and a case whose check refuses are reported too | `differential::atk_parity_inventory_complete` | existed |
| omitted capability | for each kind, a row left out is `Missing`, an invented row `Invented`, each inverted cell `Untrue`, and a list element the file lacks `Missing` | `coverage::gaps::atk_native_gaps_complete_and_true` | existed |

The owner rule now lives in one function of the audit, `misowned`: the
command is v0.0.3-m3's; a row supported on Windows is v0.0.3-m2's; a Windows
gap is v0.0.3-m1's unless it is one of the three listed above.

### Red checks

| Corruption | Result | Restored |
| --- | --- | --- |
| `parity.rs` checked out at `cadecb24` (owner accepted on a completed row) | `the_reader_refuses_a_malformed_row` and `a_completed_row_round_trips_with_an_empty_owner` fail with `no refusal`; `the_owner_moves_to_m2_with_the_windows_cell` passes, as it reads no reader refusal | both pass |
| `ReleaseFailure` prefixed with `@grant.acquisitionFailed` | `a_failed_release_is_a_line_after_the_endings_and_changes_no_status` fails: "a failed release has no code: @grant.acquisitionFailed releasing @out failed: the handle is stuck" | passes |

Each restored file was touched before the rerun, so no stale object was
tested.

## Partial capabilities at M4

What the inventories can and cannot see today, for
[step 03](../steps/03.md) and the [accounting rules](../../handoff.md#partial-capabilities):

- `parity::uses` gives an `interpret` or `workspaceTest` case its operation
  alone. Both operations are Windows gaps, so a `matched` cell of either is a
  conflict today, but nothing below the operation is collected.
- For a `workspaceRun` case, a snapshot or preparation that fails also gives
  the operation alone, silently. The handoff asks that missing preparation
  evidence be a failed comparison. No matched case takes that path today
  (`parity_agrees_with_the_gaps` passes), but the path fails open.
- `Inventory::conflicts_with` reads no stepper cell, which has no column in
  the gap inventory. A `matched` stepper cell is held only by the
  differential run.
- A row's cell is one key: a supported subcase and a residual refusal share
  it. Step 03 extends the audit with distinct predicates and keys where a key
  conflates them.

## Verification and handback

See [`runs/01/`](runs/01/) for the whole output of each command. The logs
replace the local checkout path with `<repo>` and the home directory with
`<home>`. Nothing else in them is edited.

Commands 1 to 10 ran at `ec0e3488`. Command 8 failed on the formatting of
the new tests. `dc2c2137` is `cargo fmt` alone. On it, commands 8, 5, 9 and
10, the bridge's `launch` tests, `cargo doc` and the boundary tests were run
again. Later commits change only documentation and logs.

| # | Command | Exit | Counts | Log |
| ---: | --- | ---: | --- | --- |
| 1 | `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | system archive `vibra_nexus_bridge.lib`, SHA-256 `D0D38EA1…7C74154` | `1-system-archive.txt` |
| 2 | the same with `--features harness --target-dir target/nexus-harness` | 0 | harness archive, SHA-256 `67EED170…E98B6` | `2-harness-archive.txt` |
| 3 | `cargo test --locked --offline -p vibra-build --all-features` | 0 | 43 passed, 0 failed, 0 ignored | `3-build.txt` |
| 4 | `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 | 38 passed, 0 failed, 0 ignored | `4-differential.txt` |
| 5 | `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 | 26 passed, 0 failed, 0 ignored; rerun at `dc2c2137` the same | `5-coverage.txt`, `5-coverage-rerun.txt` |
| 6 | `cargo test --locked --offline --workspace --all-targets --all-features` | 0 | 3,627 passed, 0 failed, 6 ignored | `6-workspace.txt` |
| 6b | `cargo test --locked --offline -p vibra-nexus-bridge --all-features --test it launch`, at `dc2c2137` | 0 | 23 passed, 0 failed | `6b-bridge-launch-rerun.txt` |
| 7 | `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | 1,747 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 361 matched; stepper 19 matched, 342 unavailable; native 19 matched, 342 unavailable; 0 failed in each | `7-corpus.txt` |
| 8 | `cargo fmt --all --check` | 1, then 0 at `dc2c2137` | the new tests' formatting | `8-fmt.txt`, `8-fmt-rerun.txt` |
| 9 | `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0, and 0 at `dc2c2137` | | `9-clippy.txt`, `9-clippy-rerun.txt` |
| 10 | the same with `--target x86_64-unknown-linux-gnu --target-dir target/linux-lint` | 0, and 0 at `dc2c2137` | | `10-clippy-linux.txt`, `10-clippy-linux-rerun.txt` |
| 11 | `cargo doc --locked --offline --workspace --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings` | 0 | | `11-doc.txt` |
| 12 | `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 | 46 passed | `12-boundary.txt` |
| 13 | `git diff --check` | 0 | | |

Not run: the workspace tests under `RUSTFLAGS=-D warnings` (clippy with
`-D warnings` covers the same targets), and anything on Linux or macOS.

```text
Milestone / step / X3 / branch / PR / integration base / tested SHA
  v0.0.3 M1 / 01 / prep (evidence) / m1/01-m4-obligations / none (the integrator squashes) / v0.0.3/m1 at cadecb24 / ec0e3488 (all), dc2c2137 (fmt and affected reruns)
Spec sections / decisions / changed keys / Rust tests / corpus IDs
  06 Tail calls, Entry outcome, Registry versioning, @auditTrace.v2; 07 registry, refusal table, item 13, Differential execution; 04 Build products
  / C1, C2a, C2b / no inventory row changed; the gap reader refuses an owner on a row with no gap
  / coverage::gaps::{a_completed_row_round_trips_with_an_empty_owner, the_owner_moves_to_m2_with_the_windows_cell} added; the_reader_refuses_a_malformed_row, every_gap_has_an_owner, launch::a_failed_release_is_a_line_after_the_endings_and_changes_no_status extended / none
Target / tool and archive identities / quotas / commands and exit codes
  x86_64-pc-windows-msvc, Windows 11 / rustc and cargo 1.96.1; archives as in rows 1 and 2 / unbounded and one, as the differential tests run them / the table above
Host passed, failed, ignored / corpus passed, failed, unknown, unavailable per executor
  3,627 / 0 / 6 (workspace) / 1,747 / 0 / 0 / 0; stepper and native 19 matched, 342 unavailable, 0 failed
Pending before and after / first difference or none / evidence links
  parity 342 pending v0.0.3-m1 on the stepper and on Windows, before and after; gaps 424 rows, 335 v0.0.3-m1, unchanged / none / runs/01/
Review and CI state / actual merge SHA when known / next row and blockers
  not reviewed, no CI (not pushed) / unknown / 03, blocked by 02
```

## Open questions

1. **Reboxing in 07 item 13.** 06 makes `Self` reboxing work after the
   return, but item 13 lists only a pending `ensures … else` and widening,
   so no coverage row holds it. Recommendation: add "or reboxing" to item 13
   and a `pendingRebox` coverage row owned by v0.0.3-m1, in the change that
   lands step 54 or in a specification prerequisite before it. Alternative:
   leave item 13 as is and let step 54 hold reboxing under
   `tailCallInterfaceMember`.
2. **The M4 exit record's 425.** `docs/roadmap/v0.0.2/m4/exit.md` lines 30 and
   121 give the freeze run's 425 and 340, its tables the base's 424 and 339.
   Recommendation: keep both as the freeze run's numbers and say so, or
   update both to 424 and 339. This step changes neither.
3. **Where a spurious owner is refused.** This step refuses it in the reader,
   symmetric with an ownerless gap, rather than only in the audit. The
   encoding is unchanged: an empty sixth field after the tab.
