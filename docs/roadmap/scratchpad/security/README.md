# Authentication, authorization and cryptography in Vibra

Unscheduled research · 2026-12-19 · reviewed against `1413e191362a7f4dd9f72aa3c16b587dc2f4785f`.
**Candidate for v0.0.6, timing and scope TBD.** The [release map](../../README.md)
assigns no milestone to this work. Names below are sketches. The active
specification and the blue-sky D5 deferral remain unchanged.

**Start with a protected operation.** Suppose a report service holds write
access to tenants A and B. Alice may publish only to A. The checker can
tell us that publishing performs `DirWriteText`. The runtime can keep the
write inside a directory. Neither knows Alice. The missing link is a
trusted module that checks Alice's request and uses its own narrower
authority on exactly the object it checked.

| Question | Evidence | Who enforces it? |
| --- | --- | --- |
| What could this code do? | Written effect ceiling, target admission | Checker and project tooling |
| What can this invocation actually reach? | Live grant, effective scope and remaining limits | Runtime broker |
| Whose request is this, for which audience, and how recently authenticated? | Profile-specific verified evidence | Trusted verifier |
| May that principal perform this action on this object now? | Policy, resource state and request context | Application enforcement point |
| Where can the resulting data go? | A separate disclosure policy | Only partial protection from today's types |

The first two are current mechanisms. The last three are research questions.
A positive policy answer cannot widen the target's rights. A broad grant
cannot stand in for the caller's permission. Some applications need no
principal at all, for example a CLI given a single output directory.

## What belongs in Vibra and what belongs in an application?

**Prioritize a narrow language guarantee.** A programmer should be able to
process a protected value without accidentally exposing it through a
return value, an effect or tooling. The application decides who may see
the result. The compiler and runtime need trustworthy descriptions of
the inputs, destinations and observers to enforce that decision.

| Concern | Language and checker | Runtime, standard library and trusted adapters | Application and deployment |
| --- | --- | --- | --- |
| Authentication | Reuse private representations and typed outcomes | Validate credentials with maintained protocol libraries and bind an opaque session to the channel | Choose issuers, audiences, assurance requirements, session lifetime and revocation policy |
| Authorization | Reuse effect ceilings, explicit grants and brands | Enforce scope and limits on the bound resource at use | Define principals, tenants, roles, relationships, policy engine and consistency requirements. Keep raw grants behind the operation. |
| Secret handling | Investigate a transitive ban on encoding protected values and exposing them in generic diagnostics | Provide opaque transformations, protected input and safe trace projections from the first read | Classify data, define authorized audiences and approve deliberate disclosures |
| Callback confinement | Check effects, captured authority and protected results, including errors and deferred work | Mediate indirect operations and verify dynamic destinations at every execution | Select allowed operations and supply trusted resource-to-audience mappings |
| Data labels and refinements | Explore proving that every observer satisfies a reader predicate | Supply current facts for checks that depend on live state | Define reader predicates and how facts such as membership are maintained |
| Cryptography | Reuse types and effects. Keep algorithms out of the grammar. | Use maintained libraries for pure operations and separate grants for protected key operations | Select trust anchors, key purposes, rotation, recovery and storage policies |
| Budget isolation | Keep ordinary narrowing semantics | Test fixed allocations first. Consider an atomic broker operation for dynamic partitions. | Choose isolation boundaries and provision capacity, including external quotas and audit access |

These are recommended responsibilities. Only the mechanisms identified
as existing below are assumed available. A trusted adapter may be supplied
by a deployment. Trusting an adapter requires reviewing its behavior,
including logs and failures. An interface declaration alone cannot do that.

### Suggested order of investigation

1. **Application fixture today.** Model a two-tenant report service with
   synthetic identity facts, private brands and test-world grants. Try
   bypassing the mediator, changing the destination and reusing a plan.
   Keep authentication protocols and tenant vocabulary in application code.
2. **First candidate for language work.** Test opaque secrets with pure
   transformations, protected results and trusted delivery. Include
   compiler diagnostics, provider traces and assertion failures. A private
   wrapper that still encodes its contents fails this test.
3. **Expand only on evidence.** If handlers need multiple effects inside
   callbacks, evaluate capture checking and runtime mediation. If fixed
   allocations cannot support dynamic admission, evaluate partitioning.
   If useful safe flows are rejected, try refinement-backed audience
   checks before committing to general label syntax or automated repair.

### Research and reproducible examples

