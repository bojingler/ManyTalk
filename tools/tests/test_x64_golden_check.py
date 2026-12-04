"""Tests for tools/x64_golden_check.py (ADR-036 A.2, J2; slice WS-J2a): the golden encodings are
read from the encoder's test with their texts and bytes, in order; the golden listing's lines are
read with each section's labels made local to it; the repository holds both; and the check passes
on the repository (or says it skipped where no assembler is installed)."""

from __future__ import annotations

import contextlib
import io
import os
import sys
import tempfile

from helpers import REPO, ToolCase

import x64_golden_check

SOURCE = '''
    fn golden_encodings() {
        g("mov rax, rcx", "48 89 c8", |a| a.mov(RAX, RCX));
        g("ret", "c3", |a| a.ret());
        g(
            "movabs rax, 0x123456789",
            "48 b8 89 67 45 23 01 00 00 00",
            |a| a.mov_imm(RAX, 0x1_2345_6789),
        );
    }
'''

LISTING = """# a comment
## trampolines
000000  53                                push rbx
L0:
000001  0f 85 fa ff ff ff                 {disp32} jne L0
## a method
L0:
000000  4c 8d 1d 00 00 00 00              lea r11, [rip + L0]
"""


def run_main():
    out = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
        argv = sys.argv
        sys.argv = ["x64_golden_check.py"]
        try:
            status = x64_golden_check.main()
        finally:
            sys.argv = argv
    return status, out.getvalue()


class X64GoldenCheckTest(ToolCase):
    def test_the_goldens_are_read_with_their_texts_in_order(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "x64.rs")
            with open(path, "w", encoding="utf-8") as f:
                f.write(SOURCE)
            self.assertEqual(
                x64_golden_check.goldens(path),
                [("mov rax, rcx", bytes.fromhex("4889c8")), ("ret", b"\xc3"),
                 ("movabs rax, 0x123456789", bytes.fromhex("48b88967452301000000"))],
            )

    def test_the_listing_is_read_with_local_labels(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "x64.lst")
            with open(path, "w", encoding="utf-8") as f:
                f.write(LISTING)
            lines, want = x64_golden_check.listing(path)
        self.assertEqual(lines, [
            "push rbx", ".Lj1_0:", "{disp32} jne .Lj1_0", ".Lj2_0:", "lea r11, [rip + .Lj2_0]",
        ])
        self.assertEqual([(b.hex(" "), s) for b, s, _ in want], [
            ("53", 1), ("0f 85 fa ff ff ff", 1), ("4c 8d 1d 00 00 00 00", 2),
        ])

    def test_the_repository_holds_the_goldens_and_the_listing(self):
        crate = os.path.join(REPO, "crates", "mt-jit")
        pairs = x64_golden_check.goldens(os.path.join(crate, "src", "x64.rs"))
        self.assertGreater(len(pairs), 80)
        self.assertEqual(len({t for t, _ in pairs}), len(pairs), "every text once")
        _, want = x64_golden_check.listing(os.path.join(crate, "golden", "x64.lst"))
        self.assertGreater(len(want), 1000)

    def test_no_assembler_for_x86_64_is_a_skip(self):
        probe = x64_golden_check.probe
        x64_golden_check.probe = lambda how, tool: False
        try:
            status, out = run_main()
        finally:
            x64_golden_check.probe = probe
        self.assertEqual(status, 0)
        self.assertIn("skipped", out)

    def test_the_repository_passes(self):
        status, out = run_main()
        self.assertEqual(status, 0, out)
        self.assertRegex(out, r"instructions match|skipped")
