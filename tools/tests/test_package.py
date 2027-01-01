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
written. Since slice WS-N1.2 (ADR-024 E.1) the Windows branch too — natively on Windows, through
``MT_PLATFORM=windows`` elsewhere —: ``manytalk.exe``, the zip with its digest in ``shasum``'s
format written by ``tools/package_zip.py``, the smoke test over the unpacked zip with the import
check (``tools/pe_imports.py --check``, a stand-in here, its own tests in test_pe_imports.py), and
the build refused with ``RUSTFLAGS`` set (A.4). Since slice WS-CC1 (ADR-035 H.1) the archive
carries ``claude-code/``, the Claude Code plugin's marketplace, its tracked files alone: an eval
run's untracked ``results/`` stays behind. Since slice WS-K48 (the administrator's decision D154)
both archives carry ``THIRD-PARTY-NOTICES.txt`` beside ``LICENSE``, written for the staged binary
by ``tools/third_party_notices.py`` (a stand-in here, its own tests in test_third_party_notices.py),
and the tool's refusal fails the packaging before an archive is written."""

from __future__ import annotations

import hashlib
import os
import platform
import shutil
import stat
import subprocess
import tarfile
import tempfile
import textwrap
import unittest
import zipfile
from pathlib import Path

from helpers import REPO

import proctree

SCRIPT = REPO / "scripts" / "package.sh"
FLAGS = REPO / "scripts" / "release-flags.sh"
BASH = proctree.which("bash")
WINDOWS = os.name == "nt"

# ADR-021 G.1: what the archive holds, and nothing else (spec/ and CONTRIBUTING.md since slice
# WS-K7, so the README's links resolve).
CONTENTS = {"manytalk", "kernel.mtimage", "corpus", "README.md", "CHANGELOG.md", "SECURITY.md",
            "LICENSE", "THIRD-PARTY-NOTICES.txt", "docs", "spec", "CONTRIBUTING.md", "CREDITS.md", "claude-code"}
WINDOWS_CONTENTS = CONTENTS - {"manytalk"} | {"manytalk.exe"}
DOCS_CHECK = REPO / "tools" / "docs_check.py"
DOCS_CHECK_ALLOW = REPO / "tools" / "docs_check_allow.txt"
# The stub's README links as the real one does: the specification, CONTRIBUTING.md and the owner's
# docs/understand/history.md, tracked since the owner released it on 2026-10-29 (D37, question 11).
README = textwrap.dedent('''
    # ManyTalk

    The [Foundation](spec/foundation_specification.md), the [Companion](spec/companion.md),
    [CONTRIBUTING.md](CONTRIBUTING.md), [the history](docs/understand/history.md) and
    [the guide](docs/maintain/development.md#commands).
''').lstrip("\n")
VERSION_LINE = "manytalk 0.11.0 (image format 2, bytecode 2, runtime layout 12)"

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
# A stand-in for tools/pe_imports.py in the stub repository (the binary is a shell script, no PE
# file): it answers as the real check answers a statically linked executable, or fails.
PE_IMPORTS = textwrap.dedent('''
    import sys
    print("pe_imports: stub: " + " ".join(sys.argv[1:]))
    if EXIT:
        print("pe_imports: FAILED: stub imports the C runtime's VCRUNTIME140.dll", file=sys.stderr)
    sys.exit(EXIT)
''').lstrip("\n")


# A stand-in for tools/elf_needs.py, as for tools/pe_imports.py.
ELF_NEEDS = textwrap.dedent('''
    import sys
    print("elf_needs: stub: " + " ".join(sys.argv[1:]))
    if EXIT:
        print("elf_needs: FAILED: it asks for GLIBC_2.34, above glibc 2.28", file=sys.stderr)
    sys.exit(EXIT)
''').lstrip("\n")


# A stand-in for tools/third_party_notices.py (the binary is a shell script, no executable of the
# toolchain): it writes a notice as the real tool does, its first line naming the version, or
# refuses as the real tool refuses a binary that links a crate the notice would not cover.
NOTICES = textwrap.dedent('''
    import argparse, sys
    parser = argparse.ArgumentParser()
    parser.add_argument("command")
    parser.add_argument("--binary", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    print("third_party_notices: stub: " + args.command + " " + args.binary.replace("\\\\", "/"))
    if EXIT:
        print("third_party_notices: FAILED: the notice would not cover what the binary links:\\n"
              "  the binary links the crate foldhash 0.2.0, which the list lacks", file=sys.stderr)
        sys.exit(EXIT)
    with open(args.out, "w", encoding="utf-8", newline="\\n") as out:
        out.write(f"Third-party notices for ManyTalk {args.version}, stub (stub)\\n\\nMIT\\n")
''').lstrip("\n")


