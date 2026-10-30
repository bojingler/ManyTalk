"""Tests for scripts/package.sh, the release archive of ADR-021 G.1 with the smoke test of J.1
step 9 (slice WS-H1.1): the script's steps in their order, and — run with ``--no-build`` over a
stub repository whose ``target/release/manytalk`` is a shell script standing in for the release
binary — the archive's name and listing (exactly G.1's contents under one directory, the tracked
files only, nothing of ``web/`` or ``target/``, no untracked draft), its neutral ownership, the
smoke test's three commands, and the failures the script must report: a wrong ``3 + 4``, an
unreadable version, a stale ``WebAssets``. Since slice WS-K7 the archive carries ``spec/`` and
``CONTRIBUTING.md``, which the README links, and every relative link of the staged Markdown must
resolve inside the staged directory (``tools/docs_check.py --root``, with the repository's
allow-list): a link to a document the archive lacks fails the packaging before the archive is
written."""

from __future__ import annotations

import os
import platform
import shutil
import stat
import subprocess
import tarfile
import tempfile
import textwrap
import unittest
from pathlib import Path

from helpers import REPO

SCRIPT = REPO / "scripts" / "package.sh"

# ADR-021 G.1: what the archive holds, and nothing else (spec/ and CONTRIBUTING.md since slice
# WS-K7, so the README's links resolve).
CONTENTS = {"manytalk", "kernel.mtimage", "corpus", "README.md", "CHANGELOG.md", "SECURITY.md",
            "LICENSE", "docs", "spec", "CONTRIBUTING.md"}
DOCS_CHECK = REPO / "tools" / "docs_check.py"
DOCS_CHECK_ALLOW = REPO / "tools" / "docs_check_allow.txt"
# The stub's README links as the real one does: the specification, CONTRIBUTING.md and the owner's
# docs/history.md, tracked since the owner released it on 2026-10-29 (D37, question 11).
README = textwrap.dedent('''
    # ManyTalk

    The [Foundation](spec/foundation_specification.md), the [Companion](spec/companion.md),
    [CONTRIBUTING.md](CONTRIBUTING.md), [the history](docs/history.md) and
    [the guide](docs/development.md#commands).
''').lstrip("\n")
VERSION_LINE = "manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 10)"

STUB = textwrap.dedent('''
    #!/bin/sh
    # A stand-in for the release binary (tools/tests/test_package.py): the commands the package
    # script runs, answered as the real binary answers them.
    [ -z "${MANYTALK_IMAGE:-}" ] || { echo "MANYTALK_IMAGE is set" >&2; exit 1; }
    case "$1" in
      --version|version) echo "VERSION_LINE" ;;
      build) printf 'stub image\\n' > "$4"; echo "built $4 from $2" ;;
      run)
        case "$*" in *--image*) echo "--image given" >&2; exit 1 ;; esac
        here=$(cd "$(dirname "$0")" && pwd)
        [ -f "$here/kernel.mtimage" ] || { echo "no kernel.mtimage next to $0" >&2; exit 1; }
        echo "ANSWER" ;;
      verify) [ -d "$2" ] && [ -f "$3" ] && echo "ok: stub corpus matches $3" || exit 1 ;;
      *) exit 2 ;;
    esac
''').lstrip("\n")


def platform_suffix() -> str:
    system = {"Darwin": "macos"}.get(platform.system(), platform.system().lower())
    machine = {"arm64": "arm64", "aarch64": "arm64"}.get(platform.machine(), platform.machine())
    return f"{system}-{machine}"


