#!/usr/bin/env python3
"""The JIT's x86-64 encoder against the system's assembler (ADR-036 A.2, J2; slice WS-J2a).

``crates/mt-jit/src/x64.rs``'s test ``golden_encodings`` pins each instruction form the
templates use to its bytes, written beside the Intel-syntax text they encode::

    g("mov rax, qword ptr [rbx + 16]", "48 8b 43 10", |a| a.load(Size::Q, RAX, m(RBX, 16)));

and ``crates/mt-jit/golden/x64.lst``, which ``mt-jit``'s test ``the_x64_golden_listing_holds``
regenerates and compares, lists every instruction of the x86-64 trampolines and of a set of
compiled methods (every template, with and without the exit stress) with its offset, its bytes
and its text, the labels between them. The tests check the encoder against the bytes; this tool
checks the bytes against the text: it assembles every text with the system's assembler for
x86-64 (``clang --target=x86_64-pc-windows-msvc``, through ``xcrun`` on macOS, or ``llvm-mc``),
each listing section's labels made local to it, reads the instructions back with
``llvm-objdump -d`` and compares their bytes in order. A branch to a label says ``{disp32}``, so
that the assembler keeps the encoder's rel32 form; a golden's branch goes to an external symbol,
whose displacement the object leaves 0. Each assembler is first asked to assemble one ``ret``;
where none installed can target x86-64 (or no ``llvm-objdump``) the tool says so and exits 0:
the bytes were read from LLVM's assembler when they were written, and the tests keep the encoder
to them everywhere.

    tools/x64_golden_check.py [--source PATH] [--listing PATH]

Exit status 0 when every instruction matches (or no assembler is found), 1 on a difference.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile

GOLDEN = re.compile(r'\bg\(\s*"([^"]+)",\s*"([0-9a-f ]+)"\s*,')

# A listing line: the offset (6 hex digits), two spaces, the bytes in a field of 33 characters,
# a space, the text; a label line `L<n>:`; a section line `## <name>`; a comment `#`.
OFFSET, BYTES, TEXT = slice(0, 6), slice(8, 41), slice(42, None)
LABEL = re.compile(r"\bL(\d+)\b")

CLANG_TARGET = "--target=x86_64-pc-windows-msvc"
MC_TRIPLE = "-triple=x86_64-pc-windows-msvc"


def goldens(source):
    with open(source, encoding="utf-8") as f:
        text = f.read()
    return [(m.group(1), bytes.fromhex(m.group(2))) for m in GOLDEN.finditer(text)]


def listing(path):
    """The listing's lines to assemble (labels renamed local to their section) and the expected
    bytes of each instruction, with its section and text for the report."""
    lines, want = [], []
    section = 0
    with open(path, encoding="utf-8") as f:
        for raw in f:
            line = raw.rstrip("\n")
            if not line or line.startswith("# "):
                continue
            if line.startswith("## "):
                section += 1
                continue
            m = re.fullmatch(r"L(\d+):", line)
            if m:
                lines.append(f".Lj{section}_{m.group(1)}:")
                continue
            text = line[TEXT]
            lines.append(LABEL.sub(lambda m: f".Lj{section}_{m.group(1)}", text))
            want.append((bytes.fromhex(line[BYTES].replace(" ", "")), section, text))
    return lines, want


def which_xcrun(tool):
    if shutil.which("xcrun") is None:
        return None
    found = subprocess.run(["xcrun", "--find", tool], capture_output=True, text=True)
    path = found.stdout.strip()
    return path if found.returncode == 0 and path else None


def assemble(how, tool, lines, work, name):
    """Assembles `lines` (Intel syntax) for x86-64 into an object: its path, or None and the
    assembler's complaint."""
    source = os.path.join(work, name + ".s")
    obj = os.path.join(work, name + ".o")
    with open(source, "w", encoding="utf-8") as f:
        f.write(".intel_syntax noprefix\n.text\n")
        for t in lines:
            f.write(t + "\n" if t.endswith(":") else f"    {t}\n")
    if how == "clang":
        cmd = [tool, CLANG_TARGET, "-c", "-x", "assembler", source, "-o", obj]
    else:
        cmd = [tool, MC_TRIPLE, "-filetype=obj", source, "-o", obj]
    done = subprocess.run(cmd, capture_output=True, text=True)
    if done.returncode != 0:
        return None, done.stderr
    return obj, ""


