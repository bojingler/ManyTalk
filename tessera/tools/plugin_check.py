#!/usr/bin/env python3
"""Check TESSERA's Claude Code plugin ``tessera`` against the project it teaches (the branch's
decisions T34 to T36).

The plugin lives in ``tessera/claude-code/``, a marketplace of one plugin:
``.claude-plugin/marketplace.json`` and ``plugins/tessera/`` with its
``.claude-plugin/plugin.json``, ``skills/<name>/SKILL.md`` with ``references/``, and ``evals/``.
T36's rule — a change to a request, answer or turn rule, a profile bound, a node option, or a
class a skill names changes the skill, its references and the pages in ``tessera/docs/`` in the
same commit — is checked where a tool can see it:

- **manifests**: the marketplace ``tessera`` lists the one plugin ``tessera`` at
  ``./plugins/tessera``; both manifests carry the workspace's version (``Cargo.toml``);
- **layout**: no file or directory a guard entry of ``.gitignore`` names (``.claude/``,
  ``.remember/``, ``CLAUDE.md``, ``plans/``), nothing but its manifest in a ``.claude-plugin/``;
- **skills**: the skills ``SKILLS``, each ``SKILL.md`` with complete front matter (``name`` its
  directory's, a ``description`` that with ``when_to_use`` stays within the listing's cut), under
  500 lines, with ``references/``, every reference file linked from it and every relative link
  of it resolving;
- **copies**: each reference that copies a page (``COPIES``) is that page's rendering — a header
  naming the page, its links as plain paths, since an installed plugin does not see the
  repository (``render_copy``); ``--write`` writes them;
- **names**: every class a skill, a reference or an eval names (a word ``Tessera…``) is a class
  of the project (a Tonel ``#name : #…`` under ``tessera/src/``), every ``tessera:<skill>`` a
  skill of this plugin and every ``manytalk:<skill>`` one of ``manytalk``'s;
- **examples**: every example a skill marks, as ``tools/plugin_check.py`` runs ``manytalk``'s —
  ```` ```smalltalk run ```` with its ``"=> …"`` lines the standard output of ``manytalk run
  --eval``, ```` ```smalltalk refused ```` with them in standard error, ```` ```tonel ```` read by
  ``manytalk inspect`` — but evaluated in the project's image, built from ``tessera/`` over the
  kernel's corpus;
- **evals**: every case has a ``prompt.md`` or a ``case.yaml`` and at least one grader of a known
  type.

``claude plugin validate`` is not run: no agent and no automatic check runs ``claude`` (the
integrator's ruling on ADR-035 H.5).

Usage, from anywhere:
    python3 -B tessera/tools/plugin_check.py [--manytalk BIN] [--image IMG] [--kernel DIR]
                                             [--root DIR] [--write] [--static] [--jobs N]

``--manytalk`` defaults to ``target/debug/manytalk`` under the root; ``--image`` to the project's
image built into a scratch directory; ``--static`` runs the checks that need no binary alone.
Exit codes: 0 every check passed, 1 a check failed, 2 a bad argument or a missing binary.
Standard library only, with ``tools/plugin_check.py``'s readers.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import importlib.util
import posixpath
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent


def _manytalk_check():
    """``tools/plugin_check.py``, manytalk's plugin check, under a name of its own: its readers,
    limits and example runner (it imports ``proctree`` from ``tools/``)."""
    name = "manytalk_plugin_check"
    if name in sys.modules:
        return sys.modules[name]
    if str(ROOT / "tools") not in sys.path:
        sys.path.append(str(ROOT / "tools"))
    spec = importlib.util.spec_from_file_location(name, ROOT / "tools" / "plugin_check.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


mt = _manytalk_check()

PROJECT = Path("tessera")
MARKETPLACE_DIR = PROJECT / "claude-code"
MARKETPLACE = MARKETPLACE_DIR / ".claude-plugin" / "marketplace.json"
PLUGIN_DIR = MARKETPLACE_DIR / "plugins" / "tessera"
PLUGIN_JSON = PLUGIN_DIR / ".claude-plugin" / "plugin.json"
SKILLS_DIR = PLUGIN_DIR / "skills"
EVALS_DIR = PLUGIN_DIR / "evals"
DOCS_DIR = PROJECT / "docs"
SOURCES_DIR = PROJECT / "src"

NAME = "tessera"
SKILLS = ("requests", "modelling", "testing", "operating")
# The references that copy a page of tessera/docs/: reference (under SKILLS_DIR) -> page.
COPIES = {
    "requests/references/answers.md": "answers.md",
    "modelling/references/modelling.md": "modelling.md",
    "testing/references/testing.md": "testing.md",
    "operating/references/deploying.md": "deploying.md",
}
COPY_HEADER = ("<!-- A copy of {page}, its links as plain paths: the plugin carries it, since an\n"
               "     installed plugin does not see the repository. Change both in the same commit "
               "(T36). -->\n\n")

CLASS_RE = re.compile(r"\bTessera[A-Z][A-Za-z0-9]*")
TONEL_NAME_RE = re.compile(r"#name\s*:\s*#'?([A-Za-z][A-Za-z0-9_]*)")
SKILL_REF_RE = re.compile(r"\b(tessera|manytalk):([a-z][a-z-]*[a-z])")
MD_LINK_RE = re.compile(r"\[([^\]]+)\]\(([^)\s]+)\)")


# --- Reading -------------------------------------------------------------------------------------

def skill_files(root: Path) -> list[Path]:
    """Every Markdown file of the skills, SKILL.md first in each."""
    files = []
    for skill in SKILLS:
        directory = root / SKILLS_DIR / skill
        if (directory / "SKILL.md").is_file():
            files.append(directory / "SKILL.md")
        files += sorted((directory / "references").glob("*.md"))
    return files


def eval_files(root: Path) -> list[Path]:
    base = root / EVALS_DIR
    return sorted(p for p in base.rglob("*") if p.is_file() and p.suffix in (".md", ".yaml")) \
        if base.is_dir() else []


def project_classes(root: Path) -> set[str]:
    """The classes the project defines: each Tonel class file's ``#name``."""
    names = set()
    for path in (root / SOURCES_DIR).rglob("*.class.st"):
        match = TONEL_NAME_RE.search(path.read_text(encoding="utf-8"))
        if match:
            names.add(match.group(1))
    return names


