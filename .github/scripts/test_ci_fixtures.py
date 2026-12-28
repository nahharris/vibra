"""Selection and result accounting with throwaway cases and a stand-in runner."""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import ci_fixtures
import ci_scope

CASE = "SRC-DECL/V2-SRC-DECL-anon-fn"
FIXTURE = f"conformance/cases/{CASE}/input.vib"


class SelectionTests(unittest.TestCase):
    def test_real_case_collapses_multiple_edits(self):
        edits = [("M", FIXTURE), ("M", FIXTURE.replace("input", "formatted"))]
        self.assertEqual(ci_scope.select(edits)[:2], ("fixtures", [CASE]))
        edits.append(("M", FIXTURE.replace("anon-fn", "anon-proc")))
        self.assertEqual(ci_scope.select(edits)[:2],
                         ("fixtures", [CASE, CASE.replace("anon-fn", "anon-proc")]))

    def test_unknown_or_mixed_changes_run_full(self):
        for change in [
            ("D", FIXTURE), ("A", FIXTURE), ("M", "AGENTS.md"),
            ("M", f"conformance/cases/{CASE}/case.toml"),
            ("M", f"conformance/cases/{CASE}/tree.vibon"),
            ("M", FIXTURE.replace("input", "../input")),
            ("M", FIXTURE.replace("anon-fn", "absent")),
            ("M", FIXTURE.replace("SRC-DECL", "TOOL")),
            ("M", "conformance/cases/SRC-EXPR/V2-SRC-EXPR-anon-fn-capture/main.vib"),
            ("M", "conformance/cases/CONTRACT/V2-CONTRACT-anonymous-ensures-ok/main.vib"),
            ("M", "crates/vibra-fmt/tests/it/atom.rs"),
        ]:
            with self.subTest(change=change):
                self.assertEqual(ci_scope.select([("M", FIXTURE), change])[0], "full")

    def test_layout_and_operation_must_be_verified(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            folder = root / "cases" / CASE
            folder.mkdir(parents=True)
            parity = root / "native-parity.tsv"
            parity.write_text("case\tstepper\twindows\tlinux\tmacos\n")
            (folder / "input.vib").touch()
            manifest = folder / "case.toml"
            text = ('id = "V2-SRC-DECL-anon-fn"\nprofile = "readerV2"\noperation = "reader"\n'
                    '[inputs]\nsource = "input.vib"\n[expect]\nverdict = "accepted"\n')
            for invalid in [text.replace('"reader"', '"interpret"'), text.replace('anon-fn', 'x'),
                            text.replace('readerV2', 'unknown'), text.replace('input', 'other'), '[']:
                manifest.write_text(invalid)
                self.assertEqual(ci_fixtures.affected([("M", FIXTURE)], root), [])
            manifest.write_text(text)
            self.assertEqual(ci_fixtures.affected([("M", FIXTURE)], root), [CASE])
            original = parity.read_text()
            parity.write_text(original + "V2-SRC-DECL-anon-fn\tmatched\tmatched\tmatched\tmatched\n")
            self.assertEqual(ci_fixtures.affected([("M", FIXTURE)], root), [])
            parity.write_text(original)
            (folder / "extra").touch()
            self.assertEqual(ci_fixtures.affected([("M", FIXTURE)], root), [])

    def test_staged_cases_are_read_only_and_exact(self):
        command = [sys.executable, "-c", """
import sys
from pathlib import Path
assert sys.argv[1:3] == ['--no-cache', '--root']
root = Path(sys.argv[3])
assert (root.parent / 'rules.tsv').is_file()
assert not (root.parent / 'native-parity.tsv').exists()
assert list(root.glob('*/*')) == [root / 'SRC-DECL/V2-SRC-DECL-anon-fn']
assert all(not p.stat().st_mode & 0o222 for p in root.rglob('*') if p.is_file())
"""]
        passed = "print('PASS V2-SRC-DECL-anon-fn')\n"

        def run(code):
            ci_fixtures.run([CASE], [*command[:-1], command[-1] + code])

        run(passed)
        for code in ["", passed * 2, "print('PASS wrong')", passed + "print('PASS extra')"]:
            with self.assertRaisesRegex(ValueError, "passing case IDs"):
                run(code)
        with self.assertRaises(subprocess.CalledProcessError):
            run(passed + "sys.exit(7)")
        for cases in [[], [CASE, CASE], ["../bad"]]:
            with self.assertRaises(ValueError):
                ci_fixtures.run(cases, command)


if __name__ == "__main__":
    unittest.main()
