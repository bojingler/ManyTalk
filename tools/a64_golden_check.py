#!/usr/bin/env python3
"""The JIT's arm64 encoder against the system's assembler (ADR-036 A.2; slice WS-J1a).

``crates/mt-jit/src/a64.rs``'s test ``golden_encodings`` pins each instruction form the
templates use to a word, written beside the assembly text it encodes::

    g("add x0, x1, #1", 0x9100_0420, |a| a.add_imm(x(0), x(1), 1));

The test checks the encoder against the word; this tool checks the word against the text: it
assembles every text with the system's assembler for arm64 (``clang`` — through ``xcrun`` on macOS
— or ``llvm-mc``), reads the words back with ``llvm-objdump`` (or from ``llvm-mc``'s encoding
comments) and compares them in order. Where no assembler for arm64 is installed it says so and
exits 0: the words were read from LLVM's assembler when they were written, and the test keeps the
encoder to them everywhere.

    tools/a64_golden_check.py [--source PATH]

Exit status 0 when every word matches (or no assembler is found), 1 on a difference.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile

GOLDEN = re.compile(r'\bg\(\s*"([^"]+)",\s*0x([0-9A-Fa-f_]+)\s*,')


def goldens(source):
    with open(source, encoding="utf-8") as f:
        text = f.read()
    return [(m.group(1), int(m.group(2).replace("_", ""), 16)) for m in GOLDEN.finditer(text)]


def which_xcrun(tool):
    if shutil.which("xcrun") is None:
        return None
    found = subprocess.run(["xcrun", "--find", tool], capture_output=True, text=True)
    path = found.stdout.strip()
    return path if found.returncode == 0 and path else None


def assemble_with_clang(texts, clang, objdump, work):
    source = os.path.join(work, "golden.s")
    obj = os.path.join(work, "golden.o")
    with open(source, "w", encoding="utf-8") as f:
        f.write(".text\n")
        for t in texts:
            f.write(f"    {t}\n")
    subprocess.run([clang, "-c", "-arch", "arm64", "-x", "assembler", source, "-o", obj],
                   check=True, capture_output=True, text=True)
    dump = subprocess.run([objdump, "-d", "--no-print-imm-hex", obj], check=True,
                          capture_output=True, text=True).stdout
    words = []
    for line in dump.splitlines():
        # Mach-O: "       0: d2800540     mov x0, #42", the word; ELF: "0: 40 05 80 d2 ...", four
        # little-endian bytes after the offset.
        m = re.match(r"\s*[0-9a-f]+:\s+([0-9a-f]{8})\s", line)
        if m:
            words.append(int(m.group(1), 16))
            continue
        m = re.match(r"\s*[0-9a-f]+:\s+((?:[0-9a-f]{2} ){4})", line)
        if m:
            b = bytes(int(h, 16) for h in m.group(1).split())
            words.append(int.from_bytes(b, "little"))
    return words


def assemble_with_llvm_mc(texts, mc):
    out = subprocess.run([mc, "-triple=aarch64", "-show-encoding"], input="\n".join(texts) + "\n",
                         check=True, capture_output=True, text=True).stdout
    words = []
    for line in out.splitlines():
        m = re.search(r"encoding: \[(0x[0-9a-f]{2}),(0x[0-9a-f]{2}),(0x[0-9a-f]{2}),(0x[0-9a-f]{2})\]",
                      line)
        if m:
            words.append(int.from_bytes(bytes(int(h, 16) for h in m.groups()), "little"))
    return words


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--source", default=os.path.join(here, "..", "crates", "mt-jit", "src",
                                                         "a64.rs"))
    args = parser.parse_args()
    pairs = goldens(args.source)
    if not pairs:
        print(f"a64_golden_check: no goldens found in {args.source}", file=sys.stderr)
        return 1
    texts = [t for t, _ in pairs]
    clang = which_xcrun("clang") or shutil.which("clang")
    objdump = which_xcrun("llvm-objdump") or shutil.which("llvm-objdump")
    mc = shutil.which("llvm-mc") or which_xcrun("llvm-mc")
    try:
        if clang and objdump:
            with tempfile.TemporaryDirectory() as work:
                words = assemble_with_clang(texts, clang, objdump, work)
            how = "clang and llvm-objdump"
        elif mc:
            words = assemble_with_llvm_mc(texts, mc)
            how = "llvm-mc"
        else:
            print("a64_golden_check: skipped, no assembler for arm64 installed")
            return 0
    except subprocess.CalledProcessError as e:
        print(f"a64_golden_check: the assembler failed: {e.stderr or e}", file=sys.stderr)
        return 1
    if len(words) != len(pairs):
        print(f"a64_golden_check: {len(pairs)} texts but {len(words)} words assembled",
              file=sys.stderr)
        return 1
    bad = 0
    for (text, want), got in zip(pairs, words):
        if want != got:
            bad += 1
            print(f"  {text}: the test pins {want:#010x}, the assembler answers {got:#010x}")
    if bad:
        print(f"a64_golden_check: {bad} of {len(pairs)} goldens differ", file=sys.stderr)
        return 1
    print(f"a64_golden_check: {len(pairs)} goldens match ({how})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
