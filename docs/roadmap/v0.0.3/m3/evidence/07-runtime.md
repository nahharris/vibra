# M3 step 07 · Windows distribution observations

The test starts with the [seeded project](../../../../../examples/repair/seeded/).
It must reproduce the [failing test and repair](../../../v0.0.2/m3/repair/observation.md)
under the installed CLI. The selected test is
`@tests.main."a read past the reader's limit is logged as exceeded"`.
Require that failure and the other six passes before any write. In both
the full and selected runs, check the same failed equality as in the
[registered failure](../../../v0.0.2/m3/repair/runs/envelopes/2.json).
The expected log includes `c.txt: limit exceeded`, while the actual log
has `c: limit exceeded`. Require the rest of the two operands to match.
Inspect `@gate.tally.readNote`, preview a replacement of its `.do` body and apply
only that preview at the observed revision and approval. Run the selected
test and all seven, and check the repaired files against the pristine
[release program](../../../../../examples/gate/). Preserve the pinned approval.
Record the wrong approval, stale revision and changed test refusals. The
isolated build must leave a verified pair before distribution begins.
Recreate the full current selection from the target, triple, generation
and raw digests of the executable and manifest. Require the exact record,
no previous selection and both identities in the response manifest.
Copy the compact manifest from the JSON response to a separate scratch
directory. Preview `vibra fmt response.vibon` there without writing.
This is a [syntax-only preview](../../../../spec/05-tooling.md#formatting)
outside a project. Require `limits.complete` true, a null workspace
revision, `payload.complete` false, no voided approvals, `changed` true
and both `written` and `durable` false.
Require the preview's exact UTF-8 bytes, including the final LF, to
match the selected manifest. Preserve the original compact input and
retain the preview envelope and selected bytes with the repair evidence.

## Process expectations

Transfer only the verified executable and expected digest to the clean
runtime job, separately from the observation script. Do not check out
the repository or install a compiler there. Compare the file digest to
the manifest's artifact identity before execution. Use an empty directory
for the program and a separate working directory per row. Withhold
`GATE_METRICS` unless specified. Close stdin and read both redirected
streams as bytes. Every newline below is a single LF.

Use the [project's grants](../../../../../examples/gate/project.vibon)
with the current directory holding `logs` and the sole argument naming
`notes with spaces`. The fixed output directory is relative to that
working directory. Give the first two notes the following exact contents.

| File | Bytes | Observation |
| --- | --- | --- |
| `a.txt` | `one\ntwo\n` | 2 lines |
| `b.txt` | `1\n2\n3` | 3 lines |
| `c.md` | `ignored\n` | Suffix denied |
| `d.txt` | One byte, hex FF | Granted read returns `FsError.invalidText` |

Only the first two notes contribute to the summary. The invalid text
exercises the exact error branch changed by the repair. The seeded
version would log `d: not text`. Require `d.txt: not text` in the
distributed program. The denied file alone cannot distinguish them
because its name lacks the `.txt` suffix.

| Row | Change | Exit | Observation |
| --- | --- | --- | --- |
| Optional absent | No variable | 0 | Summary, full log with `metric: absent`, no metric file |
| Optional present | Variable names the metric directory | 0 | Same summary, log ends in `metric: gate.metric`, metric gives integer mean 2 |
| Usage | Append a second argument | 2 | Only `usage: gate <notes directory>\n`, no writes |
| Required refusal | First argument names a nonexistent directory | 1003 | Empty stdout, one diagnostic on stderr naming `@grant.requiredUnavailable` and `@notes.list`, no writes |

The [native exit table](../../../../spec/06-runtime.md#entry-outcome)
governs the four process observations. Compare all file bytes in the
working directory before and after, including a sibling sentinel.
Require exactly the original three directories and no reparse points.
The absent and present rows leave six and seven files respectively.
The usage and refusal rows leave only the five inputs.
Standard error is empty except on the required refusal. Recheck the
program's digest and its directory contents after every run.

## First repair trial

The [Windows job on `657e00bd4`](https://github.com/nahharris/vibra/actions/runs/52185814455/job/161388805517)
used PowerShell 7.6.11 on `win25-vs2026 20261213.340.1`. The profile
and original search path checks passed. The ZIP digest matched the
[Windows bundle](07-package.md#windows-bundle). Under the outbound block,
requirements exited 0, the missing linker gave exit 1 before a write
and installation after restoration exited 0.

Both test selections reproduced the seeded log error. The queries and
preview succeeded. The wrong approval, stale revision and changed test
were refused without writing. Apply changed only the registered span.
The selected test, all seven tests, check and build then exited 0.
The trial verified the current selection and both digests.

The [saved envelopes](https://github.com/nahharris/vibra/actions/runs/52185814455/artifacts/18008905860)
show a successful formatter preview with no project snapshot. The trial
incorrectly required a complete approval assessment and stopped before
comparing bytes or distributing the program. Repeat with the syntax-only
checks above and preserve the selected manifest before comparison.

## Clean install and distribution

The [repair trial](https://github.com/nahharris/vibra/actions/runs/52190994655/job/161394107502)
and [standalone trial](https://github.com/nahharris/vibra/actions/runs/52190994655/job/161394333749)
ran on separate `win25-vs2026 20261213.340.1` VMs with PowerShell
7.6.11. The tested merge `ac9bc0d5b` and head `632305541` share tree
`76bd18bc5098535213b6c5da062cd345dc884a0c`. Neither machine had a
checkout. Both confirmed the absence of Rust toolchains and Vibra
before the trial, including the profile and original search path checks.

The [Windows packaging job](https://github.com/nahharris/vibra/actions/runs/52190994655/job/161390432378)
and installer independently observed ZIP SHA-256
`f5d0838e262078922b608879911e4874907f7a6c134cd7b08f6844ae114c9e02`.
The installed CLI digest was
`093de9c1304a8c49f56c0a895667dd0a5f71b99577f04abf632fd3c548da7a18`.
The system archive and both files of the reproduction fixture retained
the [earlier digests](07-package.md#windows-bundle).

The unprivileged account had an active outbound block. Without the
locator, requirements exited 0 and installation exited 1 naming the
missing MSVC linker. No destination existed. Restoring discovery alone
allowed installation with exit 0. The installed files matched the
archive members. The [repair records](https://github.com/nahharris/vibra/actions/runs/52190994655/artifacts/18009317149)
hold the command envelopes and selected manifest.

| Observation | Exit | Result |
| --- | ---: | --- |
| Check before repair | 0 | Current approval, original revision |
| All tests and selected test | 1 each | Only the registered mismatch, in both selections |
| Source and procedure queries | 0 each | Exact source and procedure identity |
| Replacement preview | 0 | Only bytes `[2455, 2466)` in `src/gate/tally.vib`, no write |
| Wrong approval, wrong revision and changed test | 1 each | All three refused, listings preserved |
| Apply | 0 | Same edit, resulting listing matches the release program |
| Selected test, all tests and check | 0 each | One and seven passes, current approval |
| Offline build | 0 | Repaired revision, one current generation, no previous selection |
| Syntax-only preview | 0 | All 57,389 published bytes matched, input unchanged |

| Identity | SHA-256 |
| --- | --- |
| Approval | `586a4b19684d51479962490d4a971d99d14a64ac831ffc2742fd69ef2c963a87` |
| Original revision | `95ff1f26ef650c901dd6b5efe048b3c9c2497beee9ae75eb98c817059d39395e` |
| Repaired revision | `7a2f1e11f729f3ecb16eeb5146044fc8977a0f3c28c169ed5bb5ac273e53e9df` |
| Selected manifest | `f450550f290a4e660f280005b6034e56351298e2017bb69726f631ec01ed268d` |
| Standalone executable | `478cc4390e44774f4addcba0420d40b9c0ac74d954991b6974c195a2f1d59033` |

The independent observer received the [lone executable](https://github.com/nahharris/vibra/actions/runs/52190994655/artifacts/18008821850)
and expected digest separately. It checked the digest and contents of
the distribution directory before execution and after every invocation.
All stream and file bytes matched the [registered rows](#process-expectations).
Each working tree retained three directories and the sentinel.

| Row | Exit | Stdout bytes | Stderr bytes | Final files |
| --- | ---: | ---: | ---: | ---: |
| Optional absent | 0 | 39 | 0 | 6 |
| Optional present | 0 | 39 | 0 | 7 |
| Usage | 2 | 30 | 0 | 5 |
| Required refusal | 1003 | 0 | 99 | 5 |

The refusal named `@grant.requiredUnavailable` and `@notes.list`.
The successful logs included `c.md: denied` and `d.txt: not text`.
Only the present case created the metric file.
