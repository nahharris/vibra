//! The coverage audit of milestone M4.
//!
//! An M4 form is an owner row whose step column names an M4 step. Beside the
//! owner table, the audit reads the agreement argument
//! (`docs/roadmap/v0.0.2/m4/architecture.md`, section 3, rows I1 to I31) and
//! the diagnostic codes the owner table assigns to M4.
//!
//! A row or code is owed once the step table of
//! `docs/roadmap/v0.0.2/m4/README.md` marks its owning step `landed`, so no
//! step edits this file to register its rows. An `ATK-` identity is met by a
//! host test function named after it (`ATK-launch-sequence-single` by
//! `atk_launch_sequence_single` or a name that extends it); a `V2-` identity
//! by a case of the corpus.

use super::{Audit, Findings, LandedSteps, Milestone, OwnerTable, World, audit_landed};

const M4_README: &str = "docs/roadmap/v0.0.2/m4/README.md";
const M4_STEPS: &str = "docs/roadmap/v0.0.2/m4/steps";
const M4_ARCHITECTURE: &str = "docs/roadmap/v0.0.2/m4/architecture.md";

/// The codes the owner table gives M4 that no corpus case expects in this
/// release: the code, the host test or test directory that produces it, the
/// needle that shows it, and the specification sentence that makes it
/// host-only.
const HOST_CODES: &[(&str, &str, &str, &str)] = &[
    (
        "@runtime.invalidCheckedProgram",
        "crates/vibra-nexus-bridge/tests",
        "RuntimeInvalidCheckedProgram",
        "06 Traps: a defect of the checked program or the toolchain, never a \
         program outcome; checked source cannot produce one, so only host \
         tests produce it",
    ),
    (
        "@runtime.invalidHostValue",
        "atk_forged_token",
        "assert!(invalid(",
        "06 Host calls: an invalid, stale, or foreign boundary value; checked \
         source cannot make one, so only a host test hands the broker one",
    ),
    (
        "@tool.unsupportedTarget",
        "crates/vibra-build/tests",
        "ToolUnsupportedTarget",
        "no command builds in this release; produced by the build pipeline \
         under host tests of `vibra-build`",
    ),
    (
        "@tool.missingLinkTool",
        "crates/vibra-build/tests",
        "ToolMissingLinkTool",
        "no command builds in this release; produced by the build pipeline \
         under host tests of `vibra-build`",
    ),
    (
        "@tool.linkFailed",
        "crates/vibra-build/tests",
        "ToolLinkFailed",
        "no command builds in this release; produced by the build pipeline \
         under host tests of `vibra-build`",
    ),
    (
        "@tool.buildFileFailed",
        "crates/vibra-build/tests",
        "ToolBuildFileFailed",
        "no command builds in this release; produced by the build pipeline \
         under host tests of `vibra-build`",
    ),
    (
        "@tool.incompatibleArtifact",
        "crates/vibra-nexus-bridge/tests",
        "ToolIncompatibleArtifact",
        "no command builds in this release; produced by artifact admission \
         under host tests of `vibra-nexus-bridge`",
    ),
];

/// M4's data for the shared audit engine.
const M4: Milestone = Milestone {
    name: "M4",
    owns_step: |step| step.contains("M4"),
    owns_code: |owner| owner.contains("M4"),
    documents: &["types", "result", "testRun", "targetRun"],
    host_rows_hold_gaps: false,
    chapters: false,
    discharge_rules: &[],
    host_only: &[],
    host_codes: HOST_CODES,
    authority: Some((M4_ARCHITECTURE, 31)),
    coverage: &[],
    unavailable: None,
};

fn landed_now() -> LandedSteps {
    LandedSteps::from_milestone(M4_README, M4_STEPS)
}

fn assert_clean(findings: &Findings) {
    assert!(
        findings.gaps.is_empty(),
        "{} gaps:\n{}",
        findings.gaps.len(),
        findings.gaps.join("\n")
    );
}

/// Every M4 owner row, diagnostic code, and agreement-argument invariant
/// whose owning step is marked `landed` in the M4 README is met.
#[test]
fn m4_coverage() {
    let landed = landed_now();
    let findings = audit_landed(&M4, &landed);
    assert_clean(&findings);
}

/// The three `ATK-` tests of the comparison harness and parity inventory are
/// met when their step is marked `landed`.
#[test]
fn m4_harness_step_rows_resolve_when_landed() {
    let landed = LandedSteps::with_landed(["01", "04"], M4_STEPS);
    let findings = audit_landed(&M4, &landed);
    assert_clean(&findings);
}

