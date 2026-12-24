#!/usr/bin/env python3
"""Find and convert the comparisons that an array literal meets (ADR-042; spec §1.11).

Since 0.10.0 ``#(1 2)`` is a value of the class ``LiteralArray``: it equals another literal with
equal elements and no mutable ``Array``, whatever that holds. A comparison that used to be true of
an ``Array`` and a literal is false now, without an error. This tool reads Tonel sources (a corpus,
a project, a package or one file) and

    tools/literal_arrays.py [--summary] [--kind KIND ...] PATH...
        lists every place where the two forms can meet, as file:line:column, its kind and the text:

        expect      a literal is a whole argument of an assertion (a selector with a part equals:)
        compare     a literal is an operand of = ~= == ~~
        inner       a literal is an element of a brace expression that is such an argument or operand,
                    { name. #(1 2) } equals: answer, however deep
        key         a literal is what a collection looks up or stores: the argument of includes:,
                    indexOf:, at:, at:put:, add:, remove: and their kin, or an operand of ->
        nested      a literal that holds a literal is asked includes:, indexOf: and their kin
        class       a test of the class: class == Array, isKindOf: Array, isMemberOf: Array, and
                    isKindOf: with a superclass of Array, which a literal no longer has

    tools/literal_arrays.py --observe OUT PATH
        writes a copy of the corpus PATH to OUT in which every expect, compare and inner site reports,
        when a test runs it, what the literal was compared with. Build an image of OUT, run its tests and
        keep what they print:

            manytalk build OUT -o observed.mtimage
            manytalk test --image observed.mtimage > observed.txt

        A comparison that only the two forms make false passes there, so that a test runs on to its
        next one. OUT must not exist.

    tools/literal_arrays.py --convert observed.txt [--write] PATH
        converts the sites of PATH by what the run saw. Where every comparison met a mutable Array
        the literal becomes one, ``#(1 2) asArray``; a literal in a literal is converted where its
        counterpart was mutable, and the arrays around it become brace arrays. Where the comparison
        met a literal nothing changes. A site that met both, that met neither or that no test
        reached is listed and left alone. Without --write the changes are only counted.

The sites are numbered in the order of the files' paths and of the text, so OUT and the run belong
to one state of PATH: observe again after a change. Converting converted sources changes nothing.
Standard library only.
"""

from __future__ import annotations

import argparse
import re
import shutil
import sys
from collections import Counter, defaultdict
from collections.abc import Iterator
from dataclasses import dataclass, field
from pathlib import Path

TOKEN = re.compile(
    r"""
      (?P<space>\s+)
    | (?P<comment>"(?:[^"]|"")*")
    | (?P<string>'(?:[^']|'')*')
    | (?P<char>\$(?:.|\n))
    | (?P<arrayopen>\#\()
    | (?P<bytesopen>\#\[)
    | (?P<symbol>\#+(?:'(?:[^']|'')*'|[A-Za-z_][\w:]*|[-+*/\\<>=~@%&?!,|·×÷±]+))
    | (?P<number>\d+(?:r-?[0-9A-Z]+)?(?:\.\d+)?(?:[eEdq]-?\d+)?(?:s\d*)?)
    | (?P<assign>:=)
    | (?P<keyword>[A-Za-z_]\w*:(?!=))
    | (?P<name>[A-Za-z_]\w*)
    | (?P<binary>[-+*/\\<>=~@%&?!,|·×÷±]+)
    | (?P<mark>.)
    """,
    re.VERBOSE,
)

OPEN = {"(", "[", "{"}
CLOSE = {")", "]", "}"}
COMPARISONS = {"=", "~=", "==", "~~"}
# What looks an element or a key up by =, or stores what a later lookup finds.
LOOKUPS = {
    "includes:", "indexOf:", "indexOf:ifAbsent:", "occurrencesOf:", "copyWithout:", "copyUpTo:",
    "copyAfter:", "copyUpToLast:", "copyAfterLast:", "after:", "before:", "copyReplacing:with:",
    "copyReplacing:withObject:", "remove:", "remove:ifAbsent:", "add:", "addIfNotPresent:",
    "includesKey:", "at:", "at:put:", "at:ifAbsent:", "at:ifAbsentPut:", "at:ifPresent:",
    "at:ifPresent:ifAbsent:", "removeKey:", "removeKey:ifAbsent:", "keyAtValue:",
    "keyAtValue:ifAbsent:", "key:value:",
}
# Whose argument is an index or a key, and whose other arguments are not looked up.
FIRST_ONLY = {"at:put:", "at:ifAbsent:", "at:ifAbsentPut:", "at:ifPresent:", "key:value:",
              "at:ifPresent:ifAbsent:", "copyReplacing:with:", "copyReplacing:withObject:"}
