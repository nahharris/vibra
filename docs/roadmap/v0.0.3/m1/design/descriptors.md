# Type descriptors

The representation of closed type descriptions in native code, for steps
[23](../steps/23.md), [68](../steps/68.md), [24](../steps/24.md),
[25](../steps/25.md), [12](../steps/12.md), [30](../steps/30.md) and
[31](../steps/31.md) of [M1](../README.md#step-table). It applies N15 of the
[Nexus ledger](../../../nexus/decisions.md) and the runtime chapter's
[generic instantiation](../../../../spec/06-runtime.md#generic-instantiation).
Names in backticks that the code does not have yet are proposals. Paths
start at `crates/vibra-<crate>/src/`.

## Decisions

1. A program has one **type table**: a list of nodes, each a form, a head
   and the indices of its components. A node's components precede it, and
   no two nodes are equal, so a type is one index and a cycle cannot be
   written.
2. A **descriptor** is a cell of its own class, `TYPE`, that holds an index
   into the type table of its context. Only the runtime writes that class.
   A descriptor is an ordinary value of a slot: copied, moved, passed and
   captured as any scalar, with no reference count.
3. The table of a context is the program's table followed by the nodes the
   context interns when it instantiates an open node. Two descriptors of one
   context name the same type exactly when their indices are equal.
4. The object carries the table. `VibraProgram` grows from 192 to 224 bytes
   and `ABI_VERSION` goes from 5 to 6. The admission fact `Fact::Types`
   validates the table before any code runs.
5. Type arguments are leading parameters of a function, and captures of a
   function value, a closure and a plan. No transfer, frame layout or
   function header changes.
6. An interface value is an object of two cells: the held value and the
   descriptor of its type. The implementation is selected at each call from
   that descriptor and the call's interface, by matching.
7. The value walk shows a descriptor as a leaf that names its index. The
   frame carries the nodes that the program's table does not hold. The
   runner turns an index into a `vibra_ir::Type` and never reads a name
   from the process.

Step 23 is split. [23](../steps/23.md) lands the table, the object layout
and the admission fact. [68](../steps/68.md) lands the cell class, the
instruction, both executors, the interner of the lowering and the walk's
leaf. 12 and 24 start from 68.

## Theory

Closed types are ground terms over a ranked alphabet of heads. The table is
**hash-consing**: a term graph in topological order with maximal sharing,
where equality of terms is equality of indices. An open type is a term with
variables, instantiation is substitution, and selecting an implementation
is first-order **matching** of a key pattern against a ground term. The
[overlap](../../../../spec/02-type-system.md#overlap) rule makes the match
unique. Passing the terms at run time is intensional type passing; the
alternatives are dictionary passing and monomorphization, both turned down
[below](#alternatives-rejected).

The ground terms one run can build are finite. A generic callable may not
reach itself at a type built around its own parameter
([Generics](../../../../spec/02-type-system.md#generics),
`ir/instantiation.rs`), so the type arguments of every activation come from
a set the program fixes. The interned nodes of a context are therefore
bounded by the program and never by its input.

## The type table

A node is `{form, head, components}`. `head` is a number whose meaning
depends on the form. `components` are indices of earlier nodes.

| Code | Form | Head | Components |
| ---: | --- | --- | --- |
| 0 to 14 | `i8` `i16` `i32` `i64` `u8` `u16` `u32` `u64` `f32` `f64` `char` `atom` `void` `never` `any` | 0 | none |
| 15 | `atomSingleton` | head row | none |
| 16 | `list` | 0 | the element |
| 17 | `tuple` | its component count | the components |
| 18 | `record` | head row | the field types, in canonical name order |
| 19 | `fn` | head row | positional parameters, labelled parameters in canonical label order, then the result |
| 20 | `proc` | head row | as `fn` |
| 21 | `intent` | head row | the result |
| 22 | `declared` | head row | the type arguments, in parameter order |
| 23 | `interface` | head row | positional arguments, then the choices in canonical name order |
| 24 | `param` | its position | none |

The forms are those of `vibra_ir::Type`. `Bool`, `Str`, `Bytes`, `Dict`,
`Option` and `Result` are `declared`, as in the
[canonical type encoding](../../../../spec/06-runtime.md#types). `param` is
the one open form: `Binder`, `Self` and an association slot all become a
position in the type arguments of the activation that instantiates the
node (see [activations](#generic-activations)). A node is **closed** when
no `param` is reachable from it, and its **arity** is one more than the
highest position reachable, or zero.

A **head row** holds what names a type and is not a component:

| Form | The head row holds |
| --- | --- |
| `atomSingleton` | the atom's text |
| `record` | the field names |
| `fn` | the positional count and the label names |
| `proc` | the positional count, the label names and the row's entity references |
| `intent` | the row's entity references |
| `declared` | the entity reference and the argument count |
| `interface` | the entity reference, the positional count and the associated names |

Head rows live in the execution IR (`Program::type_heads`), interned like
nodes: one row per distinct datum. The runtime and the object never see
them. To the runtime a head is an opaque number that two nodes share or do
not. A head row fixes its form and its component count.

Canonical rules, the same in the verifier and at admission:

- every component index is below the index of its node;
- a form without components has none, `list` and `intent` have one, a
  `tuple`'s head is its count, and a scalar form and `list` have head 0;
- two nodes with one head row have one form and one component count;
- no two nodes are equal as `{form, head, components}`;
- a node nests at most 64 levels, the limit of
  [structural types](../../../../spec/02-type-system.md#structural-types);
- a `param` position is below 65 536, the frame bound.

By induction over the indices, two nodes are the same type exactly when
they are the same index. Record fields, labels and choices are in canonical
order, so the rule holds for the types that compare their named parts as
sets.

## Where the table lives

**Execution IR.** `exec/types.rs` holds `TypeRef`, `TypeForm`, `TypeNode`,
`TypeHead` and `TypeInterner`, which builds a table that satisfies the
canonical rules. `Program` gains `types` and `type_heads`, set through
`Program::with_types`. `resolve_type` turns an index into a
`vibra_ir::Type` over any node lookup, with a work list and no recursion.
`exec/text.rs` prints and reads both tables.

**Object.** `VibraProgram` gains two tables after `params`:

| Offset | Size | Field | Meaning |
| --- | --- | --- | --- |
| 192 | 16 | `types` | `VibraType[len @ ptr]`, the nodes in index order |
| 208 | 16 | `type_components` | `u32[len @ ptr]`, the component lists of all nodes, end to end |

`VibraType`, 16 bytes, alignment 4: offset 0, 4, `form`; 4, 4, `head`; 8,
4, `first`, the position of the node's first component in
`type_components`; 12, 4, `count`. A program without a type has two empty
tables. The object holds no head row and no name of a type.

`ABI_VERSION` becomes 6, because the layout of the descriptor changes
(`nexus/lib.rs`: the version "changes with any change to a transfer, a
layout, or a status code"). An object of version 5 is refused at
`Fact::Abi`, before a field of the new layout is read.

**Runtime.** Nexus keeps its own `TypeTable` (`nexus/types.rs`), since it
does not depend on the execution IR (N5). `Context::set_types` installs the
program's nodes once, as `Context::set_origins` installs the origins. The
stepper passes the nodes of its `Program`, and the bridge those it admitted.
The program's nodes are not charged to the memory limit, like the origin
table. A node interned at run time is charged, counts in a counter of its
own (`Stats::type_bytes`), and lives until the context ends.

## Admission

`Fact::Types` follows `Fact::Counts` in `ADMISSION_FACTS`. It holds when:

- both tables are within `MAX_TABLE_LEN` and readable;
- every `form` is one of the codes above;
- the component lists tile `type_components`: the first node starts at 0,
  each node starts where the one before it ends, and the last ends at the
  table's length;
- the canonical rules hold.

A refusal is `@tool.incompatibleArtifact` and names the fact, the node, the
value found and the value wanted, as every fact does. It is made before a
driver is built. `Admitted` then holds the nodes as owned data and the
launcher installs them in the context before the first step.

Cyclic data cannot pass: a cycle needs a component that is not below its
node. Out-of-range data cannot pass: a component, a `first` and a `count`
are each held to their table before anything is read through them.

## Descriptor values

`vibra_ir::arena::class` gains `TYPE` (5). A cell of that class holds a
table index in its low 32 bits. It is a scalar for the store: no reference
count, and a release never follows it.

**The invariant.** Every `TYPE` cell of a context holds an index below the
context's node count, and the node is closed. It holds by construction.
Two methods write the class, `Context::type_descriptor` and
`Context::instantiate`, and both answer an index they checked or interned.
`Inst::Scalar` cannot name the class, since `ScalarClass` has no such
member, and `nexus_scalar` refuses its code.

**Instructions.** Both borrow their operands, never transfer control and
never yield.

| Instruction | Step | Meaning |
| --- | --- | --- |
| `Inst::Type { dst, ty }` | 68 | Writes the descriptor of the closed node `ty` of the program's table. |
| `Inst::Instantiate { dst, ty, args }` | 24 | Writes the descriptor of node `ty` with the descriptor in `args[i]` in the place of each `param` of position `i`. |

`Context::instantiate` walks the nodes below `ty` once, in index order. A
closed node maps to itself, a `param` to its argument, and any other node
to the interned node of its mapped components. The walk uses no host stack.
Its work is charged with `Context::add_charge`. A result that is already a
node of the table, the program's part included, is that node, which is what
gives one type one index. Running out of memory is the host event.

A node interned at run time is charged to the memory limit, 16 bytes and 4
for each component, and is never freed: a descriptor is a scalar, so nothing
counts the cells that name a node. `Stats::type_bytes` is the sum, and it is
part of the live size. The `retained` counter of a frame is what the module
values keep and that sum, so a run still leaks nothing when its live size is
its `retained`. An operand count other than the node's arity, an operand
that is no descriptor and an index past the table are
`@runtime.invalidCheckedProgram`.

The 64-level rule is checked on the program's table, whose types the
checker bounded. A node interned at run time may nest deeper: the table
stores each node's depth, nothing recurses over a node, and an observation
of such a type answers what the interpreter's encoder answers. See the
[first question](#questions-for-the-owner).

**Routines.** `nexus_type(ctx, dst, index)` and
`nexus_instantiate(ctx, dst, index, args, count)`, where `args` crosses as
every operand list does: a pointer to slot indices and a count. The
stepper's arms call the two context methods and list them in `METHODS`.

**Where a class is not known.** The verifier observes nothing of a cell
read from an object or of the answer of a function value, as today. The
runtime checks the class where a descriptor is required
(`Context::instantiate`, the build of an interface value, a member
selection) and records `@runtime.invalidCheckedProgram` otherwise.

## What the verifier guarantees

| Rule | Guarantee | Relied on by |
| --- | --- | --- |
| VT1 | The type table satisfies the canonical rules, and each node agrees with its head row. Checked from bounded state, before any per-function state is allocated. | The generator emits the table as written. `resolve_type` and `Context::instantiate` walk it without a cycle check. |
| VT2 | `Inst::Type` names a node that exists and is closed. | `Context::type_descriptor` on a verified program never traps. |
| VT3 | `Inst::Instantiate` names a node that exists and passes exactly as many operands as its arity. | `Context::instantiate` finds an operand for every position the node mentions, so its result is closed. |
| V4, extended | `ValueClass::Type` is a class of the data-flow analysis. An operand of `Inst::Instantiate` and the second cell of an interface build hold it on every path, and a parameter used as one is held to it at every direct call. A scalar operation, a branch, a switch and an object read refuse it. | The generator passes slots to the two routines without a class test. |
| VI1 | Each row of the implementation table names nodes that exist and are open in no more than its binders, its keys fix every binder, it has the argument and choice count of the interface's first row, its members ascend, and each member's entry exists, takes an environment and takes the operand count every entry of that member takes. Checked from the tables alone, after VT1. | `Context::select` matches a row without a range check, and every entry of a member takes the operands its call passes. |
| VS | `Inst::Select` names an interface that has a row, passes as many argument descriptors as its first row has keys, and names a member every row supplies or a choice the rows have. Its receiver and arguments hold `ValueClass::Type`. | A selection that matches one row writes a value the call can take. No match and two matches remain defects at run time. |
| VK | `Inst::Sealed` reads a slot that holds an object on every path and writes an `I32`. | The generator passes the slot to the routine without a class test. An object that is neither a sealed grant nor an interface value remains a defect at run time. |
| V6 | `dst` is empty where each of these instructions writes it, and each operand is full. | As for every instruction. |

Admission establishes VT1 again for the object, from the bytes, because the
object is what the process trusts, and VI1 as the implementation table fact.
VT2, VT3, VS and VK are properties of code and are established once, before
emission.

## Passing descriptors

### Generic activations

Step 24. A checked function with binders takes one descriptor parameter for
each, before its value parameters. The body of a default member takes them
for the interface's parameters and the member's own, then for `Self`, then
for each associated type in canonical name order: the three maps of the
[substitution](../../../../spec/02-type-system.md#substitution), in the
order of the interpreter's `TypeEnv`. Those positions are the positions of
`param` in every node the body uses.

- A closed type a body needs lowers to `Inst::Type`. A type that is one of
  the activation's arguments is a copy of its descriptor slot. Any other
  type open in them lowers to `Inst::Instantiate` over the frame's
  descriptor slots: the first `arity` of them in order, where the arity of
  a node is one more than the highest position it mentions.
- The operand at checked position `i` is in slot `i` after the descriptors.
- A call of an invariant's predicate passes the arguments of the type that
  is built.
- A direct call evaluates its operands, then the descriptor of each type
  argument, and passes the descriptors first. A missing one is the arity
  violation of V4, and a value in its place is the class violation.
- A tail call passes them the same way. The frame is replaced, so the
  callee's type arguments replace the caller's with no rule of its own, and
  a loop of tail calls keeps a constant frame.
- A module value's initializer is closed and takes none.

A value carries no type: a construction at an instantiated type builds the
same object as at any other. The exceptions are the values below, which
hold descriptors because the specification says they keep them.

### Function values, closures and plans

Step 25. All three keep descriptors as captures, so the function object
keeps its header `[function][slots][params][captures…]`.

Capture `i` is cell `FUNCTION_HEADER + i` of the object, and the
environment of a body is the slot after its parameters. A call through a
value, tail or not, holds the header to the program (step 29): the function
takes an environment, and `slots` and `params` are the ones the stepper's
program or the bridge's image gives it; the arity is that of the call, and
every operand is a slot of the frame. Anything else is the trap of a
toolchain defect that takes nothing. Only then does the callee take its
reference to the value, so a tail transfer keeps the captures and
descriptors of a value its outgoing frame alone held. From step 28 the
first `labels` captures are zero-argument functions in canonical label order.
Each holds the creator's descriptors. Ordinary value captures start at
`FUNCTION_HEADER + labels`, followed by the body's descriptors.

- **A module function as a value.** One wrapper body exists for each module
  function used as a value. It takes the function's operands and an
  environment, reads the descriptors from the environment and tail-calls
  the function with them in front. The value captures the descriptor of
  each type argument of the use: closed ones are `Inst::Type`, and ones
  open in the activation that names the function are instantiated there.
- **A closure.** Its body is lowered under its creator's positions. The
  closure captures the creator's descriptors after its value captures, so
  the descriptor at position `p` is cell `FUNCTION_HEADER + labels + captures + p`.
  The body reads one from the environment where it needs it, and reads the
  ones a node mentions before it instantiates. A closure made in a closure
  passes on the descriptors of the first creator the same way.
- **A plan.** `Inst::Plan` captures the operands in parameter order, and the
  descriptors are the leading parameters, so each `await` passes them
  again. A plan over a generic procedure does this from step 24, since its
  captures are the operands of a call.
- **A plan over a procedure value.** `Inst::Plan` names a direct function,
  so the plan is over a body that exists once for each arity: it takes the
  value and the operands, and tail-calls the value with them. The plan
  captures the value first, so each `await` calls it again.
- **A call through a value.** The callee is evaluated once, before the
  operands, into a slot the call borrows and the caller drops when the call
  returns. In tail position the transfer takes the value with it.
- **A nonliteral default on a direct call** is evaluated in the caller's
  frame, at the type arguments of the call: a type of the callee's
  positions is instantiated with them. A default that names a generic
  function, or that is an anonymous callable, so captures descriptors the
  caller built.
- **An omitted label on a call through a value** uses the corresponding
  function in the held environment. After the written operands finish,
  the caller invokes just the omitted defaults in canonical label order
  and transfers the complete argument vector in parameter order. A
  procedure application fills the vector before creating the plan.

- **A generic anonymous callable.** Step 26. The checked IR has no generic
  closure: the checker replaces the callable's own type parameters by the
  type arguments of each use, so a use is a closure written in the
  positions of its creator alone. Each use has a body of its own, which
  takes the operands and no descriptor. The creator's descriptors are its
  captures, as for any closure, and a type argument of the use is a type of
  the body: `Inst::Type` when it is closed, and the capture or an
  instantiation over the captures when it is open in the creator. The two
  substitutions therefore never share a position.

The bodies of closures, wrappers, defaults and plans over values are numbered after
every function and module value of the program, in the order the lowering
first needs them.

### Interface values

Step 12. `vibra_ir::arena::kind` gains `INTERFACE` (12) and `ObjectKind`
gains `Interface`: two cells, the held value and the descriptor of the held
type. Widening lowers to the descriptor of the operand's type, by
`Inst::Type` or `Inst::Instantiate`, then the build. V4 holds the build to
two cells with a descriptor second.

The object holds no selected implementation. The checked selection evidence
of a widening is the pair of the held type and the interface the value's
type names, and the implementation follows from it: keys do not overlap, so
one closed key selects at most one implementation, at the widening and at
every later call alike. The interpreter keeps the same pair (`Held` in
`interp/value.rs`) and selects at the call (`Machine::dispatch`).

A grant already has an interface value type and is never widened. A value
of such a type is therefore an interface object or the sealed grant itself,
which has no descriptor, as in the interpreter (`Machine::sealed`). The
object kind tells the two apart.

### Selection and dynamic dispatch

Steps 30 and 31 own the instruction. This note fixes what it reads.

- The program carries an **implementation table**: for each implementation
  its interface, its key as nodes open in the implementation's binders, its
  choices as such nodes, and its member functions. 30 adds it with its
  verification rule and its admission fact.
- Selection takes the descriptor of the receiver and those of the
  interface's positional arguments and matches them against the keys.
- A type that only an implementation's choice gives is the instantiated
  choice of the selected row.
- The selection instruction writes one part of the selected row: a member
  (a function value over the row's entry for it, which holds the descriptor
  of each binder the match bound) or a choice (its node instantiated over
  those binders). Step 30 lowers it for a call on a receiver open in a type
  parameter. The entry of a row reads the binders its key fixes from its
  environment. It fixes each other binder of the implementation, one a
  label of a bound names, by selecting that choice from the row of the
  bound. A row's binders in the table are those its key fixes, in order.
- For a destination call (32), the receiver descriptor is the type at
  the checked result's `Self` positions. For `TryFrom` that is the success
  type inside `Result`. The source is the positional key. The error type
  comes from the chosen implementation and never participates in selection.
  For a single abstract destination member, entry reachability first walks
  all candidates. If every entry into its caller is direct and fixes the
  key, a second walk uses the union of those targets. Escaped functions,
  unresolved keys and calls in closures retain the conservative set.
  The member table omits unreachable bodies. A selection of an associated
  choice can need other keys, so it has a separate table number in this
  case. Every activation still executes the same selection instruction.
- For an inherited body (33), the entry builds the interface arguments,
  receiver and choices over the completed row binders. It passes the
  interface arguments, the member's own arguments, the receiver and the
  choices in UTF-8 name order before the operands. A supplied body takes
  the row binders followed by the member's own arguments instead. Both
  transfers enter the checked function with its guards.
- A selected call fills each omitted label in canonical order after written
  operands. A separate entry under the same selection key passes the same
  descriptors and no value operands to the label's checked constant.
  Applying a selected procedure saves the selected function and completed
  arguments in a plan. Awaiting it again reuses those arguments.
- A call through an interface value (31) is lowered in the frame of its
  caller. It reads the held value and the held descriptor from the object,
  selects the member with that descriptor and the interface of the call's
  static type, and calls the selected value with the held value in the
  receiver slot.
- The result is reboxed along its `Self` map: `Self` alone, and `Self` in
  a tuple, a record, an `Option`, a `Result` and a `List`, each becomes a
  new interface value built with a copy of the same descriptor. Reboxing is
  work after the member returns, so a call whose result has a `Self`
  position is never a tail transfer. A call whose result has none is one
  where it stands in tail position.
- A `proc` member gives a plan (56). The member is selected where the plan
  is built, so evidence that matches no row traps there, before any
  invocation, and the plan keeps the selected value, the held value in the
  receiver slot and the other operands. Each `await` is a new invocation
  of that member over the same receiver. The plan's body applies the
  selected value to them: in tail position where the result has no `Self`
  position, so an `await` of the plan in tail position replaces its
  activation with the member's. Where the result has one, the plan also
  captures the descriptor, and its body calls the value, which is no tail
  call, and reboxes the result after it returns; the `await` itself may
  still be in tail position, since the reboxing belongs to the plan's body.
- On the sealed edge the plan is built over the host member itself, with
  the grant as its receiver, so only its await submits to the broker. A
  plan over a model runs package code and performs no host event.
- A sealed grant has an interface value type and holds no descriptor. Where
  the interface binds a member for grants, the call first tests the kind of
  its receiver with `Inst::Sealed`, which writes `1` for a sealed grant and
  `0` for an interface value. A grant enters the host member of its
  interface, with no descriptor and no reboxing. Where no widening to the
  interface is reachable the receiver is always a grant and the call is
  static. Where the interface binds no member for grants the receiver is
  always an interface value and nothing is tested.
- A default member is selected through an interface value as on an open
  receiver: the entry of the held type's row enters the inherited body.
- A call through an interface value that omits a labelled argument fills
  it from the held row (76): the selection of the label's entry reads the
  held descriptor, as the member's does. A row of a grant has no descriptor
  to select from, so on the grant's side the label takes the default the
  interface binds. An implementation's default equals the contract's
  ([02](../../../../spec/02-type-system.md#implementations)), so both sides
  give one value.
- A call of an interface nothing implements never runs: no type meets the
  bound and no value is held. It lowers to its written operands and a trap,
  and evaluates no omitted default (82). An interface with a host-bound
  member is not one, since its value can be a sealed grant.
- `non-static contract call` is a refusal of constructed IR alone. An `impl`
  declares no parameters of its own, so its key names every binder and each
  entry can construct its activation.
- `Equatable` and `Ordered` have a **structural row** for each closed
  type the program instantiates them at structurally (76): an atom, an atom
  singleton, a tuple and a record, each a node of the type table. Its key
  is the shape over one binder per component. Its `equal` or `compare`
  entry reads each component's descriptor from its environment and selects
  the member at it, then compares the components left to right, in
  canonical field order for a record, and answers at the first that is not
  equal; the last is a tail transfer. The default members of the interface
  are inherited bodies, lowered once, as for a declared row. `Atom`'s
  `equal` compares the spellings with `str.equal`. Its `compare` (36)
  reads both spellings as lists of scalars with `str.toChars` and walks
  them in a loop: the first differing scalar decides, else the shorter is
  `less`. Scalar order is the order of their UTF-8 encodings, so this is
  the spec's order by the UTF-8 bytes of the spelling. `List`,
  `Option` and `Dict` implement neither interface
  ([spec](../../../../spec/02-type-system.md#dict-keys-equality-and-order)),
  so they have no row.
- The stdlib declares rows of both interfaces for types whose members the
  slice cannot lower (`Char`, `Str`). A declared row of either is lowered
  only where a descriptor of its receiver, and of each of its interface's
  arguments, can reach a selection: the lowering walks the reachable bodies
  for the types they write as descriptors, takes the rows whose key those
  types match, adds the types those rows mention, and repeats until no
  row is added. The checker's reachability admits such a row's members on
  the same condition (`CheckedProgram::reachable_admitting`).
- A dict whose key type names no `Ordered` function statically compares
  its keys with the member a selection of `Ordered.compare` at the key's
  descriptor gives.

## The value walk

The structural tree of the
[harness protocol](../README.md#harness-roots-and-private-observation)
gains two shapes.

- **A descriptor leaf** names the index of a `TYPE` cell. 68 adds it.
- **An interface node** holds the tree of the held value and the leaf of
  its descriptor. 12 adds it.

An index below the program's node count names a node the runner already
has. For any other index the walk gives the node, and every node it
reaches that the program does not hold, in index order. In a frame they are
a list beside the tree, inside the payload. The stepper's runner reads them
from the context.

The runner resolves a leaf with `resolve_type` over the program's nodes and
the frame's, with the head rows of the `Program` it lowered. Converting an
interface node at a checked interface value type gives
`vibra_ir::Value::Interface` with the resolved held type and the held tree
converted at that type. The encoder the interpreter uses then writes
`held` as the [values](../../../../spec/06-runtime.md#values) section
requires. These are failures of the harness: an index that neither table
holds, a node that breaks a canonical rule, an open node, and a descriptor
leaf anywhere but in an interface node.

The lowering of an expression root interns the root's checked result type
and answers its index beside the program. The runner resolves that index
and requires the checked type before it converts a tree. The checked type
stays the type a value is rendered at; the comparison only holds the table
to it, on every `interpret` case, before any form of the language uses a
descriptor.

An index is internal. It appears in the private frame and never in
`@value.v2`, an audit projection or a snapshot.

`assert.equal` compares two interface values in the process by the index
of their descriptors and by their held values, kind by kind. One type has
one index, so that is the equality of the two encodings.

## Alternatives rejected

| Alternative | Why not |
| --- | --- |
| Descriptors as store objects with reference counts | Every pass of a type argument would touch a count, and a tail loop would allocate. Identity would need a table anyway. The closed list of [value kinds](../../../../spec/06-runtime.md#value-arena) would gain a kind that is no value of the language. |
| A descriptor as an `I32` cell | The runtime could only range-check it, and an integer could stand where a type is required. The class makes every `TYPE` cell valid by construction. |
| No table in the object: build every descriptor through routine calls | Nothing would be admitted, a closed type would cost a lookup at each use, the keys of the implementation table would have no home, and the runner could not name a type by index. |
| The table inside the launch record field | That field is startup data of the host crate, and a harness root already uses it. A type table is program structure, like `functions`. |
| A selected implementation stored in the interface value | A second statement of what the descriptor and the interface already fix. The two could disagree, and reboxing would copy both. |
| Dictionary passing (one witness value per bound) | A second kind of evidence value, with its own captures and its own verification, for what matching answers from the descriptor. The interpreter passes types alone, and N15 ports that choice. |
| Monomorphization | N15: an optimization to measure later. It also changes how the lowering names a function, which every later step would inherit. |
| Enumerating every instantiation at lowering | The same code runs under many argument lists, so a substitution still needs a run-time lookup. The analysis would duplicate the checker's instantiation graph in the lowering. |
| Names (paths, identities, field names) in the object | The process compares and never prints a type. The runner lowered the program it launches and holds the head rows. The descriptor carries no identity field (N32). |

## Test vectors

Written from the type chapter and the canonical type encoding, never from
an executor's output.

**Identity (23).** With `TypeInterner`:

- `List(I32)` twice is one index. `List(I32)` and `List(I64)` differ.
- `{a: U8 b: Str}` and `{b: Str a: U8}` are one index.
- `Option(I32)` and `Option(U8)` differ. `Iter(Item: U8)` and
  `Iter(Item: Str)` differ.
- `Fn({I32} I32)` and `Proc({I32} I32)` with an empty row differ. Two
  `Intent(Void …)` with different rows differ.
- `@a` and `@b` as singleton types differ. `{}` and `{{}}` differ.
- `{List(I32) List(I32)}` adds three nodes to an empty table.
- Every type above resolves to the `vibra_ir::Type` it came from.

**Rejections (23).** Each is refused by the verifier on a `Program` and by
`Fact::Types` on the bytes of a built object, with nothing run:

- a node whose component is itself, and one whose component follows it;
- a component past the table;
- two equal nodes;
- `list` with two components, a `tuple` whose head is not its count, a
  scalar with a head, one head row at two counts;
- a chain of 65 nested `list` nodes;
- at admission only: an unknown form code, a `first` that leaves a gap, one
  that overlaps, a count past `type_components`, a null address with a
  nonzero length, a length above `MAX_TABLE_LEN`, and an object of ABI 5.

**Descriptor values (68).**

- A hand-built root returns a tuple of the descriptors of `I32`,
  `List(I32)` and `List(I32)`. On the stepper and in a linked process the
  tree has three leaves, the last two with one index, and each resolves to
  its type.
- `Inst::Type` over a missing node and over an open node is refused by VT2.
- A descriptor as an operand of a scalar operation, a branch and an object
  read is refused by V4.
- A hand-built call of `Context::type_descriptor` past the table, and of
  `nexus_scalar` with class 5, records the defect trap.
- For every `interpret` case the lowering accepts, the interned result type
  of the root resolves to the checked result type. With one head row
  swapped the comparison fails.

**Instantiation (24).**

- `List(param 0)` at `I32` is the index of the program's `List(I32)`.
- At a type the program does not hold it is a new index, and the same index
  the second time.
- A closed node instantiates to itself with no operand.
- A limit one node short gives the host event, and the frame is intact.
- A generic identity called at `I32` and at `Str`, a nested generic
  container, and a tail loop that changes its type argument at each
  transfer in a constant frame.
- A direct call with a descriptor missing, and one with a value in its
  place, are refused by V4.

**Captures (25).** A function value of a generic function at `U8`, a
closure that outlives its generic creator and instantiates with the
creator's argument, and a plan awaited twice that instantiates each time.

**Generic callables (26).** One generic anonymous callable used at two
types; one made in a generic function and used at a closed type, at the
creator's parameter and at a type built around it, the creator run at two
types; two callables that each declare `T`, one using the other; a type
argument only the expected type fixes, and an application that fixes none.

**Interface values (12).** The `U8` 200 widened to `Any` encodes as
`{kind: @interface held: {format: @value.v2 typeInfo: @u8 value: 200u8}}`.
A list of two interface values with different held types. A build with one
cell, and one with a scalar second, are refused. A frame whose interface
node names an index no table holds fails the harness.

**Dynamic held types (24 with 12).** A generic function that widens its
operand to `Any`: the frame carries the interned node, and the encoding
names the instantiated type.

## Questions for the owner

Recorded with recommendations in the report of this design. None blocks 23
or 68.

1. A closed type that only instantiation makes deeper than 64 levels.
2. Whether the admission clause of the runtime chapter names the type
   table.
3. Whether the closed list of value kinds names the interface value.
