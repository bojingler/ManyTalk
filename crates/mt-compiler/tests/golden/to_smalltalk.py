#!/usr/bin/env python3
"""Regenerate the golden cases of the in-image compiler's CodeGeneratorTest from this suite.

corpus/Kernel-Compiler-Tests/CodeGeneratorTest.class.st reproduces mt-compiler's golden methods in
the image (ADR-021 B.1, slice WS-B6.2): each case of tests/golden.rs, with its temporaries policy
and side and its expected disassembly from tests/golden/methods.txt, becomes a method goldenN of
the category 'golden cases' answering { name. policy. side. source. expected }, and goldenCaseCount
answers how many there are; the rest of the class is written by hand and kept as it is. Two
adaptations where the image's model differs from the Rust compiler's by construction: a numeric
literal prints its value, as a heap method holds it (16rFF is 255, 1e3 is 1000, 1.5e-3 is 0.0015,
2r1.1e2 is 6.0), and a case with a scaled decimal, which has no heap representation, is left out
(golden.rs carries "literals of every kind without the scaled decimals" for it). A case whose class
context declares the class-side forms of ADR-021 F.1 and that names a variable declared local,
dynamic or once — outside initializeDeclaredBindings, which the Rust compiler compiles without the
rewriting — is left out too: the in-image compiler does not desugar the forms yet (slice WS-B6.3);
their standard forms, compiled against the same names as constants, are reproduced.

Run it after MANYTALK_UPDATE_GOLDEN=1 rewrote the golden file:

    python3 crates/mt-compiler/tests/golden/to_smalltalk.py [--check]

--check exits 1, changing nothing, when the test class is not current.
"""
import re
import sys
from fractions import Fraction
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
GOLDEN_RS = HERE.parent / 'golden.rs'
METHODS = HERE / 'methods.txt'
TEST = ROOT / 'corpus' / 'Kernel-Compiler-Tests' / 'CodeGeneratorTest.class.st'
CATEGORY = "{ #category : #'golden cases' }"

# constructor: (policy, side, whether the context declares the class-side forms)
KINDS = {
    'case': ('classic', 'instance', True),
    'class_side': ('classic', 'class', True),
    'doit': ('classic', 'doit', True),
    'immutable': ('immutable', 'instance', True),
    'immutable_doit': ('immutable', 'doit', True),
    'standard_form': ('immutable', 'instance', False),
    'class_side_standard_form': ('classic', 'class', False),
}
CASE_RE = re.compile(
    r'\b(case|class_side|doit|immutable|immutable_doit|standard_form|class_side_standard_form)'
    r'\(\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",?\s*\)', re.S)
FORM_RE = re.compile(r'"(\w+)"(?:\.into\(\))?,\s*(?:form\()?ClassSideForm::(?:Local|Dynamic|Once)\b')
SCALED_RE = re.compile(r'(?<![\w.])\d+(\.\d+)?s\d*(?![\w])')
NUMBER_RE = re.compile(r'(-?)(?:(\d+)r)?([0-9A-Z]+)(?:\.([0-9A-Z]+))?(?:e(-?\d+))?')


def form_names():
    """The names golden.rs's class context declares local, dynamic or once."""
    text = GOLDEN_RS.read_text()
    context = text[text.index('fn class_context'):text.index('fn globals')]
    return set(FORM_RE.findall(context))


def cases():
    text = GOLDEN_RS.read_text()
    body = text[text.index('const CASES: &[Case] = &['):text.index('\n];', text.index('const CASES'))]
    found = []
    for m in CASE_RE.finditer(body):
        kind, name, source = m.groups()
        if '\\' in name or '\\' in source:
            sys.exit(f'to_smalltalk.py: a Rust escape in case {name!r} is not handled')
        policy, side, forms = KINDS[kind]
        found.append({'name': name, 'policy': policy, 'side': side, 'source': source, 'forms': forms})
    return found


def rewritten(case, forms):
    """Whether the Rust compiler rewrites a class-side form in the case (ADR-021 F.1)."""
    if not case['forms'] or case['source'].split()[:1] == ['initializeDeclaredBindings']:
        return False
    return any(re.search(r'(?<![\w#])' + name + r'(?!\w)', case['source']) for name in forms)


