# 06 Integer conversions (X3-10)

Registered against 0e2a55eb. Chapters 02 Conversion and 06 Integer
operations require the 56 distinct ordered integer pairs. Test the
intersection endpoints, source extrema and adjacent failures through
Nexus. Check the V2-TYPE-CONVERT from-integer and tryfrom-integer roots,
plus tryfrom-low, tryfrom-high, tryfrom-below and tryfrom-negative.
Expect scalar widening, Result.ok at -128 and 127, and
ConversionError.outOfRange below -128, above 127 or below unsigned zero.
Reject a wrong result class before emission. No source, diagnostic,
formatter, registry signature or schema change. Open dispatch stays in 32.

## Implementation and verification

ABI 14 appends slots 128 through 183 in source and destination order,
skipping identities, after the list rows of 34 at 124 through 127. The existing static contract
resolution and checked signature substitution select the implementation.
The verifier requires one source scalar and either the destination scalar
(18 total pairs) or an object (38 partial pairs). Nexus decodes the source
as i128 before checking the destination range. It reuses the checked
arithmetic allocator for Result, with error case zero for outOfRange.
The frame and public contracts are unchanged.

- integer_conversion_boundaries checks all distinct pairs and registry
  samples, including U64 maximum. The intrinsic verifier suite exercises
  wrong classes and arity. a_slot_outside_the_frame_is_a_toolchain_defect
  checks rejection before allocation. The codegen suite retains
  unsupported_intrinsic_refused_before_emission.
- integer_conversions_on_every_executor formats the six registered roots
  twice, rechecks and compares them to committed documents. The corpus
  also checks V2-TYPE-CONVERT-no-from-narrowing for @type.unsatisfiedBound.
  The [first audit](runs/06/audit.txt) also measured
  V2-TYPE-INTERFACE-generic-twice, whose Celsius implementations widen I8
  and I16 to I32. The correction promotes it on both measured executors.
  The first coverage link overlapped a running test executable and failed
  with LNK1104. Both coverage reruns passed.
- Parity grows from 412 to 416 cases. Stepper and Windows each move from
  162 to 169 matched and 250 to 247 pending. The two suite keys now have
  successors in HOMES. Gaps move from 425 to 423 rows and M1 obligations
  from 200 to 142. Linux and macOS execution remain with M2.

[Commands and exits](runs/06/final/summary.txt) and [logs](runs/06/final/)
cover d5e44a59 and the inventory-only correction bb6c4602. All final gates
exited zero with RUSTFLAGS and RUSTDOCFLAGS set to -D warnings. Rust 1.96.1
(31fca3adb), Cargo 1.96.1 (356927216), x86_64-pc-windows-msvc.
System archive SHA-256 8F2C6BA244EB29DCD0C839D79DD05B00BFE589614265407F1046275A4FA8D717.
Harness SHA-256 B6134A2A5561709833B58C227977BE6B51F5F46FB279F5740DCBF215B507873E.

Workspace passed 3,850 across 46 targets with zero failed and six ignored.
Build passed 48, differential 42, coverage 28, focused 2 and boundary 46.
Formatting, Windows and Linux Clippy and documentation passed. The corpus
passed 1,813 with no failures, unknowns or unavailable cases. Interpreter
matched 416. Stepper and Windows each matched 169 at one and unbounded,
with 247 unavailable, zero pending comparisons and zero failures.
Native workspaceRun diagnostics remain outside comparison.

## Merge onto 24 and 34

Merged origin/v0.0.3/m1 at ff6beec7 (steps 13, 15, 16, 19, 20, 24, 34,
58, 74, 75 and the interpret-root pin). Rows that landed keep their
positions: the 56 conversions moved from 124–179 to 128–183 in vibra-exec
INTRINSIC_ROWS and vibra-nexus INTRINSICS, the boundary table and every
count (5 + 59 + 60 + 4 + 56 = 184). ABI 14 (34 took 13): boundary.rs
table, admission.rs pairs (15, 14), (13, 14), (2, 14), PREVIOUS_ABI 13 and
fixture.abi 14. The four tryfrom cases name entry = '@app.main.main'.

Parity has 432 cases; stepper and Windows each match 187 with 245
pending. Gaps hold 423 rows, 133 owed by M1. Every measured cell of both
sides is kept. A probe that marked every pending stepper and Windows
cell matched found all 245 unavailable on both executors, so the
combination earns no further cell.

[Commands and exits](runs/06/merged/summary.txt) and
[logs](runs/06/merged/) cover 5df49138, every command exit 0, with
RUSTFLAGS and RUSTDOCFLAGS set to -D warnings, Rust 1.96.1 (31fca3adb),
Cargo 1.96.1 (356927216), x86_64-pc-windows-msvc.
System archive SHA-256 981E890446B81ABA6AE6570E4B99382B32A5982563B3F1A1B860655AB47214AD.
Harness SHA-256 36BCF6FA2D52C9CDA4C47D0333BCE6E46893F87B86C9C6B1724768F4DAAD2710.
Workspace passed 3,898 across 46 targets with zero failed and six ignored.
Build passed 48, differential 42, coverage 30, focused 2 and boundary 46.
Formatting, Windows and Linux Clippy, documentation and git diff --check
passed. The corpus passed 1,831 with no failures, unknowns or unavailable
cases. Interpreter matched 432. Stepper and Windows each matched 187, with
245 unavailable, zero pending comparisons and zero failures.