def probe(how, tool):
    """Whether this assembler assembles for x86-64 at all (one `ret`): a clang built without the
    X86 back end cannot, which is no defect of the goldens."""
    with tempfile.TemporaryDirectory() as work:
        return assemble(how, tool, ["ret"], work, "probe")[0] is not None


def instructions(objdump, obj):
    """Each instruction's bytes, in order, from `llvm-objdump -d`."""
    dump = subprocess.run([objdump, "-d", obj], check=True, capture_output=True,
                          text=True).stdout
    out = []
    for line in dump.splitlines():
        # "       a: e9 00 00 00 00               \tjmp\t...": the bytes, then a tab.
        m = re.match(r"\s*[0-9a-f]+:\s+((?:[0-9a-f]{2} )*[0-9a-f]{2})\s*\t", line)
        if m:
            out.append(bytes.fromhex(m.group(1).replace(" ", "")))
    return out


def compare(name, got, want):
    """Reports the differences: the count of instructions that differ (or all of them)."""
    if len(got) != len(want):
        print(f"x64_golden_check: {name}: {len(want)} instructions but {len(got)} assembled",
              file=sys.stderr)
        return max(len(want), 1)
    bad = 0
    for g, (w, where, text) in zip(got, want):
        if g != w:
            bad += 1
            if bad <= 20:
                print(f"  {where}{text}: pinned {w.hex(' ')}, the assembler answers {g.hex(' ')}")
    return bad


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    crate = os.path.join(here, "..", "crates", "mt-jit")
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--source", default=os.path.join(crate, "src", "x64.rs"))
    parser.add_argument("--listing", default=os.path.join(crate, "golden", "x64.lst"))
    args = parser.parse_args()
    pairs = goldens(args.source)
    if not pairs:
        print(f"x64_golden_check: no goldens found in {args.source}", file=sys.stderr)
        return 1
    lst_lines, lst_want = listing(args.listing)
    if not lst_want:
        print(f"x64_golden_check: no instructions in {args.listing}", file=sys.stderr)
        return 1
    objdump = which_xcrun("llvm-objdump") or shutil.which("llvm-objdump")
    candidates = [("clang", which_xcrun("clang") or shutil.which("clang")),
                  ("llvm-mc", shutil.which("llvm-mc") or which_xcrun("llvm-mc"))]
    chosen = None
    if objdump:
        chosen = next(((how, tool) for how, tool in candidates if tool and probe(how, tool)),
                      None)
    if chosen is None:
        print("x64_golden_check: skipped, no assembler for x86-64 installed (a clang or "
              "llvm-mc that targets x86-64, and llvm-objdump)")
        return 0
    how, tool = chosen
    bad = 0
    with tempfile.TemporaryDirectory() as work:
        for name, lines, want in [
            ("goldens", [t for t, _ in pairs], [(b, "", t) for t, b in pairs]),
            ("listing", lst_lines, [(b, f"[{s}] ", t) for b, s, t in lst_want]),
        ]:
            obj, err = assemble(how, tool, lines, work, name)
            if obj is None:
                print(f"x64_golden_check: the assembler failed on the {name}: {err}",
                      file=sys.stderr)
                return 1
            bad += compare(name, instructions(objdump, obj), want)
    if bad:
        print(f"x64_golden_check: {bad} instructions differ", file=sys.stderr)
        return 1
    print(f"x64_golden_check: {len(pairs)} goldens and the listing's {len(lst_want)} "
          f"instructions match ({how} and llvm-objdump)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