TRACKED_NOTICE = "Third-party notices for ManyTalk, macOS arm64 and Windows x86_64 (the repository's)\n"


def architecture() -> str:
    """The archive name's architecture as the script reads it from ``uname -m``."""
    machine = subprocess.run([BASH, "-c", "uname -m"], capture_output=True, text=True).stdout.strip()
    return "arm64" if machine in ("arm64", "aarch64") else machine


def native_suffix() -> str:
    system = platform.system()
    return f"{ {'Darwin': 'macos'}.get(system, system.lower()) }-{architecture()}"


class StubRepository:
    """A temporary checkout with the script, a stub binary and the files the archive takes; with
    ``windows`` the Windows branch's (``manytalk.exe`` and the tools it runs), with ``linux`` the
    Linux branch's anywhere."""

    def __init__(self, root: Path, version_line: str = VERSION_LINE, answer: str = "7",
                 embed_check_exit: int = 0, readme: str = README, windows: bool = WINDOWS,
                 imports_exit: int = 0, notices_exit: int = 0, linux: bool = False, needs_exit: int = 0) -> None:
        self.root = root
        self.windows = windows
        self.linux = linux
        self.write("scripts/package.sh", SCRIPT.read_text(encoding="utf-8"), executable=True)
        self.write("scripts/release-flags.sh", FLAGS.read_text(encoding="utf-8"))
        stub = STUB.replace("VERSION_LINE", version_line).replace("ANSWER", answer)
        self.binary = self.write("target/release/manytalk" + (".exe" if windows else ""), stub, executable=True)
        self.write("tools/docs_check.py", DOCS_CHECK.read_text(encoding="utf-8"))
        self.write("tools/docs_check_allow.txt", DOCS_CHECK_ALLOW.read_text(encoding="utf-8"))
        self.write("tools/third_party_notices.py", NOTICES.replace("EXIT", str(notices_exit)))
        self.write("tools/elf_needs.py", ELF_NEEDS.replace("EXIT", str(needs_exit)))
        if windows:
            for tool in ("proctree.py", "package_zip.py"):
                self.write(f"tools/{tool}", (REPO / "tools" / tool).read_text(encoding="utf-8"))
            self.write("tools/pe_imports.py", PE_IMPORTS.replace("EXIT", str(imports_exit)))
        self.write("tools/README.md", "# Tools (not packaged)\n")
        self.write("corpus/Kernel-Objects/package.st", "Package { #name : #'Kernel-Objects' }\n")
        self.write("corpus/Kernel-Objects/Object.class.st", "Class { #name : #Object }\n")
        self.write("corpus/Web-Assets/WebAssets.class.st", "Class { #name : #WebAssets }\n")
        self.write("docs/maintain/development.md", "# Development guide\n\n## Commands\n")
        self.write("docs/understand/history.md", "# Background and Technical Overview\n")
        self.write("docs/maintain/adr/README.md", "# ADRs\n\nSee [the guide](../development.md).\n")
        self.write("spec/foundation_specification.md", "# Foundation\n")
        self.write("spec/companion.md", "# Companion\n\nRead with [the Foundation](foundation_specification.md).\n")
        self.write("README.md", readme)
        self.write("CONTRIBUTING.md", "# Contributing\n\nSee [the README](README.md).\n")
        self.write("CREDITS.md", "# Credits\n")
        self.write("CHANGELOG.md", "# Changelog\n")
        self.write("SECURITY.md", "# Security\n")
        self.write("LICENSE", "MIT\n")
        # D161 (slice WS-K52): the repository tracks its own notice, every target's, beside LICENSE;
        # the archive carries the target's, written at packaging, under the same name.
        self.write("THIRD-PARTY-NOTICES.txt", TRACKED_NOTICE)
        # Slice WS-CC1: the Claude Code plugin's marketplace travels (ADR-035 H.1).
        self.write("claude-code/.claude-plugin/marketplace.json", '{"name": "manytalk"}\n')
        self.write("claude-code/plugins/manytalk/skills/workflow/SKILL.md",
                   "---\nname: workflow\n---\n\nSee [the tools](references/tools.md).\n")
        self.write("claude-code/plugins/manytalk/skills/workflow/references/tools.md", "# Tools\n")
        self.write("web/app.js", "// not packaged: the image embeds it\n")
        self.write("web/embed.py", f"import sys\nprint('stub embed --check')\nsys.exit({embed_check_exit})\n")
        subprocess.run(["git", "init", "-q", str(root)], check=True, capture_output=True)
        subprocess.run(["git", "-C", str(root), "add", "-A"], check=True, capture_output=True)
        # An untracked draft must not travel: the archive takes the tracked files only (G.1).
        self.write("docs/draft.md", "# draft\n")
        self.write("docs/.DS_Store", "junk\n")
        # Nor does an eval run's output, which .gitignore holds out of git (ADR-035 H.5).
        self.write("claude-code/plugins/manytalk/evals/results/run/report.html", "<html></html>\n")

    def write(self, rel: str, content: str, executable: bool = False) -> Path:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8", newline="\n")
        if executable:
            path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        return path

    def package(self, *args: str, build: bool = False, **env: str) -> subprocess.CompletedProcess:
        environ = dict(os.environ, MANYTALK_IMAGE="/nonexistent/k.mtimage", **env)
        environ.pop("MT_PLATFORM", None)
        if self.windows and not WINDOWS:
            environ["MT_PLATFORM"] = "windows"  # the Windows branch on another platform (ADR-024 C.2)
        if self.linux:
            environ["MT_PLATFORM"] = "Linux"
        return subprocess.run([BASH, str(self.root / "scripts" / "package.sh"),
                               *([] if build else ["--no-build"]), "--out", str(self.root / "out"), *args],
                              capture_output=True, text=True, env=environ, cwd=self.root, timeout=120)


class PackageScriptTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)

    def test_the_script_parses_and_its_steps_run_in_order(self):
        result = subprocess.run([BASH, "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = subprocess.run([BASH, str(SCRIPT), "--help"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--out DIR", result.stdout)
        self.assertIn("--no-build", result.stdout)
        self.assertIn("ADR-021 G.1", result.stdout)
        self.assertIn("ADR-024 E.1", result.stdout)
        result = subprocess.run([BASH, str(SCRIPT), "--frobnicate"], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        text = SCRIPT.read_text(encoding="utf-8")
        body = text[text.index("set -uo pipefail"):]  # after the header comment
        steps = ["unset MANYTALK_IMAGE", "cargo build --release -p manytalk", '"$manytalk" --version',
                 "web/embed.py --check", "build corpus -o", 'third_party_notices.py" write', "git ls-files -z",
                 'tools/docs_check.py --root "$top" --allow tools/docs_check_allow.txt', "tar -c -z -f",
                 "shasum -a 256", "./$bin --version", "./$bin run --eval '3 + 4'",
                 "./$bin verify corpus kernel.mtimage", 'head -1 "$unpacked/$notice"']
        positions = [body.index(step) for step in steps]
        self.assertEqual(positions, sorted(positions), "the steps are out of order")
        # The Windows branch's own steps (ADR-024 E.1): the build refused under RUSTFLAGS, the zip
        # and its digest, the unpacking, the smoke test, then the import check.
        windows_steps = ["RUSTFLAGS is set", 'package_zip.py" zip', 'package_zip.py" sha256', 'package_zip.py" unzip',
                         "./$bin verify corpus kernel.mtimage", 'pe_imports.py" --check']
        positions = [body.index(step) for step in windows_steps]
        self.assertEqual(positions, sorted(positions), "the Windows branch's steps are out of order")
        for word in CONTENTS:
            self.assertIn(word, body)

    def test_the_archive_holds_g1s_contents_and_the_smoke_test_passes(self):
        if WINDOWS:
            self.skipTest("Windows' own branch: test_the_windows_archive_is_a_zip_with_its_digest")
        repo = StubRepository(self.tmp, windows=False)
        result = repo.package()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        name = f"manytalk-0.11.0-{native_suffix()}"
        archive = self.tmp / "out" / f"{name}.tar.gz"
        self.assertTrue(archive.is_file(), result.stdout)
        digest = (self.tmp / "out" / f"{name}.tar.gz.sha256").read_text(encoding="utf-8")
        self.assertRegex(digest, rf"^[0-9a-f]{{64}} [ *]{name}\.tar\.gz\n$")
        self.assertEqual(sorted(p.name for p in (self.tmp / "out").iterdir()),
                         sorted([f"{name}.tar.gz", f"{name}.tar.gz.sha256"]),
                         "only the archive and its digest remain")
        with tarfile.open(archive) as tar:
            members = tar.getmembers()
            notice = tar.extractfile(f"{name}/THIRD-PARTY-NOTICES.txt").read().decode("utf-8")
        self.assertTrue(notice.startswith("Third-party notices for ManyTalk 0.11.0, stub (stub)"),
                        "the target's notice, not the repository's (D161)")
        names = [m.name for m in members]
        self.assertIn(name, names, "one top-level directory of the archive's name")
        self.assertTrue(all(n == name or n.startswith(name + "/") for n in names), names)
        top_level = {n.split("/")[1] for n in names if "/" in n}
        self.assertEqual(top_level, CONTENTS)
        self.assertIn(f"{name}/corpus/Kernel-Objects/Object.class.st", names)
        self.assertIn(f"{name}/docs/maintain/adr/README.md", names)
        self.assertIn(f"{name}/spec/foundation_specification.md", names)
        self.assertIn(f"{name}/spec/companion.md", names)
        self.assertIn(f"{name}/CONTRIBUTING.md", names)
        self.assertIn(f"{name}/docs/understand/history.md", names)
        self.assertIn(f"{name}/claude-code/.claude-plugin/marketplace.json", names)
        self.assertIn(f"{name}/claude-code/plugins/manytalk/skills/workflow/SKILL.md", names)
        self.assertIn(f"{name}/THIRD-PARTY-NOTICES.txt", names)
        for forbidden in ("web/", "target/", "tools/", "draft.md", ".DS_Store", "._", "results/"):
            self.assertEqual([n for n in names if forbidden in n], [], forbidden)
        for member in members:
            self.assertEqual((member.uid, member.gid, member.uname, member.gname), (0, 0, "root", "root"), member.name)
        binary = next(m for m in members if m.name == f"{name}/manytalk")
        self.assertTrue(binary.mode & stat.S_IXUSR, "the binary stays executable")
        out = result.stdout
        # Slice WS-K7: the staged Markdown's links resolve inside it, the owner's docs/understand/history.md
        # among them since its release (2026-10-29); the untracked draft does not travel.
        self.assertIn("docs_check: 9 relative link(s) in 12 Markdown file(s), 0 unresolved, "
                      "0 allowed failure(s)", out)
        self.assertNotIn("does not resolve", out)
        self.assertIn(f"./manytalk --version: {VERSION_LINE}", out)
        self.assertIn("./manytalk run --eval '3 + 4': 7", out)
        self.assertIn("from an unrelated directory: 7", out)
        self.assertIn("./manytalk verify corpus kernel.mtimage: ok:", out)
        # D154: the notice written for the staged binary, unpacked beside LICENSE.
        self.assertRegex(out, rf"third_party_notices: stub: write \S*/stage/{name}/manytalk\n")
        self.assertIn("THIRD-PARTY-NOTICES.txt: Third-party notices for ManyTalk 0.11.0, stub (stub)", out)
        self.assertIn("package: ok", out)
        self.assertIn("WARNING: the working tree has uncommitted changes", out,
                      "the stub repository has no commit")
        self.assertNotIn("pe_imports", out)

    def test_the_windows_archive_is_a_zip_with_its_digest_and_the_import_check(self):
        # ADR-024 E.1: manytalk-<version>-windows-<arch>.zip, deflated, its entries sorted, under one
        # top directory; <archive>.sha256 in shasum's format; the smoke test over the unpacked zip
        # with manytalk.exe; the import check last.
        repo = StubRepository(self.tmp, windows=True)
        result = repo.package()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        name = f"manytalk-0.11.0-windows-{architecture()}"
        archive = self.tmp / "out" / f"{name}.zip"
        self.assertTrue(archive.is_file(), result.stdout)
        self.assertEqual(sorted(p.name for p in (self.tmp / "out").iterdir()), sorted([f"{name}.zip", f"{name}.zip.sha256"]),
                         "only the archive and its digest remain")
        self.assertEqual((self.tmp / "out" / f"{name}.zip.sha256").read_bytes(),
                         f"{hashlib.sha256(archive.read_bytes()).hexdigest()}  {name}.zip\n".encode())
        with zipfile.ZipFile(archive) as zipped:
            infos = zipped.infolist()
            notice = zipped.read(f"{name}/THIRD-PARTY-NOTICES.txt").decode("utf-8")
        self.assertTrue(notice.startswith("Third-party notices for ManyTalk 0.11.0, stub (stub)"),
                        "the target's notice, not the repository's (D161)")
        names = [info.filename for info in infos]
        self.assertEqual(names, sorted(names))
        self.assertEqual(names[0], f"{name}/")
        self.assertEqual({n.split("/")[1] for n in names if n.count("/") >= 1 and n.split("/")[1]}, WINDOWS_CONTENTS)
        self.assertTrue(all(info.compress_type == zipfile.ZIP_DEFLATED for info in infos if not info.is_dir()))
        for forbidden in ("web/", "target/", "tools/", "draft.md", ".DS_Store"):
            self.assertEqual([n for n in names if forbidden in n], [], forbidden)
        out = result.stdout
        self.assertIn(f"archive name: {name}.zip", out)
        self.assertIn(f"./manytalk.exe --version: {VERSION_LINE}", out)
        self.assertIn("./manytalk.exe run --eval '3 + 4': 7", out)
        self.assertIn(f"{name}/manytalk.exe run --eval '3 + 4' from an unrelated directory: 7", out)
        self.assertIn("./manytalk.exe verify corpus kernel.mtimage: ok:", out)
        self.assertRegex(out, rf"third_party_notices: stub: write \S*/stage/{name}/manytalk\.exe\n")
        self.assertIn("THIRD-PARTY-NOTICES.txt: Third-party notices for ManyTalk 0.11.0, stub (stub)", out)
        self.assertIn(f"{name}/THIRD-PARTY-NOTICES.txt", names)
        self.assertRegex(out, r"pe_imports: stub: --check \S*manytalk\.exe")
        self.assertIn(f"sha256: {hashlib.sha256(archive.read_bytes()).hexdigest()}", out)
        self.assertIn(f"  {name}/manytalk.exe", out)
        self.assertIn("package: ok", out)

    @unittest.skipIf(WINDOWS, "the Linux archive is packed by tar, whose options Git Bash's has not")
    def test_the_linux_archive_says_what_it_needs_and_is_linked_in_an_older_system(self):
        repo = StubRepository(self.tmp, windows=False, linux=True)
        # The script that builds in an older system: here it puts the stand-in where cargo would.
        repo.write("scripts/linux-build.sh", "#!/bin/sh\necho stub linux-build\n"
                                             "mv target/kept target/release/manytalk\n", executable=True)
        repo.binary.rename(self.tmp / "target" / "kept")
        result = repo.package(build=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        name = f"manytalk-0.11.0-linux-{architecture()}"
        self.assertEqual(sorted(p.name for p in (self.tmp / "out").iterdir()),
                         [f"{name}.tar.gz", f"{name}.tar.gz.sha256"])
        with tarfile.open(self.tmp / "out" / f"{name}.tar.gz") as tar:
            self.assertEqual({n.split("/")[1] for n in tar.getnames() if "/" in n}, CONTENTS)
        out = result.stdout
        self.assertLess(out.index("stub linux-build"), out.index("elf_needs: stub: --check ./target/release/manytalk"))
        self.assertIn("./manytalk run --eval '3 + 4': 7", out)
        self.assertIn("package: ok", out)

    @unittest.skipIf(WINDOWS, "the Linux archive's branch")
    def test_a_program_that_needs_a_newer_system_is_no_linux_archive(self):
        repo = StubRepository(self.tmp, windows=False, linux=True, needs_exit=1)
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("it asks for GLIBC_2.34, above glibc 2.28", result.stderr)
        self.assertIn("build it with scripts/linux-build.sh", result.stderr)
        self.assertFalse((self.tmp / "out").exists(), "nothing is staged")

    def test_the_import_check_fails_the_windows_archive(self):
        repo = StubRepository(self.tmp, windows=True, imports_exit=1)
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("manytalk.exe imports a C runtime DLL or has a stack reserve under 8 MiB", result.stderr)
        self.assertNotIn("package: ok", result.stdout)

    def test_a_refused_notice_fails_the_packaging_before_an_archive_is_written(self):
        # D154: a binary that links a crate the notice would not cover is not packaged, on either
        # platform (natively on Windows its own branch alone, as the other tests there).
        for windows in (True,) if WINDOWS else (False, True):
            with self.subTest(windows=windows):
                root = self.tmp / ("windows" if windows else "macos")
                repo = StubRepository(root, windows=windows, notices_exit=1)
                result = repo.package()
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn("the binary links the crate foldhash 0.2.0, which the list lacks", result.stderr)
                self.assertIn("the third-party notice would not cover what manytalk", result.stderr)
                self.assertIn("no archive is written (ADR-021 G.1, D154)", result.stderr)
                self.assertNotIn("package: ok", result.stdout)
                self.assertEqual([p for p in (root / "out").iterdir() if p.suffix in (".gz", ".zip")], [],
                                 "no archive is written")

    def test_a_directory_of_the_machine_in_the_binary_fails_the_packaging(self):
        # G.1's amendment of 2026-12-28: a crate's panics name its source by the builder's path.
        for name in ("HOME", "CARGO_HOME"):
            with self.subTest(name=name):
                own = self.tmp / name.lower() / "someone"
                own.mkdir(parents=True)
                repo = StubRepository(self.tmp / ("repo-" + name.lower()))
                with repo.binary.open("a", encoding="utf-8", newline="\n") as binary:
                    binary.write(f"# {own}{os.sep}registry/src/index/rustls-0.23.49/src/lib.rs\n")
                result = repo.package(**{name: str(own)})
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn("names directories of this machine", result.stderr)
                self.assertIn("someone", result.stderr)
                self.assertNotIn("package: ok", result.stdout)
                self.assertEqual([p for p in (repo.root / "out").iterdir() if p.suffix in (".gz", ".zip")], [],
                                 "no archive is written")

    def test_the_release_flags_name_the_cargo_home_once(self):
        # Joined to what the target's variable holds, and not again where the gate has set them.
        script = ('. "$1"; release_flags && release_flags && '
                  'env | grep "^CARGO_TARGET_.*_RUSTFLAGS=" | grep -v "^CARGO_TARGET_OTHER_"')
        host = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
        host = next(line[6:] for line in host.splitlines() if line.startswith("host: "))
        name = "CARGO_TARGET_" + host.upper().replace("-", "_") + "_RUSTFLAGS"
        home = self.tmp / "cargo-home"
        home.mkdir()
        environ = {k: v for k, v in os.environ.items() if not k.startswith("CARGO_TARGET_")}
        environ.update({"CARGO_HOME": str(home), name: "--cfg one"})
        run = subprocess.run([BASH, "-c", script, "-", str(FLAGS)], capture_output=True, text=True, env=environ)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(run.stdout.strip(), f"{name}=--cfg one --remap-path-prefix={home}=/cargo")
        environ["CARGO_HOME"] = str(self.tmp / "cargo home")
        run = subprocess.run([BASH, "-c", script, "-", str(FLAGS)], capture_output=True, text=True, env=environ)
        self.assertEqual(run.returncode, 1, run.stdout)
        self.assertIn("white space", run.stderr)

    def test_rustflags_refuses_the_windows_build(self):
        # A.4: cargo ignores .cargo/config.toml's target rustflags when RUSTFLAGS is set; the script
        # refuses before it builds (cargo never runs here).
        repo = StubRepository(self.tmp, windows=True)
        result = repo.package(build=True, RUSTFLAGS="-C opt-level=1")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("RUSTFLAGS is set", result.stderr)
        self.assertNotIn("==> cargo build", result.stdout)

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
        self.assertEqual([p for p in (self.tmp / "out").iterdir() if p.suffix in (".gz", ".zip")], [],
                         "no archive is written")

    def test_without_the_link_check_the_script_says_so(self):
        repo = StubRepository(self.tmp)
        (self.tmp / "tools" / "docs_check.py").unlink()
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("tools/docs_check.py is missing", result.stderr)

    def test_without_the_release_binary_the_script_says_so(self):
        repo = StubRepository(self.tmp)
        repo.binary.unlink()
        result = repo.package()
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("is not built", result.stderr)

    def test_shutil_which_finds_the_tools_the_script_needs(self):
        # macOS's branch packs with tar and shasum, Windows' with Python (tools/package_zip.py).
        for tool in ("bash", "git", "tar", "perl", "python3") + (() if WINDOWS else ("shasum",)):
            self.assertIsNotNone(shutil.which(tool), tool)


if __name__ == "__main__":
    unittest.main()