class StubRepository:
    """A temporary checkout with the script, a stub binary and the files the archive takes."""

    def __init__(self, root: Path, version_line: str = VERSION_LINE, answer: str = "7",
                 embed_check_exit: int = 0, readme: str = README) -> None:
        self.root = root
        self.write("scripts/package.sh", SCRIPT.read_text(encoding="utf-8"), executable=True)
        stub = STUB.replace("VERSION_LINE", version_line).replace("ANSWER", answer)
        self.write("target/release/manytalk", stub, executable=True)
        self.write("tools/docs_check.py", DOCS_CHECK.read_text(encoding="utf-8"))
        self.write("tools/docs_check_allow.txt", DOCS_CHECK_ALLOW.read_text(encoding="utf-8"))
        self.write("tools/README.md", "# Tools (not packaged)\n")
        self.write("corpus/Kernel-Objects/package.st", "Package { #name : #'Kernel-Objects' }\n")
        self.write("corpus/Kernel-Objects/Object.class.st", "Class { #name : #Object }\n")
        self.write("corpus/Web-Assets/WebAssets.class.st", "Class { #name : #WebAssets }\n")
        self.write("docs/development.md", "# Development guide\n\n## Commands\n")
        self.write("docs/history.md", "# Background and Technical Overview\n")
        self.write("docs/adr/README.md", "# ADRs\n\nSee [the guide](../development.md).\n")
        self.write("spec/foundation_specification.md", "# Foundation\n")
        self.write("spec/companion.md", "# Companion\n\nRead with [the Foundation](foundation_specification.md).\n")
        self.write("README.md", readme)
        self.write("CONTRIBUTING.md", "# Contributing\n\nSee [the README](README.md).\n")
        self.write("CHANGELOG.md", "# Changelog\n")
        self.write("SECURITY.md", "# Security\n")
        self.write("LICENSE", "MIT\n")
        self.write("web/app.js", "// not packaged: the image embeds it\n")
        self.write("web/embed.py", f"import sys\nprint('stub embed --check')\nsys.exit({embed_check_exit})\n")
        subprocess.run(["git", "init", "-q", str(root)], check=True, capture_output=True)
        subprocess.run(["git", "-C", str(root), "add", "-A"], check=True, capture_output=True)
        # An untracked draft must not travel: the archive takes the tracked files only (G.1).
        self.write("docs/draft.md", "# draft\n")
        self.write("docs/.DS_Store", "junk\n")

    def write(self, rel: str, content: str, executable: bool = False) -> Path:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        if executable:
            path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        return path

    def package(self, *args: str) -> subprocess.CompletedProcess:
        env = dict(os.environ, MANYTALK_IMAGE="/nonexistent/k.mtimage")
        return subprocess.run(["bash", str(self.root / "scripts" / "package.sh"), "--no-build",
                               "--out", str(self.root / "out"), *args],
                              capture_output=True, text=True, env=env, cwd=self.root, timeout=120)


class PackageScriptTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)

    def test_the_script_parses_and_its_steps_run_in_order(self):
        result = subprocess.run(["bash", "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run(["bash", str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--out DIR", result.stdout)
        self.assertIn("--no-build", result.stdout)
        self.assertIn("ADR-021 G.1", result.stdout)
        result = subprocess.run(["bash", str(SCRIPT), "--frobnicate"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        text = SCRIPT.read_text(encoding="utf-8")
        body = text[text.index("set -uo pipefail"):]  # after the header comment
        steps = ["unset MANYTALK_IMAGE", "cargo build --release -p manytalk", '"$manytalk" --version',
                 "web/embed.py --check", "build corpus -o", "git ls-files -z",
                 'tools/docs_check.py --root "$top" --allow tools/docs_check_allow.txt', "tar -c -z -f",
                 "shasum -a 256", "./manytalk --version", "./manytalk run --eval '3 + 4'",
                 "./manytalk verify corpus kernel.mtimage"]
        positions = [body.index(step) for step in steps]
        self.assertEqual(positions, sorted(positions), "the steps are out of order")
        for word in CONTENTS:
            self.assertIn(word, body)

    def test_the_archive_holds_g1s_contents_and_the_smoke_test_passes(self):
        repo = StubRepository(self.tmp)
        result = repo.package()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        name = f"manytalk-0.1.0-{platform_suffix()}"
        archive = self.tmp / "out" / f"{name}.tar.gz"
        self.assertTrue(archive.is_file(), result.stdout)
        digest = (self.tmp / "out" / f"{name}.tar.gz.sha256").read_text(encoding="utf-8")
        self.assertRegex(digest, rf"^[0-9a-f]{{64}} [ *]{name}\.tar\.gz\n$")
        self.assertEqual(sorted(p.name for p in (self.tmp / "out").iterdir()),
                         sorted([f"{name}.tar.gz", f"{name}.tar.gz.sha256"]),
                         "only the archive and its digest remain")
        with tarfile.open(archive) as tar:
            members = tar.getmembers()
        names = [m.name for m in members]
        self.assertIn(name, names, "one top-level directory of the archive's name")
        self.assertTrue(all(n == name or n.startswith(name + "/") for n in names), names)
        top_level = {n.split("/")[1] for n in names if "/" in n}
        self.assertEqual(top_level, CONTENTS)
        self.assertIn(f"{name}/corpus/Kernel-Objects/Object.class.st", names)
        self.assertIn(f"{name}/docs/adr/README.md", names)
        self.assertIn(f"{name}/spec/foundation_specification.md", names)
        self.assertIn(f"{name}/spec/companion.md", names)
        self.assertIn(f"{name}/CONTRIBUTING.md", names)
        self.assertIn(f"{name}/docs/history.md", names)
        for forbidden in ("web/", "target/", "tools/", "draft.md", ".DS_Store", "._"):
            self.assertEqual([n for n in names if forbidden in n], [], forbidden)
        for member in members:
            self.assertEqual((member.uid, member.gid, member.uname, member.gname), (0, 0, "root", "root"), member.name)
        binary = next(m for m in members if m.name == f"{name}/manytalk")
        self.assertTrue(binary.mode & stat.S_IXUSR, "the binary stays executable")
        out = result.stdout
        # Slice WS-K7: the staged Markdown's links resolve inside it, the owner's docs/history.md
        # among them since its release (2026-10-29); the untracked draft does not travel.
        self.assertIn("docs_check: 8 relative link(s) in 9 Markdown file(s), 0 unresolved, "
                      "0 allowed failure(s)", out)
        self.assertNotIn("does not resolve", out)
        self.assertIn(f"./manytalk --version: {VERSION_LINE}", out)
        self.assertIn("./manytalk run --eval '3 + 4': 7", out)
        self.assertIn("from an unrelated directory: 7", out)
        self.assertIn("./manytalk verify corpus kernel.mtimage: ok:", out)
        self.assertIn("package: ok", out)
        self.assertIn("WARNING: the working tree has uncommitted changes", out,
                      "the stub repository has no commit")

    def test_a_wrong_answer_to_3_plus_4_fails_the_smoke_test(self):
        repo = StubRepository(self.tmp, answer="8")
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("run --eval '3 + 4' printed \"8\", not 7", result.stderr)
        self.assertNotIn("package: ok", result.stdout)

    def test_an_unreadable_version_fails_before_anything_is_staged(self):
        repo = StubRepository(self.tmp, version_line="manytalk (development build)")
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("cannot read the version", result.stderr)
        self.assertFalse((self.tmp / "out").exists())

    def test_a_stale_web_assets_class_fails_the_packaging(self):
        repo = StubRepository(self.tmp, embed_check_exit=1)
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("corpus/Web-Assets is out of date", result.stderr)

    def test_a_link_to_a_document_the_archive_lacks_fails_the_packaging(self):
        # Slice WS-K7: the README links tools/README.md, a tracked file of the checkout that the
        # archive does not carry, so the link would be dead in the unpacked archive.
        repo = StubRepository(self.tmp, readme=README + "\nThe [tools](tools/README.md).\n")
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("docs_check: unresolved link README.md -> tools/README.md", result.stderr)
        self.assertIn("a relative link of the staged Markdown does not resolve inside the archive",
                      result.stderr)
        self.assertNotIn("package: ok", result.stdout)
        self.assertEqual(list((self.tmp / "out").glob("*.tar.gz")), [], "no archive is written")

    def test_without_the_link_check_the_script_says_so(self):
        repo = StubRepository(self.tmp)
        (self.tmp / "tools" / "docs_check.py").unlink()
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("tools/docs_check.py is missing", result.stderr)

    def test_without_the_release_binary_the_script_says_so(self):
        repo = StubRepository(self.tmp)
        (self.tmp / "target" / "release" / "manytalk").unlink()
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("is not built", result.stderr)

    def test_shutil_which_finds_the_tools_the_script_needs(self):
        for tool in ("bash", "git", "tar", "shasum", "perl", "python3"):
            self.assertIsNotNone(shutil.which(tool), tool)


if __name__ == "__main__":
    unittest.main()
