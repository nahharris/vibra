# v0.0.4 M5 · Foundational libraries

A programmer can combine nine library areas in an offline data packer,
reuse the separately maintained M1 CBOR library and verify the result in
another implementation. Read the [profiles and quality gate](../libraries.md),
[decision register](../contracts.md) and [implementation handoff](../handoff.md).

## Gate map

Enter `v0.0.4/m5` after [M4 exit](../m4/README.md#gate-map).
Bring the M1 CBOR releases forward unchanged as pinned inputs.
Start at [01](steps/01.md). The library code uses ordinary Vibra packages
where possible. Any new compiler primitive must be justified and specified
before implementation. No dependency on the M6 scheduler is permitted.

| Gate | Stories | Steps and evidence |
| --- | --- | --- |
| Words and data | 16 | 02–05 and 09 verify bit widths, byte order and encoded text against independent values |
| Numerical work | 17 | 06–08 cover domains, exceptional values, accuracy and reproducibility |
| Configuration | 18 | 10–14 load equivalent checked configuration through JSON and a documented YAML subset |
| Compression | 19 | 15–19 verify checksums and cross-read DEFLATE and zlib streams |
| Consumer and exit | 16–19 | 20–21 demonstrate one offline program and the complete quality matrix |

## Step table

Rows describe integration outcomes. Package development belongs in its
own versioned source. Only qualified revisions count toward this gate.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 01 | Contract | [Freeze library boundaries and quality criteria](steps/01.md) | — | not started | — |
| 02 | Bits | [Define exact unsigned word operations](steps/02.md) | 01 | not started | — |
| 03 | Bits | [Add modular arithmetic and bit counts](steps/03.md) | 02 | not started | — |
| 04 | Binary | [Read bounded binary fields](steps/04.md) | 02 | not started | — |
| 05 | Binary | [Write binary fields and pack bits](steps/05.md) | 04 | not started | — |
| 06 | Math | [Specify and deliver checked numerical helpers](steps/06.md) | 01 | not started | — |
| 07 | Math | [Qualify floating roots and powers](steps/07.md) | 06 | not started | — |
| 08 | Math | [Qualify logarithmic and trigonometric functions](steps/08.md) | 07 | not started | — |
| 09 | Encoding | [Encode and decode text representations of bytes](steps/09.md) | 05 | not started | — |
| 10 | Parsing | [Compose parsers with precise failures](steps/10.md) | 01 | not started | — |
| 11 | JSON | [Parse and emit JSON values](steps/11.md) | 10 | not started | — |
| 12 | YAML | [Parse configuration mappings and sequences](steps/12.md) | 10 | not started | — |
| 13 | YAML | [Emit and independently validate YAML](steps/13.md) | 12 | not started | — |
| 14 | Data | [Share typed decoding across configurations](steps/14.md) | 11, 13 | not started | — |
| 15 | Checksum | [Compute incremental checksums](steps/15.md) | 03 | not started | — |
| 16 | Compression | [Inflate stored and fixed blocks](steps/16.md) | 05 | not started | — |
| 17 | Compression | [Inflate dynamic blocks](steps/17.md) | 16 | not started | — |
| 18 | Compression | [Produce interoperable compressed streams](steps/18.md) | 16 | not started | — |
| 19 | Compression | [Read and write zlib containers](steps/19.md) | 15, 17, 18 | not started | — |
| 20 | Program | [Build a portable offline data packer](steps/20.md) | 08, 09, 14, 19 | not started | — |
| 21 | Evidence | [Qualify the library set and consumer](steps/21.md) | 20 | not started | — |
