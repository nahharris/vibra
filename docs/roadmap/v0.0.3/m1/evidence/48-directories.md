# M1 48 Directories

03 Scope policies and Delivery, 06 Host calls and Audit trace. Register
fs.metadataStat and grant.limit, grant.sub, grant.restrict. Exercise the
host payload matrix, malformed replies and grant exhaustion. Expect file
size 5 and missing notFound in V2-GRANT-test-stat-file, all six operations
in V2-GRANT-test-each-fs-operation, and denied or exhausted children with
shared ancestor limits in the GRANT suite. Freeze at 3c49b2fb.

## Results

M1 48 / X3-19 / m1/48-directories / standing draft PR #452.
Base 3c49b2fbc0a60cc899276fa4d06db10cb0002588, still current at the
one pre-verification merge. Tested 1a1dba49526cf62c381b65aa0e57860a542bba94.
[Gate logs and measured cases](48-logs.zip).

Private ABI 24 appends fs.metadataStat at 16 and grant.limit, grant.restrict
and grant.sub at 228–230. No public registry, schema, syntax or diagnostic
change. The other five directory operations and fs.validNames were present.
All seventeen host operations now have rows. The former unsupported-row
verifier example is no longer representable. Invalid shapes, malformed
operands and out-of-range bridge positions remain rejected. The test root
counts all submissions, including refusals without a receipt. It checks
strictly increasing invocation ordinals, completed events in order and an
independent record of receipt commits against the broker trace.

The two new GRANT cases were frozen at 207f13fe and c81b2f80.
V2-GRANT-test-stat-projections reads the size and kind of a five-byte
file before a missing entry. V2-GRANT-directory-refusals rejects a parent
name and checks denied and limitExceeded with an empty audit trace.
Both sources passed two formatting checks. The original stat case and
V2-GRANT-test-each-fs-operation cover both kinds and all six operations.
The Nexus metadata allocation test checks the third kind, full-width size,
wrong reply and cleanup on exhaustion. Existing broker and adapter tests
cover shared ancestor spending, denied writes and unchanged disk contents.

The interpreter matched 491. The stepper and Windows executable each
matched 398 at unbounded and one, up from 385 of 489. Pending fell from
104 to 93, including 62 blocked on list.next and eight on text rows.
No unavailable counted as matched. No first difference. Linux and macOS
execution remain M2. Of 423 capabilities, 34 are owned by M1, 388 by M2
and one by M3. The four new Windows capabilities transfer to M2.

Windows x86_64-pc-windows-msvc with Rust and Cargo 1.96.1. Archive hashes
and dumpbin /linkermember:1 checks are in archives48.log. Both archive
checks exited 0. The common brief replaces the full workspace test with
the affected crates and their reverse dependencies. Commands follow.

~~~powershell
pwsh -NoProfile -File ../v003-m1-briefs/affected.ps1
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
git diff --check origin/v0.0.3/m1
pwsh -NoProfile -File ../v003-m1-briefs/check-table.ps1
~~~

Affected tests passed 3,325 with zero failures and five ignored, including
320 passed and one ignored in the conformance integration suite. Corpus
1,893 passed with zero failed, unknown or unavailable overall. The table check exited 1 with only `48 landed ahead of 36`.
The landed row is conditional on integration after step 36.
The remaining final commands exited 0. An earlier affected run hit a Windows executable lock
during the test build. The preliminary runner was stopped and the affected
script rerun serially. Linux Clippy passed after replacing indexed reads
in the dispatch ordering check. Documentation passed with warnings denied.
No macOS run or Linux execution. Integration review, CI and merge remain
with the integrator. Step 51 retains the host failure matrix.
