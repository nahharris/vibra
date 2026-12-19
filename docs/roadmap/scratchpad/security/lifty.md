# Liquid Information Flow Control through opaque callbacks

Research, 2026-12-19. Companion to [labels and refinements](labels.md).
Baseline `1413e191`. D5 remains deferred. The owner's proposal in this
conversation is an opaque `Secret` with callback access, checked effects
and tenant-limited capabilities. All API names and restrictions below are
experimental. This note supersedes the assumption that a caller could
directly ask the wrapper for the length of its contents.

## The interface a programmer would see

A tenant A report is opaque outside the callback. Inside, ordinary code
can process its plain text. The boundary protects everything that leaves.
Here is illustrative type algebra, with P denoting a reader policy and
E a written effect ceiling. Neither is a proposed new Vibra type parameter.

```text
mapSecret  : Secret(P, T) × (T → U)                 → Secret(P, U)
bindSecret : Secret(P, T) × (T → Secret(Q, U))      → Secret(P ∧ Q, U)
withSecret : Secret(P, T) × checkedProc(T → U, E)   → Intent(Secret(P, U), E)
```

For the last signature assume the callback reads only public inputs and
the one secret. Put a fallible callback's entire `Result` in U. The
callback's success, absence or error can all reveal the input. An
independent admission failure before opening the secret can be public
only when the decision itself is public. Restrict U initially to inert
data with no callable, plan, grant or nested protected value. Use
`bindSecret` for nested protection. A generic callback returning plain U
would let the identity function extract the value with an empty row.

For example, compute a report summary with `mapSecret`. The result
remains a secret even if it is only a count. A trusted delivery operation
can send the summary to A after checking its actual recipient. For
`withSecret`, a callback that sends two different messages to A according
to the text can be permitted. A callback that sends even one constant to
B conditionally is rejected. The callback body needs no proxy operations
on strings. All its outputs are conservatively treated as dependent.

