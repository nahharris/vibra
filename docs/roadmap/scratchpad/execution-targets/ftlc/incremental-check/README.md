# Declaration-level incremental checking

A checking session lets one check of a thread hand the next what it decided,
declaration by declaration. A check in a session returns what the same check
returns with no session. On `tree511`, a check after a one-literal edit takes
a median of 32.3 ms in a session and 80.5 ms alone.

The code is `crates/vibra-types/src/check/session.rs`; its module
documentation is the full statement of what is reused and why that is sound.

## Using it

```rust
// On the thread that runs the checks, for as long as they should share work:
let session = vibra_types::CheckSession::open();

// Every check of this thread that records no facts now uses the session:
let result = vibra_types::without_facts(|| {
    vibra_types::check_targets(&input, &units, &targets)
});

// What the last check reused:
let report: Option<vibra_types::CheckReuse> = session.last();
```

- `CheckSession::open()` opens a session on the current thread. Dropping it
  ends it. It is not `Send`: the thread that opens it owns it.
- `check_targets`, `check_workspace` and `check_feedback` need no change. A
  check uses the session when it runs under `without_facts`, which is how
  `vibra_workspace::check_snapshot` runs. A check that records facts takes
  nothing from the session and leaves what it holds untouched.
- `CheckSession::last()` answers a `CheckReuse` for the last check:
  `fallback()` (`None` when units were reused, otherwise a `CheckFallback`),
  `resolution_reused()`, `settled_reused()`, `units_reused()`,
  `units_checked()` and `kept()`.
- `CheckSession::forget()` drops the check the session holds.
- Sessions nest. An inner one answers the checks until it is dropped, then
  the outer one goes on with the check it held. Drop them in reverse order.

The session holds one check: its input, sources, parsed documents,
resolution and the checked units of both passes. Its size is bounded by one
workspace.

## What a check reuses

Each pass over the bodies is a sequence of units: the contracts no function
holds, then each function, each module value and each test. A unit reads the
declaration headers, the layout of its pass and the text of its own
declaration. It reads no other body.

A check reuses the units of the session's last check when all of this holds:

1. The graph is the same apart from the bytes of the local modules: package,
   units, kinds, dependencies, module paths and identities, and the whole
   embedded library.
2. Every local module that differs has the same length, parses without a
   diagnostic before and after, differs only inside the bodies of its
   functions and tests, and has the same syntax tree (kind and span of every
   node) outside the bodies that differ.
3. What the headers are read against is the same: the units checked,
   resolution's choices, the prelude, the roles and the library.
4. The declarations read are the same: the count of each kind, the place of
   each body and the provisional layout.

Then only the units whose body holds a differing byte are checked. The
settled pass reuses units only if the settled layout (constants and skipped
standard-library declarations) is also the same.

If, in addition, every differing byte lies in an integer, float, string or
character literal of a body whose tree is unchanged, the check takes the last
check's resolution and does not resolve.

Everything after the two body passes runs on every check: effects analysis,
contract review, written bounds, initializer cycles, expanding
instantiations, the depth bound, assembly of the module set, the facts and
the types document.

Unchanged modules are not parsed again: the session hands their documents to
the next check.

### What a reused unit carries

A unit also hands the program the bound goals, row repeats and row warnings
it finds (each kept once, whoever finds it first) and hands the recording its
checked edges. The session records every one a unit hands over, kept or not,
and hands them over again in the same order when it reuses the unit. So the
goals, their order, the decided diagnostics and the checked edges are those
of a full check.

### Fallbacks

Any other difference is checked whole. `CheckFallback` says which:

| Fallback | The check differs from the last one in |
| --- | --- |
| `Facts` | it records facts |
| `First` | the session held no check |
| `Graph` | the package, a unit, a module's path or identity, or the embedded library |
| `Edit` | a module's length, text outside the bodies, the syntax around a body, or a module that does not parse |
| `Context` | the units checked, a resolution choice, the prelude, a role or the library |
| `Declarations` | the declarations read from the headers |

A whole check replaces what the session holds. The one exception is a check
in which a changed module does not parse: the session keeps the check before
it, so the repair is compared with the text the edit started from
(`kept()` is `false` for that check).

An edit of a module value, a guard, a labelled default, a `where` predicate
or any header is an `Edit` fallback. So is an edit that changes a module's
length or moves the end of a body.

## Tests

`crates/vibra-types/src/check/tests/incremental.rs` has 17 tests. Each checks
a sequence of workspaces alone and then in one session, and compares the
whole `CheckResult` of every step: diagnostics, notes, module set with
origins, types document, tests, obligations, targets and facts (checked
edges and declared records). They also assert what `CheckReuse` reports.

