# M3 repair scenario: seeding

This document records the seeding of the repair scenario that
[`registration.md`](registration.md) registers.

## The seeder

The seeder is one session of the model `claude-fable-5-2`, separate from
the runner's session, as [Roles](registration.md#roles) says: neither is
started from the other and neither receives a message of the other. It
plants the defect and writes the sealed file, as
[Seeding](registration.md#seeding) says.

## The failing selector

```text
@tests.main."a read past the reader's limit is logged as exceeded"
```

## The sealed file

The SHA-256 of the sealed file `seed.txt`, in lowercase hexadecimal:

```text
83fa0ac5739d44486cd46d08914055eabf420d15314ee48472009429cdd46d63
```

## The seeded commit

The seeded commit is the commit of `v0.0.2/m3-repair` that first holds
`examples/repair/seeded/`. Its hash is recorded below by the commit that
follows it.