ASKED = {"includes:", "indexOf:", "indexOf:ifAbsent:", "occurrencesOf:", "includesAll:",
         "includesAny:", "copyWithout:", "difference:", "intersection:", "union:"}
KINDS = ["expect", "compare", "inner", "key", "nested", "class"]
# The kinds whose sites a run observes and --convert changes.
OBSERVABLE = {"expect", "compare", "inner"}
# Unary messages to a brace expression that answer an Array with the same elements.
SAME_ELEMENTS = {"asArray", "asReadOnlyCopy"}


@dataclass
class Token:
    kind: str
    text: str
    start: int
    end: int


@dataclass
class ArrayLiteral:
    """An array literal of a method body: its span and its elements, in order."""

    start: int
    end: int
    elements: list["ArrayLiteral | Token"] = field(default_factory=list)

    @property
    def nested(self) -> bool:
        return any(isinstance(each, ArrayLiteral) for each in self.elements)


@dataclass
class Site:
    kind: str
    start: int
    end: int
    literal: ArrayLiteral | None = None
    operator: str = ""
    operator_start: int = -1


def tokens_of(text: str, start: int = 0) -> list[Token]:
    """The tokens of a Tonel file from ``start`` on, without spaces and comments."""
    out = []
    position = start
    while position < len(text):
        match = TOKEN.match(text, position)
        assert match is not None, "the last alternative takes any character but a newline"
        position = match.end()
        kind = match.lastgroup
        if kind not in ("space", "comment"):
            out.append(Token(kind, match.group(), match.start(), match.end()))
    return out


def read_array(tokens: list[Token], at: int, nested: bool = False) -> tuple[ArrayLiteral, int]:
    """The array literal whose opening token is ``tokens[at]``, and the index after its end."""
    literal = ArrayLiteral(tokens[at].start, tokens[at].end)
    at += 1
    while at < len(tokens):
        token = tokens[at]
        if token.text == ")" and token.kind == "mark":
            literal.end = token.end
            return literal, at + 1
        if token.kind == "arrayopen" or (token.kind == "mark" and token.text == "("):
            inner, at = read_array(tokens, at, nested=True)
            literal.elements.append(inner)
        elif token.kind == "bytesopen" or (token.kind == "mark" and token.text == "["):
            first = token
            while at < len(tokens) and tokens[at].text != "]":
                at += 1
            last = tokens[min(at, len(tokens) - 1)]
            literal.elements.append(Token("bytes", "", first.start, last.end))
            at += 1
        elif token.kind == "binary" and token.text == "-" and at + 1 < len(tokens) \
                and tokens[at + 1].kind == "number" and tokens[at + 1].start == token.end:
            number = tokens[at + 1]
            literal.elements.append(Token("number", "-" + number.text, token.start, number.end))
            at += 2
        elif token.kind in ("name", "keyword"):
            first = token
            while at + 1 < len(tokens) and tokens[at].kind == "keyword" \
                    and tokens[at + 1].kind == "keyword" \
                    and tokens[at + 1].start == tokens[at].end:
                at += 1
            text = "".join(each.text for each in tokens[tokens.index(first): at + 1])
            literal.elements.append(Token(first.kind, text, first.start, tokens[at].end))
            at += 1
        else:
            literal.elements.append(token)
            at += 1
    raise ValueError(f"an array literal opened at offset {literal.start} does not end")


Item = "Token | ArrayLiteral"


def bodies(text: str) -> list[list]:
    """The method bodies of a Tonel file, each a list of tokens with its array literals read."""
    tokens = tokens_of(text)
    out: list[list] = []
    body: list | None = None
    depth = 0
    at = 0
    while at < len(tokens):
        token = tokens[at]
        if body is not None and token.kind == "arrayopen":
            literal, at = read_array(tokens, at)
            body.append(literal)
            continue
        at += 1
        if token.kind == "mark" and token.text in OPEN or token.kind == "bytesopen":
            if depth == 0 and token.text == "[":
                body = []
                depth = 1
                continue
            depth += 1
        elif token.kind == "mark" and token.text in CLOSE:
            depth -= 1
            if depth == 0 and body is not None:
                out.append(body)
                body = None
                continue
        if body is not None:
            body.append(token)
    return out


