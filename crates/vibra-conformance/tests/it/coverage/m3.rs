//! The coverage audit of the M3 exit.
//!
//! An M3 form is an owner row whose step column names an M3 step. Beside
//! the owner table the audit reads the identity and evidence argument
//! (`docs/roadmap/v0.0.2/m3/architecture.md`, section 2, rows I1 to I32)
//! and required coverage 14 of chapter 07. A `V2-` identity is a corpus
//! case and an `ATK-` identity a host test. Each check is one test and
//! reports every gap it finds at once.

use super::{Audit, CoverageMap, Findings, Milestone, OwnerTable, World};

/// The `@tool.unavailable` cases of the corpus: the case, the form it
/// holds, and that form's owner. They are M2's two; no M3 form is left
/// unavailable.
const UNAVAILABLE: &[(&str, &str, &str)] = &[
    (
        "V2-PROJECT-git-dependency-unavailable",
        "a `@git` dependency",
        "not in this release (owner table, Findings)",
    ),
    (
        "V2-PROJECT-test-unavailable-closure",
        "a contract call on an interface's type parameter whose bound leaves an \
         associated type open",
        "the checker of M1 (an interface takes no extra parameter for the choice)",
    ),
];

/// Required coverage 14 of chapter 07, item by item, without MCP, which is
/// not in this release: the item's words and the cases or host tests that
/// hold it.
const COVERAGE_14: CoverageMap = &[
    (
        "One engine and one revision across CLI",
        &[
            "V2-TOOL-query-revision-named",
            "ATK-engine-reads-enumerated",
            "ATK-fix-edit-envelope-one-snapshot",
        ],
    ),
    (
        "exact, recovered, and unavailable facts",
        &[
            "V2-TOOL-query-semantic-beside-broken-module",
            "V2-TOOL-query-recovered-fact",
            "V2-TOOL-query-mixed-status-node",
            "V2-TOOL-query-unavailable-in-trivia",
        ],
    ),
    ("roles by slot", &["V2-TOOL-query-role-by-slot"]),
    (
        "stable implementation identities",
        &[
            "ATK-impl-anchor-comment-same",
            "ATK-impl-anchor-one-derivation",
            "ATK-impl-anchor-two-singleton-targets",
            "V2-TOOL-fix-identity-impl-receivers",
        ],
    ),
    (
        "bounded output",
        &[
            "ATK-output-bound-oversized-scalar",
            "ATK-output-bound-oversized-item",
            "ATK-output-bound-applied-edit",
            "V2-TOOL-query-index-bounded",
        ],
    ),
    ("schema validation", &["ATK-schema-every-ending"]),
    (
        "stale and replaced plans and a dirty tree rejected",
        &[
            "ATK-edit-apply-expect-revision",
            "ATK-edit-apply-stale-document",
            "ATK-edit-apply-fingerprint-mismatch",
            "ATK-edit-apply-unedited-input-changed",
            "ATK-edit-apply-two-writers-one-revision",
        ],
    ),
    (
        "a changed policy, test body, helper, fixture, or selection stated as \
         voiding the approval that pinned it",
        &[
            "V2-GRANT-approval-unapproved-binding",
            "V2-GRANT-approval-stale-test",
            "V2-GRANT-approval-stale-helper",
            "V2-GRANT-approval-stale-fixture-constant",
            "V2-GRANT-approval-selection-missing",
            "V2-TOOL-edit-replace-test-voids-approval",
        ],
    ),
    (
        "and refused under a pin",
        &[
            "ATK-edit-apply-pinned-approval-denied",
            "ATK-approval-expected-replaced",
            "ATK-approval-expected-binding",
        ],
    ),
    (
        "while the code under repair stays editable",
        &[
            "V2-TOOL-edit-replace-under-approval-no-void",
            "V2-GRANT-approval-body-edit-current",
        ],
    ),
    (
        "no identity change on a body edit",
        &["V2-TOOL-claim-body-edit-same"],
    ),
    (
        "and a visible one on rename or move",
        &[
            "V2-TOOL-claim-rename-changes",
            "V2-TOOL-edit-rename-postconditions-nominal",
            "V2-TOOL-claim-move-changes",
        ],
    ),
    (
        "edits across files written document by document under one exclusive \
         hold",
        &[
            "ATK-edit-apply-several-documents",
            "ATK-edit-apply-written-per-document",
            "ATK-edit-apply-order-of-operations",
            "ATK-coordination-writer-blocked-by-reader",
        ],
    ),
    (
        "each replacement atomic",
        &[
            "ATK-publish-reader-keeps-old-bytes",
            "ATK-publish-failure-before-rename",
        ],
    ),
    (
        "every vibra command reading before or after",
        &[
            "ATK-coordination-reader-holds-across-capture",
            "ATK-coordination-reader-blocked-by-writer-busy",
            "ATK-coordination-dependency-root",
        ],
    ),
    (
        "an interrupted write reported with each document's `written` and \
         `durable`",
        &[
            "ATK-edit-apply-move-failed-after-another",
            "ATK-edit-apply-directory-flush-failed",
        ],
    ),
    (
        "never as applied when a move failed",
        &[
            "ATK-edit-apply-move-failed-after-another",
            "ATK-edit-apply-second-move-same-directory-failed",
        ],
    ),
    (
        "vendored and escaping paths denied",
        &[
            "ATK-edit-apply-vendored-refused",
            "ATK-edit-apply-dotdot-refused",
            "ATK-edit-apply-symlink-refused",
        ],
    ),
];

