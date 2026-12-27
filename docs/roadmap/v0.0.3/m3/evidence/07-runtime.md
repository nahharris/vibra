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