/// An invented row added to M4's owner table or architecture argument is
/// reported as a gap, and multiple gaps are reported all at once.
#[test]
fn m4_audit_reports_gaps() {
    let world = World::get();
    let audit = Audit {
        world,
        milestone: &M4,
    };
    let landed = landed_now();

    // Baseline passes on the checked-in owner table.
    let baseline = audit.rows_for(
        &OwnerTable::parse(world.owners(), world.registry()),
        Some(&landed),
    );
    assert!(baseline.gaps.is_empty(), "{:?}", baseline.gaps);

    // One invented owner row assigned to a landed step (`M4 01`): exactly
    // that row is reported.
    let invented_attack = "ATK-m4-invented-for-audit";
    let anchor = "| The parity inventory and the gap inventory |";
    let extra_row = format!(
        "| Invented M4 form for audit | M4 01 | the host test `{invented_attack}` | none | none |\n{anchor}"
    );
    let altered_owners = world.owners().replacen(anchor, &extra_row, 1);
    assert_ne!(
        altered_owners,
        world.owners(),
        "anchor row exists in owners.md"
    );
    let one_gap = audit.rows_for(
        &OwnerTable::parse(&altered_owners, world.registry()),
        Some(&landed),
    );
    assert_eq!(one_gap.gaps.len(), 1, "{:?}", one_gap.gaps);
    assert!(
        one_gap.gaps[0].contains(invented_attack)
            && one_gap.gaps[0].contains("Invented M4 form for audit"),
        "{:?}",
        one_gap.gaps
    );

    // Two missing items (one `ATK-` host test and one `V2-` case) in landed
    // rows: every gap is reported at once.
    let invented_case = "V2-RUNTIME-m4-invented-for-audit";
    let two_rows = format!(
        "| Invented M4 host row | M4 01 | the host test `{invented_attack}` | none | none |\n\
         | Invented M4 case row | M4 01 | `{invented_case}` | none | none |\n\
         {anchor}"
    );
    let altered_two = world.owners().replacen(anchor, &two_rows, 1);
    let many_gaps = audit.rows_for(
        &OwnerTable::parse(&altered_two, world.registry()),
        Some(&landed),
    );
    assert!(
        many_gaps
            .gaps
            .iter()
            .any(|gap| gap.contains(invented_attack)),
        "{:?}",
        many_gaps.gaps
    );
    assert!(
        many_gaps.gaps.iter().any(|gap| gap.contains(invented_case)),
        "{:?}",
        many_gaps.gaps
    );

    // One invented row in M4's architecture argument, tagged with a landed
    // step: exactly that row is reported.
    let arch_path = crate::support::workspace_root().join(M4_ARCHITECTURE);
    let arch_text = std::fs::read_to_string(&arch_path)
        .expect("M4 architecture reads")
        .replace("\r\n", "\n");
    let arch_anchor = "| I31 |";
    let invented_inv = "ATK-m4-invented-invariant";
    let altered_arch = arch_text.replacen(
        arch_anchor,
        &format!(
            "| I32 | Invented invariant | none | none | `{invented_inv}` [01] | never |\n{arch_anchor}"
        ),
        1,
    );
    assert_ne!(
        altered_arch, arch_text,
        "I31 row exists in M4 architecture.md"
    );
    let mut arch_findings = Findings::default();
    audit.authority_in(&altered_arch, 32, &mut arch_findings, Some(&landed));
    assert_eq!(arch_findings.gaps.len(), 1, "{:?}", arch_findings.gaps);
    assert!(
        arch_findings.gaps[0].contains("I32")
            && arch_findings.gaps[0].contains(invented_inv),
        "{:?}",
        arch_findings.gaps
    );
}

/// Deliberately unannotated helper for the A-06 negative test below: it has no
/// `#[test]` attribute, so it must never satisfy `ATK-m4-unannotated-helper`.
#[allow(dead_code)]
fn atk_m4_unannotated_helper() {}

/// A-06: an ordinary function without `#[test]` must not satisfy an `ATK-` row
/// in either the owner table or the authority argument.
#[test]
fn m4_audit_rejects_unannotated_atk_helper() {
    let world = World::get();
    let audit = Audit {
        world,
        milestone: &M4,
    };
    let landed = landed_now();

    let helper_id = "ATK-m4-unannotated-helper";
    let anchor = "| The parity inventory and the gap inventory |";
    let extra_row = format!(
        "| Unannotated helper row | M4 01 | the host test `{helper_id}` | none | none |\n{anchor}"
    );
    let altered_owners = world.owners().replacen(anchor, &extra_row, 1);
    let owner_gaps = audit.rows_for(
        &OwnerTable::parse(&altered_owners, world.registry()),
        Some(&landed),
    );
    assert!(
        owner_gaps.gaps.iter().any(|gap| gap.contains(helper_id)),
        "unannotated helper `atk_m4_unannotated_helper` must not satisfy `{helper_id}`: {:?}",
        owner_gaps.gaps
    );

    let arch_path = crate::support::workspace_root().join(M4_ARCHITECTURE);
    let arch_text = std::fs::read_to_string(&arch_path)
        .expect("M4 architecture reads")
        .replace("\r\n", "\n");
    let arch_anchor = "| I31 |";
    let altered_arch = arch_text.replacen(
        arch_anchor,
        &format!(
            "| I32 | Unannotated helper invariant | none | none | `{helper_id}` [01] | never |\n{arch_anchor}"
        ),
        1,
    );
    let mut arch_findings = Findings::default();
    audit.authority_in(&altered_arch, 32, &mut arch_findings, Some(&landed));
    assert!(
        arch_findings.gaps.iter().any(|gap| gap.contains(helper_id)),
        "unannotated helper must not satisfy authority invariant `{helper_id}`: {:?}",
        arch_findings.gaps
    );
}
