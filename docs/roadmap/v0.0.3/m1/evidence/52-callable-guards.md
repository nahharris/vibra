# Step 52 evidence: Callable guards

Step of v0.0.3 M1, [guide 52](../steps/52.md), X3-28. The guards of an
anonymous callable and of a contract member, supplied or inherited, already
lower and run on the stepper and in a linked process. This step adds the
tests that hold them. No lowering, instruction, routine, row or ABI changed.
The eight pending cells the guide names stay pending: each is refused for a
reason outside the guards (below).

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `496feb6b` (unchanged at the final fetch) |
| Branch | `m1/52-callable-guards` |
| Spec sections | 02 Guards (Predicates, Bare guards, Guards with `else`, Guards and callable types) |
| Decisions | the [descriptor design](../design/descriptors.md), Selection and dynamic dispatch (inherited bodies enter the checked function with its guards) |
| Target | `x86_64-pc-windows-msvc`, rustc 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | `ABI_VERSION` 19, untouched |

## What holds the guards

| Behavior | Test |
| --- | --- |
| An anonymous callable's `requires … else` fails: its consequence is the result, once; neither the body nor the `ensures`, which would fail too, runs. It holds: the body's candidate fails the `ensures` and is replaced once. Called by its `let` name and through a function value. | `vibra-lower` `guards::anonymous_entry_failure_skips_the_body_and_a_failing_exit` |
| The same for a contract member that both types supply (`size`) and one both inherit (`area`), under the same declared guards, at a closed receiver, through an interface value and at a bounded type parameter. | `guards::member_guards_run_once_in_supplied_and_inherited_bodies` (24 programs) |
| Every call of a consequence is made in the callee, never in the caller, at an origin whose text is the consequence written in the guard: inside the anonymous callable, or inside the `interface` for every supplied and inherited copy. | both tests above (`consequences_at`) |
| A bare contract `requires` that a dominating branch establishes leaves no code in a supplied or an inherited member: the predicate is called only in the branch. | `guards::a_bare_member_requires_leaves_no_code_in_either_implementation` |
| All of the above in one linked root, at both quotas: the digest of the consequences is exact, and live storage returns to retained after replaced candidates that hold lists. | `vibra-build` `guards::native_guards_return_each_declared_consequence` |

Each stepper program is also held to the interpreter's value, and each run
ends with nothing live but the type nodes it interned (`agrees`). The
entered functions are recorded at each quota and must be equal.

Red checks (logs in `52-logs.zip`): moving the exit candidate's binding in
`lower/emit.rs:body` before the entry guard, so that an entry consequence
returns through the exit guard, fails the two new behavior tests and the
existing `entry_failure_skips_body_and_exit` (`red-entry-through-exit.log`).
A wrong expected digest fails the linked test on its exit status
(`red-native-digest.log`), so the linked process ran.

An implementation cannot supply a member that has a default
(`@type.defaultOverride`), so "override" in the guide is read as a supplied
abstract member beside an inherited default under the same declared guards.

## Why the eight cells stay pending

The focused corpus of the 17 `V2-CONTRACT-anonymous-*`, `-member-*` and
`-where-anonymous-guards-ok` cases (`probe-before.log`) matched 8 on the
stepper and on Windows and left 9 unavailable. Lowering each of the 9 gives
the same refusal: `non-static contract call` at `@std.core` bytes
1398..1425, `Ordered.compare(left right)` in the default body of
`Ordered.greater`. Each of them evaluates `Ordered.greater(… 0i32)` at run
time, in a guard with `else`, in a body, or in a dominating branch. The
call at `I32` reaches the inherited default body, which calls `compare` at
its open `Self`, and `select::structural` excludes `Equatable` and `Ordered`
from selection. The matched cases evaluate no such call: their bare guards
leave no code.

With `Ordered.greater(` replaced by a user `gt` over the static
`Ordered.compare` at `I32`, all 17 lower, and the 8 pending ones agree with
the interpreter on the stepper at both quotas (the probe is not committed).
No cell moved.

## Verification

Tested SHA `e4b4e2c3`, `RUSTFLAGS` and `RUSTDOCFLAGS` `-D warnings`, raw
logs and `results.txt` in `52-logs.zip`. Archive SHA-256: system
`ED384ECA27C235E46FEE8635C0F19375C176EC2BE409827318CB324033E231B1`,
harness `10D14297CBDEFA08698203FA9725CD1DCC3AEF263F590D5E402A8E3D1EA43655`.

| Command | Exit | Count |
| --- | ---: | --- |
| both archive builds | 0 | |
| `cargo test -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test -p vibra-conformance --all-features differential` | 0 | 44 passed |
| `cargo test -p vibra-conformance --all-features coverage` | 0 | 31 passed |
| `cargo test --workspace --all-targets --all-features --no-fail-fast` | 0 | 4,016 passed, 0 failed, 6 ignored, 46 targets |
| corpus runner | 0 | 1,873 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 472 matched; stepper and native 288 matched, 0 pending, 184 unavailable, 0 failed |
| `cargo fmt --all --check` | 0 | |
| host clippy, Linux-target clippy, `cargo doc` | 0 | |
| boundary selection | 0 | 46 passed |

Pending before and after: unchanged; no parity or gap row moved. First
difference: none.