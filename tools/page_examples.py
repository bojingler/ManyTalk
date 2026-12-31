#!/usr/bin/env python3
"""Run the examples that the pages for readers show, and compare each result with the page (D264, D268).

The pages are the steps of ``docs/learn/``, in the order of their names — a reader goes through them
so, and has the classes of the earlier steps —, and the references ``docs/use/language.md`` and
``docs/use/library/``, each page for itself. The examples run as those of the skills do, through
``tools/plugin_check.py``'s ``run_example`` (``manytalk run --eval``); this tool reads the pages'
form, which is written for people, and makes the project that a page asks its reader to make.

What a page may hold:

- **an example**: a fenced block ```` ```smalltalk ```` that ends in ``"=> …"`` lines, what the
  workspace shows for it: the result's printString, or the text of the error. A line that ends in
  ``…`` shows the beginning. A ``smalltalk`` block without such a line is a failure, unless it is one
  of the following three;
- **a class**: a ``smalltalk`` block that begins with ``Class {``, and **a project**, one that begins
  with ``Project {``: the text a reader puts into the browser's class pane or into ``project.st``;
- **a method**: a block ```` ```smalltalk method Account ```` (``method Account class`` for the class
  side), the text a reader puts into the method pane: its first line is the name and the arguments.
  A class and its methods are there for every example after them, on the later pages too; a method
  shown again replaces the former one. At the end the classes build as the last step leaves them, and
  their tests pass;
- **commands**: a block ```` ```console ````, whose ``$ ./manytalk …`` lines run in a folder beside the
  project's, each followed by what it prints. ``./manytalk new ../bank`` names the reader's project from
  there on;
- **a solution** in the text: ``One way: `code`. It answers X.`` (the answer in backquotes or not).

``sh`` and ``powershell`` blocks do not run (they start servers, install or open something); the tool
counts them. A page has at least one example, a class with its method, or such a block.

Usage:
    python3 -B tools/page_examples.py [--manytalk BIN] [--image IMG] [--kernel DIR] [--root DIR]
                                      [--jobs N] [--verbose]

``--manytalk`` defaults to ``target/debug/manytalk`` under the root, ``--image`` to a fresh image
built from ``--kernel`` (the root's ``corpus/``). ``scripts/check.sh`` runs it in lane I, after the
plugin's check. Exit codes: 0 every example shows what the binary does, 1 one does not or a page's
form is wrong, 2 a bad argument or a missing binary. Standard library only.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import re
import shlex
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field, replace
from pathlib import Path

from plugin_check import EXPECT_RE, Binary, Example, fenced_blocks, resolve_binary, run_example, same_output

ROOT = Path(__file__).resolve().parent.parent
STEPS = "docs/learn/*.md"
REFERENCES = ("docs/use/language.md", "docs/use/library/*.md")
# The languages of blocks that a reader types and this tool does not run.
NOT_RUN = ("sh", "powershell")
SOLUTION_RE = re.compile(r"One way: (`+)(?P<code>.+?)\1\. It answers (`?)(?P<answer>.+?)\3\.\)", re.DOTALL)
CLASS_NAME_RE = re.compile(r"#name\s*:\s*#?'?([A-Za-z0-9_-]+)")
CATEGORY_RE = re.compile(r"#category\s*:\s*#?'?([A-Za-z0-9_-]+)")
NEW_RE = re.compile(r"^\$ \./manytalk new (?:\S*/)?([A-Za-z0-9_-]+)$", re.MULTILINE)
METHOD_RE = re.compile(r"^method\s+([A-Z][A-Za-z0-9_]*)(\s+class)?$")
UNCLASSIFIED = "{ #category : #'as yet unclassified' }"


@dataclass(frozen=True)
class Project:
    """What the reader has made up to a point of the pages: the text of ``project.st``, the classes'
    headers by name and their methods by class, side and selector pattern, in the order shown."""

    declaration: str = "Project { #name : 'Learn', #sources : 'src' }"
    classes: tuple[tuple[str, str], ...] = ()
    methods: tuple[tuple[tuple[str, str], str], ...] = ()

    @property
    def name(self) -> str:
        return CLASS_NAME_RE.search(self.declaration).group(1)

    def with_class(self, header: str) -> "Project":
        name = CLASS_NAME_RE.search(header).group(1)
        return replace(self, classes=_put(self.classes, name, header))

    def with_method(self, owner: str, source: str) -> "Project":
        pattern = source.strip().split("\n", 1)[0]
        selector = "".join(re.findall(r"[A-Za-z0-9_]+:", pattern)) or pattern.split()[0]
        return replace(self, methods=_put(self.methods, (owner, selector), source.strip()))

    def write(self, parent: Path) -> Path:
        """The project as files under ``parent``, in a folder of its name in small letters."""
        directory = parent / self.name.lower()
        directory.mkdir(parents=True)
        (directory / "project.st").write_text(self.declaration + "\n", encoding="utf-8")
        requires = ["Kernel-Objects", "SUnit"]
        for name, header in self.classes:
            package = CATEGORY_RE.search(header).group(1)
            home = directory / "src" / package
            if not home.is_dir():
                home.mkdir(parents=True)
                names = ", ".join(f"#'{each}'" for each in requires)
                (home / "package.st").write_text(
                    f"Package {{ #name : #'{package}', #requires : [ {names} ] }}\n", encoding="utf-8")
                requires.append(package)
            parts = [f'"{name}, as the pages show it."\n{header.strip()}\n']
            for (owner, _), source in self.methods:
                if owner in (name, f"{name} class"):
                    pattern, _, body = source.partition("\n")
                    parts.append(f"{UNCLASSIFIED}\n{owner} >> {pattern.strip()} [\n{body}\n]\n")
            (home / f"{name}.class.st").write_text("\n".join(parts), encoding="utf-8")
        return directory


def _put(entries: tuple, key, value) -> tuple:
    """``entries`` with ``key``'s value, in its old place or at the end."""
    if any(each == key for each, _ in entries):
        return tuple((each, value if each == key else old) for each, old in entries)
    return entries + ((key, value),)