A useful first implementation experiment can omit the effectful callback
entirely. Offer a pure transformation and a small set of trusted delivery
operations. This tests how much application code requires general callbacks.
A pure transformation still needs protection against observable failures
and termination channels. A private representation alone does not prevent
[structural encoding and observation](README.md#secrets-and-observations-come-first).

## What Lifty actually does

Primary source: Polikarpova et al., [Liquid Information Flow Control,
ICFP 2020, author manuscript v3](https://arxiv.org/abs/1607.03445v3)
([paper](https://arxiv.org/pdf/1607.03445)). The distinction between
checking and automated repair matters for Vibra.

1. **Protect a computation.** Sections 3.1–3.2, figures 5–7, hide the
   representation of `TIO a <i,o>`. Input predicate i describes who may
   learn the result given what was read. Output predicate o bounds who
   might observe outputs. Predicates range over viewers and can mention
   application facts. Trusted atomic operations supply these specifications.
   Assigning an incorrect audience to a log defeats the proof.
2. **Check the continuation.** Figure 6 types `bind` so every possible
   viewer of the continuation's outputs satisfies the first computation's
   input policy. Its callback gets the plain value. The composite result
   retains both input restrictions by conjunction. Possible output
   audiences combine by union. A pure `return` introduces no reads or
   observers. The closest Vibra analogue is a protected callback returning
   another protected computation. An ordinary `Intent` records only roots.
3. **Recover precision.** A continuation can include a later unrelated
   public output and get rejected. Lifty's `seq` permits independent
   sequencing when the earlier result is discarded. Move an unconditional
   heartbeat outside the callback and check that its occurrence really is
   independent. A secret-dependent early exit or shared quota can invalidate
   that reasoning in Vibra.
4. **Use refinements for policy facts.** In the conference example,
   a decision becomes visible after the conference reaches its final phase.
   A trusted getter relates its result to a logical store measure. Inside
   the final-phase branch the checker can prove the required implication.
   The trusted Boolean `downgrade` rule requires proof that the result is
   false outside a condition. It cannot publish an arbitrary comparison
   such as a password match. Such a release needs a separate application
   contract.
5. **Repair is additional machinery.** Sections 3.3 and 5 locate unsafe
   reads and synthesize guards and redacted alternatives using available
   policy queries and defaults. Section 6 covers a conference manager,
   course manager and health portal. The paper reports 30–60 seconds for
   patch synthesis per case study. Those measurements say little about
   Vibra build latency. Policy logic and search are limited, and losing
   correlations can reject safe code. Start with a diagnostic showing the
   reader that violates the implication. A guessed fallback could turn a
   denial into a plausible but wrong report.

Section 4.4 proves termination-insensitive noninterference for the paper's
core calculus via an instrumented semantics and LIO. It does not prove
this callback design. Vibra adds repeatable plans, host failures, trace
projections and shared limits. [Dynamic LIO](https://www.scs.stanford.edu/~dm/home/papers/stefan%3Alio.pdf)
offers a comparison point: track a current security label at runtime and
bound it with clearance. A scoped runtime check for Vibra could instead
hold the policy fixed throughout a callback, trading precision for fewer
changes to ordinary code.

## How to check the callback

Let P be the readers allowed by every protected input. For each observable
action, require this implication for every observer r in the relevant state.

```text
observes(r, action, boundResource, state)  ⇒  P(r, state)
```

For a fixed audience this is a subset check. A tenant A grant can satisfy
it while a tenant B grant of the same interface fails. A recipient who
has access to both tenants does not make the whole B channel safe.
For multiple inputs, check **all** readers of each output against the
intersection. Opening an additional secret inside the callback requires
checking the inner operation under the intersection and retaining its
restrictions on any escaping result. Initially prohibit nested effectful
opens. An extra protected read cannot silently leave the result at P.

| Boundary | Proposed check | Failure this prevents |
| --- | --- | --- |
| Compiler | Check the complete performed row against the callback ceiling and reject roots with no trusted observation contract | Public stdout from a callback limited to tenant delivery |
| Compiler | Include captured values, indirect calls, prebuilt plans, model implementations and defaults in the authority analysis, or reject unknown cases | Capturing B's writer while declaring only A's parameter |
| Trusted binder | Associate the real resource, aliases, audit readers and shared state with an audience | Treating a directory prefix as proof of its readers |
| Runtime | At every await, establish the current policy and actual grants, then mediate every nested host call before any observable reservation, denial or trace | Reusing a previously valid plan or swapping a recipient |
| Return boundary | Keep result and callback-dependent errors protected, including across generic helpers | Returning a bit, a closure or a deferred operation to an unrestricted caller |

Current [effect rows and capabilities](../../../spec/03-effects.md)
give a starting point. Vibra passes grants as values. There is no separate
checked capture list or tenant-indexed `capabilities` clause today.
A proposed clause could bound the **actual accessible grants** transitively.
For a first experiment use closed callbacks with explicit data and grant
parameters and no opaque higher-order inputs. Permit only audited providers.
A later implementation could accept closures with verified capture
summaries. Checking a list supplied by the author without checking the
closure environment would be unsound.

For changing membership, a check at plan construction is insufficient.
Resolve the destination and check the policy at each execution. A strong
commit-time guarantee requires the resource service to validate and commit
under one consistency boundary. Treat policy-dependent denial, including
the presence of a denial event, as protected. If the check itself cannot
be made privately, reject the combination before opening the secret.
Building a plan is pure, but selecting which plan to build can carry a bit.

### One surprising observer in Vibra

See [Who pays and who can observe?](identity.md) for budget isolation,
identity verification and the allocation experiment.

[Grant limits](../../../spec/03-effects.md#limits) are shared through
ancestors. Give A and B different directories under a parent with one
invocation remaining. If A uses its child only when a private bit is set,
B can learn that bit by trying its own child. No payload crossed tenants.
Adding child limits leaves the shared parent intact. For this experiment
use independent budgets throughout the ancestry or reject that sharing.
Likewise count a shared audit reader as an observer even if payloads are
redacted. Isolate event existence, ordinals and metadata as needed.

## Reproducible D5 probe

Run `python -B callbacks.py` in this directory. [The model](callbacks.py)
fixes the protected audience to A and compares B's observations with
the private bit clear and set. Each row represents two terminating runs.

| Callback or environment | Admission | Does B distinguish the runs? |
| --- | --- | --- |
| Protected result | Allow | No |
| Conditional A-only write, isolated | Allow | No |
| Conditional write through captured B writer | Reject | Yes |
| Conditional A write with B-visible audit event | Reject | Yes |
| Plain Boolean result | Reject | Yes |
| Plain plan that B can await later | Reject | Yes |
| Conditional A write sharing B's last quota slot | Reject | Yes |
| Unconditional public marker inside callback | Reject | No |

The last row measures lost precision. Moving the marker outside the
protected computation is safe in this model. The script supplies summaries
by hand and tests admission separately from simulated observations.
It neither infers captures nor executes Vibra. It excludes time, resource
exhaustion beyond the modeled slot, nontermination and concurrency.
The two-run test is evidence about these examples only.

## What would justify more language machinery?

1. Try pure opaque transformations and trusted delivery on a two-tenant
   report. Include attempted encoding and assertion dumps. Reject any
   path exposing a secret before the callback starts.
2. If real handlers need multiple effects, test closed callbacks with
   explicit grants, protected results and isolated observations. Compare
   the same handler using an A grant and a B grant of identical type.
   Repeat an await after membership changes. Verify the host event stream,
   denial behavior and remaining quota from each tenant's perspective.
3. Add predicate inference only for demonstrated precision gaps, such as
   publishing a decision after its release phase. Start with finite
   audiences and equality facts. Keep authorization of deliberate release
   separate from proof that an output is already independent of a secret.

The open choice is whether general callback effects justify enforcing
capture, failure and observation contracts across the runtime. The pure
API gives a useful baseline for that decision without committing Vibra
to a general label syntax.
