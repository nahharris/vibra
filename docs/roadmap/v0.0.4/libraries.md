# Libraries for application development

[Release](README.md) · [M1 bootstrap](m1/README.md) · [M5 gate](m5/README.md) · [Decisions](contracts.md)

Vibra programmers should be able to build a useful offline application from
independently tested packages. M1 supplies the first external dependency.
M5 adds nine library areas. The tables below describe planned coverage.
The exact API, conformance profiles, numerical domains and budgets belong
to [M1 48](m1/steps/48.md) and [M5 01](m5/steps/01.md).

## Package boundaries

Keep language roles, fundamental types and essential primitives in the
embedded [standard library](../../spec/04-programs-and-packages.md#the-standard-library).
Use separately versioned official Vibra packages for reusable algorithms
and formats. They use the same dependency and approval path as community
packages. No new loading privileges, automatic trust or registry. A library
receives data. The application holds grants and handles files and streams.

Start with the current [unsigned operations](../../spec/06-runtime.md#integer-operations),
[Bytes](../../../stdlib/src/std/bytes.vib) and [UTF-8 conversions](../../../stdlib/src/std/str.vib).
Current plain shifts saturate. Do not silently change them to implement
bit packing. If a portable implementation cannot meet the frozen requirements,
record the smallest missing operation with a measured example. Resolve
the specification before adding it. Include checker, interpreter, stepper,
native targets, schemas, diagnostics and manual evidence for any new primitive.

Package work uses the owning repository and its own test suite. The Vibra
integration row consumes the reviewed, immutable release and records its
source, license, toolchain, example and conformance evidence. Use the
normal publication authorization for external releases. Never make a
Vibra merge depend on an unmerged package change that itself needs that
Vibra merge. Land any required primitive first as a separately reviewed
vertical slice and update the graph if that split becomes necessary.

## CBOR before M5

[M1 48–50](m1/README.md#step-table) establish two retrievable releases of a
separately maintained CBOR codec written in Vibra. Use checked arithmetic,
existing byte and text operations and local path consumers during bootstrap.
Both commits must remain usable with the approved baseline without M5.
Record the package location, maintainer, license, release identifiers,
commit hashes, corpus and provenance at qualification.

Proposed profile for review against [RFC 8949](https://www.rfc-editor.org/rfc/rfc8949.html)
includes bounded integers, bytes, UTF-8 strings, arrays, maps, booleans and
null with definite lengths. Specify duplicate-key handling, offsets and
limits before promising support. Unsupported types and encodings produce
explicit errors. Require independent encode and decode fixtures.

Use an independently useful consumer that stores reproducible metadata.
One candidate upgrade concerns the difference between [core deterministic
ordering](https://www.rfc-editor.org/rfc/rfc8949.html#section-4.2.1) and
[length-first ordering](https://www.rfc-editor.org/rfc/rfc8949.html#section-4.2.3).
For example, integer keys 24 and −1 encode as `18 18` and `20`. Sorting the
encoded keys lexicographically puts 24 first. Sorting by encoded length
first puts −1 first. The decoded map can still compare equal.

A consumer that relied on the earlier default can fix its bytes by selecting
the required order explicitly. Qualify an actual change with a documented
migration and a failing unchanged consumer. Do not deliberately break the
codec, create two labels for one revision or relax the oracle. If the
releases do not exhibit that change, document another genuine byte-level
upgrade before accepting 06. Preserve the exact pair through M3 and M4.
M5 uses the qualified revision with an explicit ordering policy. Freeze
a reference decoding of its metadata alongside the M5 archive specification.

## M5 library profiles

| Area | Initial contract to specify | Evidence beyond a successful example |
| --- | --- | --- |
| Bits | Unsigned masks, logical shifts, rotations, counts and explicit wrapping arithmetic | All byte inputs, width boundaries and larger independent word vectors |
| Binary | Bounded cursors and writers, endian fields, variable integers and bit packing | Independently authored layouts, truncation at every boundary and offset overflow |
| Math | Checked helpers, rounding, constants, roots, powers, logarithms, exponentials and trigonometry | Reference values at higher precision, domain boundaries, accuracy and equal required observations across targets |
| Encoding | Hex, Base32, Base64 and UTF-8 conversion | [RFC 4648](https://www.rfc-editor.org/rfc/rfc4648.html) vectors, invalid padding and malformed text |
| Parsing | Cursor, token, sequence, choice, repetition and end-of-input | UTF-8 byte ranges, alternative recovery, zero-progress and depth controls |
| JSON | Values, parser, emitter and typed conversion | [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259.html) examples, independent reader and numeric precision controls |
| YAML | Read and write a documented configuration subset | Cross-read equivalent JSON and YAML through one checked configuration type |
| Checksums | Incremental Adler-32 and CRC-32 with explicit variants | Independent expected bytes over different chunk boundaries |
| Compression | Bounded [DEFLATE](https://www.rfc-editor.org/rfc/rfc1951.html) and [zlib](https://www.rfc-editor.org/rfc/rfc1950.html) | Decode stored, fixed and dynamic blocks. Generate stored and fixed blocks. Cross-read externally and reject a damaged trailer or excessive expansion. |

### YAML configuration profile

Use [YAML 1.2.2](https://yaml.org/spec/1.2.2/) as the reference. The
proposed profile accepts one UTF-8 document, block mappings with unique
string keys, nested block sequences, comments, plain and quoted scalars,
null, booleans and bounded decimal numbers. Specify indentation, empty
collections, escaping, line endings, numeric range and resolution rules in
01. A quoted `"false"` stays text. Emit ambiguous strings with quotes.
Preserve values on re-read. Comment and layout preservation is outside scope.

Reject duplicate keys, aliases, anchors, explicit tags, merge keys,
directives, multiple documents and unsupported constructs at a source
location. Never reinterpret unsupported syntax as a string. Distinguish
a document outside the profile from a valid configuration with the wrong
field type. The package handles application input. Vibra project files,
locks and persistent tooling records continue to use VIBON.

## Offline consumer

The proposed sample is a local data packer for a collection of sensor
captures. Its command-line entry owns all grants. The same typed configuration
can come from either a JSON or YAML input. The sample needs no live service,
actor runtime or application networking.

1. Decode input paths, bounded sample counts, a scale and an encoded device
   identifier. Check byte, path and count limits before processing. Load
   source files through scoped grants.
2. Read fixed-width samples, packed flags and lengths with the binary and
   bits packages. Use the math package for a root-mean-square summary with
   defined empty-input and overflow outcomes.
3. Compute CRC-32 for the original records, compress with zlib and include
   lengths, checksums and identifiers in deterministic CBOR metadata. Write
   the documented binary envelope. Render identifiers with Base64 or hex
   in the JSON report.
4. Read the envelope in a fresh process. Verify declared bounds, decompressed
   data and checksums. Compare the record count, identifiers, statistics and
   original bytes with independent expectations. The two configuration
   formats should yield the same result for equivalent values.
5. Run an independent reader against the same archive. Compare decoded
   content where several compressed byte streams are legal. Separately
   compare exact framing and deterministic metadata bytes. Fail a corrupted
   payload, invalid configuration, exceeded output bound and denied write
   without reporting a complete archive.

## Quality gate

- Register supported and excluded cases, public signatures, typed errors,
  precision and resource limits, representative input sizes, target matrix
  and measurable budgets before qualification. Keep resource limits on
  input, output, depth and work separate.
- Provide runnable examples and API documentation with limitations in each
  package. Link them from the language manual and feature map when delivered.
  Include a clean consumer that depends only on published APIs.
- Compare against independent frozen vectors or an independent implementation
  in both directions. Include malformed inputs, boundaries and recovery.
  A writer and reader sharing a bug can pass their own round-trip.
- Run package tests, focused Rust tests for implementation behavior, and
  independent Vibra conformance cases. Exercise the interpreter, stepper
  and actual Windows, Linux and macOS targets for executable cases, with
  separate evidence per platform. Run both full suites at each milestone exit.
- Reproduce the consumer offline from locked inputs. Record revision, target,
  compiler, workload, elapsed time, peak memory, throughput, failures and
  exclusions. Compare to the predeclared budgets. Reopen a budget or profile
  explicitly if it cannot be met. Missing evidence blocks qualification.

## Beyond v0.0.4

Keep the following candidates visible without promising release dates.

- Collections, algorithms, text and formatting, dates and time, wider
  numeric types, statistics, linear algebra and property-based testing.
- Data interchange beyond this release, including broader YAML, VIBON APIs,
  CSV, TOML, XML, MessagePack, regular expressions, URLs and identifiers.
- Gzip, ZIP, tar, Zstandard and LZ4.
- Networking and HTTP require a host integration gate. The [HTTP policy](../../spec/03-effects.md#http-policies)
  remains reserved. Authentication, cryptography and protected key operations
  need separate [authority and recording decisions](../scratchpad/security/README.md).
  Neither is implied by dependency sync, checksums or simulated worlds.
