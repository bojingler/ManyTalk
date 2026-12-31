#!/usr/bin/env python3
"""Check that ``docs/use/cli.md``, the ``manytalk`` command line's page, names everything the binary's
command line has, and nothing it no longer has (the administrator, 2026-11-19; slice WS-D2).

The rule (``docs/maintain/development.md``, "Conventions"): a change that adds, removes or changes a
``manytalk`` command, an option, an environment variable the binary reads, or a measuring feature's
command-line effect updates ``docs/use/cli.md`` in the same change. This check is the half of it a
tool can see. From the sources it reads:

- **options**: every string literal beginning with ``-`` in the pattern of a ``match`` arm
  (``"--seed" =>``, ``"-o" | "--output" =>``) in ``crates/manytalk/src/*.rs``, test modules left
  out;
- **commands**: the words of ``cli::COMMANDS`` and of ``cli::parse``'s arms (``"help" =>``);
- **variables**: every ``MANYTALK_*`` name read through ``env::var``, ``env::var_os`` or
  ``option_env!`` anywhere under ``crates/``, and every name ``crates/manytalk/src`` reads so — an
  argument that is a constant resolved to its string, in its file first;
- **features**: the ``[features]`` of ``crates/manytalk/Cargo.toml``.

On the page it reads the inline code spans (fenced blocks are examples, not names). It fails when
an option, a command, a variable or a feature is in no code span; when a code span that begins with
an option, or with a ``…manytalk`` command line, names an option the parser no longer matches (a
spelling the parser refuses by a prefix guard, ``flag.starts_with("--level0=")``, counts as known);
when the page names a ``MANYTALK_*`` variable no source reads; or when the first column of the
commands' table (section 1) or of the features' table (section 5) names one the sources no longer
have.

Usage:
    python3 -I tools/cli_doc_check.py                check the repository
    python3 -I tools/cli_doc_check.py --root DIR     check another tree (the tests use a temporary one)

Exit codes: 0 the page is complete and current, 1 a name missing or stale, 2 a bad argument or a
missing file. Standard library only.
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGE = Path("docs") / "use" / "cli.md"
CLI_SRC = Path("crates") / "manytalk" / "src"
CARGO_TOML = Path("crates") / "manytalk" / "Cargo.toml"

# The spellings the page shows as refused that no prefix guard of the parser covers. Keep it short:
# every entry is an option the page names on purpose although the parser does not match it.
ALLOWED_UNKNOWN = {
    # ADR-022 A.1: "`--level-0` stays an unknown option" (cli.rs), which the page says.
    "--level-0",
}

# The test modules at the end of a source file: what follows is not the binary's parser.
TEST_MODULE_RE = re.compile(r"^#\[cfg\(test\)\]\s*\n\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{",
                            re.MULTILINE)
# A match arm's pattern of string literals, an optional guard, then `=>`.
ARM_RE = re.compile(r'^\s*((?:"[^"\\]*"\s*\|\s*)*"[^"\\]*")\s*(?:if\b[^\n]*?)?=>', re.MULTILINE)
LITERAL_RE = re.compile(r'"([^"\\]*)"')
PREFIX_GUARD_RE = re.compile(r'starts_with\("(-[^"\\]*=)"\)')
COMMANDS_RE = re.compile(r"pub const COMMANDS: &\[&str\] = &\[(.*?)\];", re.DOTALL)
PARSE_FN_RE = re.compile(r"^pub fn parse\(.*?^\}", re.MULTILINE | re.DOTALL)
COMMAND_ARM_RE = re.compile(r'^\s*"([a-z][a-z0-9-]*)"\s*(?:if\b[^\n]*?)?=>', re.MULTILINE)
ENV_READ_RE = re.compile(r"\b(?:env::var(?:_os)?|option_env!)\(\s*([^()]*?)\s*\)")
CONST_STR_RE = re.compile(r'\bconst\s+([A-Z][A-Z0-9_]*)\s*:\s*&(?:\'static\s+)?str\s*=\s*"([^"\\]*)"')
FENCE_RE = re.compile(r"^(```|~~~).*?^\1[^\n]*$", re.MULTILINE | re.DOTALL)
CODE_SPAN_RE = re.compile(r"(`+)((?:(?!\1).)+?)\1", re.DOTALL)
OPTION_TOKEN_RE = re.compile(r"(?<![\w-])(--?[A-Za-z0-9][A-Za-z0-9=-]*)")
MANYTALK_NAME_RE = re.compile(r"(?<![A-Za-z0-9_])(MANYTALK_[A-Z0-9_]*[A-Z0-9])(?![A-Za-z0-9_])")


@dataclass
class Sources:
    """What the sources say the command line has."""

    options: set[str] = field(default_factory=set)
    refused_prefixes: set[str] = field(default_factory=set)
    commands: set[str] = field(default_factory=set)
    variables: set[str] = field(default_factory=set)
    features: set[str] = field(default_factory=set)


@dataclass
class Report:
    """The names missing from the page and the page's names the sources no longer have."""

    sources: Sources
    missing: list[str] = field(default_factory=list)
    stale: list[str] = field(default_factory=list)

    @property
    def ok(self) -> bool:
        return not self.missing and not self.stale


