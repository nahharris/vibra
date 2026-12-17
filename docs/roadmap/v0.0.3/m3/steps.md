# M3 step guides

Each numbered row is a guide together with its section's reading and
entry points, the [common tasks and matrix](../handoff.md#one-vertical-change),
[commands and evidence](../handoff.md#verification-and-handback) and the
[X3 tests](../../nexus/plan-v0.0.3.md) named by the [tracker](README.md#step-table).
Read [contract dependencies](../contracts.md) first. Work in table order.
Apply only the layers touched by the row. Keep all earlier probes green.

## Build and provenance

Read 04 Build products / 05 Command surface, Machine contracts / 06 Native execution / 07 Diagnostics are a language surface.

Start at workspace/identity/build.rs, workspace/run.rs, build/pipeline.rs, build/system.rs, cli/args.rs, cli/inventory.rs and schema.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 01 **Freeze the build contract** | Spec prerequisite. Resolve C4 and integrate C3. Publish versioned preimages, fixtures, error mapping and admission boundaries. | Check self-reference rejection, wrong major, absent optional inputs, exact sorting and independently computed digests. |
| 02 **Build a binary** | Prepare one target, validate pinned tools, link the system archive, publish the reviewed manifest and CLI result. Cover default and explicit selection on all targets. | No or ambiguous binary, library, unsupported target, stale archive, interrupted publication, successful retry and schema validation. Keep run, test and eval linker-free. |
| 03 **Identity and admission audit** | Evidence. Mutate one input at a time and reproduce every X3-23 identity test. Decode the manifest and compare embedded reports and admission data. | Source-only, policy-only, ABI-only and link-only changes. Reject swapped manifest, foreign origin table and harness archive. |

## Reproduction and install

Read 04 Build products / 05 Schemas, delivery and exclusions / 07 Required implementation suites.

Start at build/toolchain.rs, build/link.rs, codegen/target.rs, nexus-bridge/admission.rs and .github/workflows/ci.yml.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 04 **Windows reproduction** | Pin MSVC, SDK and archive inputs. Trace differing PE bytes to their producer and remove path, timestamp and debug variability at source. | Two offline paths, differing lengths, identical unsigned pair. Reject an unknown tool or archive before link. |
| 05 **Linux reproduction** | Pin driver, linker, sysroot and archive. Inspect ELF build IDs, search paths and input order. | Repeat clean comparison, perturb discovery order and refuse a substituted driver. |
| 06 **macOS reproduction** | Pin Apple driver, SDK, deployment settings and archive. Separate unsigned comparison from any signing stage. | Compare Mach-O identifiers, paths and full bytes. Reject a substituted SDK and run the final deliverable. |
| 07 **Package and install** | Bundle the CLI, standard library, system archives and profile data. Publish prerequisites and run the complete Windows workflow on a clean image. | No Rust or repository checkout. Missing prerequisite clearly identified, then install, repair, build, distribute and run from another directory. |

## Cutover

Read 00 Usable toolchain target / 04 Build products / 05 Schemas, delivery and exclusions / 06 Native execution / 07 Conformance profiles, Full conformance gate.

Start at conformance/profile.rs, conformance/runner.rs, cli/help.rs, docs/manual/features.md and .github/workflows/ci.yml.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 08 **Qualification text** | Spec prerequisite. Apply C5 only with green X3-22, X3-24 and install evidence. Synchronize required profiles in 00 and 04–07. | Review the support table against each real runner. Block on any missing platform. |
| 09 **Required jobs** | Infrastructure. Require both profiles per executable case in CI and retain stepper localization. | A missing executor, pending cell, wrong origin, failed, unknown or unavailable required case each fails the job. |
| 10 **Published inventory** | Align package metadata, README, help, manual, examples and release roadmap with measured capabilities. | Compare installed and source inventories, run documented commands and verify old release evidence is unchanged. |
| 11 **Release audit** | Evidence. Rerun both suites, offline rebuilds and clean install on the release candidate. Link final counts, audits, profiles and artifacts. | Check admission, bridge, limits, driver authority, error and exit mapping, schemas and metadata. No open capability or parity gap. |
