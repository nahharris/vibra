# Incremental native emission

Windows x64, Intel Core Ultra 7 155H, 28 December 2026.
[Earlier probe](../profile/README.md#one-changed-literal) ·
[Redesign](../redesign/README.md#implementation-decisions) ·
[Raw measurements](timings.csv) · [Summary](summary.py)

## A leaf edit

On tree511 an edit saved **76.14 ms** of emission by paired median.
The one-function case had nothing to reuse and cost an extra 0.012 ms.
These are object emission times only. They exclude source capture,
preparation, lowering, execution IR verification, linking and launch.

| Case | Full ms | Empty cache ms | After edit ms | Paired reduction after edit | Edit wins |
| --- | ---: | ---: | ---: | ---: | ---: |
| start | 0.306 | 0.314 | 0.318 | −3.8% | 6/16 |
| tree511 | 92.861 | 94.530 | 17.872 | 81.5% | 16/16 |

The [probe](probe.rs) lowers two versions once. It changes the exit byte
on start and one checked-add literal in helper 511 on tree511. Each block
uses the same version for all three arms and alternates the version between
blocks. The control disables reuse. The fill arm starts empty. The edit
arm first emits the opposite version into a new session outside the timer.
The full and fill arms swap order around the edit. Each call verifies its
input before starting the clock. All objects, including the seeds, were
byte-identical to the corresponding clean reference. The two versions
produced different objects for each fixture.

Each time column is a median excluding block zero. Percentages and savings
are medians of within-block comparisons. Filling the cache won 8/16 pairs
on start and 9/16 on tree511, with paired reductions of −0.4% and 1.0%.
There is no clear first-build gain. The machine was shared with other
builds. This favorable edit preserves numbering and leaves nearly all
functions unchanged. These trials do not measure general hit rates, tail
latency, process startup or time through native exit.

## Reuse boundary

Wrap a synchronous request loop in
`vibra_codegen::with_function_cache(|| ...)`. The session belongs to that
thread. A nested scope starts empty and restores its predecessor on return
or unwind. A plain build outside a session retains nothing. There is no
disk format or cross-binary reuse.

Each call to `emit` requires verified execution IR, checks supported rows
and host coverage, and translates every step in declaration order. The
[cache](../../../../../../crates/vibra-codegen/src/cache.rs) compares the
target, module function ID and entire pre-compilation Cranelift function
at the same position. This includes signatures, control flow, immediates
and external-name bindings. This binary fixes the bridge ABI and all ISA
settings for a target. Introducing selectable flags would require an
expanded key. The position alone never authorizes reuse.

Cranelift verifies and compiles misses. Only a successful compilation and
function definition can populate a slot. A hit reuses that verification,
alignment, bytes and module relocations. The new module resolves each
relocation against its own declarations. Changed import or data IDs cause
misses. If a data ID is unchanged but its contents change, the current
module supplies the new contents. The descriptor, origins and launch
record are emitted afresh. Listings always use the serial compiler.

The [emitter](../../../../../../crates/vibra-codegen/src/emit.rs) keeps the
32-function parallel threshold, batches of 64 and up to four workers. It
skips chunks consisting entirely of hits. A failed worker start leaves
fresh contexts for ordinary module compilation. Results and errors are
committed in source order, including earlier pending work ahead of a
translation error. A failed build cannot return a partial object.

## Retention and checks

One session retains at most 1,024 slots. Each accepts at most 256 CLIF
instructions, 8,192 code bytes and 128 module relocations. Excess work
compiles normally. The translator uses bounded-arity bridge calls, a
dispatch table proportional to block count and external data for arbitrary
operand lists. IR is compared before compilation and cloned only on an
eligible miss. Shorter programs truncate the slot list. A miss replaces the
previous entry. There is no history per edit.

A [separate instrumented run](counts.csv) saw 513 hits on each of 17
tree edits including warm-up. The 514 retained entries held 38,246 CLIF
instructions, 357,608 code bytes and 11,035 relocations. The one start
entry held 28 instructions, 271 or 274 code bytes and eight relocations.
Every start edit missed. The bounds limit retained code to 8 MiB per
session plus IR, relocation records, container and allocator storage.
Counts exclude transient contexts, the object under construction and
other compiler state. They do not measure total heap or peak RSS.

The [integration tests](../../../../../../crates/vibra-codegen/tests/it/determinism.rs)
compare cached objects with serial emission across all three supported
targets, exercising mixed batches, changed data and import numbering,
target changes, edits, restoration, fresh launch bytes and host refusals.
Unit tests check scope, unwinding, thread isolation, capacity and key
comparison. Run `cargo test --release --locked --offline -p vibra-codegen`.
These checks generate objects on one host and do not execute them.

## Reproduction

Use rustc 1.96.1 and the locked dependencies. The measured build used a
disposable archive of `c899d0dbeec5c75f62d2b2bdadcc115ced4c085a` with
this change to `crates/vibra-codegen`. Include `Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml`, `crates`, `docs/spec` and `stdlib`. Set `$d` to the
absolute path of this directory and `$examples` to the generated
`examples/m2-baseline` from the [previous replay](../implementation.md#replay).
Only the start fixture and the tree511 produced by the
[tree generator](../prepare.py) are needed. No SDK substitution, executable
link step or runtime archive is required for the emitted objects.

Run from the disposable source root in PowerShell 7. Use an unused scratch
path. The probe edits only its own copies of the input files.

```powershell
cargo build --locked --offline --release -p vibra-codegen -p vibra-workspace -p vibra-lower -p vibra-host -p vibra-exec
$libs = 'codegen','exec','lower','host','workspace' | ForEach-Object {
    '--extern'
    "vibra_$_=target/release/libvibra_$_.rlib"
}
rustc --edition 2024 -C opt-level=3 -C overflow-checks=yes -L dependency=target/release/deps @libs "$d/probe.rs" -o probe.exe
./probe.exe $examples "$PWD/scratch" > timings.csv
Copy-Item "$d/summary.py" .
python -B summary.py
```

For the separate work-count run, apply [counts.py](counts.py) once in
that disposable root. Rebuild and relink with the same commands, then
run `./probe.exe $examples "$PWD/scratch-counts" 2> counts.csv > $null`.
Each row gives functions, hits, retained entries, CLIF instructions,
code bytes and relocations after an enabled emission. Within each block
the edit arm emits twice, first to seed and then to measure reuse.
Discard the instrumented timing output.