/// The `V2-` identities of M3 that no case can hold: the identity, the host
/// test that holds it, and the sentence that makes it host-only. A case is
/// a tree of hand-written files with the inputs of its manifest, which
/// carry no pin and no expected revision; its expected documents are
/// compared as decoded values.
const HOST_ONLY: &[(&str, &str, &str)] = &[
    (
        "V2-TOOL-query-index-bounded",
        "an_index_past_the_bound_is_the_exhausted_envelope",
        "`outputBytes` is fixed at 16 MiB, so the index past it is a generated \
         tree of 10,000 functions, which no hand-written case holds",
    ),
    (
        "V2-TOOL-query-expand-bounded",
        "an_expansion_past_the_bound_is_the_exhausted_envelope",
        "`outputBytes` is fixed at 16 MiB, so the expansion past it is a \
         generated tree of 20,000 references, which no hand-written case holds",
    ),
    (
        "V2-TOOL-edit-vendored-subject-invalid",
        "atk_edit_apply_vendored_refused",
        "no lock and no vendor directory is captured in this release, so no \
         subject can name a module under `dep/` (guide 17); the host test \
         refuses a plan document under `dep/` before the first move",
    ),
    (
        "V2-RUNTIME-run-stale-approval-refused",
        "run_stale_approval_refused",
        "the refusal needs a pin on the stale approval, which no case input \
         carries",
    ),
    (
        "V2-GRANT-approval-round-trip",
        "round_trip",
        "the row compares the canonical bytes of the encoder, which a case, \
         comparing decoded values, does not observe",
    ),
    (
        "V2-TOOL-index-round-trip",
        "the_index_round_trips",
        "the row compares the canonical bytes of the index written as VIBON, \
         which a case, comparing decoded values, does not observe",
    ),
    (
        "V2-TOOL-edit-plan-schema",
        "every_fixture_plan_validates_alone_and_in_an_envelope",
        "the row validates every fixture plan the engine renders against \
         `urn:vibra:schema:v2:editPlan`, alone and in an envelope, where a \
         case states one plan as a decoded value",
    ),
];

