"""Exercise the qualification guard with throwaway inputs only."""

from pathlib import Path
import stat
import sys
import tempfile
import unittest

from ci_corpus import qualify


class GuardTests(unittest.TestCase):
    def run_control(self, code):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            file = root / "expected"
            file.write_bytes(b"answer")
            mode = stat.S_IMODE(file.stat().st_mode)
            try:
                return qualify(root, [sys.executable, "-c",
                    "from pathlib import Path; import sys; p=Path(sys.argv[1]); " + code, str(file)])
            finally:
                self.assertEqual(stat.S_IMODE(file.stat().st_mode), mode)

    def test_locks_and_preserves_failure(self):
        self.assertEqual(self.run_control("assert not p.stat().st_mode & 0o222; sys.exit(7)"), 7)

    def test_detects_unlocked_input(self):
        with self.assertRaisesRegex(ValueError, "writable corpus"):
            self.run_control("p.chmod(0o644)")

    def test_detects_rewritten_then_relocked_input(self):
        with self.assertRaisesRegex(ValueError, "corpus changed"):
            self.run_control("p.chmod(0o644); p.write_bytes(b'forged'); p.chmod(0o444)")

    def test_detects_an_extra_file(self):
        with self.assertRaisesRegex(ValueError, "corpus changed"):
            self.run_control("p.parent.chmod(0o755); q=p.with_name('extra'); q.touch(); q.chmod(0o444)")
