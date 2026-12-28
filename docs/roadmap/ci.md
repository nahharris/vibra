# CI feedback and qualification

The goal is elapsed time from opening a pull request to its first green
revision. For a repeatable comparison use the median over successful
opening revisions on their first attempt, grouped by PR kind and similar
runner load. Keep failures and all-revision timing visible too.

| Change | Target median |
| --- | ---: |
| Unrelated documentation | under 1 minute |
| Individual test or fixture | under 3 minutes |
| Isolated compiler component | under 5 minutes |
| Shared compiler or runtime behavior | under 10 minutes |
| Full qualification | under 20 minutes |

## Which jobs run

[CI](../../.github/workflows/ci.yml) checks the release design and the
[selection](../../.github/scripts/ci_scope.py), [corpus guard](../../.github/scripts/ci_corpus.py)
and [measurement](../../.github/scripts/ci_latency.py) controls in the plan job.
On PRs it compares the entire checked merge tree with the advertised base,
checks the parent IDs and logs every path. The planner fetches three
generations. The second parent must be the PR head. The first must be the
base itself or a two-parent merge whose second parent is that exact base
and whose tree is identical to the base tree. This covers GitHub's nested
test merges without treating an unrelated equal tree as a valid parent.
Renames count as removal and
addition. The job summary explains the selected scope. In both host and
full PR matrices the [long host suites](#long-host-suites) follow their
dependencies.

| Scope | Inputs and checks |
| --- | --- |
| `docs` | Allowlisted prose without executable readers and independent scratchpad files described below. The plan job suffices. |
| `readers` | Recognized inputs to document tests, including the root README, specification, reference, manual command table and coverage inventories. One Linux job runs the affected crates' [reader tests](../../.github/scripts/check-source-audits.sh). A missing group fails the job. |
| `fixtures` | Existing reader inputs or snapshots in the four groups below. One Linux job runs their host consumers, the selected language cases and fuzz smoke. |
| `focused` | Existing independent Rust integration modules, shared name vectors and isolated actor source. Run each affected crate's tests and lints on Linux and Windows plus formatting, documentation and cross-crate source audits on Linux. |
| `layer` | Compiler changes below a verified stack tip. Run one job per OS for the selected crates, with the setup and checks described below. |
| `host` | Recognized integration modules needing installation or publication controls, and the conformance harness's own build and exhaustion fixtures. Run the full PR host test and lint matrix. The language corpus and release bundle do not consume these test inputs. |
| `full` | All other PRs, including executable language fixtures, shared helpers, production compiler changes, build files and uncertain comparisons. Run the normal Linux and Windows matrix with the separate corpus, packaging and clean-machine checks. |

The union of affected crates runs together. Any broader input wins.

The [fixture selector](../../.github/scripts/ci_fixtures.py) accepts only
edits to existing declared documents of `readerV2` cases in `SRC-DECL`,
`SRC-EXPR`, `SRC-FMT` and `SRC-READER`. Manifest, layout, mixed or
unrecognized changes run full CI. The host tests read the full checkout
for manifest, formatter, CLI and coverage checks. Fuzz smoke uses the full
seed pool. The language runner gets a separate read-only copy of the
selected cases and the rule index. It runs without caching and must report
every selected ID exactly once as passing. These cases have no executable
parity rows. Partial runs cannot qualify a target. Each full Linux corpus
job also checks the partial runner against a committed case.

The execution-target experiments under `docs/roadmap/scratchpad/execution-targets/ftlc/`
are independent of the Cargo workspace. Planning checks Python syntax,
parses JSON Lines and reads Rust snippets, PowerShell scripts, CSV and text
as UTF-8. It never executes these experiments or validates their claims.
New file types fall back to full CI. Moving an input to the active tree
also includes its destination in the comparison.

Outside a verified stack, the packaged CLI also checks the command table in chapter 05. If its
text block changes or either copy cannot be read unambiguously, the PR
runs full CI. Edits mixing executable documentation with code also run
full CI. A reader check verifies the documents against the implementation.
It does not establish that a new language rule has been implemented.

The bridge scans codegen tests, the host includes the filesystem adapter's
Windows test module, and the host and interpreter both read the name
vectors. These dependencies are outside Cargo's graph. The Linux lint,
focused or document job uses its pinned toolchain to check workspace isolation and
that the actor kernel still has no consumers. This lets the planning job
dispatch code checks without installing a second copy of Rust.
A missing or invalid plan fails CI. Keep the allowlists narrow and review
them whenever a test reads a new input or imports another crate's helpers.
Deleted Rust modules require full CI. New ones qualify for the stack
exception below only in known crates. A renamed test filter that
matches nothing must fail the [source audits](../../.github/scripts/check-source-audits.sh).

### Individual tests

For one modified integration module in one focused crate, the
[selector](../../.github/ci-tests/src/main.rs) parses both Git blobs as Rust.
It compares the bytes outside existing private `#[test]` bodies, including
the signatures, attributes, imports and helpers. It requires an unconditional
module declaration and a unique spelling for each changed test in that
crate's Rust sources. Ambiguous edits, potential crate-wide declarations,
and changes to shared helpers keep the crate suite. Multi-crate changes
keep the union of suites.

The [runner](../../.github/scripts/check-focused.sh) lints the integration
target and runs the selected names with libtest's `--exact` on both hosts.
Every name must have a passing result. The job summary records the selection.
The Linux source audits still read the test sources. This saves test execution
time but Cargo still compiles the integration binary and its dependencies.
The selector has a separate lockfile and builds offline from dependencies
already fetched for the workspace. Keep their versions aligned.

For one exact lowering test, Cargo builds the test profile at optimization
level 0. The interpreter and runtime keep their package-specific settings.
Multiple tests, whole-crate runs and qualification keep the usual profile.

An edit confined to one existing top-level conformance integration module
also takes this path. Both CLI architecture checks must pass by name on
each host. Exact tests in the runner's list of in-process readers can
skip installation. All other modules and whole-crate runs build both
runtime profiles, install the CLI and verify the installed command inventory.
Review this list when adding an external process or native dependency.
For example, an isolated test-body edit outside the index walk need not
inspect every project tree. On an ambiguous body edit the whole conformance
host crate runs. Shared module roots, mixed changes and language cases keep
their broader routes. These host tests provide no language qualification.

This optimization assumes independent tests. Review new indirect readers,
macro-generated calls and shared state when changing test infrastructure.
Unknown inputs, including new proof definitions or tools, require full CI.
New proof runners need an explicit full job and reviewed input dependencies
before their work can be selected.

[Manual macOS checks](execution.md#branch-and-pull-request-model) use the
selected ref. A push to main always runs all three hosts. A PR scope
cannot establish a release gate. Record all required results against the
same candidate before claiming [full conformance](../spec/07-diagnostics-and-conformance.md#full-conformance-gate).

### Stacked pull requests

The [stack planner](../../.github/scripts/ci_stack.py) reads one snapshot
of open PRs. A child targets its parent's branch in the same repository.
Drafts count. Standing milestone branches such as `v0.0.3/m2` integrate
independent steps, so the milestone and an ordinary step each keep their
normal checks. A stack can start at a step.

* A **tip** runs the full Linux and Windows PR matrix, even on a prose
  change. All host targets, both language runs, both bundles and clean
  installation stay enabled.
* A **lower PR** keeps the ordinary narrow plans for docs, fixtures,
  readers and tests. Compiler edits including new Rust modules in known
  crates can use the [layer runner](../../.github/scripts/check-layer.sh).
  It runs Clippy and all test targets of changed crates on both hosts,
  sharing one checkout, dependency fetch and build directory per OS.
  It prepares runtime archives and installs the CLI as needed. Linux
  also checks formatting, docs, source readers and coverage inventories.
  The tip owns workspace-wide integration, corpus runs, bundles and
  clean install. A defect spanning crates may first surface there.
* The [owner selection](../../.github/scripts/ci_suites.py) also covers
  accompanying tests, documentation, tooling cases and schema inputs.
  Crate manifests, build scripts and the listed installation and worker
  helpers require a source change in the owning crate. Unknown inputs,
  workflow edits, deletions and lockfile changes retain full CI.
* To defer integration the planner must find one path to a tip whose
  head contains the current head. It records that PR and SHA in the job
  summary. A fork, stale comparison, ambiguous path, missing parent,
  snapshot of 100 or more PRs or API error keeps unpruned integration.
  The snapshot is matched to the event's PR base branch and both SHAs.
  The plan log gives the reason for a fallback.

The role is a snapshot at planning time. A new revision or base change
supersedes an older run on the same PR, including standing drafts. Title
and body edits consume no runner and supply no latency sample. Opening
a child does not cancel work already running on its parent. If a tip is
abandoned or moved to another stack without a push to the former parent,
re-run all jobs on the newly exposed tip before accepting the stack.
Check the full result on the current tip as well as each layer's own
checks. A green lower PR alone supplies no stack integration evidence.

### Shared Linux and Windows host job

For a PR that needs the host matrix, the [suite planner](../../.github/scripts/ci_suites.py)
can exclude eight test targets from the shared host job. It follows
reverse Cargo dependencies from edited sources, including development
and platform edges. Changes to Rust test files select their own crate.
Cargo still builds every library that the remaining tests need.

| Candidate crates | Additional inputs |
| --- | --- |
| actors, codegen, diagnostics, exec, native | Own crate and Cargo dependencies |
| syntax | Source-language grammar and examples in chapter 01 |
| resolve | Embedded standard library sources |
| lower | IR test fixtures, runtime projects, interface examples and the embedded standard library |

These decisions compose across changes to source, tests, documentation
and case files. For example, an execution IR change with a runtime case
and runtime chapter edit keeps exec, codegen and lower. Other host targets
outside the eight candidates always stay in this job. The independent
language jobs follow the PR scope, regardless of host test exclusions.
Deletions, manifests, workflow edits, unknown paths and pushes to main
keep all host targets. The graph check flags new candidate features
and literal imports that would evade selection. Review dynamic reads
such as directory scans when changing a test or its dependencies.

### Long host suites

For PRs on the host or full path editing existing Rust source files
or ordinary integration modules, the [suite planner](../../.github/scripts/ci_suites.py)
walks Cargo.lock from the changed source crates to every consumer,
including development and platform-specific dependencies. Each changed
test module also selects its own crate. Only the type checker and workspace
can drop out of the long suite matrix. CLI and conformance have repository-wide
readers. Accompanying manual and milestone evidence or rule and parity
tables have no readers in these two suites and retain their own checks.
The Linux graph check compares the locked edges with Cargo metadata.
Missing data, changed manifests, shared module roots, other files and main
keep all four suites.

The full path always runs the independent Linux and Windows language
corpora. A PR editing only existing Rust sources of the conformance runner
or Nexus evaluator, their tests and accompanying evidence can omit the
release bundles and clean-machine trials. Cargo metadata checks that no
shipped crate takes either tool as a production or build dependency.
All other full runs retain both fresh Windows machines. A missing package
decision keeps packaging enabled.

When the workspace suite drops out, its launch and reachability source
checks run with the Linux CLI job. The [named source checks](../../.github/scripts/check-source-inputs.sh)
also cover actor source edits, host and filesystem test inventories, child
process launches and bridge hygiene on focused PRs. Each expected test
must pass by name.

## What can be reused

The development archive builds share Cargo dependency outputs within
each job. Each invocation selects only the bridge with its own feature
set and immediately copies the result to its own profile directory.
Distribution packaging still builds its own release archive. Clean
installation, offline reproduction and runtime observations stay fresh.

On Windows PRs the portable workspace identity and evidence tests share
one Cargo invocation with the CLI probes. This avoids building separate
dependency configurations for those groups. Each of the three workspace
filters must produce a passing test alongside the CLI observations. The
host suite with its test-only hooks still uses a separate build.

Within one host job the workspace tests print their captured output once.
The publication, tool substitution and identity checks verify named results
and observations from that log. The latter two scripts still run the tests
when invoked separately without a log. The separate Linux random fallback
build and its controlled launches keep their own configuration.

Host tests share discovery of committed cases and their executable index
within one process. Scratch corpora remain independent. The read-only
host control exercises good and deliberately wrong expectations for each
executable operation. Each scheduled qualification job locks and compares
the entire corpus around the real run, even when the runner fails.
Every executable case still goes through the interpreter, stepper and
native checks under the [qualification contract](v0.0.3/contracts.md#c5-qualification).

## Measure and investigate

Use **Actions → CI latency → Run workflow** for a read-only report.
The summary and JSON include first attempts, later revisions, new attempts,
queue estimates, current waits for runners, runner time, the last job to
finish and PRs without a green revision. For each latest revision the
report separates total time queued, longest wait and total runner time.
These totals add parallel job seconds across attempts. They are not
elapsed wall time. Active waits count through the observation time.
Jobs cancelled before assignment, skipped jobs and carried-over results
do not add runner time. The JSON includes these timings per job and
attempt. The report measures the CI
workflow by default. When using multiple `--workflow` arguments, each
workflow must report the same revision, including its tested merge SHA
when available. A missing workflow cannot count as green. It does not include
review time. A push to main measures integrated qualification separately.

For local analysis with GitHub read access, run the following from the
repository root with Python 3.11+ and an authenticated environment.

```sh
python .github/scripts/ci_latency.py --repo nahharris/vibra --days 7 --limit 60
python -B -m unittest discover -s .github/scripts -p 'test_ci_*.py'
```

The report estimates load from concurrent repository runs and the
finishing chain from job timestamps. GitHub can queue work behind other
repositories. Historical runs may lack a tested merge SHA. A first run
created more than two minutes after opening is excluded from opening
revision statistics. Changes are classified by the PR's last file list,
so the workload class can differ from the executed scope. Check the
individual revisions before drawing conclusions from a small sample.

See the [build and test experiment](scratchpad/ci.md) for the remaining
proposals and the earlier traces.
