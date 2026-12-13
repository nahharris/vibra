# v0.0.2 M4: specification questions

Each question is a place where the specification is silent, says two things,
or decides an observable behaviour of the native slice by a sentence that can
be read two ways, and each place where the specification, the
[Nexus plan](../../nexus/plan-v0.0.2.md), pull request 415, and the tree
differ. A step guide never settles one by choosing.

Every question is ruled but [Q26](#q26-the-sources-a-build-lists), which
is open for Hannah. An entry carries a **Ruling** and names who ruled it: Hannah, for language design, the security model, and the shape of a
published format or command surface (Q1 to Q8); the integrator, for the rest
(Q9 to Q25). The rows under **Depends** name the steps that rest on the
ruling, and the [architecture](architecture.md) and the step guides are
written against the rulings. Step [01](steps/01-spec-batch.md) writes into
chapters 04 to 07 the sentence each question names under **Text**; a
question with no **Text** changes no chapter.

Chapters: [02 types](../../../spec/02-type-system.md),
[03 effects](../../../spec/03-effects.md),
[04 programs](../../../spec/04-programs-and-packages.md),
[05 tooling](../../../spec/05-tooling.md),
[06 runtime](../../../spec/06-runtime.md),
[07 diagnostics](../../../spec/07-diagnostics-and-conformance.md).

## Ruled by Hannah

These eight are language design, the security model, or the shape of a
published format.

| Question | Ruling, in one line |
| --- | --- |
| [Q1](#q1-what-agree-compares) | The three executors agree when their `@targetRun.v2` documents under one fake world are equal as decoded values, a failure's `message` aside, as chapter 06 already rules; nothing else is excused. |
| [Q2](#q2-where-a-built-executables-grants-come-from) | Only from the approved recipes the build embedded; no argument, variable, or file selects a recipe, a world, or a limit. |
| [Q3](#q3-the-portable-semantic-inputs) | `@buildIdentity.v2` loses `triple`: the semantic identity does not see the target; `@build.v2` keeps it. |
| [Q4](#q4-the-second-crate-with-unsafe-code) | The sentence of chapter 06 names two reviewed places: the bridge and the file-scope adapter. |
| [Q5](#q5-the-parity-inventory-and-the-gap-inventory) | Two checked-in tables under `conformance/`, each bound by a test to the code's own lists. |
| [Q6](#q6-what-a-built-executable-writes-for-its-own-endings) | One line on standard error: the code, the message, and the location when one is known; nothing on standard output. |
| [Q7](#q7-the-harness-observation) | The harness writes one `@targetRun.v2` document and no second format. |
| [Q8](#q8-what-admission-checks-and-where-the-facts-are-carried) | The descriptor carries each fact chapter 06 lists, checked in one order; a mismatch is `@tool.incompatibleArtifact` and a provider with no driver is `@tool.unavailable`, both status 1004, before startup. |

## Agreement

### Q1. What "agree" compares

- **Anchor.** [06 Semantic reference](../../../spec/06-runtime.md#semantic-reference),
  "Agreement"; [07 Differential execution](../../../spec/07-diagnostics-and-conformance.md#differential-execution);
  [M4 exit evidence](README.md#exit-evidence).
- **Question.** The exit asks that the interpreter, the stepper, and the
  linked executable "agree on result, exit code, and audit trace". Chapter
  07 lists what a comparison covers ("canonical values, exit codes, typed
  errors, assertion outcomes, trap codes and origins, startup results, and
  the ordered audit events") and names no document, no encoding, and no
  field that may differ. A trace holds `drivers[].version`, the release of
  the toolchain; a run holds standard output and standard error; the
  interpreter reports a command result, and an executable an exit status.
- **Document.** The expectation of the M2 run case
  V2-RUNTIME-run-reads-note: one `@targetRun.v2` record with `result`,
  `applicationCode`, `stdout`, `stderr`, `startup`, `trap`, and
  `auditTrace`.
- **Ruling (Hannah).** The compared object is the `@targetRun.v2`
  document of chapter 07, which already holds every part chapter 07 lists
  for a run. Each executor runs the case in its own fresh fake world and
  produces that document; two executors agree when their documents are
  equal as decoded values once the `message` of each `failure` record is
  projected away. That is the rule chapter 06 states for a failure
  ("`message` is text for a person, not part of the contract, and
  conformance compares the record by its fields and its `code` only") and
  the comparison the conformance runner makes of a `targetRun` expectation;
  the differential harness calls the runner's function, so there is one
  comparison. Nothing else is excused: `drivers` is `@hostWorld.v2` at the
  toolchain's release on all three, the origins are span records, and the
  ordinals are fixed by evaluation order. The expectation is the one the
  case already has, written from the specification; the stepper and the
  executable are compared with it and never with each other's output. What
  an executor measures of itself (yields, peak frames, live bytes) is not
  part of the document and is never compared across executors. The exit
  status of a process is compared by [Q9](#q9-the-exit-status-of-each-ending).
- **Theory.** Agreement of executors is equality of observations under an
  observation function chosen once (trace equivalence; a simulation
  argument needs the observable alphabet fixed before the relation is
  stated). Equality of decoded values is equality in the value model the
  canonical form represents, and the one projection is of a field the
  specification places outside the contract, so the relation has no
  exception of its own.
- **Alternative.** Equality of the canonical bytes, which this entry first
  recommended. It contradicts the sentence of chapter 06 quoted above: the
  expectation of V2-RUNTIME-run-required-refused holds a `message` no
  executor writes, and an expectation file is not laid out canonically.
- **Text.** 07 Differential execution: "For a `workspaceRun` case the
  compared observation is the `@targetRun.v2` document, and executors agree
  when the documents are equal as decoded values, the `message` of a
  `failure` aside."
- **Depends.** Steps [03](steps/03-launch-seam.md),
  [04](steps/04-harness-seam.md), [23](steps/23-launcher.md),
  [30](steps/30-stepper-executor.md), [31](steps/31-native-executor.md),
  [36](steps/36-agreement-registration.md).

### Q7. The harness observation

- **Anchor.** [06 Native execution](../../../spec/06-runtime.md#native-execution),
  "Profiles"; [06 Host world](../../../spec/06-runtime.md#host-world);
  [Nexus decisions](../../nexus/decisions.md) N18, N47, N54.
- **Question.** "A separate test archive may provide a harness profile, with
  deterministic worlds and a versioned observation document." No chapter
  defines that document. The bridge of the tree writes an unversioned record
  of its own (an outcome, an audit list in the retired trace format,
  counters, and a structural dump of the value), and N54 plans an untyped
  dump that the conformance runner types.
- **Ruling (Hannah).** The harness writes exactly one `@targetRun.v2`
  document to standard output, the one [Q1](#q1-what-agree-compares)
  compares, encoded by the same writer `vibra run` uses, and nothing else on
  that stream. Its version is the `format` field. The counters of the
  runtime go to standard error as one line for a person and are no contract.
  No new format atom exists.
- **Theory.** One observation, one writer: two encoders of one fact are two
  normal forms, and their agreement would itself need a proof.
- **Alternative.** A new versioned harness format that carries the counters
  and a value dump, added to chapter 07 with its schema.
- **Depends.** Steps [03](steps/03-launch-seam.md),
  [23](steps/23-launcher.md), [31](steps/31-native-executor.md).

### Q9. The exit status of each ending

- **Anchor.** [06 Entry outcome](../../../spec/06-runtime.md#entry-outcome);
  [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results).
- **Question.** The exit compares "exit code" across three executors of
  which only one is a process whose status is the program's. `vibra run`
  exits 0 to 6; a built executable "passes application codes 0 to 255
  unchanged and exits with one of four fixed values for its own endings".
  The launcher of the tree exits 0, 3, 5, and 6.
- **Ruling (integrator).** The compared exit code is `applicationCode` of
  the observation, equal on the three. The status of a built executable is
  a function of the category of its ending alone. One table serves both
  profiles and is bound by a test to the code's list of endings:

  | Ending | `result` of the observation | Status of the executable |
  | --- | --- | --- |
  | the entry returns `ExitCode` 0 | `@command.ok` | 0 |
  | the entry returns `ExitCode` n, n from 1 to 255 | `@command.programFailed` | n |
  | a defect trap, of the program or during startup | `@command.trap` | 1001 |
  | memory exhaustion, of the program or during startup | `@command.operationalFailure` | 1002 |
  | a leaf stopped startup | `@command.operationalFailure` | 1003 |
  | admission refused: the artifact, or its binding plan | none for the artifact, since nothing started; for the plan, the result `vibra run` gives the refusal | 1004 |

  A fault of the broker or of a driver during startup is the ending
  chapter 06 gives it, a defect trap or memory exhaustion, and has that
  ending's status: the phase decides nothing, and no chapter changes. The
  harness executable writes its document, when the ending has one, and
  exits by the same table. Its own failure, an input that is not a world or
  an argument it does not know, is no ending of a program and has no row
  here: it is the status of an instrument, which
  [step 23](steps/23-launcher.md) states.
- **Not ruled.** The table is Windows's. For the other two platforms
  chapter 06 already says who rules: "Linux and macOS give a process eight
  bits of exit status; their rule is fixed by the native release, v0.0.3,
  which qualifies those platforms." This milestone links on Windows only.
- **Depends.** Steps [23](steps/23-launcher.md),
  [27](steps/27-archive-link.md), [31](steps/31-native-executor.md),
  [32](steps/32-submission-evidence.md).

## Authority

### Q2. Where a built executable's grants come from

- **Anchor.** [06 Native execution](../../../spec/06-runtime.md#native-execution),
  "Profiles" and "Admission"; [06 Entry outcome](../../../spec/06-runtime.md#entry-outcome);
  [04 Targets](../../../spec/04-programs-and-packages.md#targets);
  pull request 415.
- **Question.** "The shipped launcher uses the system profile and the
  approved binding recipes." The chapter does not say how the recipes reach
  the executable, what the executable reads from its environment, or what a
  failed acquisition does beyond its status. The launcher of the tree runs
  the old system provider, which has ambient authority and no recipe.
- **Program.** The entry `proc main takes {notes: DirReadText}` of a target
  whose recipe is `{provider: @host.fs.directory resource: {kind:
  @fixedPath path: "notes"}}`.
- **Ruling (Hannah).** The build embeds, as read-only data of the object,
  one **launch record**: for each leaf its name, its interface, whether it
  is optional, and the canonical bytes of its recipe (the bytes the recipe
  identity of chapter 05 hashes); the entry's row and ceiling; the
  workspace revision; the target and the span record of its `name` value
  in the project file, which is where chapter 07 places a diagnostic of
  the target; and the standard library's identity. The
  launcher decodes it, recomputes each recipe identity, and runs the
  admission, startup order, and release of `vibra run`, the same code, on
  the system driver. The executable reads from its environment only what a
  recipe names: process arguments through an `@host.env.args` leaf, a
  variable through an environment leaf, the working directory as the base
  of a relative `@fixedPath`. No argument, variable, file, or switch selects
  a recipe, a world, a quota, or a memory limit; the harness profile is a
  different archive. A leaf that stops startup releases what was acquired,
  writes its diagnostic as [Q6](#q6-what-a-built-executable-writes-for-its-own-endings)
  states, and exits 1003. The threat model, in one sentence: the
  executable is trusted exactly as its file is, because whoever can rewrite
  the file can rewrite its recipes, their identities, and its code
  together; the launcher's check shows that the record is whole, and
  `artifactIdentity` is the check that a file is the one a build produced.
- **Theory.** Authority enters at one audited point (object capabilities:
  no ambient authority), and a decoder that grants is confined by a
  round-trip law: decoding the embedded bytes and encoding the result gives
  the embedded bytes, and each recomputed identity equals the one stored
  beside its recipe. The check shows the integrity of the record, a record
  that is corrupt or edited in part is refused; it does not show approval,
  which nothing inside the file can.
- **Alternative.** The executable reads its recipes from a `project.vibon`
  beside it at start, so one executable runs under many policies.
- **Text.** 06 Native execution, "Profiles": "The executable carries the
  canonical bytes of each approved recipe and reads no recipe, world, quota,
  or limit from its environment."
- **Depends.** Steps [13](steps/13-launch-data.md),
  [18](steps/18-descriptor-admission.md), [23](steps/23-launcher.md),
  [27](steps/27-archive-link.md).

### Q4. The second crate with unsafe code

- **Anchor.** [06 Native execution](../../../spec/06-runtime.md#native-execution);
  [07 Full conformance gate](../../../spec/07-diagnostics-and-conformance.md#full-conformance-gate);
  [Nexus validation](../../nexus/validation.md) rule 6;
  [Nexus decisions](../../nexus/decisions.md) N10.
- **Question.** "One reviewed bridge is the only place in the workspace's
  source that contains unsafe or foreign-ABI operations." The file-scope
  adapter `vibra-fs-scope` holds the system calls of the scoped filesystem
  driver in `unsafe` blocks on the three platforms, the architecture test
  admits exactly those two crates, and the runtime archive must link the
  adapter to perform the slice's file operation under the same authority
  code as the interpreter.
- **Ruling (Hannah).** The sentence names both: the bridge, for the
  foreign ABI between generated code and the runtime, and the file-scope
  adapter, for the system calls of the filesystem driver. Each is reviewed
  under the gate's "no access to the native bridge from outside it" and the
  adapter's own attack rows. The archive links the adapter; generated code
  cannot name it, because generated code calls only the routines of the
  bridge's closed list.
- **Theory.** A trusted computing base is stated as a list; a claim of one
  element that the tree contradicts protects nothing.
- **Alternative.** The native slice reads files through a second,
  safe-only path (the standard library's `std::fs`) and the scoped rules
  are re-implemented for it.
- **Text.** 06 Native execution: "The bridge and the file-scope adapter are
  the only places in the workspace's source that contain unsafe or
  foreign-ABI operations."
- **Depends.** Steps [07](steps/07-native-graph.md),
  [23](steps/23-launcher.md), [34](steps/34-review-breadth.md).

### Q8. What admission checks and where the facts are carried

- **Anchor.** [06 Native execution](../../../spec/06-runtime.md#native-execution),
  "Admission"; [06 Registry versioning](../../../spec/06-runtime.md#registry-versioning);
  [04 Build products](../../../spec/04-programs-and-packages.md#build-products).
- **Question.** "Before startup or any program action, the runtime MUST
  check the runtime ABI; the registry major, minor, and required symbols;
  the function and block counts; the entry's shape; the identity of the
  source-origin mapping; the target and CPU profile; and the driver and
  binding policy requirements." No chapter says where an executable carries
  the last four, what they are compared with, or which code a mismatch
  reports. The descriptor of the tree carries the ABI, the registry minor,
  the symbols, and a flag that says which variant of the entry's result is
  an error, which the chapter forbids ("An old descriptor's guessed
  error-variant flag MUST NOT decide how `ExitCode` behaves").
- **Ruling (Hannah).** The descriptor carries each fact, and admission
  compares them in one order, stopping at the first mismatch. The order is
  defined once: the list `ADMISSION_FACTS` of
  [step 18](steps/18-descriptor-admission.md), eight facts of the artifact
  alone, and after it the admission of the binding plan that the launch
  sequence performs for every executor. It is the order of what each check
  needs: a fact read from the launch record follows the fact that decodes
  it, and the driver is asked last.

  | Fact, in the order of `ADMISSION_FACTS` | Carried as | Compared with |
  | --- | --- | --- |
  | runtime ABI | one number | the archive's own |
  | registry | major, minor, required symbols | the archive's registry: the same major, a minor not above its own, every symbol present |
  | function and block counts | two numbers | the tables' lengths |
  | target and CPU profile | the triple and the generator's CPU baseline name | the archive's own two constants |
  | source-origin mapping | the SHA-256 of the origin table's bytes | the digest of the table the executable holds |
  | launch record | its bytes | the decoder: the record decodes, and each recipe identity recomputes |
  | binding policy requirements | the recipes of the launch record | the decoders: each recipe decodes, its policy being a document of the format the broker decodes |
  | entry's shape | the launch record's leaves and row | the entry function's parameter count and classes |
  | driver requirements, after the list | the providers of the decoded plan | the driver of the profile, which the launch sequence's admission asks for each provider, as it does under `vibra run` |

  The chapter's seven clauses are these nine facts: the launch record
  carries the last three and is checked before them. A mismatch of one of
  the eight is `@tool.incompatibleArtifact`, the code chapter 07 gives "an
  artifact whose ABI, registry, or identities the runtime cannot admit",
  and no driver is built. A provider the profile has no driver for is
  `@tool.unavailable`, which names the target: chapter 07 gives that code
  to "a driver the platform does not support, at admission", and the
  launch sequence already answers it so for the interpreter, so the three
  executors report one code. Both are refused admission: each is written
  as [Q6](#q6-what-a-built-executable-writes-for-its-own-endings) states,
  with status 1004, no startup event, no acquisition, and no program step.
  The origin fact shows the integrity of the object: the
  table the launcher reads is the table the generator wrote. It binds the
  mapping to nothing outside the object. The error-variant flag is
  removed.
- **Theory.** Admission is a total decision procedure over a closed record
  (translation validation of the artifact's envelope, not of its code): it
  either proves each stated equality or names the first that fails.
- **Alternative.** Only the ABI and the registry are checked in this
  milestone and the other four are listed as gaps.
- **Depends.** Steps [13](steps/13-launch-data.md),
  [18](steps/18-descriptor-admission.md), [23](steps/23-launcher.md).

### Q6. What a built executable writes for its own endings

- **Anchor.** [06 Entry outcome](../../../spec/06-runtime.md#entry-outcome);
  [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results),
  "Streams".
- **Question.** A built executable exits with a fixed status for its own
  endings, "writing the diagnostic to standard error". The form of that
  text is not given: a diagnostic document, a JSON object, or a line. The
  launcher of the tree writes an atom with retired spellings. A failed
  release "is one line in the tool's log, which is the command's standard
  error": an executable is no command.
- **Ruling (Hannah).** One line per diagnostic on standard error: the
  code, a space, the message, and for a diagnostic with a known location,
  a space and the span as `sourceId:start..end`. Two diagnostics of an
  executable have one: a trap, at its origin, from the origin table; and
  `@tool.unavailable` for a provider with no driver, at the target's
  `name` value, from the launch record. The line is for a person; the
  contract is the exit status and, under the harness, the observation. A
  failed release writes one line of the same form after the ending's line
  and changes no status. Nothing of the runtime is written to standard
  output, which belongs to the program.
- **Alternative.** The canonical VIBON text of a diagnostic document, one
  per line.
- **Text.** 06 Entry outcome: "The diagnostic is one line: its code, its
  message, and its location when one is known."
- **Depends.** Steps [23](steps/23-launcher.md),
  [27](steps/27-archive-link.md).

## Identity and inventories

### Q3. The portable semantic inputs

- **Anchor.** [04 Build products](../../../spec/04-programs-and-packages.md#build-products);
  [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity);
  [v0.0.3 M3](../../v0.0.3/m3/README.md); [Nexus design](../../nexus/design.md)
  section 9; [Nexus decisions](../../nexus/decisions.md) N48;
  [M4 scope](README.md#scope).
- **Question.** The scope asks for "the portable semantic inputs of that
  slice directly from a closed snapshot, in the form the build manifest of
  v0.0.3 will record". Chapter 04 defines `@buildIdentity.v2` with "exactly
  the fields toolchain, revision, target, triple, sources, dependencies,
  effects, grants, and registry" and the semantic identity as its hash. The
  v0.0.3 plan says "A source change moves the portable input identity. A
  target, link, or ABI change moves the artifact identity", and the Nexus
  design says the semantic input identity does not see the target. With
  `triple` inside the hashed record a change of target moves the semantic
  identity. N48 and the v0.0.3 plan also list claim, witness, approval, and
  policy identities among the inputs, and the record has no field for them.
- **Document.** Two builds of one closed snapshot, for
  `x86_64-pc-windows-msvc` and for `x86_64-unknown-linux-gnu`.
- **Ruling (Hannah).** `@buildIdentity.v2` has exactly the fields
  toolchain, revision, target, sources, dependencies, effects, grants, and
  registry: `triple` leaves it and stays a field of `@build.v2`, beside
  `outputs` and `artifactIdentity`. The two builds above then have one
  `semanticIdentity` and two `artifactIdentity` values. The record gains no
  claim, witness, approval, or policy field: `revision` hashes every
  project, lock, policy, approval, source, dependency, and toolchain record
  of the snapshot, and a claim or a witness is a function of those. The
  registry's `symbols` are the host operations reachable from the entry in
  the checked program ([Q22](#q22-the-symbols-a-build-records)). M4
  produces this record and its identity as a function of the closed
  snapshot and the target's name, with no object, no linker, and no path as
  an input.
- **Theory.** An identity is a function of exactly the inputs that decide
  what it names (content addressing; a functional dependency). The meaning
  of a checked program "does not depend on what executes it", so an input
  that selects an executor is not among them.
- **Alternative (the review's).** Chapter 04 stands in this milestone:
  `@buildIdentity.v2` keeps `triple`, the scope's "portable" is met by
  independence from the host of the build and from the build directory, and
  the `triple` is ruled when v0.0.3 records `@build.v2`.
- **What each costs M4.** The ruling: step 01 changes one field
  list of chapter 04, a published preimage, before any build records it;
  step 08 writes the record without `triple` and holds the row "two
  targets, one semantic identity". The alternative: step 01 writes nothing
  for this question; step 08 writes the record of chapter 04 as it stands,
  with the one triple this milestone links for, and that row leaves the
  milestone; chapter 04 and the v0.0.3 plan ("A target, link, or ABI change
  moves the artifact identity") stay unreconciled until v0.0.3. No other
  step moves under either.
- **Text.** 04 Build products: the field list of `@buildIdentity.v2`
  without `triple`, and "It depends on no emitted byte and on no target."
- **Depends.** Steps [08](steps/08-build-identity.md),
  [26](steps/26-build-pipeline.md), [38](steps/38-m4-exit.md).

### Q5. The parity inventory and the gap inventory

- **Anchor.** [07 Differential execution](../../../spec/07-diagnostics-and-conformance.md#differential-execution);
  [07 Conformance profiles](../../../spec/07-diagnostics-and-conformance.md#conformance-profiles);
  [M4 scope](README.md#scope) and [exit evidence](README.md#exit-evidence);
  [Nexus decisions](../../nexus/decisions.md) N14, N49; pull request 415.
- **Question.** "The parity inventory lists every executable case once,
  with its owner. A listed match that fails, fails the gate." No chapter
  names the file, its columns, or what an owner is. The scope asks to
  "record, per feature and platform, what the native path does not yet
  support", and the exit asks for "the gap inventory"; neither says whether
  that is the parity inventory, what a feature is, or what makes the record
  complete. Pull request 415 proposes `conformance/native-parity.tsv` with
  one column per executor and platform.
- **Ruling (Hannah).** Two tables, both checked in and both read by a
  test.

  The **parity inventory** is `conformance/native-parity.tsv`: one row for
  each executable case of the corpus ([Q23](#q23-which-cases-are-executable)), with the columns `case`, `stepper`, `windows`, `linux`, and
  `macos`. A cell is `matched` or `pending`, and `pending` is followed by
  the milestone that owns the gap, such as `pending v0.0.3-m1`. It is
  complete when its rows are exactly the executable cases of the corpus; a
  `matched` cell that does not match fails the test, and so does a
  `pending` cell whose case does match.

  The **gap inventory** is `conformance/native-gaps.tsv`: one row for each
  element of each list the code owns, with the columns `kind`, `name`,
  `windows`, `linux`, `macos`, and `owner`. The kinds are the checked-IR
  forms the lowering names, the compiler intrinsic rows, the native rows,
  the host operations, the providers, the items of required coverage 13,
  and the commands. A cell is `supported` or `gap`. It is complete when
  each kind's rows are exactly the elements of the code's list of that
  kind, in both directions; a `supported` cell is held by a matched case of
  the parity inventory or by a host test the row names.
- **Theory.** An inventory is complete relative to an enumeration; binding
  each table to the list the code itself iterates makes omission a test
  failure and not a reading error (the closed-world assumption stated and
  checked).
- **Alternative.** One document in prose under `docs/roadmap/v0.0.2/m4`,
  reviewed by reading.
- **Text.** 07 Differential execution: "The parity inventory is
  `conformance/native-parity.tsv`: one row per executable case, one column
  for the stepper and one per platform, each cell `matched` or `pending`
  with its owner."
- **Depends.** Steps [04](steps/04-harness-seam.md),
  [33](steps/33-gap-inventory.md), [38](steps/38-m4-exit.md).

### Q23. Which cases are executable

- **Anchor.** [07 Differential execution](../../../spec/07-diagnostics-and-conformance.md#differential-execution);
  [07 Case operations and inputs](../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs);
  [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results).
- **Question.** "An executable case is an accepted `interpret`,
  `workspaceRun`, or `workspaceTest` case." The verdict of a run case is
  the status of its command, and a run that returns a non-zero `ExitCode`,
  fails startup, or ends in a host event is `unknown`. Read as the case's
  verdict, "accepted" leaves out every such run, yet the same section
  compares "exit codes, typed errors, … trap codes and origins, startup
  results". Five of the nine cases of the slice return a non-zero code or
  fail startup; step 06 gives each a row of the parity inventory and steps
  30 and 31 mark them matched.
- **Ruling (integrator, put to Hannah).** "Accepted" is the verdict of the
  check, as chapter 07 defines it ("The observed verdict of a check is
  `accepted` with no error"), not of the run. An executable case is an
  `interpret`, `workspaceRun`, or `workspaceTest` case whose program the
  check accepts; how its run ends does not matter. The parity inventory
  decides it from the case itself, never from a list kept by hand.
- **Theory.** Differential testing compares executions; its domain is the
  set of programs that execute, which is the set the checker admits. A
  predicate on the outcome would remove from the comparison exactly the
  endings an executor is most likely to get wrong.
- **Alternative.** Keep the case's verdict: the inventory holds successful
  runs only, and the slice's failing cases are compared outside it.
- **Text.** 07 Differential execution: "An executable case is an
  `interpret`, `workspaceRun`, or `workspaceTest` case whose program the
  check accepts, however its run ends."
- **Depends.** Steps [04](steps/04-harness-seam.md),
  [06](steps/06-slice-fixture.md), [30](steps/30-stepper-executor.md),
  [31](steps/31-native-executor.md), [33](steps/33-gap-inventory.md).

### Q24. The content hash of a local dependency

- **Anchor.** [04 Build products](../../../spec/04-programs-and-packages.md#build-products);
  [04 Dependencies and lock](../../../spec/04-programs-and-packages.md#dependencies-and-lock);
  [04 Content hash](../../../spec/04-programs-and-packages.md#content-hash).
- **Question.** A build records "every dependency, with its content hash".
  The content hash is defined on a file tree, and the chapter names the
  tree only for a Git dependency ("the vendored tree"). "Local dependencies
  are not copied and are fingerprinted in every snapshot", yet no sentence
  says which files of a local dependency are its tree: what the snapshot
  captured, or every regular file under its directory.
- **Ruling (integrator, put to Hannah).** The tree of a local dependency is
  what the snapshot captured for it: its `project.vibon` and the modules of
  the library target the key binds, each at its path relative to the
  dependency's directory, hashed as the chapter frames a content hash. A
  Git dependency keeps the hash of its vendored tree.
- **Theory.** The identity is a function of the closed snapshot (step 08:
  "formed from a closed snapshot and the target's name alone"); a file the
  snapshot does not hold cannot reach the checked program, so it must not
  reach the identity either, and reading it would need the file system the
  identity is defined not to read.
- **Alternative.** Every regular file under the dependency's directory, as
  for a vendored tree: a README would then move the identity, and forming
  it would read the file system.
- **Text.** 04 Build products: "The content hash of a `@git` dependency is
  that of its vendored tree. The content hash of a local dependency is the
  content hash of the files the snapshot captured for it, its project file
  and the modules of its library target, each at its path relative to the
  dependency's directory."
- **Depends.** Steps [08](steps/08-build-identity.md),
  [26](steps/26-build-pipeline.md).

### Q25. Whether a startup read is a symbol of the build

- **Anchor.** [06 Registry versioning](../../../spec/06-runtime.md#registry-versioning);
  [04 Build products](../../../spec/04-programs-and-packages.md#build-products);
  [Q22](#q22-the-symbols-a-build-records).
- **Question.** "A build records the exact symbols it requires", and "a
  runtime supports major M, minor N only if it implements every required
  row". Q22 takes the symbols from the members reachable from the entry.
  A grant recipe can make startup perform a host operation that no body
  reaches: the fixture's `@notes` recipe reads the arguments, so every run
  has a `@startup` host event of `env.readArgs`, and the recorded symbols
  are `fs.readText` alone.
- **Ruling (integrator, put to Hannah).** The symbols are the host
  operations of the members reachable from the entry, together with the
  host operations the startup plan performs, sorted by their bytes. The
  derived minor is the greatest `since` among all of them.
- **Theory.** Admission is sound when every row the process can ask of the
  runtime is among the rows it checked. Startup is part of the process, and
  its operations are fixed by the validated recipes, so the set is still a
  function of the snapshot and the target.
- **Alternative.** A startup read belongs to the runtime and is no symbol:
  a row added for a recipe would then never raise the minor, and an
  executable would pass admission on a runtime that lacks it.
- **Text.** 06 Registry versioning: "The symbols a build requires are the
  host operations of the members reachable from its entry and those its
  startup plan performs."
- **Depends.** Steps [08](steps/08-build-identity.md),
  [10](steps/10-fix-rebase.md), [26](steps/26-build-pipeline.md).

### Q26. The sources a build lists

- **Anchor.** [04 Build products](../../../spec/04-programs-and-packages.md#build-products).
- **Question.** `sources` is "every source the target and its dependencies
  contributed". For a dependency every module of its library is listed,
  imported or not. For a library of the same package the chapter does not
  say whether an unimported module contributed: the import closure, every
  module of each library the target names, and every source of the
  snapshot all fit the sentence.
- **Ruling.** Open, for Hannah. Until it is ruled the identity lists the
  import closure of modules for a library of the package and every module
  of a dependency, as step 08 built it, and step 26 does not record
  `sources` in a published artifact before the ruling.
- **What the tree does.** The check closes over modules, not units: it
  marks the modules of the target and every module they import,
  transitively, and checks those. Names are resolved across every module
  of the snapshot, so a name error in an unimported module stops the
  target, and a type error there does not. The checked data keeps no
  import edge, of modules or of units; the identity finds its list by
  parsing the snapshot's sources again.
- **Choice A (the integrator's recommendation).** A unit contributes
  whole: the sources are every module of the target, of each library of
  its package that its modules import, directly or through another, and
  of each dependency. One rule for every unit, the one Q24 already uses
  for a dependency. The check result keeps the unit edges of the
  resolution it computes, and the identity reads them and parses nothing.
  Text, 04 Build products, after the field table: "A unit contributes
  every module it holds: the target, each library of its package that its
  modules import, directly or through another, and each dependency."
- **Choice B.** The import closure of modules, which is what the check
  type-checks. The check result keeps the module edges, the identity
  reads them, and a dependency lists only its imported modules too, so
  that one rule holds; Q24's content hash still covers the whole library.
  Text: "A source contributed when it is a module of the target or one a
  contributing module imports."
- **Depends.** Steps [08](steps/08-build-identity.md),
  [26](steps/26-build-pipeline.md).
### Q22. The symbols a build records

- **Anchor.** [06 Registry versioning](../../../spec/06-runtime.md#registry-versioning);
  [04 Build products](../../../spec/04-programs-and-packages.md#build-products).
- **Question.** "A build records the exact symbols it requires and the
  derived registry minor". The symbols can be read from the entry's
  ceiling, from the host members reachable in the checked program, or from
  the lowered program. The three sets differ: a ceiling may name an
  operation no path performs, and a lowering may drop a function no call
  reaches.
- **Ruling (integrator).** The symbols of the build identity are the host
  operations of the members reachable from the entry in the checked
  program, by the flow facts the checked module set already holds,
  together with the host operations the startup plan performs
  ([Q25](#q25-whether-a-startup-read-is-a-symbol-of-the-build)), sorted by
  their bytes. The lowered program's own list is re-validated against the
  operations of the reachable members: the two sets are equal, or the
  build fails as a defect of the toolchain. The descriptor carries the same
  list as the identity.
- **Theory.** The identity is defined on the semantic object (the checked
  program), and the artifact is validated against it, not the reverse.
- **Depends.** Steps [08](steps/08-build-identity.md),
  [18](steps/18-descriptor-admission.md), [26](steps/26-build-pipeline.md).

## Steps, guards, and plans

### Q11. A step, a quota of one, and where a boundary falls

- **Anchor.** [06 Native execution](../../../spec/06-runtime.md#native-execution),
  "Scheduling" and the checkpoint paragraph;
  [06 Activations and memory](../../../spec/06-runtime.md#activations-and-memory),
  "No fuel"; [07 Differential execution](../../../spec/07-diagnostics-and-conformance.md#differential-execution).
- **Question.** "A step runs from its saved resume block to the next
  checkpoint and leaves all resumable state in the context", and the corpus
  runs "with an unrestricted scheduling quota and with a quota of one". The
  unit of the quota is not stated, nor whether a boundary can fall inside
  the evaluation of a guard, between the building of a plan and its
  `await`, or during startup acquisition. The interpreter has no scheduler,
  so "a quota of one" names nothing for it.
- **Program.**

  ```vibra
  proc readOnce
    takes {notes: DirReadText at: RelativePath wanted: Bool}
    returns code: ExitCode
    requires wanted else ExitCode(7u8)
    performs {DirReadText}
    do
      let Result.ok(value: _) be await DirReadText.read(notes at) else
        return ExitCode(3u8)
      endlet
      return ExitCode(0u8)
  endproc
  ```

- **Ruling (integrator).** A step is one execution of generated or stepped
  code from a resume block up to and including one of the five checkpoint
  transfers. The quota counts steps: with a quota of one the dispatcher
  returns to its caller after every transfer and is entered again, until
  the run ends. A boundary therefore falls after any Call, TailCall,
  Return, Host, or Global transfer and nowhere else:

  | Position | A boundary falls there |
  | --- | --- |
  | inside a guard's predicate or consequence | only at a call the predicate makes; a predicate of scalars and intrinsics is inside one step |
  | between building a plan and awaiting it | exactly where a transfer lies between them: building a plan is an instruction, not a transfer, so a call or another `await` between the two is a boundary, and with nothing between them the next one is after the `await`'s Call transfer |
  | between two `await`s of one plan | yes, after the first invocation's Return |
  | around a host operation | before the Host transfer's step and after it, never inside it |
  | during startup acquisition | no: startup runs in the launcher before the first step, outside the scheduler |

  The interpreter has no scheduler, so it is compared once per case: a
  second run "at the other quota" would be the same run. The stepper and
  the executable are each compared twice, unbounded and at one, and "equal
  step counts between engines are not required".
- **Theory.** Small-step semantics with a scheduler that is a stuttering
  refinement: the quota inserts silent steps between labelled transitions
  and may not reorder or duplicate a labelled one, so observations are
  invariant under the schedule.
- **Depends.** Steps [17](steps/17-ir-plans.md), [21](steps/21-ir-host.md),
  [30](steps/30-stepper-executor.md), [31](steps/31-native-executor.md),
  [32](steps/32-submission-evidence.md).

### Q12. The identity of a submission

- **Anchor.** [06 Host calls](../../../spec/06-runtime.md#host-calls),
  "Suspension" and step 5; [06 Audit trace](../../../spec/06-runtime.md#audit-trace),
  "Invocations"; [M4 exit evidence](README.md#exit-evidence).
- **Question.** "Suspending and resuming around a submitted host
  instruction MUST NOT submit it again", and the exit asks that "no host
  operation is submitted twice". Neither says what identifies a submission,
  what a resumed step may repeat, or how a second submission would be seen:
  a trace records completed events, and a second submission whose event was
  dropped leaves a correct trace.
- **Ruling (integrator).** A submission is one call of the shared dispatch
  boundary for one invocation ordinal. Every `await` of a host-bound member
  takes one ordinal, and at most one dispatch carries it. A resumed step
  repeats nothing: the state a step leaves is the frame and its resume
  block, a step is entered at a block's first instruction, and the Host
  transfer ends its block, so no instruction before or after a host call
  runs twice. It is observed three ways, each on the three executors unless
  the row says otherwise:

  | Observation | What a second submission does to it |
  | --- | --- |
  | a grant limited to as many invocations as the program has host awaits | the last await is refused with `limitExceeded`, and the exit code differs |
  | a wrapper of the `HostContext` the entry is given, which records the operation, the ordinal, and the room of every dispatch the entry makes | an ordinal recorded twice fails the row |
  | the broker's rule that one reply is pending at a time | a dispatch before the commit of the last is a fault, a defect trap |

  The wrapper is one type of `vibra-host`, placed between the broker and
  the entry, so it counts at the dispatch boundary: a dispatch the broker
  refuses is recorded like one that reaches a driver. Its list holds the
  dispatches of the entry, from the entry's ordinal on: a startup read is
  dispatched by the launch sequence and passes through no entry. Two
  executors are compared on their lists as pairs of operation and ordinal.
  The room is what an executor measures of itself, which
  [Q1](#q1-what-agree-compares) excludes from any comparison across
  executors, so it is read only within one run. For the interpreter
  and the stepper it runs in the test's process; for generated code it runs
  inside the harness executable, which writes the recorded list on its
  counters line. The system executable shows no dispatch: its observations
  are its status, its two streams, and what its driver did to the real
  directory. On it a second submission is visible only through the limit of
  the first row, which a row of [step 27](steps/27-archive-link.md) holds;
  the count for generated code is held by the harness row of
  [step 32](steps/32-submission-evidence.md).

- **Theory.** Exactly-once delivery is at-most-once dispatch plus a
  continuation that advances atomically with the reply; a bounded linear
  resource (the invocation limit) turns a duplicate into an observable
  difference.
- **Depends.** Steps [03](steps/03-launch-seam.md),
  [21](steps/21-ir-host.md), [22](steps/22-gen-host.md),
  [23](steps/23-launcher.md), [27](steps/27-archive-link.md),
  [32](steps/32-submission-evidence.md).

### Q13. The lowered form of a guard and what "no code" shows

- **Anchor.** [06 Callable contract execution](../../../spec/06-runtime.md#callable-contract-execution);
  [02 Guards](../../../spec/02-type-system.md#guards);
  [07 Full conformance gate](../../../spec/07-diagnostics-and-conformance.md#full-conformance-gate).
- **Question.** "Bare guards leave no code", a `requires C else V`
  evaluates `C` once and `V` once, "the body and the `ensures` are both
  skipped", and "Lowering MUST preserve the distinctions below, and MUST
  NOT introduce a trap for a failed guard." What is decided before
  lowering, what the lowered form is, and how the absence of code is shown
  are not stated; the scope asks for "a discharged bare guard that leaves
  no code".
- **Ruling (integrator).** The checker decides everything static: a
  discharged bare guard has no node in the checked function, and a guard
  with a consequence is the function's entry guard or exit guard, a
  predicate and a consequence. Lowering adds no instruction kind for
  either. An entry guard is the function's first blocks: the predicate, a
  branch, and on false the consequence and a Return that no exit guard
  follows. An exit guard is one block every `return` of the body jumps to,
  with the candidate in the result slot: the predicate, a branch, and on
  false the consequence and a Return. A lowered guard holds no trap
  terminator, which the lowering's own test reads off the function.

  "No code" is shown three ways. By type: a checked function holds an
  optional entry guard and an optional exit guard, each a predicate with a
  consequence, and nothing else, so the checked IR cannot hold a bare guard
  and the lowering has no case for one. By the checker: a bare `requires`
  that no rule discharges is `@contract.unproved` and the program is not
  accepted, which the case V2-CONTRACT-bare-requires-unproved holds; a
  program that is not accepted is never lowered. By equality: the whole
  lowered program of a source whose bare guard is discharged at its call,
  the caller included, is equal, instruction for instruction with origins
  set aside, to that of the same source with the guard removed. The
  equality follows from the first two and cannot fail while they hold, so
  it is a positive row; what can change is the type, and the lowering
  therefore reads a checked function by naming every field, so that a
  field added for a bare guard stops its build.
- **Theory.** Guards with a consequence are total conditionals (the
  semantics is a case split, not a partial assertion), and erasure of a
  discharged guard is the erasure of a proof term: it has no computational
  content, so the erased and the guard-free program are the same term.
- **Depends.** Steps [19](steps/19-lower-guards.md),
  [28](steps/28-review-semantics.md).

### Q14. One plan awaited twice

- **Anchor.** [06 Cold plans and invocation identity](../../../spec/06-runtime.md#cold-plans-and-invocation-identity);
  [06 Tail calls](../../../spec/06-runtime.md#tail-calls);
  [06 Audit trace](../../../spec/06-runtime.md#audit-trace), "Invocations".
- **Question.** "A plan has no 'consumed' bit and no memoized result", and
  "A second explicit `await` is a separate invocation". What the second
  `await` observes on each executor, the value a plan is on native code,
  and the parent of an invocation started by `return await p`, whose
  activation is replaced, are left to the reader.
- **Program.** `let plan be readOnce(notes at true) endlet`, then `await
  plan` twice, the second as `return await plan`.
- **Ruling (integrator).** On every executor each `await` runs the entry
  guard again, takes the next ordinal, and performs its own host call: two
  invocations, two ordinals, two events in the trace, in order. A plan on
  native code is an immutable object of the arena with the layout of a
  closure (the entry, the captured operands) and the kind of an intent; an
  `await` is a Call transfer whose callee is a plan, and `return await p` is
  a TailCall transfer whose callee is a plan. The parent of an invocation
  is the ordinal of the invocation whose body performed the `await`, read
  before the activation is replaced, so a tail `await` and a plain one
  record the same parent. Awaiting a value that is no plan is a defect of
  the toolchain, the trap `@runtime.invalidCheckedProgram`.
- **Theory.** A plan is a value of a thunk type and `await` is its
  elimination; values are not linear, so elimination twice is two
  computations (call-by-name, not call-by-need).
- **Depends.** Steps [17](steps/17-ir-plans.md),
  [20](steps/20-gen-plans.md), [24](steps/24-lower-plans.md).

### Q21. When a new instruction "arrives"

- **Anchor.** [06 Native execution](../../../spec/06-runtime.md#native-execution);
  [07 Differential execution](../../../spec/07-diagnostics-and-conformance.md#differential-execution).
- **Question.** "A new IR operation arrives together with its verification
  rule, its accepted and rejected tests, its stepper semantics, and its
  code generation." Read of every merge, the sentence makes each new
  instruction one step across five crates.
- **Ruling (integrator).** The sentence binds what a lowering may emit and
  what a gate reads. An instruction lands in two steps: its definition,
  verification rule, accepted and rejected tests, and stepper semantics;
  then its code generation and bridge routine. Between the two the
  generator rejects the instruction by name, as "It MUST reject an
  unsupported instruction and MUST NOT emit partial code" requires, and no
  lowering step may emit an instruction before both halves have landed. A
  kind is owed its verification rule, stepper arm, and generated code at the
  first gate after the step that makes it emittable (so the reserved
  `Intrinsic` placeholder becomes emittable in step 14 and is owed all four
  parts at gate 28, not at gate 09), and at the exit every instruction has
  all four parts, which one test reads from the instruction list. Between
  the halves the
  generator's crates build unchanged: a runtime half changes the signature
  of no public item of `vibra-nexus` or `vibra-exec` that `vibra-codegen`
  or `vibra-nexus-bridge` names. It adds items, and variants of enums
  marked `#[non_exhaustive]`, and nothing else. The list of kinds is one
  of those enums, and `vibra-exec` gives one small verified example
  program per kind, which the runtime half that adds a kind adds with it:
  the generator's test of "emits or rejects by name" iterates the list and
  those examples, so it covers a kind between its halves and its source
  does not change.
- **Depends.** Steps [12](steps/12-ir-intrinsics.md) to
  [22](steps/22-gen-host.md).

### Q15. A program outside the slice

- **Anchor.** [06 Semantic reference](../../../spec/06-runtime.md#semantic-reference),
  "No partial runs"; [07 Differential execution](../../../spec/07-diagnostics-and-conformance.md#differential-execution).
- **Question.** "An executor that does not support an admitted operation
  MUST reject the program before running any of it. The result is
  unavailable or unsupported, with the profile and the reason." No command
  reaches the native path in this release, so no envelope carries that
  result, and the code and the reason's form are not fixed.
- **Ruling (integrator).** The lowering refuses a program at the first form
  outside the slice, before any instruction exists, with the name of the
  form from its closed list. The build pipeline maps the refusal to the
  diagnostic `@tool.unavailable`, whose message names the profile
  `nativeV1` and the form; the differential harness reports the executor
  as unavailable for that case, and the parity inventory's cell is
  `pending`. The names of the closed list are the rows of kind "form" in
  the gap inventory.
- **Depends.** Steps [11](steps/11-lower-core.md),
  [26](steps/26-build-pipeline.md), [33](steps/33-gap-inventory.md).

## Memory and origins

### Q16. Memory: representation, ownership, and the limits compared

- **Anchor.** [06 Activations and memory](../../../spec/06-runtime.md#activations-and-memory);
  [06 Host calls](../../../spec/06-runtime.md#host-calls), "Memory";
  [06 Value arena](../../../spec/06-runtime.md#value-arena);
  [06 Reclamation](../../../spec/06-runtime.md#reclamation).
- **Question.** "Two runs that differ only because their memory limits
  differ are not a parity violation. A comparison MUST state the limits and
  compare like profiles." The interpreter accounts its own values against a
  budget; the native context accounts arena bytes against a limit. The two
  counts of one program differ, so the point of exhaustion differs, and the
  chapter does not say what "like" is. A host request carries the room the
  caller has left, which decides whether a read is memory exhaustion.
- **Ruling (integrator).** Values of the slice are cells of a frame (a
  scalar, or a reference into the context's arena) and arena objects of the
  closed kinds; ownership is the slot rule the verifier checks, and a
  release walks iteratively. The comparison states one profile: the limit
  of the launcher's system profile and of the interpreter's default, 256
  MiB, on the three executors. The agreement cases stay below a hundredth
  of it, so no executor's accounting decides an observation. Exhaustion is
  compared by kind and never by position: one row runs the fixture on each
  executor under a limit the row states, as the chapter requires of a
  comparison, against a file sixteen times that limit. The limit is 64 KiB
  unless the fixture's startup and its two reads of a small file do not
  fit in it on some executor; it is then the smallest power of two in
  which they do, which a row of [step 06](steps/06-slice-fixture.md) finds
  for the interpreter before any native step exists. The row holds only
  when the read itself was refused for room: the document equals a
  hand-written expectation, whose trace holds the startup events and no
  event of the entry, and the wrapper of
  [Q12](#q12-the-identity-of-a-submission) recorded exactly one request,
  whose room is below the file's size. An executor that exhausts before the
  read, in its frames or its path list, records no request and fails the
  row. The room of a native request is the context's limit minus the bytes
  the store has charged.
- **Depends.** Steps [06](steps/06-slice-fixture.md),
  [15](steps/15-ir-grants.md), [21](steps/21-ir-host.md),
  [32](steps/32-submission-evidence.md),
  [36](steps/36-agreement-registration.md).

### Q17. Origins and the origin table

- **Anchor.** [06 Audit trace](../../../spec/06-runtime.md#audit-trace),
  "Origins"; [06 Traps](../../../spec/06-runtime.md#traps);
  [Nexus design](../../nexus/design.md).
- **Question.** "Nothing numbers origins", and "The interpreter, native
  code, and the trace of a trap write the same record". The execution IR
  and the descriptor of the tree hold an origin as an ordinal into a table,
  and the harness of the tree prints the ordinal.
- **Ruling (integrator).** The table is private to the artifact: an
  instruction holds an index, the table holds span records, and every
  observation, event, and diagnostic holds the record. The index never
  leaves the process. The table's digest is the "identity of the
  source-origin mapping" of [Q8](#q8-what-admission-checks-and-where-the-facts-are-carried).
  The digest shows the integrity of the object, that the table the
  launcher reads is the table the generator wrote; it binds the mapping to
  nothing outside the object.
- **Depends.** Steps [02](steps/02-exec-vocabulary.md),
  [18](steps/18-descriptor-admission.md), [23](steps/23-launcher.md).

## Building and linking

### Q18. The build diagnostics without a build command

- **Anchor.** [07 Runtime and tool failures](../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures);
  [05 Command surface](../../../spec/05-tooling.md#command-surface);
  [owner table](../m0/owners.md); [M4 README](README.md#not-in-this-milestone).
- **Question.** The owner table gives `@tool.unsupportedTarget`,
  `@tool.missingLinkTool`, `@tool.linkFailed`, and
  `@tool.incompatibleArtifact` to M4, and `vibra build` is not in this
  milestone. A corpus case needs an operation, and no operation reaches a
  build.
- **Ruling (integrator).** The first three are produced by the build
  pipeline's library entry and held by host tests of `vibra-build`, each
  naming "the exact target and toolchain" in its message; the fourth is
  produced by the launcher and held by host tests of the bridge and by the
  linked executable. No corpus case expects any of the four in this
  release, and the coverage audit lists them as host-only with this
  sentence. `vibra build` stays `@tool.unavailable`.
- **Depends.** Steps [18](steps/18-descriptor-admission.md),
  [26](steps/26-build-pipeline.md), [27](steps/27-archive-link.md),
  [38](steps/38-m4-exit.md).

### Q19. Linking on Windows

- **Anchor.** [06 Native execution](../../../spec/06-runtime.md#native-execution);
  [06 Determinism and observability](../../../spec/06-runtime.md#determinism-and-observability);
  [Nexus decisions](../../nexus/decisions.md) N13;
  [v0.0.3 M1 feasibility](../../v0.0.3/m1/feasibility.md).
- **Question.** "Generated objects link with a static runtime archive that
  contains the Nexus kernel, the shared host and native implementations,
  and the launcher." Which linker, how the archive is built and found, what
  a machine needs for the test to run, and what the linked file is not
  claimed to be are not stated. No test of the tree links an executable.
- **Ruling (integrator).** The linker is the MSVC `link.exe` the build
  pipeline discovers through the Visual Studio installer's locator and the
  Windows SDK's library directories, never through `PATH`. The archive is
  the static library of the bridge crate, built by one explicit `cargo
  build` of that package alone into a target directory of its own, once
  with no feature (the system profile) and once with the feature `harness`;
  a test reads its location from that directory and fails, on Windows, when
  it is absent. A machine needs the MSVC x64 build tools and a Windows 10
  or 11 SDK, which the workflow's Windows runner has; on Windows a missing
  tool fails the row with `@tool.missingLinkTool`, and on Linux and macOS
  the row prints `NOT RUN: no native target on this platform`. Not claimed
  in this milestone: a byte-identical executable (the object is, and a row
  shows it); an executable that runs on a machine without the Visual C++
  runtime; a signed executable; any other linker; an archive shipped with
  the toolchain.
- **Depends.** Steps [26](steps/26-build-pipeline.md),
  [27](steps/27-archive-link.md), [38](steps/38-m4-exit.md).

### Q20. How a case reaches three executors

- **Anchor.** [07 Conformance profiles](../../../spec/07-diagnostics-and-conformance.md#conformance-profiles);
  [07 Case operations and inputs](../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs);
  [07 Differential execution](../../../spec/07-diagnostics-and-conformance.md#differential-execution).
- **Question.** `nativeV1` has no case "of its own: it runs the executable
  cases of `interpreterV2` on native code", and "The runner reports, per
  profile and executor, the counts of passed, failed, unknown, and
  unavailable cases", with "a missing executor is reported missing". No
  manifest field selects an executor, and the runner of the tree counts by
  profile alone.
- **Ruling (integrator).** No manifest changes. The differential driver
  reads the parity inventory: for each row it runs the case's one manifest
  on each executor whose cell is `matched`, the interpreter once and the
  stepper and native code at each quota, and compares each observation
  with the case's expectation. The runner prints one line
  per executor of `nativeV1` beside its profile lines: `stepper` on every
  platform, `native` on Windows, and `native: missing` on Linux and macOS
  with the reason. In this milestone the lines are reported and `nativeV1`
  is not claimed; the corpus gate stays the count of the profiles the
  release claims.
- **Depends.** Steps [04](steps/04-harness-seam.md),
  [30](steps/30-stepper-executor.md), [31](steps/31-native-executor.md).

## The slice

### Q10. The fixture and its file operation

- **Anchor.** [M4 scope](README.md#scope); [Nexus plan](../../nexus/plan-v0.0.2.md),
  X2-03 and X2-04; [03 Standard operation inventory](../../../spec/03-effects.md#standard-operation-inventory).
- **Question.** The scope lists what the slice contains and names neither
  the file operation nor the program. The Nexus plan names `fs.readText`
  through `DirReadText`.
- **Ruling (integrator).** The operation is `fs.readText` through a
  `DirReadText` leaf. The target binds two leaves: `@args`, an
  `@host.env.args` recipe, and the directory, an `@host.fs.directory`
  recipe whose resource is `@argumentPath` at index 0 of `@args`. Startup
  therefore acquires two grants and performs one read, of the arguments,
  which is invocation 1; the entry is invocation 2, each awaited plan the
  next ordinal, and its read the one after. A row of
  [step 17](steps/17-ir-plans.md) starts the entry at ordinal 5, so an
  executor that numbers from 1 fails in both places. The fixture
  is one binary target whose entry builds a `RelativePath`, builds one plan
  of a procedure that has a `requires … else` and performs the read, awaits
  that plan twice, calls a function whose bare `requires` is discharged at
  the call, and returns an `ExitCode`. Its variants move one thing each: a
  false guard, a missing file, a refused required leaf, an absent optional
  leaf, a path the invariant rejects, and a non-zero code. Each is a
  `workspaceRun` case with a hand-written expectation that passes on the
  interpreter before any native step uses it.
- **Depends.** Steps [06](steps/06-slice-fixture.md),
  [17](steps/17-ir-plans.md), [25](steps/25-lower-host.md),
  [36](steps/36-agreement-registration.md).

## Where the documents differ

Each row is a difference between the specification on this branch, the
Nexus plan or pull request 415, and the tree. The specification governs.
Pull request 415 was written against the retired spelling of atoms and the
retired statuses; where a row names it, this plan follows the specification
and the pull request is closed or rewritten by its owner.

| Topic | Specification | Nexus plan or pull request 415 | Tree | Followed here |
| --- | --- | --- | --- | --- |
| compiled against | one checked IR, one broker | X2-01 moves the track | the seven native crates use the five `-v1` crates | steps 02, 05, 07 |
| exit statuses | application code, 1001 to 1004 | 0, 6, 5, 3 | 0, 6, 5, 3, and 3 for admission | [Q9](#q9-the-exit-status-of-each-ending) |
| artifact refusal | `@tool.incompatibleArtifact` | a `runtime` code in the retired spelling | the retired spelling | [Q8](#q8-what-admission-checks-and-where-the-facts-are-carried) |
| authority of an executable | approved recipes | the system provider, ambient | the system provider, ambient | [Q2](#q2-where-a-built-executables-grants-come-from) |
| defect traps | two, on every executor | the host-value trap is not a native trap | atoms of retired traps | both traps exist on native code; step 05 |
| build manifest | `@build.v2`, `@buildIdentity.v2` | a `v1` native manifest with its own fields | none | [Q3](#q3-the-portable-semantic-inputs) |
| parity inventory | "every executable case once, with its owner" | `conformance/native-parity.tsv`, a column per executor | none | [Q5](#q5-the-parity-inventory-and-the-gap-inventory) |
| observation of the harness | "a versioned observation document" | an untyped dump typed by the runner (N54) | an unversioned record | [Q7](#q7-the-harness-observation) |
| origins | span records; "Nothing numbers origins" | an ordinal table | ordinals printed | [Q17](#q17-origins-and-the-origin-table) |
| error-variant flag | forbidden | a field of the descriptor | a field of the descriptor | removed in step 18 |
| unsafe code | one bridge | the bridge only (rule 6) | the bridge and `vibra-fs-scope` | [Q4](#q4-the-second-crate-with-unsafe-code) |
| the old suite's tests | none | [the remainder list](../../nexus/x2-01-remainder.md) moves them | the old conformance crate is gone | the list's rows are owned by the steps the [architecture](architecture.md) names, or by the gap inventory |
| `build` | in the command surface | `build TARGET` in X3 | `@tool.unavailable` | unchanged; [Q18](#q18-the-build-diagnostics-without-a-build-command) |
| WebAssembly | none | none (N55) | none | unchanged |
| status banners of the chapters | "none of this chapter is implemented" | | the interpreter, the broker, and the tools exist | the release's exit owns the banners, not this milestone |
