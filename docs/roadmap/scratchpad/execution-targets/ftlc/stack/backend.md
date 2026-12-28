# Optimization levels and the cost of replacing Cranelift

[Open choice P5](contracts.md) · [Build trials](variants.jsonl) · [Execution trials](execution.jsonl) · [Audit](audit_backend.py)

## User stories

1. A developer wants to shorten the edit-to-execution loop with a bounded
   memory increase and no change in program behavior.
2. A release engineer needs the exact code generation policy recorded
   and deterministic output on every supported target.
3. A compiler maintainer wants evidence that a replacement can earn back
   the cost of another emitter, ABI implementation and qualification matrix.

## Implementation decisions

**Keep the baseline allocator and verifier. Advance bounded parallel
emission to a qualification experiment.** Separate three decisions.
The product determines whether publication runs. Diagnostic completeness
determines whether a response can authorize execution. A code generation
level determines how the same verified program becomes machine code.
Never let an optimization level silently relax a language or admission rule.

The [prototype](backend.py) changes only the private development path.
It measures Cranelift 0.136.2 with the existing Windows system archive,
MSVC linker and local toolchain pins. Each arm builds a fresh executable.
Five randomized pairs after warm-up, medians in ms, peak compiler
working set in MiB. The large case contains 514 emitted functions.

| tree511 | Emission | CLI wall | Paired wall reduction | Wins | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Current flags | 226.4 | 890.6 | — | — | 54.8 |
| Four workers | 141.5 | 827.5 | 7.1% | 5/5 | 88.0 |
| Single-pass allocation | 144.6 | 845.5 | 8.8% | 4/5 | 55.1 |
| Four workers and single-pass | 91.0 | 826.2 | 13.0% | 4/5 | 55.8 |
| Speed | 284.6 | 974.7 | −6.1% | 2/5 | 54.5 |
| Speed and size | 348.7 | 1,118.4 | −8.5% | 1/5 | 54.7 |
| Cranelift verifier off, diagnostic control | 184.4 | 951.5 | −3.0% | 2/5 | 54.2 |

Emission includes translation and object construction. The worker arm
retains contexts, declares symbols serially, compiles in four chunks for
32 or more functions and commits in original order. Its images matched
serial bytes. The probe can panic on backend failure. Before adoption,
bound in-flight contexts by memory, handle spawn failure, cancel and
report errors in source order, and verify deterministic object bytes and
diagnostics under varied scheduling. Treat the different resident peaks
as observations, not stable memory bounds.

Single-pass increased the object from 1,094,775 to 1,597,151 bytes and
the executable from 2,679,808 to 3,182,080 bytes. Turning off Cranelift's
own verifier retained Vibra's execution-IR verification but removed a check
of the translator's output. It did not reliably improve wall time. Keep
both. These flags never apply to the normal command in the probe.

**Runtime matters.** A separate run compiled the existing million-step
tail loop once per setting and timed fresh native processes in shuffled
order. Serial was 1,001 ms and single-pass 1,254 ms, a paired 25.3%
slowdown. Speed and speed-and-size produced the same image here, yet had
medians of 993 and 978 ms. The two serial-image controls measured 1,001
and 1,002 ms. Neither optimized setting showed a reliable runtime win.
Use longer, diverse application workloads before offering an optimizer.
Timing noise was large in the earlier build series too. The seven-function
spin case never enabled workers, yet its identical-code worker arm
appeared 16.5% faster. Do not read small wall differences as causal.

| Candidate policy, names provisional | Lowering and allocation | Status |
| --- | --- | --- |
| Baseline | Existing verified unoptimized translation with backtracking | Preserve as reference and default |
| Low latency | Same bytes, bounded concurrent function emission above a measured threshold | Qualify next, allow serial fallback under memory pressure |
| Throughput | Selected optimization passes, keep allocator and verification | No promotion until runtime gains repeat |
| Size | Separate objective for deployers, measure full static image and startup | Neither smaller nor faster on tree511 |

A level changing object bytes needs a pinned selector and toolchain record,
generator name/version/settings, object digest, effective target features,
link provenance, cache separation and a reproducibility test per profile.
Keep portable semantic identity tied to the specified language facts. Resolve
the exact profile and identity rules with the owner before changing any
CLI, schema, build pin, or manual. Reject unknown combinations. A
byte-preserving scheduling choice should stay internal once qualified.

## Would a different backend be materially faster?

The median per-observation fraction of wall time spent in the *entire*
emitter was 0.21% for start, 0.79% for the short tail loop, and 25.42%
for tree511. Even deleting that interval, leaving other work unchanged,
would cap the large case at about 1.34×. With parallel compilation that
fraction was 16.45%, or at most 1.20×. With parallel single-pass it was
10.87%. A proposed 10% wall reduction from the parallel baseline needs
roughly 61% of its emission interval eliminated, assuming unchanged work
elsewhere. Different object sizes can also change link, read and launch
costs. No replacement backend was timed. These are conditional bounds.

