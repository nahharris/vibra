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
On PRs it compares the entire checked merge tree with the exact base parent,
checks both parent IDs and logs every path. Renames count as removal and
addition. The job summary explains the selected scope. In both host and
full PR matrices the [long host suites](#long-host-suites) follow their
dependencies.

| Scope | Inputs and checks |
| --- | --- |
| `docs` | Only allowlisted contributor and planning prose. The plan job suffices. The root README, specification, reference and manual have executable readers and remain outside this set. |
| `focused` | Existing independent Rust integration modules, shared name vectors and isolated actor source. Run each affected crate's tests and lints on Linux and Windows plus formatting, documentation and cross-crate source audits on Linux. |
| `host` | Recognized integration modules needing installation or publication controls, and the conformance harness's own build and exhaustion fixtures. Run the full PR host test and lint matrix. The language corpus and release bundle do not consume these test inputs. |
| `full` | All other PRs, including language fixtures, shared helpers, production compiler changes, build files and uncertain comparisons. Run the normal Linux and Windows matrix with the separate corpus, packaging and clean-machine checks. |

The union of affected crates runs together. Any broader input wins.
The bridge scans codegen tests, the host includes the filesystem adapter's
Windows test module, and the host and interpreter both read the name
vectors. These dependencies are outside Cargo's graph. The Linux lint or
focused job uses its pinned toolchain to check workspace isolation and
that the actor kernel still has no consumers. This lets the planning job
dispatch code checks without installing a second copy of Rust.
A missing or invalid plan fails CI. Keep the allowlists narrow and review
them whenever a test reads a new input or imports another crate's helpers.
A new or deleted Rust module requires full CI. A renamed test filter that
matches nothing must fail the [source audits](../../.github/scripts/check-source-audits.sh).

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
* A **lower PR** keeps the ordinary selection for its own merge diff.
  For edits to existing Rust sources, optionally with their integration
  tests, planning prose and execution-target experiments, it runs the
  dependency-selected host matrix. The tip covers the independent language
  corpus, release bundles and clean installation. Manifests, installer
  edits, new language cases, new source files and unknown inputs keep
  their normal broader checks.
* To defer integration the planner must find one path to a tip whose
  head contains the current head. It records that PR and SHA in the job
  summary. A fork, stale comparison, ambiguous path, missing parent,
  snapshot of 100 or more PRs or API error keeps unpruned integration.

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
finish and PRs without a green revision. The report measures the CI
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