def production_text(text: str) -> str:
    """A Rust file's text up to its test module."""
    match = TEST_MODULE_RE.search(text)
    return text[:match.start()] if match else text


def read_options(src: Path) -> tuple[set[str], set[str]]:
    """The option literals of the parser's match arms, and the refused prefixes its guards name."""
    options: set[str] = set()
    prefixes: set[str] = set()
    for path in sorted(src.glob("*.rs")):
        text = production_text(path.read_text(encoding="utf-8"))
        for arm in ARM_RE.finditer(text):
            options.update(lit for lit in LITERAL_RE.findall(arm.group(1)) if lit.startswith("-"))
        prefixes.update(PREFIX_GUARD_RE.findall(text))
    return options, prefixes


def read_commands(cli: Path) -> set[str]:
    """``COMMANDS`` and the words ``parse`` dispatches on."""
    text = production_text(cli.read_text(encoding="utf-8"))
    commands: set[str] = set()
    listed = COMMANDS_RE.search(text)
    if listed:
        commands.update(LITERAL_RE.findall(listed.group(1)))
    parse = PARSE_FN_RE.search(text)
    if parse:
        commands.update(COMMAND_ARM_RE.findall(parse.group(0)))
    return commands


def read_variables(crates: Path, binary_src: Path) -> set[str]:
    """``MANYTALK_*`` names read anywhere under ``crates``, every name ``binary_src`` reads."""
    files = sorted(crates.rglob("*.rs"))
    texts = {path: path.read_text(encoding="utf-8") for path in files}
    everywhere: dict[str, set[str]] = {}
    for text in texts.values():
        for name, value in CONST_STR_RE.findall(text):
            everywhere.setdefault(name, set()).add(value)
    variables: set[str] = set()
    for path, text in texts.items():
        local = dict(CONST_STR_RE.findall(text))
        for argument in ENV_READ_RE.findall(text):
            literal = LITERAL_RE.fullmatch(argument)
            if literal:
                name = literal.group(1)
            else:
                ident = argument.rsplit("::", 1)[-1]
                if ident in local:
                    name = local[ident]
                elif len(everywhere.get(ident, ())) == 1:
                    name = next(iter(everywhere[ident]))
                else:
                    continue  # a parameter or an ambiguous constant: not a name this check knows
            if name.startswith("MANYTALK_") or binary_src in path.parents:
                variables.add(name)
    return variables


def read_features(cargo_toml: Path) -> set[str]:
    with cargo_toml.open("rb") as file:
        return set(tomllib.load(file).get("features", {}))


def read_sources(root: Path) -> Sources:
    src = root / CLI_SRC
    options, prefixes = read_options(src)
    return Sources(
        options=options,
        refused_prefixes=prefixes,
        commands=read_commands(src / "cli.rs"),
        variables=read_variables(root / "crates", src),
        features=read_features(root / CARGO_TOML),
    )