The opportunity is specific to Vibra. A [step](../../../../../../crates/vibra-codegen/src/function.rs#L223)
dispatches on a resume block, passes a context and slot indices to bridge
routines, checks returned status and exits at transfers. A direct emitter
could specialize these few shapes with fixed registers and outgoing
argument space. It still has to handle every supported kind, branch
fixups, stack alignment, callee saves, object relocations and errors.
Do not bypass the checked program, execution verifier, runtime descriptor
or host bridge. Do not inline private store layout as part of this trial.

| Route | What to reuse | New work or reason to defer |
| --- | --- | --- |
| Handwritten templates with a vendored encoder | Keep the verified step model, descriptor and object builder. First try [Cranelift's x64 assembler](https://docs.rs/cranelift-assembler-x64/latest/cranelift_assembler_x64/) and the existing byte-definition path. | Own register use, resume dispatch, bridge ABI, patching, branch reach and relocation checks. Keeping Cranelift modules for object writing still leaves a dependency. |
| Independent Rust object writer | [object](https://docs.rs/object/latest/object/write/index.html) supports relocatable COFF, ELF and Mach-O. | Replace symbol, relocation and descriptor emission explicitly. Qualify byte layout and link parity again. It supplies no instruction selector. |
| Vendored [AsmJit](https://asmjit.com/) | x86-64 and AArch64 encoders, optional allocation. | Adds C++ build and binding work. The current runtime chapter restricts foreign ABI boundaries. Resolve that constraint before adding bindings. An out-of-process trial must include its transport cost. |
| [QBE](https://c9x.me/compile/) | Smaller optimizing backend with its own IR and C ABI support. | Translate the step IR and prove target/ABI, assembler, object and error compatibility on all three hosts before depending on it. Measure the extra process. |
| [Winch](https://docs.wasmtime.dev/stability-platform-support.html) or a Wasm route | Study baseline compilation techniques. | Winch builds on Cranelift emission. A Wasm adapter would add translation and complicate the existing native ABI. |
| LLVM or generated C | Use as a runtime-quality comparator if throughput becomes an objective. | Add IR or source generation, toolchain pinning and another optimization pipeline. No compile-latency advantage established. |

### Estimated lift and stop conditions

Planning estimates for one experienced compiler engineer, not measurements
or scheduled commitments. Ranges are incremental. Re-estimate after the first
working slice. They assume the bridge ABI is stable and exclude external
review, hosted queue delay, toolchain distribution and long-term maintenance.

1. **Windows spike, 1–2 engineer-weeks.** Build only the step shapes
   required by start, tree511 and the tail loop. Use a pinned encoder,
   existing object writer and existing link. Report unsupported shapes
   explicitly and include fallback rate and cost. Require identical native
   observations, negative cases and a measured end-to-end win.
2. **Windows completeness, another 4–8 weeks.** Cover the 31 entries in
   [GENERATED](../../../../../../crates/vibra-codegen/src/emit.rs), including
   metadata-only entries. Implement frame and relocation validation, all
   continuation paths, limits, deterministic diagnostics, provenance, the
   complete corpus and representative application tests.
3. **Linux x64 and macOS arm64, another 5–10 weeks.** System V, Apple
   AArch64, ELF and Mach-O each impose their own work. Test jump distances,
   relocation ranges, calling conventions, reproducibility and hosted
   native behavior. Share descriptor tests with the reference.
4. **Independent replacement, another 3–6 weeks** if removing Cranelift's
   object machinery as well. Budget separately for alternative vendor
   integration, upgrades and CI. Summed range for this route is 13–26
   engineer-weeks, with substantial uncertainty around arm64 and admission.

Suggested decision gate, open for review. Require at least 10% median
end-to-end improvement over the best qualified Cranelift configuration on
several representative large projects, repeated across machines. Reject
material startup, runtime, code size or memory regressions. Require the
same language observations, deterministic artifacts per backend, reference
parity on every supported executable case and refusal of unsupported IR.
If the first spike misses, prioritize evidence and publication work instead.

## Testing decisions

From the same disposable lab after [experiment 2](development.md).

```powershell
New-LabVariant backend backend
& $py -B "$stack/variants.py"
& $py -B "$stack/execution.py"
& $py -B "$stack/audit_backend.py"
```

[Variants](variants.py) records 133 CLI trials, including warm-ups, a
nonzero exit and a 100,000-step workload. [Execution](execution.py)
records 30 separate process runs. The latter includes process startup
and shutdown. Keep block zero out of both summaries. Check repeated
image hashes, object sizes, exit and stdout/stderr per case, including
serial/parallel equivalence. `backend_ns` times serial define calls or
the parallel compilation window before ordered definition. Compare
`emit` for like boundaries. Rerun files go under `tmp/runs-variants`
and `tmp/runs-execution`. Copy both alongside the two audit scripts
to validate a new run. The internal probe uses experimental switches
and the earlier parallel spike. It is unsuitable for distribution.