@dataclass
class Shown:
    """One thing a page shows and this tool runs, with the project the reader has at that point."""

    example: Example       # its kind "run", or "console": the commands, whose output is in ``source``
    project: Project


@dataclass
class Pages:
    shown: list[Shown] = field(default_factory=list)
    problems: list[str] = field(default_factory=list)
    last: Project | None = None  # as the last step leaves it
    files: int = 0
    not_run: int = 0


def split_expected(body: str) -> tuple[str, list[str]]:
    """A block's code and what its trailing ``"=> …"`` lines show."""
    lines = body.rstrip("\n").split("\n")
    expected: list[str] = []
    while lines and EXPECT_RE.match(lines[-1]):
        expected.insert(0, EXPECT_RE.match(lines.pop()).group(1).replace('""', '"'))
    return "\n".join(lines).strip(), expected


def read_pages(root: Path) -> Pages:
    """Everything the pages show, in reading order."""
    pages = Pages()
    project = Project()
    references = sorted(path for pattern in REFERENCES for path in root.glob(pattern))
    for path in sorted(root.glob(STEPS)) + references:
        if path in references:
            pages.last = pages.last or project
            project = Project()
        rel = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8")
        pages.files += 1
        # A solution stands in the prose; its place among the blocks is its line.
        found = [(text.count("\n", 0, match.start()) + 1, "solution", match) for match in SOLUTION_RE.finditer(text)]
        found += [(line, info, body) for info, body, line in fenced_blocks(text)]
        for line, info, body in sorted(found, key=lambda each: each[0]):
            where = f"{rel}:{line}"
            if info == "solution":
                code = " ".join(body.group("code").split())
                pages.shown.append(Shown(Example(rel, line, "run", code, [body.group("answer")]), project))
                continue
            language, _, rest = info.partition(" ")
            if language in NOT_RUN:
                pages.not_run += 1
            elif language == "console":
                pages.shown.append(Shown(Example(rel, line, "console", body, []), project))
                if made := NEW_RE.search(body):
                    name = made.group(1)[0].upper() + made.group(1)[1:]
                    project = replace(project, declaration=f"Project {{ #name : '{name}', #sources : 'src' }}")
            elif language == "smalltalk" and rest:
                method = METHOD_RE.match(rest.strip())
                owner = method.group(1) if method else ""
                if not method:
                    pages.problems.append(f"{where}: `smalltalk {rest}` is no form this tool knows")
                elif owner not in dict(project.classes):
                    pages.problems.append(f"{where}: a method of {owner}, which no page has shown yet")
                else:
                    project = project.with_method(owner + (" class" if method.group(2) else ""), body)
            elif language == "smalltalk" and body.lstrip().startswith("Class {"):
                if CLASS_NAME_RE.search(body) and CATEGORY_RE.search(body):
                    project = project.with_class(body)
                else:
                    pages.problems.append(f"{where}: a class without a #name or a #category")
            elif language == "smalltalk" and body.lstrip().startswith("Project {"):
                project = replace(project, declaration=body.strip())
            elif language == "smalltalk":
                code, expected = split_expected(body)
                if expected and code:
                    pages.shown.append(Shown(Example(rel, line, "run", code, expected), project))
                else:
                    pages.problems.append(f"{where}: an example that shows no result (\"=> …\")")
    pages.last = pages.last or project
    return pages


def as_error(example: Example) -> Example:
    """The example whose result is the text of its error, as the workspace words it
    (``ToolSession >> failureText:``), marked so that no result can be taken for one."""
    source = example.source.replace("'", "''")
    text = example.expected[0].replace("'", "''")
    shown = "'error: " + text + ("" if text.rstrip().endswith("…") else "'")
    return replace(example, expected=[shown], source=(
        f"[ Compiler evaluate: '{source}' ] on: Error do: [ :error | "
        "error return: 'error: ' , ((ToolSession on: nil) failureText: error) ]"))