def render_copy(page_text: str, page: str) -> str:
    """A reference's text from the page ``tessera/docs/<page>``: the header, then the page with
    each relative link written as a plain path from the repository's root — the path alone when
    the link's text is a part of its file's name (``[guide.md](guide.md)``, ``[ADR-T01](…)``),
    else the text and the path in parentheses — and a link within the page as its text."""
    base = posixpath.join(DOCS_DIR.as_posix())

    def plain(match: re.Match) -> str:
        text, target = match.group(1), match.group(2)
        if re.match(r"[a-z]+:", target):
            return match.group(0)
        path = target.split("#")[0]
        if not path:
            return text
        resolved = posixpath.normpath(posixpath.join(base, path))
        if text.strip("`").lower() in posixpath.basename(resolved).lower():
            return f"`{resolved}`"
        return f"{text} (`{resolved}`)"

    return COPY_HEADER.format(page=f"{DOCS_DIR.as_posix()}/{page}") + MD_LINK_RE.sub(plain,
                                                                                    page_text)


# --- The static checks ---------------------------------------------------------------------------

def check_manifests(root: Path) -> tuple[list[str], str]:
    problems: list[str] = []
    version = mt.workspace_version(root)
    market = mt.read_json(root, MARKETPLACE, problems)
    plugin = mt.read_json(root, PLUGIN_JSON, problems)
    if market is not None:
        if market.get("name") != NAME:
            problems.append(f"{MARKETPLACE}: name {market.get('name')!r}, not {NAME!r}")
        plugins = market.get("plugins") or []
        listed = [(p.get("name"), p.get("source")) for p in plugins if isinstance(p, dict)]
        if listed != [(NAME, f"./plugins/{NAME}")]:
            problems.append(f"{MARKETPLACE}: lists {listed}, not the one plugin {NAME!r} at "
                            f"./plugins/{NAME}")
        if market.get("version") != version:
            problems.append(f"{MARKETPLACE}: version {market.get('version')!r}, the workspace's "
                            f"{version!r}")
    if plugin is not None:
        if plugin.get("name") != NAME:
            problems.append(f"{PLUGIN_JSON}: name {plugin.get('name')!r}, not {NAME!r}")
        if plugin.get("version") != version:
            problems.append(f"{PLUGIN_JSON}: version {plugin.get('version')!r}, the workspace's "
                            f"{version!r}")
    return problems, f"ok (version {version})"


def check_layout(root: Path) -> tuple[list[str], str]:
    problems: list[str] = []
    guarded = mt.guard_names(root)
    base = root / MARKETPLACE_DIR
    count = 0
    for path in sorted(base.rglob("*")):
        rel = path.relative_to(root)
        if mt._is_results(rel):
            continue
        count += path.is_file()
        if path.name in guarded:
            problems.append(f"{rel.as_posix()}: a name .gitignore guards ({path.name})")
        if path.parent.name == ".claude-plugin" and path.name not in ("marketplace.json",
                                                                       "plugin.json"):
            problems.append(f"{rel.as_posix()}: only the manifest belongs in .claude-plugin/")
    return problems, f"ok ({count} files)"