def is_name(item, text: str | None = None) -> bool:
    return isinstance(item, Token) and item.kind == "name" and (text is None or item.text == text)


def is_binary(item, texts: set[str] | None = None) -> bool:
    return isinstance(item, Token) and item.kind == "binary" \
        and (texts is None or item.text in texts)


def is_keyword(item) -> bool:
    return isinstance(item, Token) and item.kind == "keyword"


def is_mark(item, texts) -> bool:
    return isinstance(item, Token) and item.kind in ("mark", "assign", "bytesopen") \
        and item.text in texts


def message_around(body: list, at: int) -> tuple[str, int]:
    """The keyword message whose argument starts after ``body[at]``, a keyword: its selector and
    which argument ``body[at]`` begins, counted from 0."""
    before: list[str] = []
    depth = 0
    i = at - 1
    while i >= 0:
        item = body[i]
        if is_mark(item, CLOSE):
            depth += 1
        elif is_mark(item, OPEN) or is_mark(item, {"#["}):
            if depth == 0:
                break
            depth -= 1
        elif depth == 0:
            if is_mark(item, {".", ";", ":=", "^"}) or is_binary(item, {"|"}):
                break
            if is_keyword(item):
                before.insert(0, item.text)
        i -= 1
    after: list[str] = []
    depth = 0
    i = at + 1
    while i < len(body):
        item = body[i]
        if is_mark(item, OPEN) or is_mark(item, {"#["}):
            depth += 1
        elif is_mark(item, CLOSE):
            if depth == 0:
                break
            depth -= 1
        elif depth == 0:
            if is_mark(item, {".", ";"}):
                break
            if is_keyword(item):
                after.append(item.text)
        i += 1
    return "".join(before) + body[at].text + "".join(after), len(before)


def literal_site(body: list, at: int) -> Site | None:
    """The site the array literal ``body[at]`` is, if any."""
    literal = body[at]
    before = body[at - 1] if at > 0 else None
    after = body[at + 1] if at + 1 < len(body) else None
    span = (literal.start, literal.end)
    if is_name(after):
        # The receiver of a unary message: what it answers is compared, not the literal.
        return None
    if is_binary(before, COMPARISONS):
        return Site("compare", *span, literal, before.text, before.start)
    if is_binary(after, COMPARISONS) and not is_binary(before):
        return Site("compare", *span, literal, after.text, after.start)
    if is_mark(before, {"{", "."}) and is_mark(after, {".", "}"}):
        return inner_site(body, at, literal)
    if is_binary(before, {"->"}) or is_binary(after, {"->"}) and not is_binary(before):
        return Site("key", *span, literal)
    if is_binary(before) or is_binary(after):
        return None
    if is_keyword(before):
        selector, argument = message_around(body, at - 1)
        if "equals:" in selector and argument < 2:
            return Site("expect", *span, literal)
        if selector in LOOKUPS and (argument == 0 or selector not in FIRST_ONLY):
            return Site("key", *span, literal)
        return None
    if literal.nested and is_keyword(after):
        selector, _ = message_around(body, at + 1)
        if selector in ASKED:
            return Site("nested", *span, literal)
    return None


# Array and the superclasses it has below IdentityObject.
ARRAY_CLASSES = ("Array", "ArrayedCollection", "SequenceableCollection", "Collection", "Iterable")


