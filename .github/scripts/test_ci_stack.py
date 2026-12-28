"""Stack topology, containment and the scope ultimately sent to Actions."""

from contextlib import redirect_stdout
import io
from pathlib import Path
from unittest import TestCase
from unittest.mock import Mock, patch

import ci_scope
import ci_stack
import ci_suites


REPO = "owner/vibra"
SOURCE = ("M", "crates/vibra-codegen/src/emit.rs")
PROSE = ("M", "AGENTS.md")
LAB = "docs/roadmap/scratchpad/execution-targets/ftlc/stack/"


def branch(ref, char, repo=REPO):
    return dict(ref=ref, sha=char * 40, repo={"full_name": repo})


def event(pr):
    return dict(GITHUB_EVENT_NAME="pull_request", GITHUB_REPOSITORY=REPO,
                PR_NUMBER=str(pr["number"]), BASE_SHA=pr["base"]["sha"],
                PR_BASE_REF=pr["base"]["ref"], HEAD_SHA=pr["head"]["sha"],
                GITHUB_SHA="e" * 40)


def plan(role, changes):
    # Supply actual contents for the synthetic experiment paths. Keep the
    # lockfile and other reads on disk so we exercise the real workspace.
    read = Path.read_text
    def contents(path, *args, **kwargs):
        if path.as_posix().startswith(LAB):
            return "{}\n"
        return read(path, *args, **kwargs)

    with (patch("ci_scope.changed_files", return_value=changes),
          patch.object(Path, "read_text", contents), redirect_stdout(io.StringIO())):
        env = dict(GITHUB_EVENT_NAME="pull_request", STACK_ROLE=role,
                   BASE_SHA="a", HEAD_SHA="b", GITHUB_SHA="c")
        return ci_scope.stack_plan(env)[0]