def check_skills(root: Path) -> tuple[list[str], str]:
    problems: list[str] = []
    directory = root / SKILLS_DIR
    present = sorted(p.name for p in directory.iterdir() if p.is_dir()) \
        if directory.is_dir() else []
    if sorted(SKILLS) != present:
        problems.append(f"{SKILLS_DIR.as_posix()}/: the skills are {present}, not "
                        f"{sorted(SKILLS)}")
    total = 0
    for skill in SKILLS:
        path = directory / skill / "SKILL.md"
        rel = path.relative_to(root).as_posix()
        if not path.is_file():
            problems.append(f"{rel}: missing")
            continue
        text = path.read_text(encoding="utf-8")
        lines = text.count("\n") + (0 if text.endswith("\n") else 1)
        total += lines
        if lines >= mt.SKILL_LINES:
            problems.append(f"{rel}: {lines} lines; a SKILL.md stays under {mt.SKILL_LINES}")
        try:
            front, body = mt.parse_front_matter(text)
        except ValueError as error:
            problems.append(f"{rel}: the front matter does not read: {error}")
            continue
        if front is None:
            problems.append(f"{rel}: no front matter (--- on the first line)")
            continue
        unknown = set(front) - mt.SKILL_KEYS
        if unknown:
            problems.append(f"{rel}: unknown front matter keys {sorted(unknown)}")
        if front.get("name") != skill:
            problems.append(f"{rel}: name {front.get('name')!r}, not its directory's {skill!r}")
        description = front.get("description")
        if not isinstance(description, str) or not description.strip():
            problems.append(f"{rel}: a description is required")
        else:
            listed = description + (" " + front["when_to_use"] if front.get("when_to_use") else "")
            if len(listed) > mt.DESCRIPTION_LIMIT:
                problems.append(f"{rel}: the description with when_to_use is {len(listed)} "
                                f"characters; the listing cuts at {mt.DESCRIPTION_LIMIT}")
        references = directory / skill / "references"
        targets = [t for _, t in MD_LINK_RE.findall(mt.prose(body))]
        linked = {t.split("#")[0] for t in targets}
        if not references.is_dir() or not any(references.glob("*.md")):
            problems.append(f"{rel}: no references/")
        else:
            for reference in sorted(references.glob("*.md")):
                if f"references/{reference.name}" not in linked:
                    problems.append(f"{rel}: references/{reference.name} is not linked from it")
        for target in sorted(linked):
            if target and not re.match(r"[a-z]+:", target) \
                    and not (path.parent / target).is_file():
                problems.append(f"{rel}: the link {target} resolves to no file")
    return problems, f"ok ({len(SKILLS)} skills, {total} lines of SKILL.md)"


def check_copies(root: Path, write: bool) -> tuple[list[str], str]:
    problems: list[str] = []
    for reference, page in COPIES.items():
        source = root / DOCS_DIR / page
        target = root / SKILLS_DIR / reference
        rel = target.relative_to(root).as_posix()
        if not source.is_file():
            problems.append(f"{DOCS_DIR.as_posix()}/{page}: missing, which {rel} copies")
            continue
        text = render_copy(source.read_text(encoding="utf-8"), page)
        if write:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text, encoding="utf-8", newline="\n")
        elif not target.is_file() or target.read_text(encoding="utf-8") != text:
            problems.append(f"{rel}: not the rendering of {DOCS_DIR.as_posix()}/{page}: change "
                            "both in one commit, or run python3 -B tessera/tools/plugin_check.py "
                            "--write")
    verb = "written" if write else "ok"
    return problems, f"{verb} ({len(COPIES)} pages copied)"


def check_names(root: Path) -> tuple[list[str], str]:
    problems: list[str] = []
    classes = project_classes(root)
    if not classes:
        return [f"{SOURCES_DIR.as_posix()}/: no Tonel class found"], ""
    named = 0
    for path in skill_files(root) + eval_files(root):
        rel = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8")
        for number, line in enumerate(text.split("\n"), 1):
            for name in CLASS_RE.findall(line):
                named += 1
                if name not in classes:
                    problems.append(f"{rel}:{number}: {name} is no class of the project")
            for plugin, skill in SKILL_REF_RE.findall(line):
                known = SKILLS if plugin == NAME else mt.SKILLS
                if skill not in known:
                    problems.append(f"{rel}:{number}: {plugin}:{skill} names no skill of "
                                    f"{plugin}")
    return problems, f"ok ({named} class names, {len(classes)} classes in the project)"


