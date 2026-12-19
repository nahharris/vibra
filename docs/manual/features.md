# Feature map

This is a topic-level map of the active repository. A milestone exit is
evidence for its scoped cases, not a claim that every rule in a linked
specification chapter is implemented. For the capabilities of a particular
binary, consult `vibra reference commands` and its checked reference examples.

| Manual topic | Pre-M4 support and limits | Specification | Evidence |
| --- | --- | --- | --- |
| [Values, types and control flow](language.md) | Checked and executed on the interpreter. Includes patterns, generics, interfaces, and immutable collections. Native code runs labelled `U8` calls, omitted `U8` defaults, and field reads of records whose fields are supported. A projected value remains valid after its container is released. | [Source language](../spec/01-source-language.md), [type system](../spec/02-type-system.md) | [M1 coverage audit](../roadmap/v0.0.2/m1/exit.md#coverage-audit), [checked examples](../../crates/vibra-cli/reference/examples), [labelled U8 call](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-labelled-u8), [string field read](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-field-read-str) |
| [Checked integers](language.md) | The interpreter, stepper and Windows native harness return typed results for checked integer arithmetic and shifts at every width. Only signed types have `negChecked`. | [Integer operations](../spec/06-runtime.md#integer-operations) | [Zero divisors](../../conformance/cases/RUNTIME/V2-RUNTIME-checked-zero-all), [shift at the width](../../conformance/cases/RUNTIME/V2-RUNTIME-checked-shift-width), [negative remainder](../../conformance/cases/RUNTIME/V2-RUNTIME-checked-rem-negative) |
| [Wrappers and atoms](language.md) | The native harness preserves nested wrapper identities and widens atom singletons to `Atom`. | [Widening](../spec/02-type-system.md#widening) | [Nested wrappers](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-nested-atom), [atom parameter](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-widen-atom) |
| [Variants and conditional evaluation](language.md) | The native harness runs `if` and `match` and returns variants with supported fields, including recursive lists. A `match` evaluates its subject once and runs the first arm whose wildcard, binding, tuple, record, case or wrapper pattern matches. Literal, constant and list patterns remain outside this slice. | [Evaluation](../spec/06-runtime.md#evaluation), [coverage](../spec/02-type-system.md#coverage) | [Selected branch](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-if-selected-variant), [recursive tree](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-recursive-list), [later arm](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-later-arm), [first arm](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-first-arm), [product arms](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-product-arms) |
| [Module values](language.md) | The first read initializes a shared value once per run. Forward references are allowed. | [Initialization](../spec/06-runtime.md#module-value-initialization) | [Two imports](../../conformance/cases/RUNTIME/V2-RUNTIME-module-value-diamond), [cycle rejection](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-initializer-cycle) |
| [Divergence](language.md#binding-and-branching) | The native harness runs only the selected branch. A call returning `Never` supplies no value to an enclosing binding. Both branches must use supported forms. | [Return and Never](../spec/02-type-system.md#return-and-never) | [Guarded return](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-never-join) |
| [Propagation](language.md) | The native harness unwraps `some` and `ok` and returns `none` or `err` through the enclosing exit guard. The operand, payload and surrounding code must also be supported. | [Try](../spec/02-type-system.md#try) | [Calls and exit guards](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-try-call), [awaited procedures](../../crates/vibra-lower/tests/it/plans.rs) |
| [Interface values](language.md) | The native harness widens a value of a closed type to an interface value type such as `Any` and shows it with the type it holds. A widening inside a generic function and a call through the value remain unavailable. | [Interface values](../spec/02-type-system.md#interface-values) | [A `U8` held as `Any`](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-any-holds-u8), [two held types in a list](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-any-list-held-types) |
| [Contracts and invariants](contracts.md) | Static discharge and rejection for bare guards, explicit consequences for guards with `else`. Native code builds a wrapper, declared tuple or declared record whose bare `where` was proved with no check, and checks one whose `where` has an `else` inside a program. | [Guards](../spec/02-type-system.md#guards) | [M1 contract evidence](../roadmap/v0.0.2/m1/exit.md#contract-evidence), [proved record](../../conformance/cases/CONTRACT/V2-CONTRACT-where-bare-record-proved), [arguments once](../../conformance/cases/CONTRACT/V2-CONTRACT-where-bare-tuple-operands), [fallible construction](../../conformance/cases/CONTRACT/V2-CONTRACT-where-else-products) |
| [Standard library](standard-library.md) | Pure operations and the implemented M2 interfaces. The manifest lists the available modules. | [Types](../spec/02-type-system.md), [effects](../spec/03-effects.md) | [Manifest](../../stdlib/manifest.vibon), [M1](../roadmap/v0.0.2/m1/exit.md), [M2](../roadmap/v0.0.2/m2/exit.md) |
| [Procedures, effects and grants](effects.md) | Plans, written ceilings, required and optional grants, typed denials. Real directory support is Windows-only. | [Effects](../spec/03-effects.md), [runtime](../spec/06-runtime.md) | [M2 exit](../roadmap/v0.0.2/m2/exit.md) |
| [Projects and tests](projects.md) | Library and binary targets, local path dependencies, interpreter execution, pure and fake-world tests. | [Programs and packages](../spec/04-programs-and-packages.md) | [Hello](../../examples/hello), [gate](../../examples/gate), [M2 exit](../roadmap/v0.0.2/m2/exit.md) |
| [Tooling and repair](tooling.md) | Check, format, lint, test, run, eval, query, reference, approval, and transactional editing. Project subcommands and MCP are unavailable. | [Command surface](../spec/05-tooling.md#command-surface) | [Generated command inventory](../reference/README.md#commands), [M3 exit](../roadmap/v0.0.2/m3/exit.md) |
| Native executables | First parity slice planned for M4. General native builds and `vibra build` are unavailable. | [Native execution](../spec/06-runtime.md) | [M4 gate](../roadmap/v0.0.2/m4/README.md) |
| Remote dependencies, networking and concurrency | Outside the pre-M4 implementation. | [Programs and packages](../spec/04-programs-and-packages.md), [effects](../spec/03-effects.md) | [v0.0.2 scope and exclusions](../roadmap/v0.0.2/README.md#scope-and-priorities) |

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
