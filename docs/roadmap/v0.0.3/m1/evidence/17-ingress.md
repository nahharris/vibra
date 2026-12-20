# M1 step 17 ingress validation

Registration at c1006569, X3-11. Chapters 02 Type invariants and Conversion,
03 Filesystem policies and 06 Canonical value encoding. No new gap keys.
V2-CONTRACT-ingress-reuse must preserve a proved wrapper via From and
return the extracted byte for unchanged parts and the declared error for
a failed rebuild. Count predicate visits across reuse at both quotas.
Keep ingress-pattern-rebuild and ingress-constant as static controls.
Reject an invalid Positive held inside List(Any) before the body runs,
separate exhaustion and allow the next valid input. Reject a reply of
the wrong shape before commit and accept the following good reply.

## Construction audit

The implementation already enforces the rule. This step changes the tests,
inventory and manual. It adds no public decoder, diagnostic, schema, frame,
ABI, intrinsic or gap row.

- Source and rebuilding. The checker separates declared construction in
  `finish_call` from structural products. `predicate_call` uses the raw
  representation, and `prove::construct` discharges the bare obligation.
  Variant invariants are invalid. Step 15 compares the lowered code with
  the guard removed. Step 16 checks operand order and both Result arms for
  all three shapes. The new From implementation builds a proved ByteValue.
  Copy and pattern extraction preserve Item. The same components produce
  4 on reconstruction, while replacing the flag produces 9. The independent
  lower probe expects sample, valid, copy, valid, valid and zero live bytes
  after release. A two-module factory applies a private Token(T) predicate
  at U8 before returning either arm to its importer.
- Constants. In vibra-types, lower, expr::default_value and expr/guards
  exclude fallible constructions before callables::fold. A stored bare
  construction still owes its proof. Step 15 exercises a proved product
  inside a constant consequence via layout::constant_pieces. The new
  ingress-default rejects Enabled(Bool.true()) as a default at its span
  with @type.notConstant and accepts the same construction in the following
  function. The existing ingress-constant and ingress-pattern-rebuild
  retain @contract.refuted and @contract.unproved.
- Decoding. Workspace decode_counted compares the parameter encoding and
  round trips the whole value after decode_declared instantiates children.
  evaluate_counted checks the variable before publication. Interpreter
  ingress::checks_of traverses interface payloads and collection elements,
  then pops child checks ahead of their parents. An invalid last element
  cannot reach even a body ignoring its argument. The reduction cap yields
  Limit, distinct from Invalid. Observation trees have no grant restoration
  path. Interpreter soundness tests cover malformed constants and defaults.
- Native execution. Interpreter construct invokes only fallible predicates
  at construction. Lower validate retains the candidate cells and passes a
  copy in structural order. Exec verification writes the call result on
  resume and checks the scalar branch. Nexus evaluation and codegen use the
  same call and branch operations through nexus_call and nexus_branch.
  The true edge builds the nominal payload and the false edge drops the
  retained cells and builds the consequence. A halt never selects false.
- Intrinsics produce primitives, library values and containers, or carry
  checked generic values from arguments and callbacks. Grant narrowing
  returns broker grants. RelativePath is a GrantSub operand. FsValidNames
  returns Bool. Existing name vectors include the empty list and rejected
  components. Both relative-path cases and slice-invalid-path stay matched.
  Reply success accepts Void, Str, Bytes and lists of Str. A names reply
  to readText traps before commit, with empty destination and unchanged
  resume and storage. A fresh context on the same driver then commits
  exactly once after advancing. Exhaustion remains distinct from a trap.

## Residuals

A temporary inventory marked all four executable ingress cases matched.
The stepper and Windows each refused ingress-constructor, ingress-conversion
(the TryFrom success and failure pair) and ingress-interface-value at
non-static contract call. Keep these pending for member support, including
dynamic dispatch at 31. Only ingress-reuse advances. See measured.log in
the archive for this deliberately failing audit.

## Verification and handback

M1 / 17 / X3-11 / m1/17-ingress-validation / standing draft #452.
Integration base c1006569 was current at fetch and merge. Archive builds
at 48960d8f, fixture LF cleanup at 23a3f340 before the successful focused
run and corpus. [Raw logs, commands, exits and archive hashes](17-logs.zip).
Rust 1.96.1 on x86_64-pc-windows-msvc. Quotas one and unbounded.

Both archives, focused 9, build 48, differential 42, coverage 30,
boundary 46, workspace 3912 passed (0 failed, 6 ignored), corpus,
fmt, Windows and Linux Clippy, rustdoc and diff check all exited 0.
An exploratory corpus run held the Windows executable open during the
first focused build (101). The same selection passed after releasing it.
The new root formats twice and rechecks. Corpus 1838 passed, 0 failed,
unknown or unavailable. Interpreter 438 matched. Stepper and Windows
each moved from 192/437 to 193/438 matched, 245 unavailable each,
0 pending agreements or differences. Native workspaceRun diagnostics
remain excluded. Linux and macOS execution stay pending for M2.
Review, CI and actual merge SHA await integration. Landing is conditional
on merge. No new blocker or open decision.