They cover a literal edit, a same-length edit that is no literal, an
unresolved name, edits of length, header and module value, a body whose end
moves, a declaration added and removed (changed indices), an edit that fails
to type and its restore, an edit that does not parse and its restore,
interface members with two implementations, a default member and a generic
caller, an initializer cycle that a body edit creates and removes, bodies
that hand over row repeats and bound goals, a test and the function it
calls, two modules, another graph, other units, a check that records facts,
nested sessions and a binary target.

In test builds with debug assertions, a reused resolution is asserted equal
to a fresh `resolve` of the input.

```powershell
cargo test --offline --locked -p vibra-types --lib incremental
```

## Measurement

`tree511` is `tmp/verified/examples/m2-baseline/tree511/src/app/main.vib`:
57,786 bytes, 511 helpers and an entry. The run makes 40 one-literal edits, each to the
literal of one leaf (there and back, a different leaf every second step), so
each step differs from the one before it in one literal. Every step is
checked alone and then in a session, under `without_facts` and a per-check
`with_source_cache`, with the binary target `@app.main.main`. The run also
compares the whole `CheckResult` of each step between the two.

Release build, Windows 11, other cargo builds running on the machine.
Raw results: [`tree511-run1.csv`](tree511-run1.csv).

| 40 checks after a one-literal edit | alone | in a session |
| --- | --- | --- |
| median | 80.5 ms | 32.3 ms |
| minimum | 69.8 ms | 28.8 ms |
| mean | 81.9 ms | 35.5 ms |
| 90th percentile | 91.1 ms | 45.0 ms |
| maximum | 102.9 ms | 92.9 ms |

Every one of the 40 session checks reused 580 of 581 units, checked 1, and
reused the resolution. The first check of the session is whole: 77.9 ms
against 103.3 ms for the first check alone (both include warm-up).

### Where the time goes

A second run with temporary timers (not in the tree) gave this for one check,
in milliseconds:

| Phase | alone | in a session |
| --- | --- | --- |
| parse | 10.1 (every module) | 5.2 (the edited module) |
| resolve | 8.8 | 0.0 |
| build the program from the headers | 5.7 | 6.1 |
| provisional pass | 11.0 | 0.5 |
| settled pass | 13.9 | 1.7 |
| effects analysis and contract review | 2.5 | 2.0 |
| remaining diagnostics | 1.2 | 1.4 |
| declared records and types entries | 0.9 | 1.4 |
| assemble the module set | 6.5 | 7.0 |
| keep the check in the session | 0.0 | 1.0 |
| facts and types document | 1.4 | 1.5 |

The two body passes and resolution fall from 33.7 ms to 2.2 ms. What remains
is the parse of the edited module, the program built from the headers, and
the assembly of the module set, which run whole on every check.

### Running it

The timing is [`tree511_timing.rs`](tree511_timing.rs), not a file of the
crate: the architecture tests refuse time, file and environment reads in the
crate's sources, test code included. Run it in a disposable copy of the
checkout, so that the real test file is never changed:

```powershell
# In a disposable copy of the checkout:
Get-Content docs\roadmap\scratchpad\execution-targets\ftlc\incremental-check\tree511_timing.rs |
  Add-Content crates\vibra-types\src\check\tests\incremental.rs
$env:VIBRA_TREE511 = "<checkout>\tmp\verified\examples\m2-baseline\tree511\src\app\main.vib"
$env:VIBRA_INCREMENTAL_CSV = "<checkout>\tmp\tree511-run.csv"   # optional; stdout otherwise
$env:VIBRA_INCREMENTAL_ROUNDS = "40"                            # optional; 40 by default
cargo test --release --offline --locked -p vibra-types --lib -- `
  --ignored tree511_one_literal_edits --nocapture --test-threads 1
```

It prints the medians and minima and writes one CSV line per check:
`step,mode,ms,fallback,resolution,checked,reused`.

## Limits

- Only edits that keep a module's length and stay inside the bodies of
  functions and tests reuse units. Any other edit is a whole check.
- Parsing the edited module, building the program from the headers and
  assembling the module set are not incremental.
- A session answers only checks that record no facts.
- `same_graph` and `same_unit` in `session.rs` compare a `ResolveInput` part
  by part through its accessors. A part added to `ResolveInput` or
  `SourceUnit` must be added there.
- `crates/vibra-types/build.rs` compiles `src/check/**` a second time, so the
  session module is built there too.
