"""Control cases for PR selection. No GitHub access or Rust toolchain required."""

import json
import subprocess
import unittest
from unittest.mock import patch

import ci_scope


class ScopeTests(unittest.TestCase):
    def test_workspace_edges_and_archive(self):
        actors = {"name": "vibra-actors", "dependencies": []}
        ci_scope.check_graph(json.dumps({"packages": [actors]}))
        for crate in [{"name": "old", "manifest_path": "/src/archive/pre-v1/Cargo.toml", "dependencies": []},
                      {"name": "research", "manifest_path": "/src/docs/roadmap/scratchpad/x/Cargo.toml"},
                      {"name": "consumer", "dependencies": [{"name": "vibra-actors"}]}]:
            with self.assertRaises(ValueError):
                ci_scope.check_graph(json.dumps({"packages": [actors, crate]}))

    def test_independent_prose(self):
        for name in ["docs/roadmap/scratchpad/ci.md", "AGENTS.md", "docs/roadmap/v0.0.4/m2/README.md"]:
            for status in "AMD":
                self.assertEqual(ci_scope.select([(status, name)])[:2], ("docs", []))

    def test_research_inputs_stay_in_their_tree(self):
        root = "docs/roadmap/scratchpad/execution-targets/ftlc/"
        changes = [("A", root + "lab/run." + ext)
                   for ext in ("py", "jsonl", "csv", "txt", "ps1", "rs", "md")]
        self.assertEqual(ci_scope.select(changes)[:2], ("docs", []))
        for path in (root + "lab/unknown.bin", "docs/roadmap/v0.0.3/collect.py",
                     "crates/vibra-types/src/probe.rs", ".github/scripts/lab.py"):
            self.assertEqual(ci_scope.select(changes + [("M", path)])[0], "full")

    def test_research_syntax_is_checked_without_execution(self):
        root = "docs/roadmap/scratchpad/execution-targets/ftlc/"
        ci_scope.validate_research(root + "run.py", "raise RuntimeError('must never execute')")
        ci_scope.validate_research(root + "trace.jsonl", '{"n":1}\n{"n":2}\n')
        with self.assertRaises(SyntaxError):
            ci_scope.validate_research(root + "run.py", "def (")
        with self.assertRaisesRegex(ValueError, "trace.jsonl:2"):
            ci_scope.validate_research(root + "trace.jsonl", '{}\n{')

    def test_contracts_and_unknown_inputs_are_full(self):
        for path in [
            "docs/spec/unknown.md", "docs/spec/05-tooling.md", "docs/reference/other.md",
            "docs/roadmap/v0.0.3/m1/bridge-audit.md",
            "docs/roadmap/scratchpad/ci.py", "Cargo.lock", ".github/workflows/ci.yml",
            "crates/vibra-ir/tests/it/fixtures.rs", "crates/vibra-syntax/tests/it/main.rs",
            "crates/vibra-lower/tests/support/targets.rs", "crates/vibra-workspace/tests/it/support.rs",
            "crates/vibra-actors/Cargo.toml", "crates/vibra-syntax/src/lib.rs",
            "conformance/cases/X/main.vib", "unknown.md",
        ]:
            with self.subTest(path=path):
                self.assertEqual(ci_scope.select([("M", path), ("M", "CLAUDE.md")])[0], "full")

    def test_packages_are_unioned_once_across_all_changes(self):
        changes = [("M", "crates/vibra-syntax/tests/it/types.rs"),
                   ("M", "crates/vibra-syntax/tests/it/examples.rs"),
                   ("M", "crates/vibra-actors/src/kernel.rs"), ("M", "AGENTS.md")]
        self.assertEqual(ci_scope.select(changes)[:2], ("focused", ["vibra-actors", "vibra-syntax"]))
        self.assertEqual(ci_scope.select(changes + [("M", "Cargo.toml")])[0], "full")

    def test_document_readers_and_mixed_code_changes(self):
        paths = [("M", name) for name in ("README.md", "docs/manual/tooling.md",
                 "docs/reference/README.md", "docs/manual/features.md", "docs/roadmap/v0.0.3/handoff.md")]
        self.assertEqual(ci_scope.select(paths)[:2], ("readers", ["vibra-cli"]))
        paths.append(("M", "docs/spec/03-effects.md"))
        self.assertEqual(ci_scope.select(paths)[:2],
                         ("readers", ["vibra-cli", "vibra-conformance", "vibra-workspace"]))
        for other in ("crates/vibra-types/tests/it/check.rs", "crates/vibra-build/tests/it/pair.rs",
                      "Cargo.lock", "docs/roadmap/v0.0.3/m2/evidence/baseline-linux.tsv"):
            self.assertEqual(ci_scope.select(paths + [("M", other)])[0], "full")
        self.assertEqual(ci_scope.select([("D", "README.md")])[0], "full")
        self.assertEqual(ci_scope.select([("A", "docs/manual/tooling.md")])[:2],
                         ("readers", ["vibra-cli"]))
        self.assertEqual(ci_scope.select([("M", "docs/roadmap/v0.0.2/m0/owners.md"),
                                          ("A", "docs/roadmap/v0.0.2/m4/steps/13-launch-data.md")])[:2],
                         ("readers", ["vibra-conformance"]))

    def test_packaged_command_surface_must_be_identical(self):
        chapter = b"Intro\n## Command surface\n```text\nvibra [GLOBAL...] test\n```\n## Machine contracts\n"
        paths = [("M", "docs/spec/05-tooling.md")]
        for after, expected in [(chapter + b"prose", "readers"),
                                (chapter.replace(b"test", b"run"), "full"),
                                (chapter.replace(b"```text", b"bad"), "full"),
                                (chapter + chapter, "full")]:
            with patch("ci_scope.git", side_effect=[chapter, after]):
                self.assertEqual(ci_scope.select(paths, ("base", "merge"))[0], expected)
        with patch("ci_scope.git", return_value=b"no command table"):
            self.assertEqual(ci_scope.select(paths, ("base", "merge"))[0], "full")

    def test_deleted_renamed_and_unregistered_tests(self):
        for status in ["D", "A", "R"]:
            self.assertEqual(ci_scope.select([(status, "crates/vibra-fmt/tests/it/corpus.rs")])[0], "full")
        self.assertEqual(ci_scope.select([("D", "Cargo.toml"), ("A", "CLAUDE.md")])[0], "full")

    def test_host_controls_keep_all_host_consumers(self):
        files = [("M", "crates/vibra-conformance/tests/it/differential.rs"),
                 ("M", "crates/vibra-syntax/tests/it/examples.rs")]
        self.assertEqual(ci_scope.select(files[:1])[:2], ("focused", ["vibra-conformance"]))
        self.assertEqual(ci_scope.select(files)[:2], ("host", []))
        self.assertEqual(ci_scope.select(files + [("M", "crates/vibra-cli/src/lib.rs")])[0], "full")
        for name in ("main", "support", "ambient_reads/scan"):
            self.assertEqual(ci_scope.select([
                ("M", f"crates/vibra-conformance/tests/it/{name}.rs")])[0], "full")
        for status in ("A", "D"):
            self.assertEqual(ci_scope.select([(status, files[0][1])])[0], "full")

    def test_platform_suites_and_test_consumers(self):
        def selected(crate, module):
            return ci_scope.select([("M", f"crates/vibra-{crate}/tests/it/{module}.rs")])[:2]

        for crate, module in (("host", "broker"), ("fs-scope", "children"),
                              ("nexus-bridge", "hygiene"), ("workspace", "edit_apply")):
            self.assertEqual(selected(crate, module), ("focused", ["vibra-" + crate]))
        self.assertEqual(selected("codegen", "clif"),
                         ("focused", ["vibra-codegen", "vibra-nexus-bridge"]))
        self.assertEqual(selected("fs-scope", "windows"),
                         ("focused", ["vibra-fs-scope", "vibra-host"]))
        self.assertEqual(selected("workspace", "probes"), ("host", []))
        self.assertEqual(selected("fs-scope", "retire"), ("host", []))

    def test_known_host_fixtures_are_not_language_cases(self):
        vectors = "crates/vibra-host/tests/it/names.tsv"
        self.assertEqual(ci_scope.select([("M", vectors)])[:2],
                         ("focused", ["vibra-host", "vibra-interp"]))
        for name in ("fixtures/build/first/program.build.vibon", "fixtures/build/second/program.exe",
                     "fixtures/build/third.vibon", "it/differential/exhausted.vibon"):
            path = "crates/vibra-conformance/tests/" + name
            self.assertEqual(ci_scope.select([("M", path)])[0], "host")
            self.assertEqual(ci_scope.select([("D", path)])[0], "full")
        for path in ("crates/vibra-conformance/tests/fixtures/build/other.vibon",
                     "conformance/cases/CONTRACT/V2-CONTRACT-anonymous-ensures-ok/main.vib"):
            self.assertEqual(ci_scope.select([("M", vectors), ("M", path)])[0], "full")

    def test_new_cross_crate_literal_test_input_breaks_the_graph_check(self):
        for consumer, source in [
            ("vibra-host", '#[path = "../../../vibra-fs-scope/tests/it/windows.rs"]'),
            ("vibra-interp", 'include_str!("../../../vibra-host/tests/it/names.tsv")'),
        ]:
            ci_scope.check_test_consumers(consumer, source)
            with self.assertRaisesRegex(ValueError, "vibra-other reads"):
                ci_scope.check_test_consumers("vibra-other", source)

    def test_events_and_missing_comparisons(self):
        for event in ["push", "workflow_dispatch", "pull_request"]:
            self.assertEqual(ci_scope.plan({"GITHUB_EVENT_NAME": event})[0], "full")
        self.assertEqual(ci_scope.select([])[0], "full")

    @patch("ci_scope.git")
    def test_native_merge_must_wrap_advertised_base_without_tree_changes(self, git):
        base, head, revision, previous, root = [c * 40 for c in "abcde"]
        env = dict(GITHUB_EVENT_NAME="pull_request", BASE_SHA=base, HEAD_SHA=head, GITHUB_SHA=revision)
        parents = f"{revision} {previous} {head}\n".encode()
        wrapper = f"{previous} {root} {base}\n".encode()
        prose = b":100644 100644 a b M\0AGENTS.md\0"
        git.side_effect = [parents, wrapper, b"same", b"same", prose]
        self.assertEqual(ci_scope.plan(env)[0], "docs")
        self.assertEqual(git.call_args.args[-3:], (base, revision, "--"))
        for bad in [[parents, wrapper, b"new", b"old"],
                    [parents, f"{previous} {base} {root}".encode()],
                    [parents, previous.encode()], [wrapper]]:
            git.side_effect = bad
            self.assertEqual(ci_scope.plan(env)[0], "full")

    @patch("ci_scope.git")
    def test_only_the_checked_merge_can_narrow(self, git):
        base, head, revision = [c * 40 for c in "abc"]
        env = dict(GITHUB_EVENT_NAME="pull_request", BASE_SHA=base, HEAD_SHA=head, GITHUB_SHA=revision)
        parents = f"{revision} {base} {head}\n".encode()
        prose = b":100644 100644 a b M\0AGENTS.md\0"
        git.side_effect = [parents, prose]
        self.assertEqual(ci_scope.plan(env)[0], "docs")
        self.assertEqual(git.call_args.args[-3:], (base, revision, "--"))
        git.side_effect = [parents, prose + b":100644 100644 a b M\0Cargo.lock\0"]
        self.assertEqual(ci_scope.plan(env)[0], "full")
        for output in [
            [b"wrong parents"], [subprocess.CalledProcessError(128, "git")],
            [parents, prose[:-1]], [parents, prose.replace(b"100644", b"120000")],
            [parents, prose.replace(b"AGENTS", b"\xff")], [parents, b""],
        ]:
            git.side_effect = output
            self.assertEqual(ci_scope.plan(env)[0], "full")


if __name__ == "__main__":
    unittest.main()
