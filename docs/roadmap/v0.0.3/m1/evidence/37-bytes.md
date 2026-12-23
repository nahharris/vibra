# Step 37 — Bytes

At b64be9c4, 02 wrapper identity and 06 sequence operations require byte
counts, unchanged U8 values, and half-open slices. Register V2-RUNTIME-bytes-roundtrip
(0, 128, 255), -equal (equal concatenation) and -slice (split UTF-8,
empty and invalid ranges). Check malformed U8 cells and exhaustion in Nexus.
Move Bytes constructor and both inventory kinds for bytes.fromList, toList,
concat, equal, length and slice only after differential measurement.

## Scope and checks

The registered wrapper uses bytes.fromList and its projection uses
bytes.toList. Other wrappers keep their one-cell layout. The receiver and
arguments are borrowed. Nexus validates the class and range of each U8
before the native narrowing adapter sees the list. It measures before
allocating, reserves the optional slice wrapper before filling, and drops
the destination if that reservation fails. The expression runner now
decodes a checked Bytes result from a BYTES node, including inside Option.
A text node fails the shape check. The frame and public schema are unchanged.

- The three new RUNTIME cases agree on the interpreter, stepper and
  Windows. The latter two run unbounded and with quota one. All three
  sources format idempotently and the formatted programs check.
- In a scratch library, Bytes.length([0u8]) produced the 07
  @type.argumentMismatch error at bytes 45..50, on the argument.
  The following function with Bytes.length(Bytes([0u8])) was valid.
- Nexus tests exercise every byte, same-input concatenation, inequality at
  the last byte, empty and full slices after releasing the source, wide
  invalid bounds, wrong cell classes and allocation failure at every
  limit below success. Each operation that copies charges per output
  element, and equality charges the shorter length.
- The three TYPE-INTERFACE roots bytes-members, str-utf8 and iter-bytes
  still require str.toUtf8. GRANT test-stream-bytes and test-random-vector
  still require assert.equal on Result. The targeted probe in sample3
  deliberately asks for all eight matches in a temporary inventory to
  identify refusals. Unavailable roots stop before execution. Their five
  repository rows stay pending.
- Stepper and Windows each move from 223/443 to 226/446 matched, with
  220 pending. The constructor and 12 intrinsic/nativeRow cells move to
  M2 for platform coverage. Of 423 gaps, M1 owns 115, M2 307 and M3 one.

## Verification

Integration base a378099b, merged in c24a217d. Code and initial fixtures
at b4f94c76e228b7c432b8ed20f4fbc15603e2a3e4. During verification 28db7633
normalized fixture line endings. Differential, workspace and corpus ran
with those LF files. ABI 15 appends bytes.concat, equal, fromList, length,
slice and toList at 184 through 189. No other row had landed at final fetch.

Windows x86_64-pc-windows-msvc with rustc 1.96.1 (31fca3adb).
The system archive SHA-256 is
56B9E1491C0ACE1DEBB121F204DC309DC79B0FD6B484B58B1A86E83BD6935743.
The harness archive SHA-256 is
AF999DC9B8B2C630202BB8504D43727539BA0CD03227BD681FC15B8A4DCA8D3B.

All [handoff](../../handoff.md#verification-and-handback) gates exited 0.
Both archives built before linked tests. Build passed 48 tests, coverage
30, differential 42, boundary 46. Workspace with --no-fail-fast passed
3930 across 46 targets with 6 ignored and 0 failed. Formatting, Clippy
on Windows and Linux, documentation with warnings denied and git diff
--check passed. See [raw logs](37-logs.zip) and commands.txt.

Corpus passed 1846 with 0 failed, unknown or unavailable. Interpreter
matched 446. Stepper and Windows each matched 226, unavailable 220,
failed 0. No first difference. Review and CI pending.

## Merge onto 07 and 63

Merge 713ea017 took origin/v0.0.3/m1 at 7318480f. ABI 18 keeps
nexus_select, str.equal at 184 and the floats at 185 through 198.
Both intrinsic tables append the six byte rows at 199 through 204.
All three interpret cases already had the @app.main.main entry.
The fuzz test now uses str.concat as its unsupported row.

At 713ea017 both archives, differential and build passed. Coverage exited
101 (30 passed, one failed) because a step 63 negative test still treated
bytes.equal as a gap. Commit 44d360ac uses str.slice in both negative
checks. The byte tests check support for bytes.equal in both inventories.

After fetching and merging again (already current), the full block ran at
44d360ac65cba1b352a50005ba6ffcd323b55609 on x86_64-pc-windows-msvc,
rustc and cargo 1.96.1, with warnings denied. All 13 commands exited 0.
Both archives built before linked tests. SHA-256 digests follow.

- System 8B43B0E38D965FB8FE3024DE0E8FE8558437DDD11E581FD30835113040F33D9D
- Harness 35AC812429065F646F19717834E180F22F6AB57E966D8ED29CE630D5FB0802BC

Build 48, differential 44, coverage 31 and boundary 46 passed. Workspace
passed 3990 across 46 targets with 0 failed and 6 ignored. Formatting,
Clippy for Windows and Linux, documentation and git diff --check passed.
Linux was linted only. macOS was not run.

Corpus passed 1865 with 0 failed, unknown or unavailable. Interpreter
matched 464. Stepper and Windows each moved from 270/461 to 273/464
with 191 unavailable, 0 pending and 0 failed at the two quotas. Only the
three byte cases added matches. No first difference. Native workspaceRun
diagnostics remain excluded. Of 423 gaps, M1 owns 98, M2 324 and M3 one.
Review and CI remain pending. No new contract question.

[Merge verification logs](37-merged-logs.zip) include both runs.
