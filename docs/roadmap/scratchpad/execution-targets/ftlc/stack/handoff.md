# Research handoff

[GitHub stack](https://github.com/nahharris/vibra/stack/523) · [Standing PR](https://github.com/nahharris/vibra/pull/520) · [Decision ledger](contracts.md)

These are independent review questions in a cumulative experimental
checkout. No production changes, public commands, gate claims or approved
release breakdown. The [M3 archive](../m3/reproduce.md) supplies the shared
controls and probes. Keep its compiler revision fixed when replaying.
All timing series are Windows-only and use the local research pins.

| Review | Principal result | Next decision |
| --- | --- | --- |
| [1. Evidence](README.md) | Scheduling can hide work while retaining the full output. Graph retention added little on top. | Bound concurrency and test failure order before enabling it. |
| [2. Development](development.md) | Temporary execution retained the image and language checks. It omits publication and its guarantees. | Specify who owns the private executable and how launch and cleanup work. |
| [3. Backend](backend.md) | Parallel Cranelift gave identical images. Single-pass traded compilation time for runtime and size. | Try a memory-bounded queue first. Consider a native emitter spike only against that baseline. |
| [4. Feedback](feedback.md) | Skipping constant guard folding hid a real limit diagnostic and helped only the extreme case reliably. | Decide whether incomplete diagnostics deserve a separate editor contract and budget. |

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
