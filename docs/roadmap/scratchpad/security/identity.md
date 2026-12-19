# Who pays and who can observe?

Follow-up to [opaque callbacks](lifty.md). Research only, against
`1413e191`. The callback model takes A and B as given. It performs no
authentication. A grant proves authority to perform an operation within
scope. It supplies no proof of an end user's identity or the audience of a
resource.

## Keep a shared ceiling without sharing the last slot

At trusted setup, allocate fixed, disjoint spending allowances **before**
opening any secret. Prefer independent roots with separately provisioned
budgets. If a shared parent is necessary, make its limit incapable of
denying any call still within its assigned share. For each bounded ancestor
and separately for calls, input bytes and output bytes, require

```text
sum of outstanding allocation caps + all other possible spending
    <= remaining ancestor capacity
```

Calculate from a consistent accounting snapshot including outstanding
reservations exactly once. Count each allocation once, including the full
allowance of every independently created sibling. Copies must share the
same allocation counters. Use worst-case reservations, including failures
and unknown completion. [Current limits](../../../spec/03-effects.md#limits)
already charge ancestors. Keep charging them as usual. The inequality
is a setup invariant, not a second debit.

For 100 calls, issue A a child capped at 60 and B one capped at 40.
Withhold the parent and any bypassing aliases. Give every request for A
a descendant of that same child. Minting a fresh 60-call sibling per
request breaks the bound. A new provider root per request can likewise
bypass an aggregate deployment cap. Ordinary pure `limit` does not
guarantee any reservation. With dynamic tenants, a trusted allocator
would need atomic admission against a private ledger. An unbounded
spending path invalidates the argument for a finite parent.

No borrowing, visible refunds or demand-driven redistribution between
distrusting observers. Reallocate only on a public schedule using
independent inputs and account for old plans still holding grants.
With one slot and two tenants either preassign it or obtain more capacity.
Making the error generic leaves success versus failure visible.

[budgets.py](budgets.py) enumerates 1,296 tuples of parent capacity,
A cap, B cap and other fixed prior spending from 0 through 5. It varies
A's actual usage and compares B's successful unit calls. All 126 covered
tuples preserve B's full cap. Among the rest, 340 yield different results.
A parent of two with caps one each works until another alias spends one.
This is a sufficient condition in a sequential unit model. It does not
test the runtime, byte reservations, identity or concurrency.

Partition by **who can see exhaustion**. Within tenant A, a restricted
payroll callback cannot safely share a counter with every A employee.
Include audit access, provider quotas, storage capacity and any visible
usage metrics in the analysis. Without isolation, reject the sensitive
combination or scope the claim to broker counters. Timing and scheduling
require separate treatment. [LIO parallel runtime research](https://link.springer.com/chapter/10.1007/978-3-030-17138-4_1)
uses partitioning for runtime resources, a precedent for this approach.

## Bind identity to the operation

1. **Authenticate the actor.** A trusted ingress adapter validates the
   credential for its intended use. For login use [OpenID Connect Core
   §§3 and 5.7](https://openid.net/specs/openid-connect-core-1_0.html#ClaimStability).
   Identify the user within that issuer by the verified issuer and subject
   pair. For a JWT access token follow [RFC 9068 §4](https://www.rfc-editor.org/rfc/rfc9068.html#section-4),
   including token type, trusted issuer, audience, signature and expiry.
   Distinguish client identities from users. Bind verified evidence to the
   request through an opaque session handle. Never accept reconstructed
   session evidence, an email address or a tenant header as proof.
2. **Authorize the action.** Resolve the requested tenant and canonical
   resource against trusted application state. Check membership, action
   and resource policy. Derive the source reader policy from the actual
   object. A service may process data without giving its caller permission
   to read the plaintext. Keep the service identity and any delegated
   user identity separate.
3. **Authenticate the destination.** For a direct reply, bind the verified
   recipient to the actual session and channel. For storage, a trusted
   provider must attest or enforce who can observe the bound resource,
   including future reads. A folder name cannot establish that. A mutable
   ACL requires continuing enforcement or an explicit weaker guarantee.
   The token's service audience is different from the data's readers.
4. **Check the callback.** Statically check effects and allowed captures
   where possible. At use, resolve every observable sink and budget
   against trusted bindings. Require its observers to be a subset of the
   source's allowed readers. Use the resulting authorized allocation,
   never a bucket chosen by callback text. Reject missing evidence.
5. **Handle changes.** Repeat checks on each await. If immediate revocation
   is promised, bind policy version, resource and operation at commit.
   Keep policy-dependent failures and traces within the protected audience.

Try a user who belongs to both A and B. A payroll report remains A-only
even when that user can write to B. Test issuer collisions, expired
sessions, membership changes between awaits, a swapped reply channel,
an unknown storage audience and a retained parent alias. These checks
are proposed service and broker responsibilities. Current Vibra has no
built-in tenant identity service.