def inner_site(body: list, at: int, literal: ArrayLiteral) -> Site | None:
    """The site the literal is as a whole element, at ``body[at]``, of a brace expression that is an
    operand itself, or an element of one; None for a statement of a block or a method."""
    first = last = at
    while True:
        depth = 0
        while first > 0 and (depth > 0 or not is_mark(body[first - 1], OPEN)):
            first -= 1
            depth += is_mark(body[first], CLOSE) - is_mark(body[first], OPEN | {"#["})
        depth = 0
        while last + 1 < len(body) and (depth > 0 or not is_mark(body[last + 1], CLOSE)):
            last += 1
            depth += is_mark(body[last], OPEN | {"#["}) - is_mark(body[last], CLOSE)
        if first == 0 or last + 1 == len(body) or body[first - 1].text != "{":
            return None
        first, last = first - 1, last + 1
        while last + 1 < len(body) and is_name(body[last + 1]) \
                and body[last + 1].text in SAME_ELEMENTS:
            last += 1
        before = body[first - 1] if first > 0 else None
        after = body[last + 1] if last + 1 < len(body) else None
        if is_name(after):
            return None
        if is_binary(before, COMPARISONS):
            return Site("inner", literal.start, literal.end, literal, before.text, before.start)
        if is_binary(after, COMPARISONS) and not is_binary(before):
            return Site("inner", literal.start, literal.end, literal, after.text, after.start)
        if is_keyword(before) and (after is None or not is_binary(after)):
            selector, argument = message_around(body, first - 1)
            if "equals:" in selector and argument < 2:
                return Site("inner", literal.start, literal.end, literal)
        if not (is_mark(before, {"{", "."}) and is_mark(after, {".", "}"})):
            return None


def class_site(body: list, at: int) -> Site | None:
    """The test of a class that the name at ``body[at]``, one of ARRAY_CLASSES, ends, if any."""
    before = body[at - 1] if at > 0 else None
    item = body[at]
    if is_keyword(before) and before.text in ("isKindOf:", "isMemberOf:"):
        return Site("class", before.start, item.end)
    if not is_name(item, "Array"):
        return None
    if is_binary(before, COMPARISONS) and at >= 2:
        left = body[at - 2]
        if is_name(left) and left.text in ("class", "species") or is_mark(left, {")"}) \
                or is_name(left) and left.text.lower().endswith("class"):
            return Site("class", left.start, item.end)
    return None


def sites_of(text: str) -> list[Site]:
    """Every site of a Tonel file, in the order of its text."""
    out = []
    for body in bodies(text):
        for at, item in enumerate(body):
            site = None
            if isinstance(item, ArrayLiteral):
                site = literal_site(body, at)
            elif is_name(item) and item.text in ARRAY_CLASSES:
                site = class_site(body, at)
            if site is not None:
                out.append(site)
    return out


def source_files(paths: list[Path]) -> list[Path]:
    """The Tonel files of the paths given, package manifests left out, in the order of the paths."""
    out = []
    for path in paths:
        found = [path] if path.is_file() else sorted(path.rglob("*.st"))
        out.extend(each for each in found if each.name != "package.st")
    return out


def position(text: str, offset: int) -> str:
    line = text.count("\n", 0, offset) + 1
    return f"{line}:{offset - (text.rfind(chr(10), 0, offset) + 1) + 1}"


def excerpt(text: str, site: Site) -> str:
    start = text.rfind("\n", 0, site.start) + 1
    end = text.find("\n", site.end)
    return " ".join(text[start: end if end >= 0 else len(text)].split())[:160]


def list_sites(paths: list[Path], kinds: list[str], summary: bool) -> int:
    counts: Counter = Counter()
    files: dict[str, set] = defaultdict(set)
    for path in source_files(paths):
        text = path.read_text(encoding="utf-8")
        for site in sites_of(text):
            if site.kind not in kinds:
                continue
            counts[site.kind] += 1
            files[site.kind].add(path)
            if not summary:
                print(f"{path}:{position(text, site.start)}: {site.kind}: {excerpt(text, site)}")
    for kind in kinds:
        print(f"{kind}: {counts[kind]} sites in {len(files[kind])} files", file=sys.stderr)
    return 0


def numbered_sites(root: Path) -> list[tuple[Path, str, list[tuple[int, Site]]]]:
    """Every file of ``root`` that has observable sites, with its text and its sites, each
    under its number: 1, 2 … in the order of the files' paths and of the text."""
    out = []
    number = 0
    for path in source_files([root]):
        text = path.read_text(encoding="utf-8")
        numbered = []
        for site in sites_of(text):
            if site.kind in OBSERVABLE:
                number += 1
                numbered.append((number, site))
        if numbered:
            out.append((path, text, numbered))
    return out


def replaced(text: str, changes: list[tuple[int, int, str]]) -> str:
    """The text with each span ``(start, end)`` replaced."""
    for start, end, new in sorted(changes, reverse=True):
        text = text[:start] + new + text[end:]
    return text