def run_console(binary: Binary, example: Example, folder: Path) -> str | None:
    """Runs a ``console`` block's commands in ``folder``: None when each prints what follows it."""
    where = f"{example.file}:{example.line}"
    commands: list[tuple[str, list[str]]] = []
    for line in example.source.rstrip("\n").split("\n"):
        if line.startswith("$ "):
            commands.append((line[2:], []))
        elif not commands:
            return f"{where}: a console block begins with a command, `$ …`"
        else:
            commands[-1][1].append(line)
    for command, expected in commands:
        argv = shlex.split(command)
        if argv[0] != "./manytalk":
            return f"{where}: only `./manytalk …` runs in a console block, not `{command}`"
        try:
            done = binary.run(*argv[1:], cwd=folder, timeout=300)
        except subprocess.TimeoutExpired:
            return f"{where}: `{command}` did not end within 300 s"
        # The command's notes come first, on standard error: a terminal shows both. It names itself
        # as it was started.
        printed = (done.stderr + done.stdout).replace(str(binary.path), "./manytalk")
        actual = [line.rstrip() for line in printed.rstrip("\n").split("\n")]
        if done.returncode != 0 or not same_output(actual, expected):
            return f"{where}: `{command}` ended with {done.returncode} and printed {actual!r}, the page shows {expected!r}"
    return None


def run_shown(binary: Binary, image: Path, folder: Path, shown: Shown, scratch: Path) -> str | None:
    """None when the page shows what the binary does, else the difference."""
    if shown.example.kind == "console":
        return run_console(binary, shown.example, folder)
    problem = run_example(binary, image, shown.example, scratch)
    if problem is None or len(shown.example.expected) != 1:
        return problem
    second = run_example(binary, image, as_error(shown.example), scratch)
    return None if second is None else f"{problem}; as an error: {second}"


def check(root: Path, binary: Binary, kernel: Path, image: Path, scratch: Path, jobs: int,
          verbose: bool = False) -> tuple[list[str], str]:
    """Every problem of the pages, and the summary."""
    pages = read_pages(root)
    problems = list(pages.problems)
    if not pages.files:
        return [f"no page at {STEPS}"], ""
    # An image and a folder for each state of the reader's project that an example meets.
    states: dict[Project, tuple[Path, Path]] = {}
    for shown in pages.shown:
        if shown.project in states:
            continue
        # The reader's own folder is ``manytalk`` here, and the project lies beside it.
        parent = scratch / f"state-{len(states)}"
        folder = parent / "manytalk"
        folder.mkdir(parents=True)
        if not shown.project.classes:
            states[shown.project] = (image, folder)
            continue
        directory = shown.project.write(parent)
        built = binary.run("build", "--project", str(directory), "--kernel", str(kernel), timeout=600)
        if built.returncode != 0:
            return problems + [f"{shown.example.file}: the classes shown up to line {shown.example.line} do not "
                               f"build: {built.stderr.strip()[-600:]}"], ""
        states[shown.project] = (directory / "build" / f"{shown.project.name}.mtimage", folder)
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, jobs)) as pool:
        results = list(pool.map(lambda each: run_shown(binary, *states[each.project], each, scratch), pages.shown))
    if pages.last.classes:
        directory = pages.last.write(scratch / "last")
        command = "test" if any("#TestCase" in header for _, header in pages.last.classes) else "build"
        done = binary.run(command, "--project", str(directory), "--kernel", str(kernel), timeout=600)
        if done.returncode != 0:
            problems.append(f"the classes as the last step leaves them: `manytalk {command}` ended with "
                            f"{done.returncode}: {(done.stderr + done.stdout).strip()[-600:]}")
    for shown, result in zip(pages.shown, results):
        if verbose:
            print(f"page_examples: {shown.example.file}:{shown.example.line}: {'FAILED' if result else 'ok'}")
        if result:
            problems.append(result)
    return problems, (f"{len(pages.shown)} examples on {pages.files} pages show what the binary does; "
                      f"{pages.not_run} blocks of commands not run")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--manytalk", type=Path)
    parser.add_argument("--image", type=Path)
    parser.add_argument("--kernel", type=Path)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--verbose", action="store_true")
    args = parser.parse_args(argv)
    root = args.root.resolve()
    named = (args.manytalk or root / "target" / "debug" / "manytalk").resolve()
    path = resolve_binary(named)
    if path is None:
        print(f"page_examples: no manytalk binary at {named} (build it, or give --manytalk)", file=sys.stderr)
        return 2
    binary = Binary(path)
    kernel = (args.kernel or root / "corpus").resolve()
    with tempfile.TemporaryDirectory(prefix="page-examples-") as temporary:
        scratch = Path(temporary).resolve()
        image = args.image.resolve() if args.image else scratch / "kernel.mtimage"
        if args.image is None:
            built = binary.run("build", str(kernel), "-o", str(image), timeout=600)
            if built.returncode != 0:
                print(f"page_examples: building a fresh image failed: {built.stderr.strip()[-500:]}", file=sys.stderr)
                return 2
        problems, summary = check(root, binary, kernel, image, scratch, args.jobs, args.verbose)
    for problem in problems:
        print(f"page_examples: {problem}", file=sys.stderr)
    if problems:
        print(f"page_examples: FAILED: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    print(f"page_examples: {summary}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