def disassemblies():
    text = METHODS.read_text()
    found = {}
    for block in text.split('=== ')[1:]:
        name, rest = block.split('\n', 1)
        source, rest = rest.split('\n---\n', 1)
        found[name] = (source, rest[:-1] if rest.endswith('\n\n') else rest)
    return found


def number_text(text):
    """The image's printString of a numeric literal's value, or None for a token that is none."""
    m = NUMBER_RE.fullmatch(text)
    if not m or not (text[0].isdigit() or (text[0] == '-' and text[1:2].isdigit())):
        return None
    sign, radix, whole, fraction, exponent = m.groups()
    base = int(radix) if radix else 10
    scale = int(exponent) if exponent else 0
    if fraction is None:
        if scale < 0:
            sys.exit(f'to_smalltalk.py: {text}: an integer with a negative exponent')
        value = int(whole, base) * base ** scale
        return ('-' if sign else '') + str(value)
    digits = Fraction(int(whole + fraction, base)) * Fraction(base) ** (scale - len(fraction))
    value = float(-digits if sign else digits)
    printed = repr(value)
    if 'e' in printed or 'inf' in printed or 'nan' in printed:
        sys.exit(f'to_smalltalk.py: {text}: check how the image prints {printed} and extend number_text')
    return printed


def adapt(disassembly):
    """Numeric literals as values: the literal frame's entries and the instructions' notes."""
    lines = []
    for line in disassembly.split('\n'):
        m = re.match(r'^(\s+\d+ )(\S+)$', line) or re.match(r'^(.*; )(\S+)$', line)
        if m:
            value = number_text(m.group(2))
            if value is not None:
                line = m.group(1) + value
        if re.search(r'(?<![\w$#])\d+(r[0-9A-Z]|e-?\d)', line):
            sys.exit(f'to_smalltalk.py: a numeric literal left in source form: {line!r}')
        lines.append(line)
    return '\n'.join(lines)


def st_string(text):
    return "'" + text.replace("'", "''") + "'"


def golden_methods():
    texts = disassemblies()
    forms = form_names()
    if not forms:
        sys.exit('to_smalltalk.py: no class-side form found in golden.rs\'s class context')
    chunks = []
    selected = []
    for case in cases():
        source, disassembly = texts[case['name']]
        if source != case['source']:
            sys.exit(f"to_smalltalk.py: {case['name']}: golden.rs and methods.txt disagree; run the golden test")
        if SCALED_RE.search(case['source']) or rewritten(case, forms):
            continue
        selected.append((case, adapt(disassembly)))
    chunks.append(f"""
{CATEGORY}
CodeGeneratorTest >> goldenCaseCount [
	"How many cases of golden.rs the image reproduces (generated by
	crates/mt-compiler/tests/golden/to_smalltalk.py)."
	^ {len(selected)}
]
""")
    for index, (case, expected) in enumerate(selected, 1):
        chunks.append(f"""
{CATEGORY}
CodeGeneratorTest >> golden{index} [
	^ {{ {st_string(case['name'])}. #{case['policy']}. #{case['side']}.
		{st_string(case['source'])}.
		{st_string(expected)} }}
]
""")
    return ''.join(chunks)


def regenerated(current):
    """The class with its golden cases replaced: every other chunk kept as it is."""
    parts = re.split(r'(?=\n\{ #category : )', current)
    kept = [part for part in parts if not part.startswith('\n' + CATEGORY)]
    return ''.join(kept).rstrip('\n') + '\n' + golden_methods()


def main():
    current = TEST.read_text()
    result = regenerated(current)
    if '--check' in sys.argv[1:]:
        if result != current:
            print(f'{TEST.relative_to(ROOT)} is not current: run {Path(__file__).relative_to(ROOT)}')
            return 1
        print(f'{TEST.relative_to(ROOT)} is current')
        return 0
    TEST.write_text(result)
    print(f'wrote {TEST.relative_to(ROOT)}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