def code_spans(page: str) -> list[str]:
    """The page's inline code spans, whitespace collapsed; fenced blocks left out."""
    prose = FENCE_RE.sub("", page)
    return [" ".join(span.split()) for _, span in CODE_SPAN_RE.findall(prose)]


def first_column(page: str, heading: str) -> list[str]:
    """The code spans of the first column of the first table under the ``## `` heading that
    begins with ``heading``."""
    section = re.search(rf"^## {re.escape(heading)}.*?(?=^## |\Z)", page, re.MULTILINE | re.DOTALL)
    if not section:
        return []
    names: list[str] = []
    in_table = False
    for line in section.group(0).splitlines():
        if line.startswith("|"):
            cells = line.split("|")
            if len(cells) > 2 and not set(cells[1].strip()) <= set("-: "):
                if in_table:
                    names.extend(" ".join(s.split()) for _, s in CODE_SPAN_RE.findall(cells[1]))
                in_table = True
        elif in_table:
            break
    return names


def check(root: Path) -> Report:
    sources = read_sources(root)
    page = (root / PAGE).read_text(encoding="utf-8")
    spans = code_spans(page)
    tokens = [span.split(" ") for span in spans]
    report = Report(sources)

    def named_option(option: str) -> bool:
        return any(option in OPTION_TOKEN_RE.findall(span) for span in spans)

    def named_command(command: str) -> bool:
        return any(words[0] == command
                   or (words[0].endswith("manytalk") and len(words) > 1 and words[1] == command)
                   for words in tokens)

    def named_word(name: str) -> bool:
        pattern = re.compile(rf"(?<![A-Za-z0-9_]){re.escape(name)}(?![A-Za-z0-9_])")
        return any(pattern.search(span) for span in spans)

    report.missing.extend(f"option {o}" for o in sorted(sources.options) if not named_option(o))
    report.missing.extend(f"command {c}" for c in sorted(sources.commands) if not named_command(c))
    report.missing.extend(f"variable {v}" for v in sorted(sources.variables) if not named_word(v))
    report.missing.extend(f"feature {f}" for f in sorted(sources.features)
                          if f not in spans and not named_word(f))

    def known(option: str) -> bool:
        return (option in sources.options or option in ALLOWED_UNKNOWN
                or any(option.startswith(p) for p in sources.refused_prefixes))

    stale: set[str] = set()
    for words, span in zip(tokens, spans):
        if words[0].startswith("-"):
            candidates = OPTION_TOKEN_RE.findall(words[0])
        elif words[0].endswith("manytalk"):
            candidates = OPTION_TOKEN_RE.findall(span)
        else:
            continue
        stale.update(f"option {o}" for o in candidates if not known(o))
    stale.update(f"variable {v}" for v in MANYTALK_NAME_RE.findall(page)
                 if v not in sources.variables)
    stale.update(f"command {c}" for c in first_column(page, "1.")
                 if c.split(" ")[0] not in sources.commands)
    stale.update(f"feature {f}" for f in first_column(page, "5.") if f not in sources.features)
    report.stale = sorted(stale)
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--root", type=Path, default=ROOT, help="the tree to check")
    args = parser.parse_args(argv)
    for needed in (PAGE, CLI_SRC / "cli.rs", CARGO_TOML):
        if not (args.root / needed).is_file():
            print(f"cli_doc_check: {args.root / needed} is missing", file=sys.stderr)
            return 2
    report = check(args.root)
    for name in report.missing:
        print(f"cli_doc_check: {PAGE.as_posix()} does not name the {name}")
    for name in report.stale:
        print(f"cli_doc_check: {PAGE.as_posix()} names the {name}, which the sources no longer have")
    s = report.sources
    print(f"cli_doc_check: {len(s.commands)} commands, {len(s.options)} options, "
          f"{len(s.variables)} variables, {len(s.features)} features; "
          f"{len(report.missing)} missing, {len(report.stale)} stale")
    return 0 if report.ok else 1


if __name__ == "__main__":
    sys.exit(main())
