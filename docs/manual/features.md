# Feature map

[Associated constants](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-constant-key)
are declared as `let width: U64` on an interface and supplied as
`let width: U64 = 8u64` in an implementation. Read `Octet.Packet.width`
for a plain interface or `Wire.(Encoding U8).width` for an applied one.
Always write the complete interface key, even for a single implementation.

[Anonymous enums](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-anonymous)
use the expected type. Write `let reply: enum {hit: I32 miss: {}} = (.hit 6i32)`
and match `(.hit n)` or `(.miss)`. Reordering anonymous cases and named fields
preserves the type. A leading dot alone cannot supply the missing alternatives.

[Enum cases](../../crates/vibra-types/src/check/tests/bodies.rs) follow their
written payload. For `type Shape = enum {circle: I32 dot: {}}`, construct a
circle with `(Shape.circle 2i32)` and match it with `(Shape.circle radius)`.
Use `(Shape.dot)` in both places. A record supplies labelled slots, while
a tuple or type variable supplies a single positional slot.

The [M4 target grammar](../spec/01-source-language.md#grammar) is under implementation.
On the local implementation branch, record fields, dictionary entries,
pattern fields and call labels use `=` for values. Write `[=]` for an empty
dictionary. See [data decoding](../../crates/vibra-syntax/tests/it/data.rs),
[formatting](../../crates/vibra-fmt/tests/it/data.rs) and
[project loading](../../crates/vibra-workspace/tests/it/project.rs).
Plain imports end at the atom. Only an alias needs `enduse`, as in
`use @std.io as io enduse`. The [import tests](../../crates/vibra-syntax/tests/it/source.rs)
cover adjacent declarations and delimiter errors.

[Callable signatures](../../crates/vibra-syntax/tests/it/callable.rs) put
required arguments before defaulted labels in one vector. For example,
`fn pick {value: I32 fallback: I32 = 0i32} result: I32 do return value endfn`
accepts `(pick 1i32)` and `(pick 1i32 fallback = 2i32)`. Write `{}` for
zero inputs. A [local binding](../../crates/vibra-syntax/tests/it/expr.rs)
ends after the initializer, as in `let x = (pick 1i32)`. A fallback uses
`otherwise … endlet`. Module values require a type and close with `endlet`
only when followed by visibility or documentation clauses.

Write `case pattern when predicate do body endcase` inside `match`.
The optional predicate sees the pattern bindings. A false predicate
continues to the next arm. Include enough unguarded arms to cover every
value. See the [running example](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-guarded/main.vib)
and [incomplete match](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-guarded-partial/case.toml).

Clause words are available as names. For example, `visibility` in
[this function](../../conformance/cases/SRC-DECL/V2-SRC-DECL-section-after-do/input.vib)
is a parameter. The [reserved list](../spec/01-source-language.md#reserved-words)
covers form openers, separators and closers.

Write bare `requires` clauses first. The caller must prove
[each predicate](../../conformance/cases/CONTRACT/V2-CONTRACT-ordered-requires-refuted/case.toml).
Then write entry checks as `requires predicate else result endrequires`.
The first false check returns its result immediately. Later checks, the
body and `ensures` are skipped. The [interpreter tests](../../crates/vibra-types/src/check/tests/bodies.rs)
exercise the same ordering for named functions and lambdas.

For a runtime call, put the callee first inside parentheses. Write
`(I32.add x y)` for addition, `(f)` for a zero-argument call and `f` to
pass the function itself. In `((pick false) 2i32 n = 8i32)` the inner
call chooses a function. The outer call passes one positional argument
and overrides the default for `n`. See the [indirect call case](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-indirect-default/main.vib)
and the [expression tests](../../crates/vibra-syntax/tests/it/expr.rs).
Apply types and match constructors in the same direction. For example,
`(List (Option U8))` is a list of optional bytes, and `(Option.some value = x)`
matches a present value. Associated type choices use `=` in `(Iter Item = U8)`.
The [type tests](../../crates/vibra-syntax/tests/it/types.rs) cover type
operands and ordering. For anonymous callables, pair `lambda` with `endlambda` and
`procLambda` with `endprocLambda`. Reserve `fn` and `proc` for named
declarations. The [callable tests](../../crates/vibra-syntax/tests/it/callable.rs)
exercise both forms and reject mismatched closers. Declaration headers
and arm bodies remain in progress.

Use `if condition do … elseif condition do … else … endif`. The first
true condition selects its body. Only a discarded result can omit `else`.
For a standalone scope, write `block … endblock`. The
[branch order case](../../conformance/cases/SRC-EXPR/V2-SRC-EXPR-elseif-order/main.vib)
exercises overlapping conditions and the final fallback.

Other examples below describe the last integrated CLI. A new spelling is
supported only once its reader, checker, tools and conformance cases land together.

This is a topic-level map of the active repository. A milestone exit is
evidence for its scoped cases, not a claim that every rule in a linked
specification chapter is implemented. For the capabilities of a particular
binary, consult `vibra reference commands` and its checked reference examples.

[Early diagnostic feedback](tooling.md#get-early-diagnostic-feedback)
can defer constant guard evaluation. [CLI cases](../../crates/vibra-cli/tests/it/check.rs)
cover incomplete responses and retained bare guard refutations.

The [local native launcher](tooling.md#run-a-temporary-native-program)
runs a fully checked binary once. Its [installed test](../../crates/vibra-cli/tests/it/installed_build.rs)
checks that the published build survives both valid and invalid edits.

Use `vibra build` for a native executable on Windows x64, Linux x86-64
or macOS arm64. Use `run`, `test` and `eval` without a linker on the
interpreter. The [host table](../roadmap/v0.0.3/m3/evidence/08-qualification.md#host-table)
lists the tools each package expects.

For v0.0.3, [every executable case](../spec/07-diagnostics-and-conformance.md#differential-execution)
must match the same expectation under both `interpreterV2` and `nativeV1`
on each host. The native harness checks execution under controlled inputs.
The [standalone trials](../roadmap/v0.0.3/m3/evidence/07-runtime.md)
check a distributed Windows executable with real process arguments,
streams and files.

| Manual topic | Support and limits | Specification | Evidence |
| --- | --- | --- | --- |
| [Values, types and control flow](language.md) | Checked and executed on the interpreter. Includes patterns, generics, interfaces, and immutable collections. Native code runs [indirect calls with ordered arguments](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-indirect-order), [omitted defaults on callable values](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-indirect-default), field reads of records whose fields are supported, tuple or record destructuring in `let` and in parameter patterns, and `List.length`, `List.append`, `List.concat` and `List.slice`. Native code builds [dictionary literals](../../conformance/cases/RUNTIME/V2-RUNTIME-dict-integer-keys) whose key type has its own `Ordered.compare` and runs `Dict.entries`. Native code supports [constant byte and text defaults](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-library-constant-default), [guard errors](../../conformance/cases/CONTRACT/V2-CONTRACT-library-constant-guard) and [constant byte patterns](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-library-constant-pattern). Native code also supports [packing and unpacking bytes](../../conformance/cases/RUNTIME/V2-RUNTIME-bytes-roundtrip), [equality and concatenation](../../conformance/cases/RUNTIME/V2-RUNTIME-bytes-equal), and [byte lengths and slices](../../conformance/cases/RUNTIME/V2-RUNTIME-bytes-slice). It packs and unpacks text, and runs `Str.length`, `Str.concat`, `Str.slice`, `Str.toUtf8` and `Str.fromUtf8` over Unicode scalars, with [non-BMP scalars](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-str-scalar-boundaries) and [ill-formed UTF-8](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-str-utf8-ill-formed). Atoms are [ordered by their spelling](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-atom-order), so dictionary keys may be atoms. Native code looks up an index of a list, [text](../../conformance/cases/RUNTIME/V2-RUNTIME-lookup-str-scalars) or [bytes](../../conformance/cases/RUNTIME/V2-RUNTIME-lookup-bytes) and a [key of a dictionary](../../conformance/cases/RUNTIME/V2-RUNTIME-lookup-dict-reversed-key); a missing one is `(Option.none)`. Native code steps [lists](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-next-independent), [dictionaries](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-next-dict-entries) and [text, bytes and options](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-next-library) with `Iter.next`, and runs `Iter.map`, `Iter.filter`, `Iter.skip` and `Iter.take` [lazily](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-lazy-adapters). It runs [strict left folds](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-fold-order) and [converts lists of pairs to dictionaries](../../conformance/cases/TYPE-CONVERT/V2-TYPE-CONVERT-dict-from-list-duplicate) with the last value for each key. Native `let … else` supports [nested case and tuple patterns](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-let-else-nested). Native code runs function values, anonymous functions and their captures, and calls through a value, such as a [closure that outlives its generic creator](../../conformance/cases/RUNTIME/V2-RUNTIME-closure-outlives-generic-creator). A projected value, a slice and a concatenation remain valid after their sources are released. A private representation is built and read only in its declaring module; another module may pass the value back unchanged. | [Source language](../spec/01-source-language.md), [type system](../spec/02-type-system.md) | [M1 coverage audit](../roadmap/v0.0.2/m1/exit.md#coverage-audit), [checked examples](../../crates/vibra-cli/reference/examples), [labelled U8 call](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-labelled-u8), [string field read](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-field-read-str), [tuple parameter](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-param-tuple), [nested discard](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-let-nested-discard), [list slice](../../conformance/cases/RUNTIME/V2-RUNTIME-list-slice-bounds), [dictionary entries](../../conformance/cases/RUNTIME/V2-RUNTIME-dict-entries-integer), [private representation](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-representation-private-owner) |
| [Integer conversions](language.md) | The interpreter, stepper and native harness support concrete integer destinations and direct calls that fix the source and destination of a generic conversion. Use `From` when the entire source range fits and `TryFrom` otherwise. | [Conversion](../spec/02-type-system.md#conversion) | [Alternating destinations](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-destination-alternating), [typed failure](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-destination-result), [Widening](../../conformance/cases/TYPE-CONVERT/V2-TYPE-CONVERT-from-integer), [lower bound](../../conformance/cases/TYPE-CONVERT/V2-TYPE-CONVERT-tryfrom-low), [negative to unsigned](../../conformance/cases/TYPE-CONVERT/V2-TYPE-CONVERT-tryfrom-negative) |
| [Floating point](language.md) | The interpreter, stepper and native harness run `add`, `sub`, `mul`, `div`, `neg`, `equal` and `compareTotal` on `F32` and `F64`, and observe a float result, alone or inside a tuple or a list. Division by zero gives an infinity or a NaN and never traps. A NaN is unequal to itself and is observed as one `@nan` whatever its sign and payload. `compareTotal` orders `-0.0` before `0.0`. | [Floating-point operations](../spec/06-runtime.md#floating-point-operations) | [NaN observed](../../conformance/cases/RUNTIME/V2-RUNTIME-float-nan-observed), [zeros ordered](../../conformance/cases/RUNTIME/V2-RUNTIME-float-zero-order), [rounding by width](../../conformance/cases/RUNTIME/V2-RUNTIME-float-round-width), [list of floats](../../conformance/cases/RUNTIME/V2-RUNTIME-float-aggregate) |
| [Number and character conversion](language.md) | The interpreter, stepper and native harness write every integer and float as text with `From` on `Str`, read it back with `(TryFrom Str)`, and convert between a `Char` and its `U32` scalar. A parse answers `invalidFormat` for text outside the grammar and `outOfRange` for well-formed digits outside the type. Every NaN is written `nan`. `Char.fromU32` answers `none` for a surrogate or a value above U+10FFFF. `Char` literals and literal patterns are supported. | [Integer operations](../spec/06-runtime.md#integer-operations), [floating-point operations](../spec/06-runtime.md#floating-point-operations), [character operations](../spec/06-runtime.md#character-sequence-and-dictionary-operations) | [Format before range](../../conformance/cases/TYPE-CONVERT/V2-TYPE-CONVERT-parse-format-before-range), [round trip](../../conformance/cases/TYPE-CONVERT/V2-TYPE-CONVERT-text-round-trip), [special float text](../../conformance/cases/TYPE-CONVERT/V2-TYPE-CONVERT-float-text-special), [scalar bounds](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-char-scalar-bounds) |
| [Checked integers](language.md) | The interpreter, stepper and native harness return typed results for checked integer arithmetic and shifts at every width. Only signed types have `negChecked`. | [Integer operations](../spec/06-runtime.md#integer-operations) | [Zero divisors](../../conformance/cases/RUNTIME/V2-RUNTIME-checked-zero-all), [shift at the width](../../conformance/cases/RUNTIME/V2-RUNTIME-checked-shift-width), [negative remainder](../../conformance/cases/RUNTIME/V2-RUNTIME-checked-rem-negative) |
| [Wrappers and atoms](language.md) | The native harness preserves nested wrapper identities and widens atom singletons to `Atom`. | [Widening](../spec/02-type-system.md#widening) | [Nested wrappers](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-nested-atom), [atom parameter](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-widen-atom) |
| [Variants and conditional evaluation](language.md) | The native harness runs `if` and `match` and returns variants with supported fields, including recursive lists. A `match` evaluates its subject once and runs the first arm whose pattern matches: a wildcard, a binding, a tuple, record, case or wrapper pattern, an integer, `Bool`, `Str` or atom literal, a constant (compared as the pattern of its value), or a list pattern of exactly its length, whose length is tested before any element is read. A `Char` literal pattern compares the scalar, and a packed `Str` or `Bytes` wrapper pattern unpacks the characters or bytes. | [Evaluation](../spec/06-runtime.md#evaluation), [coverage](../spec/02-type-system.md#coverage) | [Selected branch](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-if-selected-variant), [recursive tree](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-recursive-list), [later arm](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-later-arm), [first arm](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-first-arm), [product arms](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-product-arms), [list lengths](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-list-lengths), [64-bit literals](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-int-literal-wide) |
| [Module values](language.md) | The first read initializes a shared value once per run. Forward references are allowed. A closure and a direct caller share that value. | [Initialization](../spec/06-runtime.md#module-value-initialization) | [Two imports](../../conformance/cases/RUNTIME/V2-RUNTIME-module-value-diamond), [closure and direct read](../../conformance/cases/RUNTIME/V2-RUNTIME-module-value-closure), [cycle rejection](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-initializer-cycle) |
| [Divergence](language.md#binding-and-branching) | The native harness runs only the selected branch. A call returning `Never` supplies no value to an enclosing binding. Both branches must use supported forms. | [Return and Never](../spec/02-type-system.md#return-and-never) | [Guarded return](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-never-join) |
| [Propagation](language.md) | The native harness unwraps `some` and `ok` and returns `none` or `err` through the enclosing exit guard. The operand, payload and surrounding code must also be supported. | [Try](../spec/02-type-system.md#try) | [Calls and exit guards](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-try-call), [awaited procedures](../../crates/vibra-lower/tests/it/plans.rs) |
| [Default members](language.md#functions-interfaces-and-iteration) | The native harness runs inherited bodies on generic receivers with declared implementations. It fills omitted labels under the selected member’s types. | [Substitution](../spec/02-type-system.md#substitution) | [Two choices and nested calls](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-default-selected), [omitted label on an abstract member](../../conformance/cases/CONTRACT/V2-CONTRACT-member-requires-open-default) |
| [Interface values](language.md) | The native harness widens a value of a closed type to an interface value type such as `Any` and shows it with the type it holds. A call through the value runs the member of the type it holds, and a result of type `Self` is an interface value of that same type. An inherited default member runs under the held type. A call that omits a labelled argument takes the default of the member it selects. A call of an interface nothing implements is checked and never runs. | [Interface values](../spec/02-type-system.md#interface-values) | [A `U8` held as `Any`](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-any-holds-u8), [two held types in a list](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-any-list-held-types), [two held types behind one interface](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-value-two-held-types), [every `Self` position](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-value-self-map-reboxed), [an interface nothing implements](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-value-nothing-implements), [a plan through a model](../../conformance/cases/RUNTIME/V2-RUNTIME-model-proc-self-reboxed) |
| [Contracts and invariants](contracts.md) | Static discharge and rejection for bare guards, explicit consequences for guards with `else`. Native code builds a wrapper, declared tuple or declared record whose bare `invariant` was proved with no check, and checks one whose `invariant` has an `else` inside a program. | [Guards](../spec/02-type-system.md#guards) | [M1 contract evidence](../roadmap/v0.0.2/m1/exit.md#contract-evidence), [record branch](../../conformance/cases/CONTRACT/V2-CONTRACT-where-bare-record-branch), [tuple branch](../../conformance/cases/CONTRACT/V2-CONTRACT-where-bare-tuple-branch), [proved record](../../conformance/cases/CONTRACT/V2-CONTRACT-where-bare-record-proved), [arguments once](../../conformance/cases/CONTRACT/V2-CONTRACT-where-bare-tuple-operands), [fallible construction](../../conformance/cases/CONTRACT/V2-CONTRACT-where-else-products), [rebuilding extracted parts](../../conformance/cases/CONTRACT/V2-CONTRACT-ingress-reuse) |
| [Standard library](standard-library.md) | Pure operations and the implemented M2 interfaces. The manifest lists the available modules. | [Types](../spec/02-type-system.md), [effects](../spec/03-effects.md) | [Manifest](../../stdlib/manifest.vibon), [M1](../roadmap/v0.0.2/m1/exit.md), [M2](../roadmap/v0.0.2/m2/exit.md) |
| [Procedures, effects and grants](effects.md) | Plans, written ceilings, required and optional grants, typed denials. Native host calls support wall and monotonic clocks and random bytes. The stepper and native harness support directory reads, lists, writes, metadata and grant narrowing. On Windows, [Linux](../roadmap/v0.0.3/m2/evidence/02-linux-process.md) and [macOS](../roadmap/v0.0.3/m2/evidence/03-macos-process.md) native executables read and write text in a real granted directory, are denied a link that leaves it ([evidence](../roadmap/v0.0.3/m2/evidence/06-directory-authority.md)), receive their arguments, copy bytes through the standard streams unchanged, and get the typed `closed` when the reader of their output is gone ([evidence](../roadmap/v0.0.3/m2/evidence/05-process-io.md)). The other directory operations on a real directory are verified on Windows only. The stepper and native harness support repeated awaits of plans stored in products or returned through closures. A call or an `await` in [tail position](../spec/06-runtime.md#tail-calls) replaces its activation on every executor, also as the final value of a branch or an arm, whatever the callee ([awaits](../../conformance/cases/RUNTIME/V2-RUNTIME-tail-await-at-the-end-of-a-branch), [interface member](../../conformance/cases/RUNTIME/V2-RUNTIME-tail-through-interface-member-ten-thousand)). A plan built through an interface value keeps the receiver it was given: one over a sealed grant reads at each await and at no other time, and one over a model runs package code, whose `Self` result is reboxed at each await. They bind an entry parameter that is a record of grants, nested or not, with required and optional leaves. | [Effects](../spec/03-effects.md), [runtime](../spec/06-runtime.md), [targets](../spec/04-programs-and-packages.md#targets) | [Directory probes](../roadmap/v0.0.3/m1/evidence/48-directories.md), [Clock and random probes](../roadmap/v0.0.3/m1/evidence/50-time.md), [M2 exit](../roadmap/v0.0.2/m2/exit.md), [stored plan](../../conformance/cases/RUNTIME/V2-RUNTIME-plan-stored-in-record), [a grant plan awaited twice](../../conformance/cases/RUNTIME/V2-RUNTIME-held-grant-plan-awaited-twice), [a deferred rebox](../../conformance/cases/RUNTIME/V2-RUNTIME-model-proc-self-deferred), [nested leaves](../../conformance/cases/GRANT/V2-GRANT-entry-record-nested), [absent optional leaf](../../conformance/cases/GRANT/V2-GRANT-entry-record-optional-absent) |
| [Observing results](projects.md) | An `interpret` root must return an `Encodable` type. The interpreter, stepper and native harness report hidden callables and plans as observation failures. | [What has no encoding](../spec/06-runtime.md#what-has-no-encoding) | [Static refusal](../../conformance/cases/TOOL/V2-TOOL-interpret-record-refused), [hidden plan](../../conformance/cases/TOOL/V2-TOOL-interpret-hidden-plan), [hidden functions](../../conformance/cases/TOOL/V2-TOOL-interpret-hidden-functions) |
| [Projects and tests](projects.md) | Library and binary targets, local path dependencies, interpreter execution, pure and fake-world tests. Each test has its own [reduction budget](projects.md#write-and-select-tests), including test-world transfers. The stepper and the native harness compare `assert.equal` operands of every encodable type, a generic helper's included, and show a failure with the canonical encoding of both operands. Assertions passed as function values report the call site. | [Programs and packages](../spec/04-programs-and-packages.md), [Assertion operations](../spec/06-runtime.md#assertion-operations) | [Hello](../../examples/hello), [gate](../../examples/gate), [item exhaustion](../../conformance/cases/PROJECT/V2-PROJECT-test-reductions-other-items-run), [test-world fixtures](../../conformance/cases/RUNTIME/V2-RUNTIME-test-world-fixtures), [every value kind](../../conformance/cases/RUNTIME/V2-RUNTIME-assert-equal-kinds), [assertion value](../../conformance/cases/PROJECT/V2-PROJECT-assert-value-open-fail), [M2 exit](../roadmap/v0.0.2/m2/exit.md) |
| [Tooling and repair](tooling.md) | Check, format, lint, test, run, eval, query, reference, approval, and transactional editing. The [formatter](../../crates/vibra-fmt/src/layout.rs) caps indentation at 86 spaces. Select a callable’s parameters and result together with `.signature`. Project subcommands and MCP are unavailable. | [Command surface](../spec/05-tooling.md#command-surface) | [Generated command inventory](../reference/README.md#commands), [M3 exit](../roadmap/v0.0.2/m3/exit.md) |
| [Repeat a local run](tooling.md#run-a-temporary-native-program) | The source-built development companion rechecks edits and reuses identical preparations. Session execution requires a grant-free entry. | [Protocol](../spec/05-tooling.md#local-native-development) | [Edit and recovery](../../crates/vibra-cli/tests/it/installed_build.rs) |
| [Prelinked development runtime](tooling.md#run-a-temporary-native-program) | Opt in with `worker` in a development session on Windows x64 MSVC. Direct PE emission requires the separate source-built package and a grant-free entry. No linker runs per request. | [Runtime](../spec/06-runtime.md#native-execution) | [Installed test](../../crates/vibra-build/worker_test.py) |
| [Install a native build package](getting-started.md#install-a-native-build-package) | The Windows x64, Linux x86-64 and macOS arm64 packages include the CLI, standard library, system archive and its pin. Run `vibra-install --requirements` to see the external tools you need. Installation requires a new destination. | [Build products](../spec/04-programs-and-packages.md#build-products) | [Package checks](../../crates/vibra-build/check_package.py), [Windows repair trial](../roadmap/v0.0.3/m3/evidence/07-runtime.md) |
| [Native executables](projects.md#build-a-native-executable) | `vibra build` produces an executable and manifest for the current Windows x64, Linux x86-64 or macOS arm64 host with matching system tools and a packaged runtime. Cross-compilation is unavailable. See the [reproduction and qualification results](../roadmap/v0.0.3/m3/README.md#step-table) for the tested hosts and pins. | [Build products](../spec/04-programs-and-packages.md#build-products), [build results](../spec/05-tooling.md#build-results) | [One binary](../../conformance/cases/TOOL/V2-TOOL-build-default), [explicit choice](../../conformance/cases/TOOL/V2-TOOL-build-selected), [installed CLI and relocation](../../crates/vibra-cli/tests/it/installed_build.rs), [Windows linker and byte comparison](../roadmap/v0.0.3/m3/evidence/04-reproduction.md#windows-baseline) |
| Remote dependencies, networking and concurrency | Unavailable in v0.0.3. | [Programs and packages](../spec/04-programs-and-packages.md), [effects](../spec/03-effects.md) | [v0.0.2 scope and exclusions](../roadmap/v0.0.2/README.md#scope-and-priorities) |

## Keeping this map current

When a change affects a programmer-facing feature, update its manual topic and
map entry in the same change. Name the supported scope and limitations, link to
the relevant specification and focused conformance case or implementation
evidence, and distinguish a planned gate from one that has exited. Review
examples against the current toolchain. If no evidence supports a claim, mark
it unverified rather than calling it implemented. Update the map when support
is removed or narrowed as well as when it is added.

This is a contributor review rule, not an automatic drift detector. Generated
references describe their own binary; milestone exit records describe the
revision and environment they name. Neither alone proves all behavior on every
platform or future revision.
