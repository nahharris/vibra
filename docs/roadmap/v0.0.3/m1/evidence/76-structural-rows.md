# Step 76 — Structural rows

M1 / X3-15 on `m1/76-structural-rows`. Cut from `081fa323`. The
integration tip `b22af74d` was merged as `b8884942`, which is the tested
commit for the full block. The clippy fix after it (`call_items` takes the
walk) changes no behavior; vibra-lower, vibra-ir, fmt and both clippies were
rerun on it. [Guide](../steps/76.md) and [raw logs](76-logs.zip).

## Contract

Spec: [dict keys, equality, and order](../../../../spec/02-type-system.md#dict-keys-equality-and-order).
`Atom`, atom singletons, and tuples and records whose components are `Ordered`
conform structurally; `List`, `Dict` and `Option` implement no `Ordered`. No
rule, diagnostic, schema, ABI, intrinsic row, routine or capability key is
added. The design note is [descriptors](../design/descriptors.md#selection-and-dynamic-dispatch).

- A structural row of `Equatable` or `Ordered` is built for each closed
  atom, atom singleton, tuple or record type in the type table. Its
  `equal` or `compare` entry selects each component's member at the
  component's descriptor and compares left to right; the last component is
  a tail transfer. Default members are inherited bodies, lowered once.
- `Atom.equal` compares spellings with `str.equal`. No row orders atoms, so
  an `Ordered` call where an atom descriptor can reach it, and a dict whose
  key mentions an atom, stay refused (`non-static contract call`,
  `other dict key`).
- Declared rows of the two interfaces are lowered only where a descriptor
  of their key can reach a selection (a fixpoint over reachable bodies),
  and the checker's reachability admits their members on that condition
  (`CheckedProgram::reachable_admitting`). Without this every stdlib row,
  `Char` and `Str` among them, would be lowered.
- A held call that omits a labelled argument fills it from the held row's
  entry, selected at the held descriptor (56-report Q2). A row of a grant
  stays refused.
- A dict whose key names no static `compare` selects `Ordered.compare` at
  the key's descriptor.

## Tests

- vibra-lower `selection`: the closed row of a structural interface;
  inherited `Ordered.greater` at `I32` and `lessOrEqual` at `U8` (one body);
  tuple and record rows; atom equality; `Ordered` at an atom refused; a
  tuple-keyed and a generic-keyed dict.
- vibra-lower `held`: an omitted label takes the default of the held row.
- New case `V2-TYPE-INTERFACE-ordered-structural` (registered in
  `rules.tsv` and matched for stepper and Windows), written from the spec.
- Four conformance tests that named a root then refused now name ones still
  refused (`V2-TYPE-NOMINAL-dict-key-atom`, `V2-TYPE-CONVERT-dict-from-list`).

## Measured cells

A probe of all 183 `pending v0.0.3-m1` cases marked matched on stepper and
native: the interpreter matched 183; the stepper and native code matched the
same 39 and refused 144 for forms other steps own. No wrong answer. The 39
cells moved to `matched`:

V2-CONTRACT-anonymous-else-converts, anonymous-ensures-else,
anonymous-requires-else, anonymous-requires-ok,
constant-construction-err-matched, constant-construction-ok,
else-converts-freely, ensures-else, ensures-else-candidate-bound,
ensures-else-once, ingress-constructor, ingress-conversion,
member-else-copied, member-ensures-pattern, member-guard-pattern,
member-requires-branch, member-requires-open-branch, requires-else-false,
requires-else-skips-ensures, requires-else-true, where-bare-branch,
where-else, where-pattern-infallible; V2-RUNTIME-ensures-else-on-await,
requires-else-on-await, return-await-tail; V2-TYPE-CONTROL-return-never-call;
V2-TYPE-GENERIC-anonymous-bound-converted, -let, -outer, -value;
V2-TYPE-INFER-consequence-open-assoc, consequence-open-result;
V2-TYPE-INTERFACE-default-member, equatable-tuple, labelled-member,
member-bound-renamed, member-value-structural, ordered-defaults.

The named cells that stay pending, with the first refusal:

| Case | Refusal |
| --- | --- |
| `V2-TYPE-CONVERT-dict-from-list`, `-duplicate` | unsupported intrinsic `dict.fromList` (step 41) |
| `V2-TYPE-GENERIC-bounded-type-implementation` | `Expr::Lookup` |
| `V2-TYPE-INTERFACE-assoc-bound-parameter` | unsupported intrinsic `list.next` (step 39) |
| `V2-TYPE-GENERIC-dict-bounded-key` | `Expr::Lookup` |
| `V2-GRANT-dict-key-generic-box` | `assert.equal` of another type `Option(Str)` |
| `V2-TYPE-NOMINAL-dict-key-tuple` | unsupported intrinsic `list.next` |
| `V2-TYPE-NOMINAL-dict-key-atom` | `other dict key` |
| `V2-TYPE-INTERFACE-equatable-str-tuple` | unsupported intrinsic `char.toU32` |
| Str-keyed dict cases of step 35 | `list.next`, `Expr::Lookup`, `assert.equal` |

## Verification

Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb). RUSTFLAGS and
RUSTDOCFLAGS `-D warnings`. Bridge SHA-256:

- System `C34B2C82AB3D466F9A7799CD74929CD9B18615C521080F5CDB0A7AD456A23B30`
- Harness `8E3A41B6AA62D37A719F94C2138B47427DDC9EDD8B9548CF99E375C9984F0B76`

~~~text
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system            exit 0
cargo build ... --features harness --target-dir target/nexus-harness                              exit 0
cargo fmt --all --check                                                                           exit 0 (rerun on the fix)
cargo clippy --workspace --all-targets --all-features -- -D warnings                              exit 0 (rerun on the fix; 101 before it)
cargo clippy ... --target x86_64-unknown-linux-gnu --target-dir target/linux-lint                 exit 0 (rerun on the fix; 101 before it)
cargo doc --workspace --no-deps --all-features                                                    exit 0
cargo test -p vibra-build --all-features                                                          exit 0, 48 + 3 passed
cargo test -p vibra-conformance --all-features differential                                       exit 0, 45 passed
cargo test -p vibra-conformance --all-features coverage                                           exit 0, 32 passed
cargo test -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::  exit 0, 46 passed
cargo test --workspace --all-targets --all-features --no-fail-fast                                exit 0, 4,035 passed, 0 failed, 6 ignored
cargo test -p vibra-lower -p vibra-ir --all-features (on the fix)                                 exit 0, 207 + 148 + 11 + 10 passed
cargo run -p vibra-conformance --bin vibra-conformance -- --root conformance/cases                exit 0
git diff --check origin/v0.0.3/m1...HEAD                                                          exit 0
~~~

Corpus: 1,881 passed, 0 failed, 0 unknown, 0 unavailable. Interpreter 480
matched; stepper 336 matched, 144 unavailable, 0 failed; native 336 matched,
144 unavailable, 0 failed. Pending `v0.0.3-m1` cells went from 183 to 144,
with one new case matched. Native ran on this platform at both quotas.
