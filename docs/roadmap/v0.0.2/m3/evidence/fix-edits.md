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

### RE-01

**Ruling.** A plan whose result the checker rejects is written and its
result returned, and `resultingRevision` is `null` exactly when the tree the
write produced has no snapshot: the `edit` payload admits `applied: true`
with a `null` revision.

**Fix.** The one schema change of the package: the `then` branch of
`payloads/edit.json` no longer requires a string revision beside
`applied: true`, and the doc comments of `EditPayload` in
`vibra-schema/src/edit_plan.rs` state the rule. The write path already
attached the staged snapshot's revision, `None` for a tree with no
snapshot; the schema refused the tool's own document after the move.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_written_without_snapshot` | the review's four writes of tree P's `project.vibon`: exit 1, `@command.diagnostics`, `applied: true`, the document `written: true`, the resulting diagnostics stated, `resultingRevision: null`; `check` after it answers `workspaceRevision: null` and the same diagnostics; the whole record written again applies with a revision, and `check` answers as on the first tree (P65) | start head: the first line answered exit 5, `@command.trap`, `payload: {}`, the project file rewritten |
| `an_applied_payload_states_a_revision_or_none` (vibra-schema) | an applied payload validates with a revision and with `null`; with a document not written it is refused in both forms | the `null` form is the one the start head's `every_document_states_what_was_committed` asserted refused, and it was |
| `every_document_states_what_was_committed` (vibra-schema) | its assertions that `applied: true` beside a `null` revision is refused are removed; the form is the one the row above validates | the row stated the old rule |

### RE-04

**Ruling.** A command refused before its first move answers its refusal,
`applied: false`, `resultingRevision: null`, no document written, whatever
the number of documents of its plan: `applied` is `true` exactly when the
command was not refused and every document is written.

**Fix.** The refusal of an edit sets `applied: false` after the plan is
attached (`vibra-cli`, `edit::write::refused`), so a plan with no document
refused at the replay is answered and not trapped; a refusal by the
expected revision or the pin comes before the plan since RE-10, with
`plan: null`. The `else` branch of `payloads/edit.json` admits a plan that
is not applied and has no document: that is the least change the ruling
needs, since the branch required a document not written.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_refused_with_no_document` | tree P, the body `double` already has, `--write --expect-revision ZERO`: exit 1, `@tool.stalePlan`, `applied: false`, `resultingRevision: null`; tree G, `--write --expect-approval ZERO` on the unchanged body of `label`: `@project.staleApproval`, the same payload; tree P, the same plan refused at the replay after a hook changed `src/app/model.vib`, previewed and written: `@tool.stalePlan`, the same payload; each tree equal | start head: the first line answered exit 5, `@command.trap`, `payload: {}`; the commit of RE-06 and RE-10: the refusal at the replay answered the same trap |
| `atk_fix_edit_fmt_refused_canonical` | `fmt` of a file already in canonical form on tree P and tree G, previewed and written, under `--expect-revision ZERO` and `--expect-approval ZERO`: exit 1 with the refusal, `written: false`, tree equal | start head: the preview under the wrong revision answered exit 0 |
| `every_document_states_what_was_committed` (vibra-schema) | `{applied: false, resultingRevision: null}` beside a plan with no document validates | the row stated the old rule: it asserted that this payload is refused |

### RE-05

**Ruling.** The trap is a defect of rendering, a diagnostic relating a
second document whose line index was not gathered; it is fixed where the
index is gathered, and the other answers that render a refusal without a
plan are audited.

**Fix.** A `fmt` answer gathered the index of its own file alone
(`unwritten` built its sources from the plan's text), so the related span
of the stale pin, in `tests/helpers.vib`, had no index and the envelope
failed to render. Every `fmt` answer that read a capture, the preview and
the write, refused or not, now gathers the sources of that capture
(`fmt::commit`), as `Response::captured` does for every other command.

**Audit.** Every answer of `vibra-cli` that carries a diagnostic of the
capture is built over `Response::captured`, except the answers of `fmt`,
fixed above. The other answers built with `Response::new` carry no
diagnostic that relates a document: invalid input, `@tool.unavailable`, a
refused hold (the coordination diagnostics, whose spans name no document),
a thread that panicked or did not start, and the trap of a plan that does
not render. `envelope` in `render.rs` renders a primary span that names no
gathered source at offset 0 of the empty document, and refuses a related
span that names none; with every capture's sources gathered, no related
span names one. The row below runs every supported command that takes
`--expect-approval` under the stale pin, so a new answer that omits the
index fails it.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_fmt_preview_stale_pin` | the review's line, `fmt loose.vibon --expect-approval PIN` on tree G with a stale approval: exit 1, `@project.staleApproval` related to `tests/helpers.vib`, as its `--write` twin, tree equal | start head: exit 5, `@command.trap`, `payload: {}` |
| `atk_fix_edit_stale_pin_renders_everywhere` | `check`, `test`, `run`, and `fmt`, `edit replace`, `edit insert`, `edit remove`, `edit fix`, `edit plan`, `approve`, each previewed and written, under the stale pin: exit 1 and `@project.staleApproval` related to `tests/helpers.vib`, tree equal | start head: the first `fmt` line answered exit 5 |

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
