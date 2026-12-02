"""Tests for tools/a64_golden_check.py (ADR-036 A.2; slice WS-J1a): the golden encodings are read
from the encoder's test with their assembly texts, in order; the repository's encoder file holds
them; and the check passes on the repository (or says it skipped where no assembler is
installed)."""

from __future__ import annotations

import contextlib
import io
import os
import tempfile

from helpers import REPO, ToolCase

import a64_golden_check

SOURCE = '''
    fn golden_encodings() {
        g("movz x0, #42", 0xD280_0540, |a| a.movz(x(0), 42, 0));
        g("ret", 0xD65F_03C0, |a| a.ret());
        g(
            "ldr x0, [x1, #8]",
            0xF940_0420,
            |a| a.ldr(x(0), x(1), 8),
        );
    }
'''


class A64GoldenCheckTest(ToolCase):
    def test_the_goldens_are_read_with_their_texts_in_order(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "a64.rs")
            with open(path, "w", encoding="utf-8") as f:
                f.write(SOURCE)
            self.assertEqual(
                a64_golden_check.goldens(path),
                [("movz x0, #42", 0xD2800540), ("ret", 0xD65F03C0),
                 ("ldr x0, [x1, #8]", 0xF9400420)],
            )

    def test_the_repository_holds_the_goldens(self):
        pairs = a64_golden_check.goldens(
            os.path.join(REPO, "crates", "mt-jit", "src", "a64.rs"))
        self.assertGreater(len(pairs), 50)
        self.assertEqual(len({t for t, _ in pairs}), len(pairs), "every text once")

    def test_no_assembler_for_arm64_is_a_skip(self):
        probes = (a64_golden_check.probe_clang, a64_golden_check.probe_mc)
        a64_golden_check.probe_clang = lambda clang: False
        a64_golden_check.probe_mc = lambda mc: False
        out = io.StringIO()
        try:
            with contextlib.redirect_stdout(out):
                import sys
                argv = sys.argv
                sys.argv = ["a64_golden_check.py"]
                try:
                    status = a64_golden_check.main()
                finally:
                    sys.argv = argv
        finally:
            a64_golden_check.probe_clang, a64_golden_check.probe_mc = probes
        self.assertEqual(status, 0)
        self.assertIn("skipped", out.getvalue())

    def test_the_repository_passes(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            import sys
            argv = sys.argv
            sys.argv = ["a64_golden_check.py"]
            try:
                status = a64_golden_check.main()
            finally:
                sys.argv = argv
        self.assertEqual(status, 0, out.getvalue())
        self.assertRegex(out.getvalue(), r"goldens match|skipped")
