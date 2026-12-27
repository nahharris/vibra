# M3 step 01 · Build contract

Specification prerequisite for X3-23 on `0e94a586c`. The [owner decisions](../../contracts.md#decision-round)
preserve the portable preimage and separate the pinned pair, generation
selection and public command. No capability or parity cell moves here.

## Review cases

| Rule | Positive control | Nearest refusal |
| --- | --- | --- |
| 04 Build products | Two independently specified pairs, exact canonical bytes and recomputed digests | Retired major, unknown or repeated field, self-reference, out-of-order inputs, changed bytes |
| 05 Build result | Six fields on success, complete envelope at the byte limit | One byte over, partial pair or stale output reported on failure |
| 05 Selection | One current pair, then one successful replacement | Loss of the selection before the first build, mixed pair, damaged previous, abandoned staging |
| 06 Admission | Embedded requirements, no sidecar needed | An incompatible descriptor cannot acquire a grant |
| 07 Build cases | A selected binary and the installed host profile | A malformed selector precedes source checking, and a foreign triple precedes discovery |

The controls for 01 are contract examples, the host schema and manifest
tests, and the inherited identity and driver regressions. Steps 12 and
13 exercise real production and publication. Step 02 owns the public
case handler and the installed CLI observations. The command stays
unavailable and no source syntax or source formatter rule changes.

## Independent vectors

The [manifest reader](../../../../../crates/vibra-conformance/tests/it/build_manifest.rs)
uses the typed data reader and SHA-256. It reconstructs the eight portable
fields in schema order, prefixes the resulting canonical record with
`vibraSemanticIdentityV2` and a zero byte, and compares the digest to a
fixed answer. [Chapter 04](../../../../spec/04-programs-and-packages.md#assembly-and-comparison)
prints the first file. Both executable fixtures contain short ASCII
strings and a final LF. Neither is runnable.

| Pair for `@hello` on `x86_64-pc-windows-msvc` | Expected selection | Approval |
| --- | --- | --- |
| [First](../../../../../crates/vibra-conformance/tests/fixtures/build/first/) | [Generation 1](../../../../../crates/vibra-conformance/tests/fixtures/build/first.vibon) | Current |
| [Second](../../../../../crates/vibra-conformance/tests/fixtures/build/second/) | [Generation 2](../../../../../crates/vibra-conformance/tests/fixtures/build/second.vibon) | Absent |

The [selection test](../../../../../crates/vibra-conformance/tests/it/build_selection.rs)
uses a literal slot preimage and hashes both files as stored, including
the manifest's layout and LF. In the [interruption table](../../../../spec/05-tooling.md#commit-and-recovery),
use first as old and second as new. A corrupt second selection permits
first only through a verified previous record. Corrupt both records and
neither directory is eligible, even with both files intact.

The [JSON tests](../../../../../crates/vibra-schema/tests/it/build_payload.rs)
use short records for shape mutations. The
[renderer test](../../../../../crates/vibra-cli/src/render.rs)
measures the validated UTF-8 string plus one LF independently of the
counting sink, then lowers the bound by one byte. These tests exercise
reporting. Step 02 checks that exhaustion also prevents publication.

For every driver code the schema tests accept a check warning followed
by one refusal without a location. They change each span field, add a
second refusal and attach a refusal to a successful result. The generic
case matcher compares source identifiers only when an expected source
is present. The build response must also prove absence of a source.

The [native refusal tests](../../../../../crates/vibra-build/tests/it/refusal.rs)
classify an oversized frame or emitted table as `@tool.limitExceeded`.
A valid check followed by 65,537 origin rows would otherwise have no
result in the table. The schema vector keeps the selected target on
`nativeBuildSize`, then forces `outputBytes` and requires both limit
diagnostics with no output or target in the exhausted payload.

The [operation inventory](../../../../../crates/vibra-cli/tests/it/inventory.rs)
compares all 13 public case operations with chapter 07. Registering
`workspaceBuild` under `nativeV1` leaves the unsupported command's
capability lists empty until step 02.

## Producer handoff

The [portable producer](../../../../../crates/vibra-workspace/src/identity/build.rs)
already checks the target against the binding plan and recomputes the
snapshot revision. Its symbol set includes startup operations. Keep that
preimage independent of the new declaration list.

The [preparation](../../../../../crates/vibra-workspace/src/run.rs)
retains a checked program and entry facts but drops the workspace check.
Step 12 needs the check's resolved references and choices before that
point. The [witness graph](../../../../../crates/vibra-workspace/src/identity/witness.rs)
already includes embedded library declarations and implementation blocks.
The [declaration map](../../../../../crates/vibra-workspace/src/identity/mod.rs)
filters its claim inputs to snapshot modules. A lookup miss there cannot
decide that an embedded declaration has no claim. Exercise an entry that
calls a library member and an entry that only binds a startup resource.
The second must add the startup symbol without inventing a declaration.

The [driver](../../../../../crates/vibra-build/src/tools.rs) checks
SDK, compiler and linker versions in that order when supplied. Its
`from_machine` path passes no expected versions. The public producer
must supply the installed profile, including the separate archive digest,
and refuse a mismatch even when the file looks newer.

## Verification

The [Ubuntu suite on b67c50b8a](https://github.com/nahharris/vibra/actions/runs/52093648984/job/161078160809)
passed 97 schema integration tests before the driver-location mutations
were added. Use the [hosted checks of #504](https://github.com/nahharris/vibra/pull/504/checks)
for the exact tested head. Required coverage includes design consistency,
formatting, lints, schema and
conformance integration tests, and the independent corpus on Windows,
Linux and macOS. No local test execution.
