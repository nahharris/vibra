# Implementation handoff

[GitHub stack](https://github.com/nahharris/vibra/stack/523) · [Standing PR](https://github.com/nahharris/vibra/pull/520) · [Decision ledger](contracts.md)

The drafts now include compiler code. [Final paired runs](../implementation.md)
compare the implemented stack with the M3 control. The experiments below
explain the individual choices. No release gate is claimed.

| Layer | Implemented | Further review |
| --- | --- | --- |
| #520 | Intrinsic index, clean command syntax cache, overlap buckets, constant alias work list, last manifest validation | Observe large working sets and invalidation under pressure. |
| [#522](README.md) | One scoped evidence job during object planning with ordered errors and serial fallback | Graph retention remains deferred. |
| [#524](development.md) | Source-built `vibra-dev` with checked private staging and cleanup | Qualify installed behavior across hosts before release bundling. |
| [#526](backend.md) | Up to four workers and 64 contexts per batch with ordered object writes | No generator, allocator or verifier change. Measure memory on larger functions. |
| [#529](feedback.md) | `check --feedback` with an explicit zero guard fold budget and incomplete diagnostics | Keep complete checks on every execution path. |

## Verification and replay order

Run the stored-data audits with Python 3.10+ and assertions enabled.
They read 460 additional observations across seven JSONL files.
The 634 M3 observations are separate. The four patch scripts were also
replayed in sequence against an independently regenerated M3 archive.
809 crate and lock files matched the measured tree byte for byte.
This checks regeneration. It does not establish correctness or host parity.

```powershell
$stack = (Resolve-Path docs/roadmap/scratchpad/execution-targets/ftlc/stack).Path
foreach ($name in 'audit','audit_dev','audit_backend','audit_feedback') {
    python -B "$stack/$name.py"
    if ($LASTEXITCODE) { throw "$name failed" }
}
python docs/roadmap/check_design.py
git diff --check
```

To reproduce rather than audit, follow the four replay sections in order.
Use one new disposable lab and leave the project fixtures from experiment
2 in place for experiment 4. The scripts use the existing M3 Git archive,
the same locally packaged system runtime and separate release executables.
They assume the lab filesystem is trusted. Never supply outside programs
or paths to a probe. Run the generated executables only on the benchmark
fixtures. Keep the production checkout and distributed CLI unchanged.

### Remaining evidence before scheduling

- Re-run the promising controls on release-pinned hosts, an idle machine
  and realistic multi-package projects. Pre-register memory and regression
  thresholds before selecting defaults. Collect blocked I/O and allocation
  stacks separately. No direct alternative backend measurements exist yet.
- Keep user input, conformance and diagnostic work independent from backend
  scheduling. Require explicit owner review of interfaces, release assignment,
  proof obligations and implementation steps. Use the [design workflow](../../../../design.md)
  before modifying an active release.
- Compare full diagnostics, types, claims, witnesses, obligations, runtime
  observations and artifacts. Include failures, interrupted builds,
  concurrent publications and cold versus reused state. Run host tests
  and Vibra conformance for any production candidate. No routine change
  here authorizes changing a language check.