/// The codes the owner table gives M3 that no case can expect: the code,
/// the host test that produces it, the text of that test that shows it,
/// and why no case can.
const HOST_CODES: &[(&str, &str, &str, &str)] = &[
    (
        "@module.caseCollision",
        "paths_that_differ_only_by_case_collide_on_a_case_sensitive_host",
        "ModuleCaseCollision",
        "two paths that differ only by case cannot be checked out on Windows",
    ),
    (
        "@module.ioError",
        "atk_edit_apply_move_failed_after_another",
        "ModuleIoError",
        "a move that fails is a failure of the filesystem a hook injects, which \
         no tree holds",
    ),
    (
        "@project.busy",
        "atk_coordination_busy_lines",
        "@project.busy",
        "a package is busy only while another command holds it, which no tree \
         holds",
    ),
    (
        "@project.ioError",
        "atk_approve_write_move_failed",
        "@project.ioError",
        "a failed write of an approval is a failure of the filesystem a hook \
         injects, which no tree holds",
    ),
    (
        "@project.staleApproval",
        "atk_edit_apply_pin_stale_refused",
        "ProjectStaleApproval",
        "the refusal needs a pin, which no case input carries",
    ),
    (
        "@tool.actionDenied",
        "atk_edit_apply_pinned_approval_denied",
        "ToolActionDenied",
        "the refusal needs a pin, which no case input carries",
    ),
    (
        "@tool.stalePlan",
        "atk_edit_apply_expect_revision",
        "ToolStalePlan",
        "the refusal needs an expected revision, which no case input carries",
    ),
];

/// The `ATK-` rows of the evidence steps 40 and 41: a registered run on
/// Windows holds each, not a host test, so each resolves to the dated
/// record of that run, by identity or, ending in `-`, by prefix.
const RECORDS: &[(&str, &str)] = &[
    (
        "ATK-repair-seed-sealed",
        "docs/roadmap/v0.0.2/m3/repair/seeding.md",
    ),
    ("ATK-repair-", "docs/roadmap/v0.0.2/m3/repair/references.md"),
];

/// The word a record's line states for a row that held.
const PASSED: &str = "passed";

/// M3's data.
const M3: Milestone = Milestone {
    name: "M3",
    owns_step: |step| step.contains("M3"),
    owns_code: |owner| owner.contains("M3"),
    documents: &["types", "result", "testRun", "targetRun"],
    host_rows_hold_gaps: false,
    chapters: false,
    discharge_rules: &[],
    host_only: HOST_ONLY,
    host_codes: HOST_CODES,
    authority: Some(("docs/roadmap/v0.0.2/m3/architecture.md", 32)),
    coverage: &[(14, COVERAGE_14)],
    unavailable: Some(UNAVAILABLE),
};

/// The record of an evidence step's row `id`, from [`RECORDS`].
fn record_of(id: &str) -> Option<&'static str> {
    RECORDS.iter().find_map(|(row, record)| {
        let named = if row.ends_with('-') {
            id.starts_with(row)
        } else {
            id == *row
        };
        named.then_some(*record)
    })
}

/// Where `record` states that `id` passed: the line, or why it does not.
fn stated_in(id: &str, record: &str) -> Result<usize, String> {
    let path = crate::support::workspace_root().join(record);
    let text = std::fs::read_to_string(&path)
        .map_err(|_| format!("`{id}`: no record {record} (its evidence step)"))?;
    let named = format!("`{id}`");
    text.lines()
        .position(|line| {
            line.contains(&named)
                && line
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|word| word == PASSED)
        })
        .map(|index| index + 1)
        .ok_or_else(|| format!("`{id}`: no line of {record} states it {PASSED}"))
}

