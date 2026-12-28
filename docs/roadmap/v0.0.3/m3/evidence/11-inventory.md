# Inventory and fixture audit

The comparison starts at the M2 merge `73eee2b79` and ends at
the [M3 freeze](https://github.com/nahharris/vibra/commit/e7a60ce7c47d0ecee0d4d7544bd5c41aefcedada).
The tree of [shipped v0.0.1 evidence](../../../v0.0.1/README.md)
is `053ba80ab3eb6a8097c7339b0f865a22007bc821` at both revisions.

## What changed

The [parity table](../../../../../conformance/native-parity.tsv) is the
same Git blob `7b49898b8c8ef3c27e3392de19891afc532f523c` at both revisions.
All 527 rows have four matches. Of the 411 [capability rows](../../../../../conformance/native-gaps.tsv),
only `command build` changed. Its three gaps became three supported
cells after the [public build trials](02-public-build.md#hosted-observations).
No cell remains open. A public build produces a pair without executing
it, so the eleven new cases raise the corpus from 1,929 to 1,940 without
changing the execution count. The eight [driver fixtures](../../../../../conformance/driver)
remain outside both inventories.

The changed `build` line ends with a tab because [C1](../../contracts.md#c1-inventory)
requires an empty sixth field on a supported row. Git reported this
delimiter as trailing whitespace. The [Git attributes](../../../../../.gitattributes)
preserve it when applying patches with whitespace repair. The exception
is specific to this file and does not change any inventory bytes.
The [coverage tests](../../../../../crates/vibra-conformance/tests/it/coverage/gaps.rs)
still require the owner column.

The corpus diff adds 37 files under those eleven case IDs. It modifies
242 existing files. The word diff of those existing files changes only
the following values. No existing source, program result, event order,
error or test expectation changed apart from release identity fields.

| Changed field | Occurrences | Reason |
| --- | ---: | --- |
| `toolVersion` | 12 | Published CLI version from 0.0.1 to 0.0.3 |
| `toolchain` | 38 | Release field of the toolchain record from 0.0.2 to 0.0.3 |
| `revision`, `workspaceRevision`, `resultingRevision` | 233, 12, 4 | Reframe each affected snapshot with the new toolchain |
| `voids[].identity` | 3 | Approval digests in the effects-list, pinned-voids and path-dependency-under-dep-voids edit cases |

See the [independent inputs](10-inventory.md#independent-calculation).
These Git commands inspect the comparison without running a compiler.

```sh
git rev-parse 73eee2b79:docs/roadmap/v0.0.1 e7a60ce7c:docs/roadmap/v0.0.1
git diff 73eee2b79 e7a60ce7c -- conformance/native-parity.tsv conformance/native-gaps.tsv
git diff --name-status 73eee2b79 e7a60ce7c -- conformance/cases
git diff --word-diff=porcelain -U0 --diff-filter=M 73eee2b79 e7a60ce7c -- conformance/cases
```

## Reusable behavior

[Decision N49](../../../nexus/decisions.md) records the move to a new corpus.
The [historical cases](https://github.com/nahharris/vibra/tree/7d1c6d630c0ea7b41be2610cce3aa0b013df19e1/conformance/cases)
used the former interpreter and Wasm contracts. The table traces examples
of reusable behavior to active cases that use explicit grants. Each
successor has a row in the parity table. [Linux](https://github.com/nahharris/vibra/actions/runs/52203694638/job/161431186650),
[Windows](https://github.com/nahharris/vibra/actions/runs/52203694638/job/161431186389)
and [macOS](https://github.com/nahharris/vibra/actions/runs/52203694638/job/161431186392)
each reported a pass for every successor at `7a49c5b58` with both
required profiles. The old syntax and Wasm runtime remain retired.

| V1-RUNTIME fixture suffix | Current executable case | Observation |
| --- | --- | --- |
| io-stdin-text-twice | `V2-GRANT-test-stdin-twice` | The second whole read is empty |
| env-read-args-from-the-world | `V2-GRANT-test-arguments` | The program receives the supplied argument sequence |
| fs-read-entries-sorted | `V2-GRANT-test-entries-sorted` | Listing order follows scalar order |
| fs-metadata-stat | `V2-GRANT-test-stat-file` | File kind, size and missing entry |
| fs-test-world-writes-are-fresh | `V2-GRANT-test-worlds-isolated` | Writes cannot leak into the next test |
| time-monotonic-steps | `V2-GRANT-test-clock-steps` | Repeated calls advance the test clock |
| time-monotonic-unavailable-at-the-top | `V2-GRANT-test-clock-overflow` | Overflow and subsequent reads return unavailable |
| random-seeded-bytes | `V2-GRANT-test-random-vector` | Known bytes from the seeded test generator |
