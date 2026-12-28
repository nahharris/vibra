# 8. Reuse local validation when assembling a checked program

The session retains one admitted module set. Reassembly compares the type
table, interfaces, globals, implementations and every function header,
including defaults, guards, slots, origin, binding kind and context. A
difference discards all reuse. Within this environment a structurally
equal expression body can reuse its local validation facts. Revisit
closure owners so their IDs always follow the current traversal. Check
globals, implementations, instantiations, dictionaries and effects again.
Construction and comparison of the new IR still cost time and the previous
set occupies memory until replacement.

## Reproduce

Use the [release setup](../reproduce.md), including the local SDK/MSVC
substitutions. Compare the preceding parser and this development command
with [session.py](session.py), fixture root, unused CSV path and
`edit 120 balanced`. Run [audit.py](audit.py) for medians. The first
pair is a warmup. Exclude block zero. Within each subsequent two-pair group
randomize the first order, then reverse it. Sum the two elapsed times for
each executable before comparing the group. This controls the pronounced
first-versus-second effect. All times below are milliseconds.

| [Full edit through exit](08-local.csv) | Mean before → after | Mean saving | Faster groups |
| --- | ---: | ---: | ---: |
| start | 11.73 → 10.66 | 9.1% | 57/60 |
| tree511 | 30.59 → 28.01 | 8.4% | 60/60 |

On tree511 the new executable won only 60/120 individual pairs. The
median group saving per request was 2.58 ms. These are same-width edits
to one literal, with the same 13 [live vs clean checks](08-local-parity.jsonl)
as step 7. The parent binary predates the checked-slice lint cleanup.

[Real assembly probe](assemble_tree.rs) prepares both programs, reconstructs
their module parts outside the timer and alternates full and incremental
admission in one release process. Each result must equal the independently
prepared set, including flow. Pass the two release rlib paths from the same
build and an unused scratch path.

```powershell
rustc --edition 2024 -O -L dependency=$release/deps --extern vibra_workspace=$workspace --extern vibra_ir=$ir assemble_tree.rs -o measure.exe
./measure.exe $fixtures/tree511 $scratch
```

[Tree admission](08-tree.csv) took 4.33 → 1.42 ms median, 51/51 wins.
The program has 841 functions including the library, one closure and one
changed body. [Synthetic check](assembly.rs) appends to the IR shape tests
in a disposable copy. Run the release integration test with --nocapture
and one test thread. The [512-function example](08-local-assembly.csv)
took 2.60 → 0.65 ms median, 51/51 wins.

## Failed first attempt

Rejecting reuse for any program containing a closure looked promising on
[synthetic IR](08-assembly.csv), but the [initial trial](08-edit.csv)
and [balanced repeat](08-balanced.csv) showed no reliable full-loop gain.
Tree means in the repeat were 32.87 → 32.82 ms, 28/60 groups. The library
closure prevented all reuse. The final version only revisits the closure
owner and functions that actually changed. [Initial parity](08-parity.jsonl)
is retained separately. 149 IR integration tests and 14 library tests
passed on the final variant, including rejection of a newly invalid caller.
