#!/usr/bin/env python3
"""The JIT's arm64 encoder against the system's assembler (ADR-036 A.2; slice WS-J1a).

``crates/mt-jit/src/a64.rs``'s test ``golden_encodings`` pins each instruction form the
templates use to a word, written beside the assembly text it encodes::

    g("add x0, x1, #1", 0x9100_0420, |a| a.add_imm(x(0), x(1), 1));

The test checks the encoder against the word; this tool checks the word against the text: it
assembles every text with the system's assembler for arm64 (``clang --target=arm64-apple-macos``,
which every clang reads alike, through ``xcrun`` on macOS; or ``llvm-mc -triple=aarch64``), reads
the words back with ``llvm-objdump -d`` (or from ``llvm-mc``'s encoding comments) and compares them
in order. Each assembler is first asked to assemble one ``ret``; where none installed can target
arm64 the tool says so and exits 0: the words were read from LLVM's assembler when they were
written, and the test keeps the encoder to them everywhere.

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


# The target every clang names alike, on any host: `-arch arm64` is Darwin's driver alone, and a
# clang elsewhere would ignore it and assemble for its own host.
CLANG_TARGET = "--target=arm64-apple-macos"


def clang_object(clang, texts, work, name):
    """Assembles `texts` for arm64 into an object: its path, or None where the assembler fails."""
    source = os.path.join(work, name + ".s")
    obj = os.path.join(work, name + ".o")
    with open(source, "w", encoding="utf-8") as f:
        f.write(".text\n")
        for t in texts:
            f.write(f"    {t}\n")
    done = subprocess.run([clang, CLANG_TARGET, "-c", "-x", "assembler", source, "-o", obj],
                          capture_output=True, text=True)
    if done.returncode != 0:
        return None, done.stderr
    return obj, ""


def clang_targets_arm64(clang, work):
    """Whether this clang assembles for arm64 at all (one `ret`): a clang built without the
    AArch64 back end cannot, which is no defect of the goldens."""
    obj, _ = clang_object(clang, ["ret"], work, "probe")
    return obj is not None


def assemble_with_clang(texts, clang, objdump, work):
    obj, err = clang_object(clang, texts, work, "golden")
    if obj is None:
        raise subprocess.CalledProcessError(1, clang, stderr=err)
    # No option beyond `-d`: the words are all that is read, so any llvm-objdump serves.
    dump = subprocess.run([objdump, "-d", obj], check=True, capture_output=True,
                          text=True).stdout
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


def probe_mc(mc):
    """Whether this llvm-mc assembles for arm64 at all (one `ret`)."""
    done = subprocess.run([mc, "-triple=aarch64", "-show-encoding"], input="ret\n",
                          capture_output=True, text=True)
    return done.returncode == 0 and "encoding:" in done.stdout


def probe_clang(clang):
    with tempfile.TemporaryDirectory() as work:
        return clang_targets_arm64(clang, work)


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
    use_clang = bool(clang and objdump) and probe_clang(clang)
    use_mc = not use_clang and bool(mc) and probe_mc(mc)
    try:
        if use_clang:
            with tempfile.TemporaryDirectory() as work:
                words = assemble_with_clang(texts, clang, objdump, work)
            how = "clang and llvm-objdump"
        elif use_mc:
            words = assemble_with_llvm_mc(texts, mc)
            how = "llvm-mc"
        else:
            print("a64_golden_check: skipped, no assembler for arm64 installed (a clang or "
                  "llvm-mc that targets arm64)")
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
