# The fixes of the review of the edit lane

This document is the evidence of [step 26](../steps/26-fix-edits.md). It
maps each finding of the [review of the edit lane](review-edits.md) to the
integrator's ruling, the rows that show the fix, how each row was seen
failing, and the commit. Package 26a builds RE-01, RE-03 to RE-06, RE-10,
and RE-15; it starts from `3b90c42f`, "the start head" below. A row seen
failing on the start head was run with the sources of the start head and
the tests of the package.

Two rules decide most of these findings. **A result is read, never
predicted**: every field of a result that states the tree is computed from
what the command read or did, and every outcome the command can reach has
a result. **A preview is the write without its moves**: a mutating command
without `--write` makes the decisions of its write in the same order and
stops before staging.

The host tests named below are in `crates/vibra-cli/tests/it/edit_apply.rs`
unless the row says otherwise.

### RE-06

**Ruling.** A mutating command without `--write` decides everything its
write decides before the first move, in the same order, under a shared
hold, and answers what the write would answer there.

**Fix.** `vibra_workspace::edit::apply` runs one sequence for both arms:
`apply` holds exclusive and moves, `preview` holds shared and stops after
the gate with `Applied::Previewed`. Every edit subcommand, `fmt`, and
`approve` reach their previews through it (`preview` and
`preview_approval`), so the expected revision, the pin, the bound, the
pin on the result, the destination rule, and the replay are decided alike.
Both arms of `approve` admit the pin with no target, so a missing pin is
named the same way in each. A preview under a shared hold creates no
coordination file (I6): the reader's absence is remembered and rechecked
as before.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_preview_decides_the_pin` | tree G with a stale approval: the preview under the stale pin and under a pin no approval has answers `@project.staleApproval`, exit 1, as its `--write` twin, tree equal; on a fresh tree G the preview of an edit that voids the pin answers `@tool.actionDenied` as its write | start head: the preview under `PIN` answered exit 0, `@command.ok`, no diagnostic, and the write exit 1 with `@project.staleApproval` |
| `atk_fix_edit_preview_decides_the_revision` | tree P: an edit preview and a `fmt loose.vibon` preview under a wrong `--expect-revision` answer `@tool.stalePlan`, exit 1, as their writes, `resultingRevision: null`, tree equal | start head: the edit preview answered exit 0, `@command.ok`, no diagnostic |
| `atk_fix_edit_approve_preview_decides` | `approve @gate` previews under a wrong revision, a pin no approval has, the pin of the approval it would renew, and a stale pin answer as the write: `@tool.stalePlan`, `@project.staleApproval`, `@tool.actionDenied`, `@project.staleApproval` | start head: the preview under the wrong revision answered exit 0 with its presentation, and the write exit 1 with `@tool.stalePlan` |
| `atk_fix_edit_preview_creates_nothing` | on a tree with no coordination file, an edit preview and a `fmt` preview under the tree's revision leave the listing unchanged, and no coordination file appears | a guard of I6: passes on the start head, whose previews held shared too |

### RE-10

**Ruling.** The expected revision and the pin on the pre-state need the
capture alone and are decided before the plan, so a command under a pin
that does not hold answers `@project.staleApproval` whatever else is wrong
with it, and one under a wrong expected revision answers `@tool.stalePlan`.

**Fix.** The order of `apply` is the hold and the capture, the expected
revision, the pin on the pre-state, the plan, the bound, the pin on the
staged result, the destinations and the preflight, and the replay; the
module doc of `apply.rs` and the architecture's list of the write path
state it. A command refused before its plan answers `plan: null`,
`applied: false`, `resultingRevision: null`; `approve` answers the empty
payload, which `command-result.json` admits for a refusal.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_pin_before_the_plan` | the review's two lines on tree G under the stale pin, a syntax rejection and a plan whose slots nest, answer `@project.staleApproval` alone, tree equal; on tree P a syntax rejection under a wrong expected revision answers `@tool.stalePlan`, previewed and written | start head: the first line answered `@syntax.invalidForm` and `@syntax.unmatchedDelimiter` |

Two rows of the start head describe the old order and now state the new:
`atk_approve_write_expect_revision` of `vibra-cli` reads the empty payload
where it read `written: false` in a presentation, and the row of the same
name of `vibra-workspace` reads `Applied::Stale(None, _)` and no check
where it read the plan's bits. The sentence that decides both is the
ruling's order: the expected revision is decided before the plan, and the
plan of `approve` holds its check and its presentation.
