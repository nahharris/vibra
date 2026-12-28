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

    def test_mixed_change_keeps_code_consumers_and_fixture_readers(self):
        graph = ci.locked_graph()
        edits = [("M", "crates/vibra-exec/src/lib.rs"),
                 ("A", "crates/vibra-cli/tests/it/extra.rs"),
                 ("A", "conformance/cases/RUNTIME/V2-RUNTIME-example/tree/main.vib"),
                 ("M", "docs/spec/06-runtime.md")]
        excluded = ci.host_exclusions(edits, graph)
        self.assertEqual(excluded, {"vibra-actors", "vibra-diagnostics", "vibra-native",
                                    "vibra-resolve", "vibra-syntax"})
        # A dependency of almost every crate still does not affect the actor kernel.
        self.assertEqual(ci.host_exclusions(edits + [
            ("M", "crates/vibra-diagnostics/src/lib.rs")], graph), {"vibra-actors"})

    def test_non_cargo_inputs_and_test_owners(self):
        graph = ci.locked_graph()
        edits = [("M", "crates/vibra-cli/src/lib.rs")]
        self.assertEqual(ci.host_exclusions(edits, graph), ci.HOST_CANDIDATES)
        for path, owners in [
            ("docs/spec/01-source-language.md", {"syntax"}),
            ("stdlib/src/std/bool.vib", {"resolve", "lower"}),
            ("conformance/cases/RUNTIME/V2-RUNTIME-a/tree/project.vibon", {"lower"}),
            ("conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-b/main.vib", {"lower"}),
            ("crates/vibra-ir/tests/it/fixtures.rs", {"lower"}),
            ("crates/vibra-codegen/tests/it/main.rs", {"codegen"}),
            ("crates/vibra-actors/tests/it/cases.rs", {"actors"}),
        ]:
            with self.subTest(path=path):
                self.assertEqual(ci.host_exclusions(edits + [("M", path)], graph),
                                 ci.HOST_CANDIDATES - {"vibra-" + name for name in owners})
        self.assertEqual(ci.host_exclusions(
            [("A", "crates/vibra-syntax/src/new.rs")], graph),
            {"vibra-actors", "vibra-diagnostics", "vibra-exec", "vibra-native"})

    def test_new_direct_inputs_and_features_require_review(self):
        graph = ci.locked_graph()
        file = Path("crates/vibra-lower/tests/it/closed.rs")
        ci.check_host_inputs(file, 'include_str!("../../../vibra-ir/src/expr.rs")', graph)
        ci.check_host_inputs(file, '#[path = "../../../vibra-ir/tests/it/fixtures.rs"]', graph)
        with self.assertRaisesRegex(ValueError, "outside selected host tests"):
            ci.check_host_inputs(file, 'include_bytes!("../../../../docs/spec/02-type-system.md")', graph)
        with self.assertRaisesRegex(ValueError, "nonliteral"):
            ci.check_host_inputs(file, 'include_str!(concat!("path", "file"))', graph)
        data = {"packages": [{"name": "vibra-syntax", "features": {"new": []}, "dependencies": []}]}
        with patch("ci_suites.locked_graph", return_value={"vibra-syntax": set()}):
            with self.assertRaisesRegex(ValueError, "feature selection"):
                ci.verify_graph(data)

    def test_unknown_inputs_never_exclude_host_tests(self):
        graph = ci.locked_graph()
        edits = [("M", "crates/vibra-cli/src/lib.rs")]
        self.assertFalse(ci.host_exclusions([], graph))
        self.assertFalse(ci.host_exclusions(edits, {}))
        for path in ("Cargo.lock", "crates/vibra-native/Cargo.toml", "proofs/reader.lean",
                     "crates/vibra-future/src/lib.rs", "crates/vibra-resolve/build.rs",
                     ".github/workflows/ci.yml", "conformance/cases/TOOL/a/proof.lean"):
            self.assertFalse(ci.host_exclusions(edits + [("M", path)], graph), path)
        self.assertFalse(ci.host_exclusions(edits + [("D", "crates/vibra-ir/src/expr.rs")], graph))

    def test_matrix_output_for_push_and_verified_merge(self):
        env = dict(GITHUB_EVENT_NAME="push", BASE_SHA="a", HEAD_SHA="b", GITHUB_SHA="c",
                   STACK_ROLE="standalone")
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
            lines = out.read_text().splitlines()
            values = [json.loads(line.removeprefix("suites=")) for line in lines if line.startswith("suites=")]
            self.assertEqual(values, [list(ci.ALL), ["vibra-cli", "vibra-conformance"], list(ci.ALL)])
            exclusions = [line.removeprefix("exclude=") for line in lines if line.startswith("exclude=")]
            self.assertEqual(exclusions, [" ".join(sorted(ci.HOST_CANDIDATES - {"vibra-codegen"}))])
            self.assertNotIn("skip_bundle=true", lines)
            diff.side_effect = None
            diff.return_value = [("M", "crates/vibra-conformance/src/differential.rs")]
            ci.main()
            self.assertEqual(out.read_text().splitlines()[-1], "skip_bundle=true")
            for role in ["tip", "full", ""]:
                os.environ["STACK_ROLE"] = role
                out.write_text("")
                diff.reset_mock()
                ci.main()
                diff.assert_not_called()
                self.assertEqual(out.read_text().splitlines(), ["suites=" + json.dumps(ci.ALL)])
