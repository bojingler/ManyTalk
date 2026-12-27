#!/usr/bin/env python3
"""Where the runtime asks whether an object is a Symbol, a String, a ByteArray or a large integer, and what
becomes of the object afterwards. Standard library only; macOS, Windows and Linux.

The class says nothing about completion (§1.3). A program can make such an object by ``basicNew:`` and change it
until it sends ``complete``, and one made in a transaction's attempt is gone when the attempt is discarded. So
an object that the runtime **keeps** beyond the call, passes on, or lets somebody else read later needs more than
its class: a name goes through ``Interpreter::interned_symbol`` or ``primitives::symbol_arg``, anything else is
asked for its completion too, and copied out of an attempt.

This check names every function of ``crates/*/src`` that mentions one of the four classes, or calls
``is_symbol``, and compares it with ``tools/kept_values.txt``, one line for each::

    <file> | <function> | <classes> | <what becomes of the object> | <why that is enough>

What becomes of it is one of

- ``read``: only looked at within the call, or its bytes copied out;
- ``compared``: only compared with what the runtime has;
- ``completed``: kept, and the function asks for its completion, or its caller has;
- ``interned``: kept as the interned Symbol;
- ``made``: the runtime makes an object of the class itself, or names the class alone.

There is no word for "kept as it is": whoever writes that has found what this check is for. A function that is not
listed, or asks for a class that its line does not name, fails, and so does a line that no function has any more.
What keeps an object without asking for its class at all is not found here.

Usage::

    tools/kept_values_check.py [--list]

``--list`` prints the functions and classes found, for a new line. Exit status 0 when both agree, 1 when not.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TABLE = "tools/kept_values.txt"
WORDS = ("read", "compared", "completed", "interned", "made")
CLASSES = ("SYMBOL", "STRING", "BYTE_ARRAY", "LARGE_INTEGER")
MENTION = re.compile(r"\b(?:well_known_classes|w|wk|classes)::(%s)\b" % "|".join(CLASSES))
QUESTION = re.compile(r"(?<!fn )\bis_symbol\(")
FUNCTION = re.compile(r"^\s*(?:pub(?:\([a-z ]+\))?\s+)?(?:const\s+)?(?:unsafe\s+)?fn\s+(\w+)")


def found(repo: Path) -> dict[tuple[str, str], set[str]]:
    """The classes that each function mentions, by its file and name; a constant outside of all is ``-``."""
    functions: dict[tuple[str, str], set[str]] = {}
    for path in sorted(repo.glob("crates/*/src/**/*.rs")):
        if path.stem == "tests" or path.stem.endswith("_tests"):
            continue
        name = path.relative_to(repo).as_posix()
        function = "-"
        lines = path.read_text(encoding="utf-8").split("\n")
        for at, line in enumerate(lines):
            if line.startswith("#[cfg(test)]") and re.match(r"(pub(\(crate\))? )?mod \w+ \{", "".join(lines[at + 1 : at + 2])):
                break
            code = line.split("//", 1)[0]
            if match := FUNCTION.match(code):
                function = match.group(1)
            asked = set(MENTION.findall(code))
            if QUESTION.search(code):
                asked.add("SYMBOL")
            if asked:
                functions.setdefault((name, function), set()).update(asked)
    return functions


def table(text: str) -> tuple[dict[tuple[str, str], set[str]], list[str]]:
    """The lines of the table, and what is wrong with their form."""
    entries: dict[tuple[str, str], set[str]] = {}
    wrong = []
    for number, line in enumerate(text.split("\n"), 1):
        if not line.strip() or line.startswith("#"):
            continue
        parts = [part.strip() for part in line.split("|")]
        at = f"{TABLE}:{number}"
        if len(parts) != 5 or not all(parts):
            wrong.append(f"{at}: five parts between bars are expected")
            continue
        name, function, classes, word, _ = parts
        if word not in WORDS:
            wrong.append(f"{at}: {word!r} is none of {', '.join(WORDS)}")
        if (name, function) in entries:
            wrong.append(f"{at}: {function} of {name} has a line already")
        entries[(name, function)] = set(classes.replace(",", " ").split())
    return entries, wrong


def compare(functions: dict[tuple[str, str], set[str]], entries: dict[tuple[str, str], set[str]]) -> list[str]:
    """What the code has and the table lacks, and the other way round."""
    wrong = []
    for key in sorted(functions.keys() | entries.keys()):
        code, listed = functions.get(key, set()), entries.get(key, set())
        for one in sorted(code - listed):
            wrong.append(f"{key[0]}: {key[1]} asks for {one} and {TABLE} does not say what becomes of the object")
        for one in sorted(listed - code):
            wrong.append(f"{TABLE}: {key[1]} of {key[0]} does not ask for {one} any more")
    return wrong


def main(arguments: list[str]) -> int:
    functions = found(REPO)
    if arguments == ["--list"]:
        for (name, function), classes in sorted(functions.items()):
            print(f"{name} | {function} | {' '.join(sorted(classes))} |  | ")
        return 0
    if arguments:
        print(__doc__, file=sys.stderr)
        return 2
    path = REPO / TABLE
    entries, wrong = table(path.read_text(encoding="utf-8") if path.exists() else "")
    wrong += compare(functions, entries)
    for line in wrong:
        print(f"kept_values_check: {line}")
    print(f"kept_values_check: {len(functions)} functions, {len(entries)} lines, {len(wrong)} failure(s)")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
