# Can refinements carry security labels?

Follow-up: [Liquid Information Flow Control through opaque callbacks](lifty.md)
tests the owner's callback proposal against captured writers and shared limits.

Research note, 2026-12-19. The [blue-sky draft](../blue-sky/spec/03-types.md#labels)
proposed lifting labels through applications and conditions, checking
destinations and declaring releases. [Debate decision D5](../blue-sky/debate/ledger.md)
deferred that guarantee pending a named policy and a two-run test.
The [active effects chapter](../../../spec/03-effects.md#exclusions)
excludes flow tracking. This is a candidate experiment, leaving D5 intact.

## One predicate language, two questions

Consider a report whose contents happen to equal a public sample.
A predicate over the bytes alone gives the same answer for both.
The report still belongs to tenant A. A checker needs trusted information
about the source or the computation to tell them apart.

- A value refinement can say that a report ID is positive.
- A policy refinement can say that a reader may see the report when
  the reader belongs to its tenant. Attach the predicate to the type as
  trusted metadata. Never let a caller supply the label for imported data.
- A flow rule tells the checker which predicate belongs on a summary,
  a Boolean derived from the report, or an action selected by that Boolean.

[Liquid Information Flow Control](https://cseweb.ucsd.edu/~dstefan/pubs/polikarpova:2020:lifty-extended.pdf)
provides a precedent for reducing policy checks to refinement reasoning
using tagged types. [The refinement types security chapter](https://ucsd-progsys.github.io/intro-refinement-types/120/15-security.html)
illustrates a library encoding. Compare [Jif](https://www.cs.cornell.edu/jif/),
which makes security labels explicit in the language. A library experiment
needs a closed set of observers. An unrestricted unwrap or an unchecked
host trace breaks that assumption.

## A candidate confidentiality rule

For each value, let P(reader) describe its permitted audience. Public
data uses true. Combining inputs conservatively intersects their audiences
by conjoining predicates. Include the predicates of conditions that control
whether the action happens. For every possible reader, require

```text
destinationAudience(reader) implies
    dataPolicy(reader) and controlPolicy(reader)
```

The implication runs this way because every observer of the destination
must be allowed to see the input. A tenant A report can reach an A-only
inbox. A shared A/B log fails on reader B. A public constant written only
when the report is empty also fails, even if the log contains no report bytes.
The writer grant authorizes the operation. The destination's audience
requires a trusted binding to the actual resource. A path or interface
name alone cannot establish who reads it.

Use the [verification track](../verification/README.md) to explore
implication checking. Start with fixed tenant sets and conjunctions.
Reject an unproved flow. A runtime failure observable by B could itself
leak the condition. Carry dependencies through captured arguments, plan
selection, callbacks and error paths. Check each await against current
membership when membership is dynamic. Static reasoning can establish a
conditional rule while a trusted service supplies the current facts.

Keep release narrow. An authentication adapter might expose a match
decision to the requesting session while retaining the credential.
Specify the permitted result, recipient and authority explicitly. A
general ability to strip a secret label would also allow raw disclosure.
Treat integrity separately. A public request can still be untrusted as a
source of tenant identity.

## D5 experiment for tenant isolation

Fix public inputs, grants, policy, initial public state and host responses.
Vary only A's private report between empty and nonempty. With no authorized
release to B, require equal B-visible observations in both terminating runs.
Compare ordered events including presence, destination, payload, visible
errors, trace projections and final public state. Exclude timing, resource
contention and termination channels from this first experiment.

| Program | Expected result |
| --- | --- |
| Send the report to A through a private channel with no B-visible metadata | Accept |
| Always emit the same public heartbeat | Accept |
| Log the report length publicly | Reject direct dependency |
| Emit a constant heartbeat only for an empty report | Reject control dependency |
| Choose between two public write plans using emptiness, then await outside the branch | Reject captured dependency |
| Hide the payload but expose the conditional operation count to B | Reject observable metadata |

Run these against a wrapper-only baseline and a policy-aware checker.
Compare false positives as well as leaks. A conservative checker may
reject identical writes in both branches even though the observations
match. The paired runs can refute a guarantee but cannot establish it for
all programs. No such checker or experiment has been implemented here.