SITE_CLASS = """"I am an array literal of a comparison in the copy of a corpus that
tools/literal_arrays.py --observe writes. I report what my literal is compared with, one letter for
each array of the literal, the outer one first: M for a mutable Array, L for a LiteralArray, N for
anything else."
Class {
	#name : #LiteralSite,
	#superclass : #IdentityObject,
	#instVars : [
		'number',
		'literal'
	],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
LiteralSite class >> number: anInteger literal: anArray [
	^ self new setNumber: anInteger literal: anArray
]

{ #category : #comparing }
LiteralSite class >> compare: left with: right [
	(left isKindOf: self) ifTrue: [ ^ left compare: right ].
	(right isKindOf: self) ifTrue: [ ^ right compare: left ].
	left = right ifTrue: [ ^ true ].
	^ self is: left like: right
]

{ #category : #comparing }
LiteralSite class >> is: left like: right [
	"Whether the two are equal but for the forms of their arrays; a site among them reports."
	((left isKindOf: self) or: [ right isKindOf: self ]) ifTrue: [ ^ self compare: left with: right ].
	left = right ifTrue: [ ^ true ].
	((self isArray: left) and: [ self isArray: right ]) ifFalse: [ ^ false ].
	left size = right size ifFalse: [ ^ false ].
	1 to: left size do: [ :i | (self is: (left at: i) like: (right at: i)) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
LiteralSite class >> isArray: anObject [
	^ anObject class == Array or: [ anObject class == LiteralArray ]
]

{ #category : #private }
LiteralSite >> setNumber: anInteger literal: anArray [
	number := anInteger.
	literal := anArray
]

{ #category : #comparing }
LiteralSite >> compare: anObject [
	| letters |
	letters := WriteStream on: String new.
	self note: anObject against: literal on: letters.
	Transcript show: String cr , 'LiteralSite ' , number printString , ' ' , letters contents , String cr.
	^ self class is: literal like: anObject
]

{ #category : #private }
LiteralSite >> note: anObject against: anArray on: aStream [
	| known |
	known := self class isArray: anObject.
	aStream nextPutAll: (known ifTrue: [ anObject class == Array ifTrue: [ 'M' ] ifFalse: [ 'L' ] ] ifFalse: [ 'N' ]).
	1 to: anArray size do: [ :i |
		(self class isArray: (anArray at: i)) ifTrue: [
			self
				note: ((known and: [ i <= anObject size ]) ifTrue: [ anObject at: i ] ifFalse: [ nil ])
				against: (anArray at: i)
				on: aStream ] ]
]

{ #category : #accessing }
LiteralSite >> printOn: aStream [
	literal printOn: aStream
]
"""
OBJECT_METHOD = """
{ #category : #comparing }
Object >> =%= anObject [
	"The = of a comparison with an array literal in a copy tools/literal_arrays.py wrote."
	^ LiteralSite compare: self with: anObject
]

{ #category : #comparing }
Object >> ~%= anObject [
	^ (LiteralSite compare: self with: anObject) not
]
"""
ASSERTION = "TestCase >> assert: expected equals: actual ["
COMPARED = "\texpected = actual ifFalse: ["
OBSERVED = {"=": "=%=", "~=": "~%="}


def observe(out: Path, root: Path) -> int:
    """Writes the reporting copy of the corpus ``root`` to ``out``."""
    if out.exists():
        print(f"{out} exists already", file=sys.stderr)
        return 2
    shutil.copytree(root, out)
    files = numbered_sites(root)
    total = 0
    for path, text, numbered in files:
        operators = {item.start: item for body in bodies(text) for item in body
                     if is_binary(item, COMPARISONS)}
        changes = []
        for number, site in numbered:
            total += 1
            literal = text[site.start: site.end]
            changes.append((site.start, site.end,
                            f"(LiteralSite number: {number} literal: {literal})"))
            if site.operator in OBSERVED:
                operator = operators[site.operator_start]
                change = (operator.start, operator.end, OBSERVED[site.operator])
                if change not in changes:
                    changes.append(change)
        (out / path.relative_to(root)).write_text(replaced(text, changes), encoding="utf-8")
    (out / "Kernel-Collections" / "LiteralSite.class.st").write_text(SITE_CLASS, encoding="utf-8")
    behaviour = out / "Kernel-Objects" / "Object.class.st"
    behaviour.write_text(behaviour.read_text(encoding="utf-8") + OBJECT_METHOD, encoding="utf-8")
    case = out / "SUnit" / "TestCase.class.st"
    text = case.read_text(encoding="utf-8")
    at = text.find(COMPARED, max(text.find(ASSERTION), 0))
    if at < 0 or ASSERTION not in text:
        print(f"{case}: assert:equals: does not compare as this tool expects", file=sys.stderr)
        return 2
    case.write_text(replaced(text, [(at, at + len(COMPARED),
                    "\t(LiteralSite compare: expected with: actual) ifFalse: [")]), encoding="utf-8")
    print(f"{total} sites in {len(files)} files; the copy is {out}", file=sys.stderr)
    return 0


