"""Cargo closure and non-Cargo readers in the long host matrix."""

import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import ci_suites as ci


class SuiteTests(unittest.TestCase):
    def test_current_workspace(self):
        graph = ci.locked_graph()
        small = ("vibra-cli", "vibra-conformance")
        def selects(*paths):
            return ci.suites([("M", "crates/vibra-" + path) for path in paths], graph)

        self.assertEqual(selects("lower/src/lib.rs"), small)
        self.assertEqual(selects("codegen/src/lib.rs", "build/tests/it/pair.rs"), small)
        self.assertEqual(selects("syntax/src/lib.rs"), ci.ALL)
        self.assertEqual(selects("fmt/src/lib.rs"), ci.ALL)  # types dev-dependency
        self.assertEqual(selects("host/src/lib.rs"),
                         ("vibra-cli", "vibra-workspace", "vibra-conformance"))
        self.assertEqual(selects("host/tests/it/broker.rs", "cli/tests/it/check.rs"), small)
        self.assertEqual(selects("workspace/tests/it/probes.rs"),
                         ("vibra-cli", "vibra-workspace", "vibra-conformance"))
        self.assertEqual(selects("workspace/tests/it/probes.rs", "types/tests/it/a.rs"), ci.ALL)

    def test_transitive_and_unverified_edges(self):
        graph = {name: set() for name in ci.ALL}
        graph.update({"vibra-a": set(), "vibra-b": {"vibra-a"}})
        graph["vibra-workspace"] = {"vibra-b"}
        graph["vibra-types"] = {"vibra-workspace"}
        self.assertEqual(ci.suites([("M", "crates/vibra-a/src/lib.rs")], graph), ci.ALL)
        cargo = {"packages": [{"name": name, "dependencies": [{"name": dep} for dep in deps]}
                              for name, deps in graph.items()]}
        with patch("ci_suites.locked_graph", return_value=graph):
            ci.verify_graph(cargo)
            graph["vibra-b"].clear()
            with self.assertRaisesRegex(ValueError, "missing edge"):
                ci.verify_graph(cargo)
            del graph["vibra-a"]
            with self.assertRaisesRegex(ValueError, "inventory"):
                ci.verify_graph(cargo)

    def test_accompanying_evidence_does_not_mask_a_real_input(self):
        graph = ci.locked_graph()
        evidence = [("A", "docs/roadmap/v0.0.3/m1/evidence/08-logs.zip"),
                    ("M", "docs/manual/features.md"), ("M", "conformance/native-parity.tsv")]
        self.assertEqual(ci.suites(evidence, graph), ci.ALL)
        edits = evidence + [("M", "crates/vibra-lower/src/lib.rs"),
                            ("M", "crates/vibra-conformance/tests/it/coverage/gaps.rs")]
        self.assertEqual(ci.suites(edits, graph), ("vibra-cli", "vibra-conformance"))
        for path in ("conformance/cases/RUNTIME/x/tree/main.vib", "docs/spec/03-effects.md",
                     "crates/vibra-boot/Cargo.toml", "stdlib/src/std/bytes.vib"):
            self.assertEqual(ci.suites(edits + [("M", path)], graph), ci.ALL)

    def test_fallbacks(self):
        graph = ci.locked_graph()
        source = "crates/vibra-codegen/src/lib.rs"
        for diff in [[], [("D", source)], [("A", source)],
                     [("M", "crates/vibra-new/src/lib.rs")],
                     [("M", "crates/vibra-codegen/tests/it/support.rs")],
                     [("M", source), ("M", "Cargo.lock")]]:
            self.assertEqual(ci.suites(diff, graph), ci.ALL)

    def test_only_test_tools_can_omit_packaging_on_the_corpus_path(self):
        graph = ci.locked_graph()
        tool = "crates/vibra-conformance/src/differential.rs"
        edits = [("M", tool), ("M", "crates/vibra-nexus-eval/src/lib.rs"),
                 ("M", "crates/vibra-conformance/tests/it/differential.rs")]
        self.assertTrue(ci.only_test_tools(edits, graph))
        for diff in [[], [("D", tool)], [("A", tool)], [edits[-1]]]:
            self.assertFalse(ci.only_test_tools(diff, graph))
        for path in ["crates/vibra-nexus/src/lib.rs", "crates/vibra-cli/src/lib.rs",
                     "crates/vibra-conformance/Cargo.toml", "docs/spec/05-tooling.md",
                     "conformance/cases/TOOL/V2-TOOL-build-second/tree/project.vibon",
                     ".github/scripts/prepare-install.py", "LICENSE"]:
            self.assertFalse(ci.only_test_tools(edits + [("M", path)], graph))

    def test_an_existing_dev_dependency_becoming_shipped_is_detected(self):
        graph = {"vibra-codegen": {"vibra-nexus-eval"}, "vibra-nexus-eval": set()}
        dep = {"name": "vibra-nexus-eval", "kind": "dev"}
        cargo = {"packages": [{"name": "vibra-codegen", "dependencies": [dep]},
                              {"name": "vibra-nexus-eval", "dependencies": []}]}
        with patch("ci_suites.locked_graph", return_value=graph):
            ci.verify_graph(cargo)
            dep["kind"] = None
            with self.assertRaisesRegex(ValueError, "review package checks"):
                ci.verify_graph(cargo)

    def test_matrix_output_for_push_and_verified_merge(self):
        env = dict(GITHUB_EVENT_NAME="push", BASE_SHA="a", HEAD_SHA="b", GITHUB_SHA="c")
        with tempfile.TemporaryDirectory() as folder, patch.dict(os.environ, env), \
                patch("ci_scope.changed_files") as diff:
            out = Path(folder) / "out"
            os.environ["GITHUB_OUTPUT"] = str(out)
            os.environ["GITHUB_STEP_SUMMARY"] = str(Path(folder) / "summary")
            ci.main()
            diff.assert_not_called()
            os.environ["GITHUB_EVENT_NAME"] = "pull_request"
            diff.return_value = [("M", "crates/vibra-codegen/src/lib.rs")]
            ci.main()
            diff.assert_called_once_with("a", "b", "c")
            diff.side_effect = ValueError("wrong parents")
            ci.main()
            values = [json.loads(line.removeprefix("suites=")) for line in out.read_text().splitlines()]
            self.assertEqual(values, [list(ci.ALL), ["vibra-cli", "vibra-conformance"], list(ci.ALL)])
            diff.side_effect = None
            diff.return_value = [("M", "crates/vibra-conformance/src/differential.rs")]
            ci.main()
            self.assertEqual(out.read_text().splitlines()[-1], "skip_bundle=true")
