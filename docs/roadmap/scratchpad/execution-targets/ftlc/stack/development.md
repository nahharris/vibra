# A local development executable

[Owner direction P1 and P2](contracts.md) · [Previous experiment](README.md) · [Dev trials](dev.jsonl) · [Analysis costs](analyses.jsonl)

## User stories

1. A programmer wants to test the current sources without changing the
   installed build, including on a failed edit.
2. An editor wants a fast answer that cannot be mistaken for completion
   of checks that have not run.
3. A release builder still needs a reproducible, verified executable,
   evidence and recoverable publication.

## Implementation decisions

**Prototype a separate development path.** It produced identical executable
bytes in all successful pairs and preserved the seven observed refusals.
Both paths use the front-end experiments in #520. The normal build also
overlaps evidence with planning from the previous experiment. No application
language check was disabled. Each arm runs in a fresh process on a fresh
project copy, with the same local Windows pins and release library.

| Median ms, seven pairs after warm-up | Full build | Local | Median paired saving | Wins |
| --- | ---: | ---: | ---: | ---: |
| start | 636.9 | 385.9 | 251.0 ms (39.2%) | 7/7 |
| tree511 | 1,041.2 | 659.1 | 393.2 ms (37.9%) | 7/7 |

The [archive patch](dev_path.py) adds an experimental command token
`lab-dev`. It reuses the ordinary CLI parser and preparation boundary.
It keeps checking, lowering, execution-IR verification, the Cranelift
verifier, toolchain discovery, archive pin and profile checks, image
descriptor verification and post-link input checks. It stops before
assembling provenance, skips computing claims and witnesses for the
manifest, and never selects a generation. No build record, durable
executable, recovery, or claim of release equivalence comes with this path.

The [fixture runner](dev.py) owns a temporary directory, compares the
image hash, runs the program and cleans the directory. It asserts no
publication slot was created. The time covers CLI start through return
of the image digest. Temporary parent creation, program launch, execution
and final cleanup are outside this interval. The control includes normal
output rendering and publication. Timing differences price the whole
choice of output, including that rendering.

The probe's private path parameter, single-invocation globals and small
success message are laboratory conveniences. Failures go through the
existing build envelope. Do not distribute this interface. A product
needs a separate command identity, schema, explicit opt-in, target and
grant selection, bounded output, handle ownership through launch,
no substitution between verification and execution, interruption and
cleanup rules, crash recovery and diagnostics. Reuse the checked linker
implementation through one common routine instead of copying its source
as this disposable experiment does. Keep release publication isolated.
A denied launch must never fall back to an older executable.

### What could be optional?

[Analysis probes](analyses.py) kept the entire checker enabled and priced
its review intervals. The values below are fresh process medians from a
separate series. They are upper bounds on the time inside each interval
that could be recovered in isolation. A removed analysis can also affect
other work and program acceptance.

| Case | Check ms | Contract review ms | Observable result |
| --- | ---: | ---: | --- |
| start | 110.7 | 0.47 | accepted |
| tree511 | 226.3 | 4.70 | accepted |
| 256 constant-return functions | 161.4 | 1.24 | accepted |
| Same functions with provable postconditions | 198.4 | 30.35 | accepted |
| 256 unresolved postconditions | 186.7 | 8.55 | 256 unproved findings |
| False postcondition | 131.9 | 6.91 | refuted |
| Unproved call requirement | 120.8 | 0.58 | unproved |
| Exponential constant guard with an explicit consequence | 2,872.9 | 2,682.99 | reduction limit reached |

The last case expands a repeated predicate until the 10,000,000-reduction
budget. It is deliberately adversarial. It warrants testing bounded editor
feedback. It does not explain the ordinary gap. The effect analysis window
was at most 0.10 ms across these medians. Neither deleting effect checks
nor skipping all contract review looks promising on ordinary programs.

| Proposed feedback | Diagnostic difference | Eligible to run? |
| --- | --- | --- |
| Partial editor result | Mark skipped or interrupted reviews and every dependent result unknown. A deferred check could otherwise hide a refutation, unproved obligation or limit. | No |
| Development execution | Preserve full language diagnostics and runtime admission. No publication-related findings because no publisher runs. | Only the checked current input |
| Normal build | Preserve the existing complete contract and output limits. | Only after existing gates |

The [guard rules](../../../../../spec/02-type-system.md#guards-and-callable-types)
distinguish a bare obligation from a guard with a consequence. Bare
obligations cannot silently become runtime checks. Proving a guard can
also affect generated code and pattern acceptance. Keep incomplete
answers outside the complete check cache. The partial-result contract,
whether any deferred analysis should be requested explicitly and the
public spelling are open under P4.

## Testing decisions

Run in the same disposable archive after [experiment 1](README.md#replay).

```powershell
New-LabVariant dev_path dev
& $py -B "$stack/dev.py"
& $py -B "$stack/analyses.py"
& $py -B "$stack/audit_dev.py"
```

[Audit](audit_dev.py) compares 48 development/build observations and
72 full checks. It includes a nonzero application exit, overlapping
implementations, conflicting conversions, cycles, missing imports,
syntax, signature and type errors. The failure responses match on
the current internal transport. Reruns write to `tmp/runs-dev` and
`tmp/runs-analyses`. Copy both JSONL files alongside the audit and
`audit.py` in a separate folder to recheck them.

Before scheduling, test an existing valid selection across success,
refusal, cancellation, process death, missing SDK and concurrent builds.
Compare canonical observations, audits, capabilities and resource limits
across executors on all three hosts, including changes of profile in the
same workspace. These trials cover synthetic Windows fixtures only.