| Question | Read | Run with Python 3 from this directory |
| --- | --- | --- |
| When does an approval go stale? | [Authorization at use](#why-the-check-belongs-inside-the-operation) | `python -B authority.py` |
| Can refinements express confidentiality? | [Labels, prior D5 decision and two-run criterion](labels.md) | Proposed checker experiment only |
| Can an opaque callback leak through a captured grant or plan? | [Lifty and callback confinement](lifty.md) | `python -B callbacks.py` |
| How do we bind identity and prevent quota leaks? | [Identity and budget isolation](identity.md) | `python -B budgets.py` |

The scripts exercise small models with synthetic inputs. They neither
authenticate real users nor establish a security guarantee for Vibra.

## What we can try with existing semantics

The [charter](../../../spec/00-charter.md) fixes the roots of authority.
[Grants and narrowing](../../../spec/03-effects.md#narrowing) let us
derive a child by `sub`, intersect policies by `restrict` and share limits
through `limit`. Only directory interfaces have the first two operations.
[Brands](../../../spec/03-effects.md#brands) let one module control
construction. This declaration follows the existing form.

```vibra
type ReportRoot of DirWriteText
  visibility @public
  representation @private
endtype
```

A trusted entry module keeps the original writer. It resolves a tenant
through a trusted directory map and wraps only the corresponding child.
A public constructor accepting arbitrary writers would defeat the intent.
An operation interface can have a source model, so receiving a writer or
verifier interface alone does not establish provider provenance. Keep
provider selection and evidence issuance inside the trust boundary.

**Two useful interfaces to compare**, shown as signatures in prose.

- A pure `decide(subject, action, resource, facts)` returns a decision
  with a reason. Good for previews, policy tests and explanations.
  Anyone can ignore the answer if they also hold the writer.
- A procedure `publish(service, session, reportId, contents)` returns a
  typed outcome. Only this module holds the writer. It resolves one
  canonical report, checks the session and policy for that report, then
  uses the bound child and resolved path internally. Never accept a second
  destination from the caller. Bind the content version too when approval
  depends on what was reviewed. Give the caller neither the child nor
  a reusable Boolean authorizing later work.

For a local snapshot and a clock read the latter can have
`performs {WallClock DirWriteText}`. A pure decision over supplied facts
adds no effect. A live policy lookup would need a further operation and
grant. Calling a pure function on yesterday's facts cannot establish
freshness. The active [inventory](../../../spec/03-effects.md#standard-operation-inventory)
has clocks and random bytes, but no network, identity or key service.
The [manual](../../../manual/features.md) records platform limits.

### Why the check belongs inside the operation

[Cold plans](../../../spec/03-effects.md#cold-plans-and-performed-rows)
can run repeatedly. A bare `requires` applies at construction. A
`requires … else` runs on each await, but a pure predicate on captured
inputs still sees the same snapshot. Read live facts inside the procedure.
Never return a prechecked raw write plan to an untrusted caller.

Run [authority.py](authority.py) with Python 3 from this directory.
It enumerates four parent scopes and two successive uses, each with two
targets, two session states and two policy answers for A. Initial application
approval is for A. The unbound variant models an API that accepts a separate
destination at use. The oracle permits only current, allowed writes to A
within scope.

| Strategy | Unsafe uses among 512 | Missed permitted uses |
| --- | ---: | ---: |
| Check only the grant after initial approval | 224 | 0 |
| Also recheck the session and permission for A, then use caller's target | 32 | 0 |
| Also bind the destination to A | 0 | 0 |

These are exhaustive counts for 256 toy histories, not probabilities or
Vibra test results. The model assumes one atomic snapshot per use and
independent attempts. It omits mutable aliases, quotas and concurrent
updates. A policy change **between** lookup and write defeats a promise
of immediate revocation. For that promise the resource service needs to
check a version and commit under the same consistency boundary. Otherwise
document authorization as of the check and the acceptable stale interval.
[Zanzibar, USENIX ATC 2019](https://www.usenix.org/conference/atc19/presentation/pang)
shows why ordering ACL and content changes matters. A directory write
alone offers no such transaction. A retry after an unknown outcome also
needs an application idempotency contract.

Evidence to revisit includes the [host broker](../../../../crates/vibra-host/src/broker.rs),
[broker tests](../../../../crates/vibra-host/tests/it/broker.rs),
[rejected brand construction](../../../../conformance/cases/GRANT/V2-GRANT-brand-forged/case.toml)
and [accepted repeated await](../../../../conformance/cases/EFFECT/V2-EFFECT-proc-await-twice/case.toml).
The latter two are static cases. Neither tests application authorization.

## Authentication as evidence

Keep raw credentials, parsed claims, verified identities and active
sessions distinct. For a login, a trusted adapter consumes a protocol
response and prior request state. For an API, a different adapter validates
an access credential for that service. Use separate private types and
return typed failures. Avoid a universal `Authenticated` flag.

- [OpenID Connect Core §3.1.3.7](https://openid.net/specs/openid-connect-core-1_0.html#IDTokenValidation)
  ties an ID token to an issuer and client and checks the nonce when
  supplied. [RFC 9068 §4](https://www.rfc-editor.org/rfc/rfc9068.html#section-4)
  gives JWT access tokens a different profile and resource audience.
  Test that a valid login token cannot substitute for API authorization.
  Delegate full protocol validation to maintained implementations.
- Preserve the issuer and subject together, intended audience, principal
  kind (user or client), validity window and any verified authentication
  time or assurance needed by policy. Missing assurance cannot satisfy
  a step-up requirement. A recent token issuance need not mean recent
  authentication. Keep tenant membership in authoritative application facts.
- A verifier over fixed public inputs can be pure. Fetching keys, reading
  time, consuming a challenge or checking a session store requires explicit
  authority. For a single-use challenge, test two simultaneous completions.
  Only an atomic consume can make the second fail reliably across workers.
  A copied private value supplies no such guarantee.
- Reject invalid evidence, distinguish unavailable verification internally
  and withhold the protected action in both cases. Return only safe public
  errors. Revalidate external data on ingress, including after persistence.
  Never reconstruct trusted evidence from an arbitrary decoded record.

## Authorization choices

Start with a typed action and resource plus a pure policy over supplied
facts. Roles can be facts, ownership an attribute, and group membership
a relation. Keep the choice of policy engine outside the grammar.

| Candidate | Payoff | Counterexample or cost |
| --- | --- | --- |
| Private purpose-specific wrapper around a child grant | Easy delegation within one program | A retained child outlives a role change. Use only for durable delegation. |
| Mediated operation with a fresh check | Handles dynamic permissions | Any parallel path to the raw grant bypasses the check. Audit the call graph and captured plans. |
| External policy engine | Central rules and independent validation | Policy errors and stale entity data can change the result. Specify both. |
| Transferable restricted credential | Cross-service delegation | Credential copying, audience and expiry become protocol concerns. No serialization of live grants. |

[Cedar's evaluation rules](https://docs.cedarpolicy.com/auth/authorization.html)
include default denial and forbid precedence, but an erroneous policy can
be skipped. Test a matching permit alongside a failing forbid. For sensitive
writes, treat evaluation diagnostics as indeterminate and refuse the write,
accepting that unrelated errors can reduce availability. Keep denial,
indeterminate policy and host refusal distinguishable for operators.

[Macaroons, NDSS 2014](https://research.google/pubs/macaroons-cookies-with-contextual-caveats-for-decentralized-authorization-in-the-cloud/)
offer a precedent for adding restrictions across trust boundaries.
Vibra's local attenuation has a similar direction. A remote credential is
data to verify against local policy. The receiver can use only its own
grants. Likewise, an authenticated [cluster peer](../concurrency/README.md)
does not establish the end user's rights.

## Cryptography as a library and a capability

Use established providers and high-level operations. Give each operation
the smallest authority it needs. A single `Crypto` root would hide the
difference between verifying a public document and using a production key.

| Candidate operation | Proposed home | What the caller holds |
| --- | --- | --- |
| Digest public bytes or verify a signature over supplied bytes | Pure library if deterministic and fully local | Data and an explicitly trusted public key for verification |
| Obtain fresh random bytes | Existing `RandomBytes` effect | Bound random source, subject to the trace caveat below |
| Sign a release manifest | Proposed `ReleaseSign` operation | Non-exportable signing grant scoped to a key and purpose |
| Seal or open a tenant record | Separate proposed `RecordSeal` and `RecordOpen` operations | Only the direction, tenant and key versions needed |
| Rotate, destroy or export keys | Separate administrative plane | Excluded from ordinary application grants |

A successful signature check says nothing about whether the supplied key
belongs to the right issuer. Bind trust configuration separately. A signing
grant should accept the intended structured manifest and have the provider
validate purpose and canonical representation. An unrestricted byte signer
would allow unrelated uses. Define precisely which bytes a protocol signs
before choosing a serialization. Keep key material behind the provider.
A key ID names a resource and confers no authority.

[Tink's AEAD guide](https://developers.google.com/tink/aead) gives a
useful record API. Bind the expected tenant, record ID and format version
as authenticated associated data derived from trusted context. Associated
data is visible. Copying a sealed record into another tenant should fail
to open. Replacing it with an older valid version for the same context
requires separate rollback protection. Prefer provider-managed randomness
and [key management](https://developers.google.com/tink/key-management-overview).
Specify unavailable provider, denied scope and invalid protected data as
typed outcomes without leaking provider internals.

A host-managed key operation would need an embedded standard interface,
registered host binding, target recipe, scope semantics, limits, test
provider and trace contract. Internal provider work belongs in that
operation's documented authority. If Vibra code itself fetches data or
requests randomness, its performed row must include those operations.
A source package cannot declare a new host binding today.

### Secrets and observations come first

[Opaque callbacks and Lifty](lifty.md) explores how to process a secret
without giving the caller unrestricted access to the result.

See [Can refinements carry security labels?](labels.md) for the earlier
blue-sky proposal, the D5 deferral and a concrete two-run test.

Two existing rules interact badly with credentials.

1. [Private representation](../../../spec/02-type-system.md#representation-visibility)
   hides construction and fields. [Structural encoding](../../../spec/02-type-system.md#interfaces)
   still admits a private wrapper over `Bytes`. A grant-containing type
   already fails that bound. A plain secret wrapper needs additional rules.
2. The [audit trace](../../../spec/06-runtime.md#audit-trace) records
   canonical host arguments and complete results with named redaction
   profiles. A grant projection omits usable credentials, but that says
   nothing about bytes obtained through an ordinary read. The [system
   random adapter](../../../../crates/vibra-host/src/system/random.rs)
   uses `getrandom`. Even excellent randomness loses secrecy if the
   result is recorded. Wrapping bytes after the read is too late.

First experiment with handles that keep secrets entirely outside source.
For unavoidable in-process data, investigate a compiler-recognized
`Secret(T)` excluded transitively from encoding, generic printing,
assertion dumps and implicit diagnostics. Design a protected input path
and safe projections **before** the first observation. Record operation,
safe correlation ID, policy version and coarse outcome. Exclude raw
tokens, plaintext, random material and provider messages. Check startup
failures, nested containers, test diffs, crash artifacts and tooling too.
Use synthetic fixtures for replay. A redacted event cannot reproduce
the original secret result by itself.

[Rust secrecy 0.10.3](https://docs.rs/secrecy/0.10.3/secrecy/trait.SerializableSecret.html)
illustrates explicit serialization opt-in. Even a strict wrapper cannot
prevent disclosure after extraction. A procedure allowed to open records
and write stdout could leak one bit by choosing which public string to
print. An effect row permits both operations and tracks no dependency
between them. [Jif](https://www.cs.cornell.edu/jif/) tracks confidentiality
and integrity with labels. [Fable](https://www.cs.umd.edu/~mwh/papers/fable.pdf)
separates policy code from clients and connects labels to protected data.
Those are stronger research directions if we need to constrain implicit
flows or trusted release of information. They require rules for branches,
errors and callbacks. No claim here covers timing, memory erasure,
malicious native code or a compromised provider.

## Experiments that would change the recommendation

1. **Try the module boundary first.** Build a synthetic two-tenant fixture
   using a test-world writer. Prove with observations that denial causes
   zero writes, an allowed A write reaches only A, and a second await
   after a policy change is checked again. Supply changed facts through
   a live model or clock, since a captured immutable record cannot change.
   Try forging the brand, injecting a model verifier and retaining a raw
   writer. If careful wiring is insufficient, investigate tooling that
   reports which entry grants can reach a procedure or escape in plans.
2. **Test confidentiality separately.** Put a synthetic sentinel through
   every observation above, including a failed operation. Check raw and
   encoded representations. Require useful audit correlation without the
   sentinel. Decide whether non-encoding suffices or whether users need
   enforcement after disclosure. Only the latter motivates a flow type system.
3. **Pilot one protected provider.** Compare local key storage and a
   managed signer behind the same manifest operation. Exercise wrong
   purpose, expired authorization, rotation, duplicate await, refusal and
   ambiguous completion. Compare public outcomes across model and real
   provider using disposable test keys and provider interoperability
   vectors. Keep deterministic test credentials out of production.
4. **Defer distributed promises.** Decide whether authorization is valid
   at lookup or commit, how long delegated rights survive, and who owns
   session invalidation. If the service cannot enforce the chosen rule,
   narrow the promise before adding syntax or generic revocable grants.

These experiments precede any [release design](../../design.md). The
[active exclusions](../../../spec/03-effects.md#exclusions) include
linear and revocable grants, resource-instance types and information-flow
tracking. None of them is required to try the first fixture.
