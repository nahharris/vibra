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

```text
a3f92d3d42de1ca162db974b0c3a7b83ec3b321e
2026-12-10T22:06:58-03:00
```

## The integrator's verification

The integrator verified the seed on 2026-12-10 without reading it: not the
sealed file, not the seeded copy, not the seeder's commit, and not the
seeder's terminal. Every number below is a count that
[`seedcheck.ps1`](../../../../../examples/repair/seedcheck.ps1) printed for
the seeded commit, on the registered binary, built from the freeze commit;
the script prints no path, atom, or text of what differs.

| Row | Result | Counts |
| --- | --- | --- |
| `check` under the pin | passed | one valid envelope, `@command.ok`, no diagnostic, one approval, `@gate`, `@current` with the pin |
| one failing test | passed | one valid envelope, `@command.testFailed`, seven items, one `@test.assertionFailed`, named by the failing selector, six `@test.passed` |
| one file | passed | 15 files in each provisioned copy, one differing, in the code under repair |
| one body | passed | 28 index records in each, none in one index only, no claim identity differing, one record that is no module with a different text |
| canonical format | passed | 12 files, `fmt` of each `payload.changed` `false` |
| `ATK-repair-seed-sealed` | passed | the sealed file is outside the repository and its SHA-256, computed by the integrator from the file's bytes, is the digest above; this document names the selector and the commit and no declaration; the runner's prompt, whose digests the registration fixed before the seeding, names nothing of the seed, and the runner's first message is the failing selector alone |

`seedcheck.ps1` ended `5 of 5 rows ok`.

The seeder's commit holds the 13 files of `examples/repair/seeded/` and
this document, and nothing else; the seeded commit is its squash with the
plan's status row.

One thing did not go as planned. A first session was started for the
seeder and took no turn, because its prompt did not reach it. After some
hours the integrator counted what it had done, without reading it: no file
changed in its working tree, no build, and no file in the sealed
directory. The integrator then asked to read that session's screen to find
the cause; the read was refused and nothing was read. The session was
stopped and a second one started with the same brief. The seeding is the
work of the second session alone.