def expression(item: ArrayLiteral | Token, text: str, letters: Iterator[str]) -> tuple[str, bool]:
    """The source of a literal, or of an element of one, as an expression that answers a mutable
    Array where its letter is M; and whether it is no literal any more."""
    source = text[item.start: item.end]
    if isinstance(item, Token):
        bare = item.kind == "name" and source not in ("true", "false", "nil") \
            or item.kind in ("keyword", "binary")
        return ("#" + source if bare else source), False
    if not source.startswith("#"):
        source = "#" + source
    letter = next(letters)
    elements = [expression(each, text, letters) for each in item.elements]
    if any(changed for _, changed in elements):
        return "{ " + ". ".join(each for each, _ in elements) + " }", True
    return (source + " asArray", True) if letter == "M" else (source, False)


def arrays_in(literal: ArrayLiteral) -> int:
    return 1 + sum(arrays_in(each) for each in literal.elements if isinstance(each, ArrayLiteral))


def verdict(seen: set[str], literal: ArrayLiteral) -> tuple[str, str]:
    """What the run says of a literal: ``mutable`` with a letter for each of its arrays, or
    ``literal``, ``both``, ``neither`` or ``unreached``."""
    seen = {each for each in seen if len(each) == arrays_in(literal)}
    if not seen:
        return "unreached", ""
    letters = ""
    for at, column in enumerate(zip(*seen)):
        met = set(column) - {"N"}
        if len(met) > 1:
            return "both", ""
        if not met and at == 0:
            return "neither", ""
        letters += met.pop() if met else "L"
    return ("mutable" if "M" in letters else "literal"), letters


OBSERVATION = re.compile(r"LiteralSite (\d+) ([MLN]+)")


def convert(observed: Path, root: Path, write: bool) -> int:
    """Converts the sites of ``root`` as the run ``observed`` saw them."""
    seen: dict[int, set] = defaultdict(set)
    for match in OBSERVATION.finditer(observed.read_text(encoding="utf-8", errors="replace")):
        seen[int(match.group(1))].add(match.group(2))
    counts: Counter = Counter()
    for path, text, numbered in numbered_sites(root):
        changes = []
        for number, site in numbered:
            found, letters = verdict(seen[number], site.literal)
            counts[found] += 1
            if found == "mutable":
                changes.append((site.start, site.end,
                                expression(site.literal, text, iter(letters))[0]))
            elif found != "literal":
                print(f"{path}:{position(text, site.start)}: {found}: {excerpt(text, site)}")
        if changes and write:
            path.write_text(replaced(text, changes), encoding="utf-8")
    for found in ("mutable", "literal", "both", "neither", "unreached"):
        done = " (converted)" if found == "mutable" and write else ""
        print(f"{found}: {counts[found]} sites{done}", file=sys.stderr)
    return 0


def main(arguments: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("paths", nargs="+", type=Path, metavar="PATH")
    parser.add_argument("--kind", action="append", choices=KINDS, help="only sites of this kind")
    parser.add_argument("--summary", action="store_true", help="only the counts")
    parser.add_argument("--observe", type=Path, metavar="OUT", help="write the reporting copy")
    parser.add_argument("--convert", type=Path, metavar="OBSERVED", help="convert by a run's output")
    parser.add_argument("--write", action="store_true", help="with --convert: change the files")
    options = parser.parse_args(arguments)
    if options.observe and options.convert or (options.observe or options.convert) \
            and len(options.paths) != 1:
        parser.error("--observe or --convert, and one PATH")
    if options.observe:
        return observe(options.observe, options.paths[0])
    if options.convert:
        return convert(options.convert, options.paths[0], options.write)
    return list_sites(options.paths, options.kind or KINDS, options.summary)


if __name__ == "__main__":
    sys.exit(main())