class StackTests(TestCase):
    def setUp(self):
        root = branch("main", "a")
        first = branch("research/compiler", "b")
        second = branch("research/backend", "c")
        last = branch("research/feedback", "d")
        self.first = dict(number=1, base=root, head=first)
        self.second = dict(number=2, base=first, head=second, draft=True)
        self.last = dict(number=3, base=second, head=last)
        self.stack = [self.last, self.first, self.second]

    def test_tip_gets_unpruned_integration_even_for_prose_and_test_tools(self):
        get = Mock(return_value=self.stack)
        role, _ = ci_stack.resolve(event(self.last), get)
        self.assertEqual(role, "tip")
        get.assert_called_once()
        for edit in [PROSE, ("M", "crates/vibra-conformance/src/lib.rs"),
                     ("M", "crates/vibra-actors/src/lib.rs"), SOURCE]:
            self.assertEqual(plan(role, [edit]), "full")

    def test_lower_layers_compare_to_the_tip_including_across_drafts(self):
        for pr in (self.first, self.second):
            sha = pr["head"]["sha"]
            compare = dict(status="ahead", merge_base_commit=dict(sha=sha))
            get = Mock(side_effect=[self.stack, compare])
            role, reason = ci_stack.resolve(event(pr), get)
            self.assertEqual(role, "lower")
            self.assertIn("#3", reason)
            get.assert_called_with(f"compare/{sha}...{'d' * 40}?per_page=1")
            self.assertEqual(plan(role, [PROSE]), "docs")
            self.assertEqual(plan(role, [SOURCE]), "layer")
            self.assertEqual(plan(role, [("M", "crates/vibra-types/tests/it/sample.rs")]), "focused")

    def test_no_child_and_fork_collisions_do_not_defer_integration(self):
        self.second["head"] = branch("research/backend", "c", "someone/fork")
        role, _ = ci_stack.resolve(event(self.first), Mock(return_value=self.stack))
        self.assertEqual(role, "standalone")
        self.assertEqual(plan(role, [PROSE]), "docs")
        self.assertEqual(plan(role, [SOURCE]), "full")
        self.assertEqual(ci_stack.resolve(event(self.second), Mock(return_value=self.stack))[0], "full")

    def test_push_never_reads_pr_metadata(self):
        get = Mock()
        self.assertEqual(ci_stack.resolve(dict(GITHUB_EVENT_NAME="push"), get)[0], "full")
        get.assert_not_called()

    def test_standing_milestones_are_independent_of_their_steps(self):
        self.first["head"]["ref"] = "v0.0.3/m2"
        get = Mock(return_value=[self.first, self.second])
        for pr in (self.first, self.second):
            self.assertEqual(ci_stack.resolve(event(pr), get)[0], "standalone")
        self.assertEqual(ci_stack.resolve(event(self.last), Mock(return_value=[self.last]))[0], "full")

    def test_incomplete_ambiguous_and_moving_stacks_are_never_optimized(self):
        env = event(self.first)
        sibling = dict(number=4, base=self.first["head"], head=branch("other", "f"))
        stale = dict(self.second, base=branch("research/compiler", "e"))
        for responses in [
            [TimeoutError()], [None], [[]], [[self.first] * 100],
            [[self.first, stale]], [self.stack + [sibling]],
            [[dict(self.first, head=branch("research/compiler", "e"))]],
            [self.stack, OSError()], [self.stack, {}],
            [self.stack, dict(status="diverged", merge_base_commit=dict(sha="b" * 40))],
            [self.stack, dict(status="ahead", merge_base_commit=dict(sha="a" * 40))],
        ]:
            with self.subTest(responses=responses):
                self.assertEqual(ci_stack.resolve(env, Mock(side_effect=responses))[0], "full")
        self.first["base"] = self.last["head"]
        self.assertEqual(ci_stack.resolve(event(self.first), Mock(return_value=self.stack))[0], "full")
        for role in ["full", "", "unexpected"]:
            self.assertEqual(plan(role, [PROSE]), "full")

    def test_production_and_research_follow_cargo_and_non_cargo_readers(self):
        changes = [SOURCE, ("M", "crates/vibra-codegen/tests/it/determinism.rs"),
                   ("M", LAB + "README.md"), ("A", LAB + "backend.py"),
                   ("A", LAB + "execution.jsonl")]
        graph = ci_suites.locked_graph()
        self.assertEqual(plan("lower", changes), "layer")
        self.assertEqual(ci_suites.layer_packages(changes, graph),
                         ["vibra-codegen", "vibra-nexus-bridge"])
        for extra in [("M", "crates/vibra-types/src/lib.rs"), ("A", SOURCE[1]),
                      ("A", "crates/vibra-codegen/src/new.rs"),
                      ("M", "crates/vibra-cli/tests/it/support.rs"),
                      ("M", "crates/vibra-codegen/Cargo.toml")]:
            self.assertEqual(plan("lower", changes + [extra]), "layer")
            self.assertEqual(plan("tip", changes + [extra]), "full")
        mixed = changes + [("A", "conformance/cases/TOOL/test/case.toml")]
        self.assertEqual(ci_suites.layer_packages(mixed, graph),
                         ["vibra-cli", "vibra-codegen", "vibra-conformance", "vibra-nexus-bridge"])
        for extra in [
            ("M", ".github/scripts/install-cli.sh"), ("M", "crates/vibra-cli/Cargo.toml"),
            ("A", "conformance/cases/OTHER/test/case.toml"), ("M", LAB + "unknown.sh"),
            ("M", "crates/vibra-new/src/lib.rs"), ("D", SOURCE[1]), ("M", "Cargo.lock"),
            ("M", ".github/workflows/ci.yml"), ("M", "proofs/reader.lean"),
        ]:
            with self.subTest(extra=extra):
                self.assertEqual(plan("lower", changes + [extra]), "full")

    def test_native_stack_uses_event_branch_and_preserves_fallback_reason(self):
        env = dict(event(self.second), GITHUB_BASE_REF="refs/pull/1/merge")
        get = Mock(side_effect=[self.stack, dict(status="ahead", merge_base_commit=dict(sha="c"*40))])
        self.assertEqual(ci_stack.resolve(env, get)[0], "lower")
        env["PR_BASE_REF"] = "wrong"
        role, reason = ci_stack.resolve(env, Mock(return_value=self.stack))
        self.assertEqual(role, "full")
        self.assertIn("stale PR", reason)
        self.assertEqual(ci_stack.resolve(event(self.first), Mock(side_effect=ValueError("raw"))),
                         ("full", "stack unavailable or ambiguous (ValueError)"))

    def test_installation_changes_require_the_owning_source_and_a_verified_tip(self):
        changes = [("A", "crates/vibra-cli/src/build/development.rs"),
                   ("M", "crates/vibra-cli/Cargo.toml"),
                   ("M", ".github/scripts/install-cli.sh"),
                   ("A", "conformance/cases/TOOL/V2-TOOL-example/tree/src/app/main.vib")]
        self.assertEqual(plan("lower", changes), "layer")
        self.assertEqual(plan("lower", changes[1:]), "full")
        for role in ("standalone", "tip", "full"):
            self.assertEqual(plan(role, changes), "full")

    def test_lower_comparison_error_cannot_select_a_layer(self):
        env = dict(event(self.second), STACK_ROLE="lower")
        with patch("ci_scope.changed_files", side_effect=ValueError("changed tree")) as diff:
            self.assertEqual(ci_scope.stack_plan(env)[0], "full")
            diff.assert_called_once()
