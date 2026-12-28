# 11. Reuse translation for unchanged verified functions

The old machine-code cache built a fresh Cranelift function before looking
it up. The session now checks the entire verified execution function first.
An exact match for the same target and function ID still needs the same
module bindings. Replay routine, operand list and reply shape declarations
in issue order. An earlier edit can shift their IDs. If one differs,
translate normally and use the existing full Cranelift key. The declarations
already replayed are an interned prefix of this translation.

Every request still verifies the program, validates host coverage, walks
the current metadata and writes a fresh object. Listings bypass the cache.
The session stores more data per slot, bounded by the existing 1,024 slots
and new limits on names, blocks, instructions and variable-length operands.
Over-budget inputs use the previous path.

## Results

[Raw backend measurements](profiles/11-backend.csv) on Windows x64.
Time in ms, 60 alternating leaf edits after a warmup. Each image must
match its clean version, which must also match the other binary's bytes.

| Functions in generated tree | Parent emit median | Current | Faster pairs |
| ---: | ---: | ---: | ---: |
| 31 | 1.615 | 1.164 | 59/60 |
| 127 | 3.460 | 1.955 | 60/60 |
| 511 | 10.305 | 4.213 | 60/60 |
| 1023 | 18.646 | 7.311 | 60/60 |

[Full worker requests](11-direct.csv) averaged 50.01 → 49.84 ms for
start and 101.38 → 99.86 ms for tree511. Only 11 and 13 of 24 balanced
groups improved respectively. These are inconclusive. Staging overlaps
compilation. [Tree1023](11-large.csv) averaged 152.73 → 141.90 ms, a 7.1%
saving with 18/20 groups and 28/40 individual pairs faster.

## Reproduce

Use the [previous step's CLI procedure](10-staging.md#reproduce) with
`direct 48 balanced` and `direct 40 balanced tree1023`. For the isolated
comparison, build [backend.rs](backend.rs) separately at each revision
from a disposable copy using the following PowerShell commands with
$pipeline set to this directory. Build both binaries using the same probe.
Run [backend.py](backend.py) with PARENT CURRENT FIXTURES UNUSED.csv.

```powershell
cargo build --release --locked --offline -p vibra-workspace -p vibra-lower -p vibra-exec -p vibra-codegen -p vibra-host
$rel = 'target/release'
rustc --edition 2024 -O -L dependency=$rel/deps --extern vibra_workspace=$rel/libvibra_workspace.rlib --extern vibra_exec=$rel/libvibra_exec.rlib --extern vibra_codegen=$rel/libvibra_codegen.rlib --extern vibra_lower=$rel/libvibra_lower.rlib --extern vibra_host=$rel/libvibra_host.rlib "$pipeline/backend.rs" -o backend.exe
```

The probe pre-lowers two programs and times verification and object
generation separately, with actual origins and a fixed placeholder launch
record. It never executes the probe objects. The installed worker test
and CLI trials use real launch records. Five generator unit tests, 54
integration tests and Clippy passed. The determinism tests exercise
renumbering of routines and lists and compare against the serial listing
path for every supported target.
