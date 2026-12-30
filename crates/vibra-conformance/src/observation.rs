//! The comparison of two decoded `@targetRun.v2` observations.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Persistent observations"
//! and "Differential execution", and `docs/spec/06-runtime.md`, "Audit trace".
//! The document has one writer and one reader, both in `vibra_host::launch`:
//! [`vibra_host::launch::decode_target_run`] decodes it under its closed
//! schema. Two observations agree when they are equal as decoded values once
//! only the `message` text of a valid `@startup` event's `failure` record is
//! set aside.

use vibra_host::launch::{
    DecodedOrigin, DecodedStartupEntry, DecodedTargetRun, DecodedTrap,
};
use vibra_host::trace::{self, Event};
use vibra_syntax::canonical_string;

use crate::differential::{Difference, first_difference_at};

/// Sets aside only the `message` string of every valid `@startup` event's
/// `failure` record (`docs/spec/06-runtime.md`, "Audit trace").
pub(crate) fn clear_startup_failure_messages(run: &mut DecodedTargetRun) {
    for event in &mut run.audit_trace.events {
        if let Event::Startup(startup) = event
            && let Some(failure) = &mut startup.failure
        {
            failure.message.clear();
        }
    }
}

/// Walks two decoded, normalized `@targetRun.v2` observations field by
/// field in schema order and returns the first differing field and both
/// canonical decoded values, or `None` when equal.
pub(crate) fn first_difference(
    left: &DecodedTargetRun,
    right: &DecodedTargetRun,
) -> Option<Difference> {
    if left.result != right.result {
        return Some(Difference {
            path: "result".to_owned(),
            expected: Some(left.result.clone()),
            observed: Some(right.result.clone()),
        });
    }
    if left.application_code != right.application_code {
        return Some(Difference {
            path: "applicationCode".to_owned(),
            expected: left.application_code.map(|code| format!("{code}u8")),
            observed: right.application_code.map(|code| format!("{code}u8")),
        });
    }
    if let Some(diff) = diff_bytes("stdout", &left.stdout, &right.stdout) {
        return Some(diff);
    }
    if let Some(diff) = diff_bytes("stderr", &left.stderr, &right.stderr) {
        return Some(diff);
    }
    if let Some(diff) = diff_startup(&left.startup, &right.startup) {
        return Some(diff);
    }
    if let Some(diff) = diff_trap(left.trap.as_ref(), right.trap.as_ref()) {
        return Some(diff);
    }
    if left.audit_trace != right.audit_trace {
        let left_trace = trace::encode(&left.audit_trace);
        let right_trace = trace::encode(&right.audit_trace);
        return Some(first_difference_at("auditTrace", &left_trace, &right_trace));
    }
    None
}
fn diff_bytes(field: &str, left: &[u8], right: &[u8]) -> Option<Difference> {
    for (index, (&l, &r)) in left.iter().zip(right).enumerate() {
        if l != r {
            return Some(Difference {
                path: format!("{field}.values[{index}]"),
                expected: Some(format!("{l}u8")),
                observed: Some(format!("{r}u8")),
            });
        }
    }
    let common = left.len().min(right.len());
    if let Some(&byte) = left.get(common) {
        return Some(Difference {
            path: format!("{field}.values[{common}]"),
            expected: Some(format!("{byte}u8")),
            observed: None,
        });
    }
    if let Some(&byte) = right.get(common) {
        return Some(Difference {
            path: format!("{field}.values[{common}]"),
            expected: None,
            observed: Some(format!("{byte}u8")),
        });
    }
    None
}

fn format_startup_entry(entry: &DecodedStartupEntry) -> String {
    let failure = entry
        .failure
        .as_deref()
        .map(|code| format!(" failure = {code}"))
        .unwrap_or_default();
    format!(
        "{{binding = {} status = {}{failure}}}",
        entry.binding, entry.status
    )
}

fn diff_startup(
    left: &[DecodedStartupEntry],
    right: &[DecodedStartupEntry],
) -> Option<Difference> {
    for (index, (l, r)) in left.iter().zip(right).enumerate() {
        if l.binding != r.binding {
            return Some(Difference {
                path: format!("startup[{index}].binding"),
                expected: Some(l.binding.clone()),
                observed: Some(r.binding.clone()),
            });
        }
        if l.status != r.status {
            return Some(Difference {
                path: format!("startup[{index}].status"),
                expected: Some(l.status.clone()),
                observed: Some(r.status.clone()),
            });
        }
        if l.failure != r.failure {
            return Some(Difference {
                path: format!("startup[{index}].failure"),
                expected: l.failure.clone(),
                observed: r.failure.clone(),
            });
        }
    }
    let common = left.len().min(right.len());
    if let Some(entry) = left.get(common) {
        return Some(Difference {
            path: format!("startup[{common}]"),
            expected: Some(format_startup_entry(entry)),
            observed: None,
        });
    }
    if let Some(entry) = right.get(common) {
        return Some(Difference {
            path: format!("startup[{common}]"),
            expected: None,
            observed: Some(format_startup_entry(entry)),
        });
    }
    None
}

fn format_origin(origin: &DecodedOrigin) -> String {
    format!(
        "{{sourceId = {} start = {}u64 end = {}u64}}",
        canonical_string(&origin.source_id),
        origin.start,
        origin.end
    )
}

fn format_trap(trap: &DecodedTrap) -> String {
    let origin = trap
        .origin
        .as_ref()
        .map(|origin| format!(" origin = {}", format_origin(origin)))
        .unwrap_or_default();
    format!("{{trapCode = {}{origin}}}", trap.trap_code)
}

fn diff_trap(
    left: Option<&DecodedTrap>,
    right: Option<&DecodedTrap>,
) -> Option<Difference> {
    match (left, right) {
        (None, None) => None,
        (Some(l), None) => Some(Difference {
            path: "trap".to_owned(),
            expected: Some(format_trap(l)),
            observed: None,
        }),
        (None, Some(r)) => Some(Difference {
            path: "trap".to_owned(),
            expected: None,
            observed: Some(format_trap(r)),
        }),
        (Some(l), Some(r)) => {
            if l.trap_code != r.trap_code {
                return Some(Difference {
                    path: "trap.trapCode".to_owned(),
                    expected: Some(l.trap_code.clone()),
                    observed: Some(r.trap_code.clone()),
                });
            }
            match (&l.origin, &r.origin) {
                (None, None) => None,
                (Some(lo), None) => Some(Difference {
                    path: "trap.origin".to_owned(),
                    expected: Some(format_origin(lo)),
                    observed: None,
                }),
                (None, Some(ro)) => Some(Difference {
                    path: "trap.origin".to_owned(),
                    expected: None,
                    observed: Some(format_origin(ro)),
                }),
                (Some(lo), Some(ro)) => {
                    if lo.source_id != ro.source_id {
                        return Some(Difference {
                            path: "trap.origin.sourceId".to_owned(),
                            expected: Some(canonical_string(&lo.source_id)),
                            observed: Some(canonical_string(&ro.source_id)),
                        });
                    }
                    if lo.start != ro.start {
                        return Some(Difference {
                            path: "trap.origin.start".to_owned(),
                            expected: Some(format!("{}u64", lo.start)),
                            observed: Some(format!("{}u64", ro.start)),
                        });
                    }
                    if lo.end != ro.end {
                        return Some(Difference {
                            path: "trap.origin.end".to_owned(),
                            expected: Some(format!("{}u64", lo.end)),
                            observed: Some(format!("{}u64", ro.end)),
                        });
                    }
                    None
                }
            }
        }
    }
}
