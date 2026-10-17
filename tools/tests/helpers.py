"""Shared fixtures for the tools tests: temporary corpus trees and matrices.

Run the suite with ``python3 -B -m unittest discover -s tools/tests`` from the repository root.
"""

from __future__ import annotations

import contextlib
import io
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent.parent
REPO = TOOLS.parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import matrixlib  # noqa: E402
from matrixlib import Requirement  # noqa: E402

SOURCE = "spec/foundation_specification.md:8134"


def req(id_: str, stage: int = 1, tests: tuple[str, ...] | list[str] = (), status: str = "missing",
        group: str = "general", text: str | None = None, notes: str = "") -> Requirement:
    return Requirement(id_, group, text or f"requirement {id_}", SOURCE, stage, list(tests), status, notes)


def tonel_class(name: str, package: str, methods: str, superclass: str = "TestCase") -> str:
    """A Tonel class file with ``methods`` (already in Tonel method syntax) appended."""
    return textwrap.dedent(f'''
        "
        I am {name}; my comment mentions a stray ] and a stray [ on purpose.
        "
        Class {{
        \t#name : #{name},
        \t#superclass : #{superclass},
        \t#category : #'{package}'
        }}

        ''').lstrip("\n") + textwrap.dedent(methods).lstrip("\n")


def test_method(class_name: str, selector: str, ids: tuple[str, ...] | list[str], body: str = "\tself assert: true",
                class_side: bool = False, category: str = "tests") -> str:
    side = " class" if class_side else ""
    pragmas = "".join(f"\t<conforms: '{id_}'>\n" for id_ in ids)
    return f"{{ #category : #{category} }}\n{class_name}{side} >> {selector} [\n{pragmas}{body}\n]\n\n"


class ToolCase(unittest.TestCase):
    """A temporary directory with helpers to lay out corpus files and matrices."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.matrix_path = self.root / "conformance" / "matrix.toml"
        self.coverage_path = self.root / "docs" / "coverage.md"
        self.corpus_path = self.root / "corpus"

    def write(self, rel: str, content: str) -> Path:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(textwrap.dedent(content).lstrip("\n"), encoding="utf-8")
        return path

    def write_corpus(self, files: dict[str, str]) -> Path:
        """``{"Package/File.st": content}`` below ``<tmp>/corpus``; packages get a manifest."""
        self.corpus_path.mkdir(parents=True, exist_ok=True)
        for rel, content in files.items():
            self.write(f"corpus/{rel}", content)
        for package_dir in {p.parent for p in self.corpus_path.rglob("*.st")}:
            manifest = package_dir / "package.st"
            if not manifest.exists() and package_dir != self.corpus_path:
                manifest.write_text(f"Package {{ #name : #'{package_dir.name}' }}\n", encoding="utf-8")
        return self.corpus_path

    def write_matrix(self, reqs: list[Requirement]) -> Path:
        matrixlib.write_matrix(reqs, self.matrix_path)
        matrixlib.write_coverage(reqs, self.coverage_path)
        return self.matrix_path

    def read_matrix(self) -> dict[str, Requirement]:
        return {r.id: r for r in matrixlib.load_matrix(self.matrix_path)}

    def paths(self) -> list[str]:
        return ["--corpus", str(self.corpus_path), "--matrix", str(self.matrix_path),
                "--coverage", str(self.coverage_path)]

    @staticmethod
    def run_main(main, argv: list[str]) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = main(argv)
        return code, out.getvalue(), err.getvalue()
