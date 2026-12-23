# 81 Constant constructions of library types

[02](../../../../spec/02-type-system.md#constant-expressions-and-constant-patterns)
admits a construction of constant operands without a fallible invariant.
The three interpreterV2 cases below each expect 1u8. The expected values
were registered in c918bee1 and the pattern input strengthened in 4d7711a9.

* [Omitted labels](../../../../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-library-constant-default/main.vib) supply the byte 1 and the scalar é.
* [Failed invariant](../../../../../conformance/cases/CONTRACT/V2-CONTRACT-library-constant-guard/main.vib) returns that pair inside Result.err.
* [Module constant](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-library-constant-pattern/main.vib) rejects a differing final byte and accepts the exact sequence.

The host tests in vibra-types check formatting stability, execution and
the existing @type.notConstant at Bytes([compute()]). The guard reader
already passes the folded value directly to Constant::new. The lowerer
uses the existing Bytes pool entry and BytesEqual intrinsic. No syntax,
diagnostic, schema or ABI change is needed. Step 82 owns the residual
nonempty dictionary and defensive pattern refusals.

## Windows verification

Tested 243bb92f on 812c324d with Rust 1.96.1 for x86_64-pc-windows-msvc.
The [raw logs](81-logs.zip) cover both bridge builds, the 12 affected crates,
the corpus, formatting, lint and documentation. All exited zero.

* Host tests passed 3,201 with 5 ignored and no failures.
* The corpus passed 1,921 with no failures, unknowns or unavailable cases.
  The interpreter matched 519. The stepper and linked Windows process each
  matched 518 with one unavailable, the pre-existing nonempty dictionary
  default. Both quotas ran with zero cache hits. All three new cases
  matched. Linux and macOS execution remain with M2.
* The affected Windows Clippy run, workspace Linux Clippy run and workspace
  documentation build used warnings as errors. No ABI or inventory gap
  row changed. The six remaining M1 gaps belong to step 82.
