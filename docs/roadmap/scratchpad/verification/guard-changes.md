# What can an old caller still assume?

Status: unscheduled research, non-normative

A library drops an `ensures`. The body stays the same. Every test passes.
A caller outside the workspace has just lost the fact it used to discharge
its next call. Could an edit preview show the loss while the author can
still decide whether it was intended?

## What the preview already knows

On [main at 1e27358][main], [M3](../../v0.0.2/m3/README.md) is planned.
The [M3 draft](https://github.com/nahharris/vibra/pull/423) at `c7b928f`
already [compares the two snapshots][report]. An `@claim` entry in
`EditPlan.postconditions` gives the old and new identities. The plan also
reports witness changes, diagnostics and the approvals it would void.
[Upgrade and repair](../../v0.0.4/m1/README.md) already calls for classifying
changes to public claims, nominal types and authority.

The missing question is directional. Given two different contracts, can
the new one replace the old for callers that respected the old one?
[Verification](README.md#stages) compares an implementation with an
interface member. [Blue sky](../blue-sky/spec/04-claims.md#strength-checks)
asks whether one claim constrains its witnesses enough. Here the two sides
are successive versions of one public function. Neither side needs a
known caller.

## Two ways to lose a promise

Consider this illustrative library function.

```vibra
fn confirm
  takes {enabled: Bool}
  returns ok: Bool
  ensures ok
  visibility @public
  do
    return Bool.true()
endfn
```

Make each edit separately. Leave the body alone.

| Edit | What to show beside the changed claim |
| --- | --- |
| Add `requires enabled` | Lost call. `confirm(Bool.false())` met every old requirement. It fails the new one. |
| Remove `ensures ok` | Lost guarantee. At `enabled = false`, the new contract permits `ok = false`. The old one excluded it. |
| Rename the result and its occurrence in the guard together | Same promise in both directions, even though the [text in the claim][claim] changes. |

The second row is a counterexample to **refinement**. Running this body
still returns true. A skill can teach the distinction in two questions.
“Which argument can I no longer pass? Which result can I no longer rule
out?” If the task was a body repair, keep the guard. If the task was to
relax the promise, show the lost fact to the reviewer.

## The test on paper

Liskov and Wing, [*A Behavioral Notion of Subtyping*][lw] (abstract), ask
that “any property proved about supertype objects also holds for its
subtype objects.” Borrow the caller's point of view. Vibra needs no
inheritance to ask this question.

Incer, Benveniste and Sangiovanni-Vincentelli,
[*Some Algebraic Aspects of Assume-Guarantee Reasoning*][ag]
(§2.2, definition 8 and proposition 1, [alphaXiv][ag-index]), describe
“a specification accepting more environments” as a refinement of one
accepting fewer, with the inclusion reversed for implementations.
For one call, take the input as the environment and compare the permitted
returns on inputs the old caller could supply.

Let `P(x)` be the bare `requires` and `Q(x, r)` the bare `ensures`.
An absent clause is true. Look for either row below, in order.

| Counterexample | Condition |
| --- | --- |
| An argument the new contract excludes | `P_old(x) ∧ ¬P_new(x)` |
| A result newly allowed on a shared input | `P_old(x) ∧ P_new(x) ∧ Q_new(x, r) ∧ ¬Q_old(x, r)` |

Dropping a requirement may open new inputs. The old guarantee imposes
nothing there. Comparing the two result predicates everywhere would
wrongly flag a new result on such an input. Run the comparison backwards
as well to distinguish a strict refinement from equivalent guards.

The conclusion covers only the written guards on calls and returns. It says
nothing about termination, equality of bodies or whether the finite
[guard rules](../../../spec/02-type-system.md#bare-guards) can still prove
every client's obligations. Recheck the callers in reach. A lost proof
and a concrete counterexample are different evidence.

A useful control comes from [MutDafny](https://arxiv.org/abs/2511.15403v2)
([alphaXiv](https://www.alphaxiv.org/abs/2511.15403)), which mutates
bodies to probe specifications, and [DSpec2Test](https://arxiv.org/abs/2609.29713)
([alphaXiv](https://www.alphaxiv.org/abs/2609.29713)), which generates
tests from specifications. For the lost guarantee, try returning false
in copies of both versions. The original promise should reject that body.
Deleting the guarantee should let it through. This makes the cost of the
edit visible without claiming the author made that second change.

## Smallest experiment

1. On paper, pair the same resolved public, non-generic `fn` in two checked
   snapshots. Fix the signature apart from binder spelling. Use one `Bool`
   argument and result, with only binders, Boolean constants and fixed
   Boolean operations in bare guards. Bind names by position. An unchanged
   guard text that calls a changed helper is outside this fragment.
2. Enumerate both inputs and all four input/result pairs. Read the rows
   above in both directions. As a control, start with `requires enabled`
   and `ensures ok`, then drop the requirement and promise `ok` only when
   enabled. The new permission to return false when disabled is harmless
   to old callers. Flag an empty old domain or an admitted input with no
   permitted result separately so a vacuous comparison cannot reassure.
3. Mock up a note alongside the plan's claim entry with both revisions,
   declaration, clause locations or absence on each side, direction and
   the first failing assignment, false before true. Replay the predicates on that
   assignment. Use “unknown” with a reason on incomplete evidence, a limit,
   an unmatched declaration or an unsupported form. In particular,
   [`requires … else`](../../../spec/02-type-system.md#guards-with-else)
   can return early and skip `ensures`, and `ensures … else` can return
   a value that fails its predicate. Neither is a bare guard.

Give one group the plan alone and another the same plan with the note.
Give both the three edits, the newly admitted input control and an `else` case in
shuffled order. Keep exploring only if readers identify more lost calls
and guarantees without inventing a failing execution or calling an
unknown case safe. Reject any comparison whose example fails replay.
Keep approvals, guard discharge and write decisions independent of this
comparison. This is a proposed experiment, with no run or schema change.

[main]: https://github.com/nahharris/vibra/blob/1e27358ebbce4b520ddeb28ce93989a9e2709af4/docs/roadmap/README.md
[report]: https://github.com/nahharris/vibra/blob/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/crates/vibra-workspace/src/edit/operations.rs#L1480-L1520
[claim]: https://github.com/nahharris/vibra/blob/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/docs/spec/05-tooling.md#L755-L781
[lw]: https://www.cs.cmu.edu/Groups/venari/subtype-toplas.html
[ag]: https://arxiv.org/pdf/2309.08875#page=5
[ag-index]: https://www.alphaxiv.org/abs/2309.08875