def check_evals(root: Path) -> tuple[list[str], str]:
    problems: list[str] = []
    base = root / EVALS_DIR
    cases = sorted({p.parent for name in ("prompt.md", "case.yaml") for p in base.rglob(name)
                    if not mt._is_results(p.relative_to(root))}) if base.is_dir() else []
    if not cases:
        return [f"{EVALS_DIR.as_posix()}/: no eval case"], ""
    for case in cases:
        rel = case.relative_to(root).as_posix()
        if not (case / "prompt.md").is_file():
            problems.append(f"{rel}: no prompt.md")
        graders = sorted((case / "graders").glob("*.md"))
        if not graders:
            problems.append(f"{rel}: no grader (graders/*.md)")
        for grader in graders:
            try:
                front, _ = mt.parse_front_matter(grader.read_text(encoding="utf-8"))
            except ValueError as error:
                problems.append(f"{rel}/graders/{grader.name}: the front matter does not read: "
                                f"{error}")
                continue
            kind = (front or {}).get("type")
            if kind not in mt.GRADER_TYPES:
                problems.append(f"{rel}/graders/{grader.name}: type {kind!r}, not one of "
                                f"{sorted(mt.GRADER_TYPES)}")
            unknown = set(front or {}) - mt.GRADER_KEYS
            if unknown:
                problems.append(f"{rel}/graders/{grader.name}: unknown keys {sorted(unknown)}")
    return problems, f"ok ({len(cases)} cases)"


# --- The examples --------------------------------------------------------------------------------

def examples_in(root: Path) -> list:
    """The examples the skills mark: ```smalltalk run```, ```smalltalk refused```, ```tonel```."""
    found = []
    for path in skill_files(root):
        rel = path.relative_to(root).as_posix()
        for info, body, line in mt.fenced_blocks(path.read_text(encoding="utf-8")):
            words = info.split()
            if words[:2] in (["smalltalk", "run"], ["smalltalk", "refused"]):
                lines = body.rstrip("\n").split("\n")
                expected: list[str] = []
                while lines and mt.EXPECT_RE.match(lines[-1]):
                    expected.insert(0, mt.EXPECT_RE.match(lines.pop()).group(1).replace('""', '"'))
                found.append(mt.Example(rel, line, words[1], "\n".join(lines).strip(), expected))
            elif words[:1] == ["tonel"]:
                found.append(mt.Example(rel, line, "tonel", body, []))
    return found


def check_examples(root: Path, binary, image: Path, scratch: Path,
                   jobs: int) -> tuple[list[str], str]:
    examples = examples_in(root)
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, jobs)) as pool:
        results = list(pool.map(lambda e: mt.run_example(binary, image, e, scratch), examples))
    problems = [result for result in results if result]
    counts = {kind: sum(1 for e in examples if e.kind == kind)
              for kind in ("run", "refused", "tonel")}
    return problems, (f"ok ({counts['run']} run, {counts['refused']} refused, "
                      f"{counts['tonel']} Tonel examples, in the project's image)")


# --- Main ----------------------------------------------------------------------------------------

def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--manytalk", type=Path)
    parser.add_argument("--image", type=Path)
    parser.add_argument("--kernel", type=Path)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--static", action="store_true")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args(argv)
    root = args.root.resolve()
    report = mt.Report()
    report.add("manifests", *check_manifests(root))
    report.add("layout", *check_layout(root))
    report.add("skills", *check_skills(root))
    report.add("copies", *check_copies(root, args.write))
    report.add("names", *check_names(root))
    report.add("evals", *check_evals(root))
    if args.static:
        report.print()
        return 1 if report.failed else 0

    named = (args.manytalk or root / "target" / "debug" / "manytalk").resolve()
    binary_path = mt.resolve_binary(named)
    if binary_path is None:
        print(f"plugin_check: no manytalk binary at {named} (build it, or give --manytalk; "
              "--static checks without it)", file=sys.stderr)
        return 2
    binary = mt.Binary(binary_path)
    kernel = (args.kernel or root / "corpus").resolve()
    with tempfile.TemporaryDirectory(prefix="tessera-plugin-check-") as temporary:
        scratch = Path(temporary)
        image = args.image.resolve() if args.image else None
        if image is None:
            image = scratch / "Tessera.mtimage"
            built = binary.run("build", "--project", str(root / PROJECT), "--kernel", str(kernel),
                               "-o", str(image), timeout=900)
            if built.returncode != 0:
                print(f"plugin_check: building the project's image failed: "
                      f"{built.stderr.strip()[-500:]}", file=sys.stderr)
                return 2
        report.add("examples", *check_examples(root, binary, image, scratch, args.jobs))
    report.print()
    return 1 if report.failed else 0


if __name__ == "__main__":
    sys.exit(main())