/// Each gap of `findings` that names no host test for a row of an evidence
/// step is resolved by that row's record: the gap is dropped when the
/// record states the row passed, and names the record otherwise.
fn resolve_records(findings: &mut Findings) {
    let marker = "no host test `";
    let mut gaps = Vec::new();
    for gap in std::mem::take(&mut findings.gaps) {
        let id = gap
            .split_once(marker)
            .and_then(|(_, rest)| rest.split_once('`'))
            .map(|(id, _)| id);
        match id.and_then(|id| record_of(id).map(|record| (id, record))) {
            Some((id, record)) => match stated_in(id, record) {
                Ok(line) => findings
                    .summary
                    .push(format!("{id}: {record}, line {line}, {PASSED}")),
                Err(reason) => gaps.push(reason),
            },
            None => gaps.push(gap),
        }
    }
    // One line per gap, in the order first found.
    let mut seen = std::collections::BTreeSet::new();
    gaps.retain(|gap| seen.insert(gap.clone()));
    findings.gaps = gaps;
}

/// Runs `check` over M3's view of the world, resolves the rows of the
/// evidence steps by their records, prints what it found, and fails on
/// every gap at once.
fn assert_clean(check: impl FnOnce(Audit<'_>, &mut Findings)) {
    let audit = Audit {
        world: World::get(),
        milestone: &M3,
    };
    let mut findings = Findings::default();
    check(audit, &mut findings);
    resolve_records(&mut findings);
    findings.print();
    assert!(
        findings.gaps.is_empty(),
        "{} gaps:\n{}",
        findings.gaps.len(),
        findings.gaps.join("\n")
    );
}

/// Every owner row whose step names M3: each case identity and `*` pattern
/// matches a case, each host test it names exists, and the row has an
/// accepted case and, where it names a diagnostic, a rejected one.
#[test]
fn m3_owner_forms_have_cases() {
    assert_clean(|audit, findings| {
        let rows = audit.rows(&audit.world.table);
        findings.gaps.extend(rows.gaps);
        findings.host.extend(rows.host);
        findings.summary.extend(rows.summary);
    });
}

/// A case identity added to an owner row of M3 that no case has is one gap,
/// and the only one.
#[test]
fn m3_owner_gap_detected() {
    let world = World::get();
    let audit = Audit {
        world,
        milestone: &M3,
    };
    let document = world.owners();
    let invented = "V2-TOOL-invented-for-the-audit";
    let altered = document.replacen(
        "`V2-TOOL-query-type-*`, `V2-TOOL-query-context-*`",
        &format!("`V2-TOOL-query-type-*`, `{invented}`, `V2-TOOL-query-context-*`"),
        1,
    );
    assert_ne!(
        altered, document,
        "the owner table names `V2-TOOL-query-context-*`"
    );
    let rows = |text: &str| {
        let mut findings = audit.rows(&OwnerTable::parse(text, world.registry()));
        resolve_records(&mut findings);
        findings
    };
    assert!(rows(document).gaps.is_empty(), "{:?}", rows(document).gaps);
    let findings = rows(&altered);
    assert_eq!(findings.gaps.len(), 1, "{:?}", findings.gaps);
    assert!(
        findings.gaps.iter().any(|gap| gap.contains(invented)),
        "{:?}",
        findings.gaps
    );
}

/// Every code the owner table gives to M3 is expected by a case.
#[test]
fn m3_diagnostics_have_cases() {
    assert_clean(|audit, findings| audit.codes(findings));
}

/// Every row of the identity and evidence argument names identities, and
/// each `V2-` identity is a case, each `ATK-` identity a host test.
#[test]
fn m3_evidence_rows_have_cases() {
    assert_clean(|audit, findings| {
        audit.host_only(findings);
        audit.authority(findings);
    });
}

/// Each item of required coverage 14, in the chapter's order, has a case or
/// a host test.
#[test]
fn m3_coverage_14() {
    assert_clean(|audit, findings| {
        for (number, map) in audit.milestone.coverage {
            audit.coverage(*number, map, findings);
        }
    });
}

/// Every case that expects `@tool.unavailable` is listed with its form and
/// owner, and none is an M3 form.
#[test]
fn m3_no_unavailable_m3_form() {
    assert_clean(|audit, findings| audit.unavailable(findings));
}
