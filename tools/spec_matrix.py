#!/usr/bin/env python3
"""Turn the specification's required tests into the conformance matrix.

Reads ``spec/foundation_specification.md`` and ``spec/companion.md`` and extracts every
normative test bullet into a stable requirement identifier (see ``docs/maintain/conformance.md``):

* ``F-34.3-nnn``    Foundation §34.3 "Required interaction tests", the bullets with a class mark, in
                    document order
* ``C-6-nnn``       Companion §6 bullets after "Conformance tests must additionally cover"
* ``X-27.6.10-nn``  Foundation §27.6.10 resource-exhaustion injection table rows
* ``E-33.6-nn``     Foundation §33.6 required executable programming-model examples
* ``R-<section>-nn`` normative examples seeded below, plus any hand-added entries in the matrix

The first three are numbered in document order once; after that a bullet keeps its number and a
bullet a revision adds gets its family's next free number (``stabilize``), so the identifiers
stay stable as the documents change.

Usage:
    tools/spec_matrix.py            regenerate conformance/matrix.toml (preserving the hand-maintained
                                    fields stage, tests, status, notes) and docs/maintain/coverage.md
    tools/spec_matrix.py --check    verify matrix and coverage against the specification, and the
                                    staged-conformance statement of docs/maintain/conformance.md against the
                                    matrix (ADR-021 A.2 and its amendment of 2026-12-24: its list of
                                    the rows of stages 7 and 8 names exactly those rows, each missing,
                                    planned or passing behind the flag; its lists of the facilities
                                    left out (stage 9) and of the known deviations (stage 10) name
                                    exactly what the rows of that stage wait for, each with its
                                    number of rows, none of them passing; its list of the withdrawn
                                    rows exactly the withdrawn rows; its own rows R-21.1-01..11 exist
                                    and are named); exit 1 on drift

A §34.3 bullet's mark gives the row's ``class`` (B, I or F) and what the brackets after it name
(``applies_to``: the path of an I test, the feature of an F test). A mark may name several
conditions, separated by semicolons. Such a test applies only where all of them are met, so that a
row with a condition that ManyTalk leaves out waits for it at stage 9 (``check_conditions``). Every
name in a mark is one of §34.3's own tables of features, paths and variants. A mark that names anything
else, and a bullet that is no marked test, ends the tool with the line and what is wrong.

The ``tests`` fields are filled by ``tools/conformance_sync.py`` and the ``passing``/``failing``
statuses by ``tools/conformance_results.py``; all three share the model and renderers in
``tools/matrixlib.py``.

Standard library only (Python 3.11+ for ``tomllib``).
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

from matrixlib import (  # noqa: F401  (re-exported for callers that import spec_matrix)
    AWAITING_STAGES,
    COVERAGE,
    DEVIATION_STAGE,
    GENERATED_PREFIXES,
    MATRIX,
    OPTIONAL_STAGE,
    ROOT,
    STATUSES,
    Requirement,
    conditions,
    load_entries,
    render_coverage,
    render_matrix,
    requirement_from_entry,
    toml_str,
)

FOUNDATION = ROOT / "spec" / "foundation_specification.md"
COMPANION = ROOT / "spec" / "companion.md"

# Normative examples and scenarios that are tests in their own right but are not bullets.
# (id, group, text, regex locating the heading line in the Foundation)
SEEDED = [
    ("R-1-01", "object-model",
     "`Object`'s only direct subclasses are `ValueObject` and `IdentityObject`, and with "
     "TESSERA `RemoteObject` (ADR-T01's decision T10; §1's wording for it the administrator's); "
     "ordinary subclass creation and reflective modification preserve the division",
     r"^#+ 1\. Object model"),
    ("R-17.2-01", "normative-examples",
     "Normative example: transactional assignment to an outer lexical variable — each retry restarts "
     "from 0, success leaves 1, final abort leaves 0",
     r"^#+ 17\.2 "),
    # R-17.2-02 and R-6.8.5-01 took over the tests of F-34.3-198 and F-34.3-040 when the revision of
    # 2026-12-24 made those two feature-conditional: ManyTalk provides neither live shared nor
    # borrowed lexical bindings, and the tests show rules that bind it without them.
    ("R-17.2-02", "transactions",
     "An abort restores no physical snapshot: a value that another process writes into a shared cell "
     "between an attempt's write and its abort stands after the abort, and an abort that restores a "
     "lexical variable leaves the copy that a child took of it as the child wrote it",
     r"^#+ 17\.2 "),
    ("R-6.8.5-01", "closures",
     "Borrowing an object that a lexical cell refers to does not lend the cell: the borrower writes the "
     "object's contents, its assignment to the captured variable leaves the lender's cell as it was, and "
     "a plan that names the cell itself among its borrows is refused with InvalidCapture before "
     "acceptance, nothing of the child running",
     r"^#+ 6\.8\.5 "),
    ("R-20.11-01", "normative-examples",
     "Required stale-failure example: a candidate failure of C1 under a recorded C0 summary is "
     "discarded after C0 actually succeeds; no aggregation, parent handler or sibling cancellation",
     r"^#+ 20\.11 "),
    ("R-20.13.2-01", "normative-examples",
     "Required executable counterexample: transaction order does not override the accepted disjoint "
     "plan; answers = #(#denied #updated) and (storage at: 2) = 99 with all grants accepted before "
     "either callback begins",
     r"^#+ 20\.13\.2 "),
    ("R-23.7.5-01", "normative-examples",
     "Normative transition example: whole-candidate validation, published x := 4 preserved, suffix "
     "recovered with anotherInput = 20 and no repeated or retracted effect",
     r"^#+ 23\.7\.5 "),
    ("R-34.3-01", "normative-examples",
     "Required illustrative outcome: transaction-local read-only borrow by A versus an otherwise "
     "authorized ordinary write by B — behaviours 1 to 5",
     r"^#+ Required illustrative outcome"),
    # R-4.22.11-01 (with depth exhaustion) and R-4.22.12.5-01 (the local fallback) were withdrawn
    # with the redelegation depth (revision of 2026-10-19; ADR-018 A9.5); the matrix keeps them.
    ("R-4.22.11-02", "normative-examples",
     "Required recursive corpus pattern: TreeBuilder under default allocation leases without an "
     "allocation plan; the same construction into another region through an explicit root lease and "
     "explicit descendant requests; ordinary partial progress; transactional rollback",
     r"^#+ 4\.22\.11 "),
    ("R-4.23.9-01", "normative-examples",
     "Required partitioned-initialization example with temporary disjoint ranges, including rejection "
     "of an out-of-range access by one callback",
     r"^#+ 4\.23\.9 "),
    ("R-3.4.1-01", "instrumentation",
     "Instrumentation follows authority: inside a transaction attempt, an access to owner-only "
     "storage records rollback state and no read-validation or conflict-detection entry, while an "
     "access to shared storage records both (Rust harness)",
     r"^#+ 3\.4\.1 "),
    ("R-33.5-01", "normative-examples",
     "Transfer-result construction helper TransferResult build: creates a fresh region, executes "
     "locally under its allocation domain, seals a transfer unit, is forbidden in transactions",
     r"^#+ 33\.5 "),
    # R-1-01, the roots of Object (ADR-021 F.7), is seeded above by slice C8.0; TESSERA
    # names the third, RemoteObject (ADR-T01 B.1; slice tessera-hood-standin).
    # ADR-021 A.2 (slice D7.1): the staged-conformance statement (ManyTalk 0.1's then, 0.2's since
    # slice WS-H2.2) — hand-selected normative statements of §21.1 ("Level 0 disabled") and of the
    # sections the statement cites, each a facility the statement leaves out with its rejection
    # before effect; stage 1, the reference language being §34.2's reference core, so that every
    # --stage N gate requires them. ADR-022 A.3 (slice WS-D8.1): R-21.1-01's "Level 0 disabled"
    # became "Level 0 off by default, behind --level0" — the same meaning, every execution without
    # the flag the reference language's. Slice WS-H2.3: the texts of R-21.1-02, -03, -05 and -07
    # name no release, as the statement's other rows. ADR-028 A.4 (slice WS-D9.1): R-21.1-01's
    # text names Level 0's two forms behind the one flag, --level0 and --level0=broad, and the
    # record's three answers — the same meaning again.
    ("R-21.1-01", "staged-conformance",
     "Level 0 off by default, behind --level0: every execution without the session flag manytalk "
     "--level0 is one of the reference language — explicit concurrency, transactions, ownership, "
     "cancellation, logical reflection and external-effect semantics —, the flag the one entry "
     "point of Level 0 in both its forms, --level0 (--level0=restricted) for restricted Level 0 and "
     "--level0=broad for broader Level 0 (no class, no application primitive); StagedConformance "
     "current levelZero answers #disabled without the flag, #restricted with --level0 and #broad "
     "with --level0=broad",
     r"^#+ 21\.1 "),
    ("R-21.1-02", "staged-conformance",
     "Replay is an optional capability the statement leaves out: no manifest, no recording; "
     "manytalk run --replay and --record are usage errors; StagedConformance current replay "
     "answers #absent",
     r"^#+ 32\. "),
    ("R-21.1-03", "staged-conformance",
     "A public become: is optional and the statement leaves it out: Object >> become: is defined "
     "and refuses before effect with shouldNotImplement",
     r"^#+ 28\.5 "),
    ("R-21.1-04", "staged-conformance",
     "Native integration is the primitive table alone: every primitive the image uses is implemented "
     "with an effect category, no foreign-function call exists, and a method declaring an unknown "
     "<primitive:> runs its fallback body",
     r"^#+ 30\.3 "),
    ("R-21.1-05", "staged-conformance",
     "Describers (ADR-016 §4) are an extension outside the baseline that the statement leaves "
     "out: a field declared #described is exported through its class's projection and the "
     "describer method is never sent",
     r"^#+ 19\.11 "),
    ("R-21.1-06", "staged-conformance",
     "Images are saved only at quiescence: manytalk build saves at the end of the boot phase and "
     "refuses while an actor is not idle or a shared region is live; no run-time save protocol exists",
     r"^#+ 29\. "),
    ("R-21.1-07", "staged-conformance",
     "Parcels as a load mechanism are a facility the statement leaves out: manytalk pack is refused "
     "with exit status 2 and nothing loads a parcel",
     r"^#+ 4\.17 "),
    ("R-21.1-08", "staged-conformance",
     "No debugger: no debug authority, no context inspection or mutation of another process; the "
     "tools' inspect.* and server.cancelConnection reach no other process's context",
     r"^#+ 31\. "),
    # The Foundation revision of 2026-12-24: condition waits are an optional capability whose waiting
    # entry form an implementation without them rejects before effect (§16.9), and an implementation
    # states which paths and variants of §34.3 it uses, as it states what it leaves out.
    ("R-21.1-09", "staged-conformance",
     "Condition waits are an optional capability the statement leaves out: the waiting entry form "
     "atomicWaiting: is refused before effect with an error of its own, its block not evaluated",
     r"^#+ 16\.9 "),
    ("R-21.1-10", "staged-conformance",
     "The statement names the implementation paths of §34.3 and their variants that ManyTalk uses, the "
     "facilities it leaves out and, apart from them, the requirements it does not meet yet; "
     "StagedConformance current answers the same as data: paths, leftOut and deviations",
     r"^#+ 34\.3 "),
    # The Foundation revision of 2026-12-26: finalizers are an optional capability too.
    ("R-21.1-11", "staged-conformance",
     "Finalizers are an optional capability the statement leaves out: every registration, "
     "whenUnreachableDo:, is refused before effect with CapabilityUnavailable, whatever its receiver and its "
     "argument are, inside a transaction and outside one, and nothing is registered",
     r"^#+ 28\.4 "),
    # ADR-023 F.1 (slices WS-W2.1 and WS-W2.2, the owner's decisions D47): weak references' legal
    # reference explanation — §28.4 is prose, so its rows are hand-selected, stage 1 as R-1-01's,
    # their tests Conformance-Execution.WeakReferencesTest; R-28.4-04 (ephemerons) is WS-W2.2's.
    ("R-28.4-01", "reflection",
     "A weak slot never exposes a discarded allocation: after an attempt that stored its own "
     "allocation into one aborts or retries, the slot answers what it held before the attempt or "
     "nil, never the discarded object, before and after a collection",
     r"^#+ 28\.4 "),
    ("R-28.4-02", "reflection",
     "A weak reference never exposes a provisional allocation, and no execution observes a clear its "
     "own view cannot explain: an attempt's reads of a weak slot, and a borrower's reads of lent "
     "storage, are explained by one state, and a slot that a validating reader may read is never "
     "cleared without that reader's validation seeing it",
     r"^#+ 28\.4 "),
    ("R-28.4-03", "reflection",
     "Weak-slot observations have a legal reference explanation: a weak slot is cleared only when "
     "nothing outside it reaches its referent; a store into a weak slot refuses a value; a cleared "
     "slot stays nil until a store",
     r"^#+ 28\.4 "),
    ("R-28.4-04", "reflection",
     "Ephemerons have a legal reference explanation and expose no discarded allocation: an "
     "ephemeron's value part is kept while its key is reached from elsewhere and cleared with it, "
     "a value part that reaches its own key not keeping it; a store into an ephemeron's key "
     "refuses a value; after an attempt that stored its own allocations into one aborts or "
     "retries, it holds what it held before the attempt, never the discarded objects",
     r"^#+ 28\.4 "),
]

# The staged-conformance statement in docs/maintain/conformance.md (ADR-021 A.2): its section, the three
# lists `--check` compares with the matrix, and the rows it carries. Since slice M8.0 (ADR-022
# A.3) the rows of stage 7 — restricted Level 0, behind the session flag `--level0` — have a list
# of their own, and the statement leaves out stage 8 and higher; since slice WS-H2.2 the section
# is the statement of ManyTalk 0.2 (its heading, the README's and getting-started's links). Since
# slice M9.0 (ADR-028 A.4) the rows of stage 8 — broader Level 0, behind `--level0=broad` — join
# stage 7's list, and the statement leaves out stage 9 and higher: the check's rule that refused a
# stage-8 row `passing` moves to stage 9. Since slice WS-H5.2 the section is the statement of
# ManyTalk 0.3 (its heading, the README's and getting-started's links; ADR-028 A.4), since
# slice WS-H6.1 of ManyTalk 0.4 (ADR-032 H), since slice WS-RCH of ManyTalk 0.5 (ADR-034 F.3),
# since slice WS-FCH of ManyTalk 0.6 (ADR-033 H.3), since slice WS-MCH of ManyTalk 0.7 (ADR-035
# I), since slice WS-J5a of ManyTalk 0.8 (ADR-036 F), since slice WS-R090 of ManyTalk 0.9 (the
# administrator's decision D198), since D241 of ManyTalk 0.10, and since D262 of ManyTalk 0.11. Since the Foundation revision of 2026-12-24 the list of stage 9's
# rows is a list of facilities, each with its number of rows, and the known deviations (stage 10)
# have a list of their own (ADR-021 A.2's amendment).
CONFORMANCE_DOC = ROOT / "docs" / "maintain" / "conformance.md"
STATEMENT_HEADING = "## The staged-conformance statement of ManyTalk 0.11"
FLAG_ROWS_HEADING = "### The rows of stages 7 and 8, passing behind the flag"
LEFT_OUT_HEADING = "### The facilities left out (stage 9)"
DEVIATIONS_HEADING = "### The known deviations (stage 10)"
# What the statement says while the list of deviations is not empty (Conformance, item 4: "Not
# describe a restricted subset as full baseline conformance").
NOT_FULL_CONFORMANCE = "does not claim full baseline conformance"
WITHDRAWN_ROWS_HEADING = "### The withdrawn rows"
STATEMENT_ROWS = tuple(f"R-21.1-{n:02d}" for n in range(1, 12))
# Level 0's stages behind the session flag: restricted Level 0's (7, `--level0`) and broader
# Level 0's (8, `--level0=broad`), listed, passing behind the flag once gated.
FLAG_STAGES = (7, 8)
# The statuses a row of the flag's stages may have in the statement (ADR-022 A.3, ADR-028 A.4):
# `missing` until its stage's skeletons plan it, `planned` until its gate ingests its runs, then
# `passing`.
FLAG_ROW_STATUSES = ("missing", "planned", "passing")
ID_RE = re.compile(r"`([A-Z]+-[0-9][0-9.]*-[0-9]+)`")
# A bullet of the two lists by name: `- **condition waits** (§16.9): 63 rows — …`.
AWAITED_RE = re.compile(r"^- \*\*([^*]+)\*\* \([^)]*\): (\d+) rows?\b")


def read_lines(path: Path) -> list[str]:
    return path.read_text(encoding="utf-8").splitlines()


def section(lines: list[str], start_pat: str, end_pat: str) -> tuple[int, list[str]]:
    """Lines from the first match of start_pat up to (excluding) the next match of end_pat."""
    start = next((i for i, line in enumerate(lines) if re.match(start_pat, line)), None)
    if start is None:
        sys.exit(f"spec_matrix: heading {start_pat!r} not found")
    end = next((i for i in range(start + 1, len(lines)) if re.match(end_pat, lines[i])), len(lines))
    return start, lines[start:end]


def clean(text: str) -> str:
    text = re.sub(r"\s+", " ", text.strip())
    return text.rstrip(";.").strip()


def rel(path: Path, line_no: int) -> str:
    return f"{path.relative_to(ROOT).as_posix()}:{line_no}"


# A required test of §34.3: a bullet that opens with its class's mark, `**B**`, `**I** (path)` or
# `**F** (feature)`. The mark is no part of the row's text. The bullets of the explanatory headings
# before the first group ("Test classes") carry no mark and are no tests.
MARKED_RE = re.compile(r"^- \*\*([BFI])\*\*(?: \(([^)]*)\))? (.+)$")
FIRST_GROUP = "General combinations"
# What a mark may name stands in three tables of §34.3, which ``named_in_34_3`` reads: the features, the
# implementation paths and the variants of a path. A mark writes a name as its table does, but for a small
# first letter; the one shorter name is this.
SHORT_FEATURES = {"cancellation of a scope child": "cancellation capability for one child of a task scope"}
# A list item, whatever begins it, and a line that opens like a test without being "- **B** …".
BULLET_RE = re.compile(r"^\s*[-*+•–—]\s")
LOOKS_MARKED_RE = re.compile(r"^\s*(?:[-*+•–—]|\d+[.)])?\s*\*\*[BFI]\*\*(?!\w)")


def table_cells(body: list[str], header: str, columns: int) -> list[tuple[str, ...]]:
    """The first ``columns`` cells of each row of the table in ``body`` whose header line begins with
    ``header``, each with a small first letter, as a mark writes it (but "Level 0")."""
    at = next((i for i, line in enumerate(body) if line.startswith(header)), None)
    if at is None:
        sys.exit(f"spec_matrix: §34.3 has no table {header!r}, which says what a mark may name")
    rows = []
    for line in body[at + 2:]:
        if not line.startswith("|"):
            break
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")][:columns]
        rows.append(tuple(c if c == "Level 0" else c[:1].lower() + c[1:] for c in cells))
    return rows


def named_in_34_3(body: list[str]) -> tuple[set[str], set[str], set[tuple[str, str]]]:
    """What a mark of §34.3 may name: the features, the paths, and the variants with their paths."""
    features = {name for name, in table_cells(body, "| Feature | Status |", 1)}
    paths = {name for name, in table_cells(body, "| Path | Used by ", 1)}
    variants = {(path, variant) for path, variant in table_cells(body, "| Path | Variant |", 2)}
    return features, paths, variants


def wrong_mark(class_: str, applies_to: str, features: set[str], paths: set[str],
               variants: set[tuple[str, str]]) -> str | None:
    """What is wrong with the brackets of a mark, or ``None``. A B test has none. An I test names one path
    first, alone or with one of its variants, and after it features; an F test names features alone."""
    if class_ == "B":
        return f"a B test names no path or feature, but ({applies_to})" if applies_to else None
    if not applies_to:
        return f"an {class_} test names its {'path' if class_ == 'I' else 'feature'} after its mark"
    named = conditions(applies_to)
    if not all(named):
        return "an empty condition in the mark"
    if len(set(named)) != len(named):
        return "a condition stands twice in the mark"
    for at, name in enumerate(named):
        path, colon, variant = (part.strip() for part in name.partition(":"))
        if path in paths:
            if class_ == "F":
                return f"an F test names no path, but {path!r}"
            if at:
                return f"an I test names one path, first in its mark, but {path!r} is condition {at + 1}"
            if colon and not variant:
                return f"an empty variant of the path {path!r}"
            if colon and (path, variant) not in variants:
                return f"{variant!r} is no variant of the path {path!r} in the table of §34.3"
        elif class_ == "I" and not at:
            return f"an I test names its path first, and {name!r} is none in the table of §34.3"
        elif SHORT_FEATURES.get(name, name) not in features:
            hint = "; semicolons separate several conditions" if "," in name else ""
            return f"{name!r} is no feature in the table of §34.3{hint}"
    return None


def foundation_34_3(lines: list[str]) -> list[Requirement]:
    """The marked bullets of §34.3 from the group ``FIRST_GROUP`` on. A bullet there without a mark, one
    that does not begin with ``- ``, and a mark that names something the tables of the section do not have
    are errors of the document: skipping the bullet would lose a required test silently, and a misspelt
    name would stand for a condition that nothing meets."""
    start, body = section(lines, r"^#+ 34\.3 ", r"^#+ 34\.4 ")
    names = named_in_34_3(body)
    reqs: list[Requirement] = []
    group, in_code, n = None, False, 0
    for off, line in enumerate(body):
        if line.startswith("```"):
            in_code = not in_code
            continue
        if in_code:
            continue
        heading = re.match(r"^#+ (.+)$", line)
        if heading and off > 0:
            title = heading.group(1).strip()
            if group is not None or title == FIRST_GROUP:
                group = title
            continue
        if group is None or not (BULLET_RE.match(line) or LOOKS_MARKED_RE.match(line)):
            continue
        where = rel(FOUNDATION, start + off + 1)
        marked = MARKED_RE.match(line)
        if marked is None:
            wrong = ("a test of §34.3 that does not begin with '- **B**', '- **F** (…)' or '- **I** (…)' and a space"
                     if LOOKS_MARKED_RE.match(line) else "a bullet of §34.3 without a class mark")
            sys.exit(f"spec_matrix: {where}: {wrong}: {line.strip()[:80]}")
        class_, applies_to, text = marked.group(1), marked.group(2) or "", marked.group(3)
        wrong = wrong_mark(class_, applies_to, *names)
        if wrong:
            sys.exit(f"spec_matrix: {where}: {wrong}: {line.strip()[:80]}")
        n += 1
        reqs.append(Requirement(f"F-34.3-{n:03d}", group, clean(text), where,
                                class_=class_, applies_to=applies_to))
    if not reqs:
        sys.exit(f"spec_matrix: §34.3 has no group {FIRST_GROUP!r} with marked tests")
    return reqs


def companion_6(lines: list[str]) -> list[Requirement]:
    start, body = section(lines, r"^# 6\. ", r"^# \d+\. ")
    reqs: list[Requirement] = []
    active, n = False, 0
    for off, line in enumerate(body):
        if line.startswith("Conformance tests must additionally cover"):
            active = True
            continue
        if not active:
            continue
        bullet = re.match(r"^\s*- (.+)$", line)
        if bullet:
            n += 1
            reqs.append(Requirement(f"C-6-{n:03d}", "companion", clean(bullet.group(1)),
                                    rel(COMPANION, start + off + 1)))
    return reqs


def exhaustion_27_6_10(lines: list[str]) -> list[Requirement]:
    start, body = section(lines, r"^#+ 27\.6\.10 ", r"^(---|#+ )")
    reqs: list[Requirement] = []
    n = 0
    for off, line in enumerate(body):
        if not line.startswith("|"):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 2 or cells[0] == "Injection point" or set(cells[0]) <= set("-: "):
            continue
        n += 1
        reqs.append(Requirement(f"X-27.6.10-{n:02d}", "exhaustion",
                                clean(f"{cells[0]} → {cells[1]}"), rel(FOUNDATION, start + off + 1)))
    return reqs


def examples_33_6(lines: list[str]) -> list[Requirement]:
    start, body = section(lines, r"^#+ 33\.6 ", r"^#+ 34\. ")
    reqs: list[Requirement] = []
    for off, line in enumerate(body):
        item = re.match(r"^(\d+)\.\s+(.+?)\s*$", line)
        if item:
            k = int(item.group(1))
            reqs.append(Requirement(f"E-33.6-{k:02d}", "programming-model", clean(item.group(2)),
                                    rel(FOUNDATION, start + off + 1)))
    return reqs


def seeded(lines: list[str]) -> list[Requirement]:
    reqs: list[Requirement] = []
    for id_, group, text, pattern in SEEDED:
        line_no = next((i + 1 for i, line in enumerate(lines) if re.match(pattern, line)), None)
        if line_no is None:
            sys.exit(f"spec_matrix: seeded heading {pattern!r} not found for {id_}")
        reqs.append(Requirement(id_, group, text, rel(FOUNDATION, line_no)))
    return reqs


def generate() -> list[Requirement]:
    foundation = read_lines(FOUNDATION)
    companion = read_lines(COMPANION)
    return (foundation_34_3(foundation) + companion_6(companion) + exhaustion_27_6_10(foundation)
            + examples_33_6(foundation) + seeded(foundation))


# The families the extractors number in document order, with their digits. `E-33.6` takes the
# specification's own example numbers and `R-` rows are seeded, so neither depends on position.
NUMBERED = {"F-34.3": 3, "C-6": 3, "X-27.6.10": 2}

# Bullets a revision reworded and that keep their number, because the requirement is the same one or
# the rest of it after a part became a bullet of its own: identifier → the new text. Every entry is
# a decision by hand; without one a reworded bullet counts as withdrawn and new. The revision of
# 2026-12-24 gave the retry leg of F-34.3-014, -135 and -155 bullets of their own (F-34.3-234, -626
# and -627, implementation-path tests) and changed a wording in the others; F-34.3-688 admits since
# 2026-12-25 what §8.4 does.
REWORDED = {
    "F-34.3-014": "allocation-domain restoration on exception and cancellation",
    "F-34.3-135": "temporary footprints invalidated on lease return",
    "F-34.3-155": "transactional construction being discarded on abort",
    "F-34.3-189": "cross-class value equality (`1 = (Fraction numerator: 1 denominator: 1)`) with class-sensitive and "
                  "reflective operations (non-substitution)",
    "F-34.3-198": "transactional captured cell written by another process between snapshot and abort (§17.2’s "
                  "no-physical-snapshot rule)",
    "F-34.3-214": "cancellation directed at an observer, pending when it observes a cancelled producer outside every "
                  "cleanup block, being delivered as the observer’s own cancellation",
    "F-34.3-216": "a waiting shared-storage write suspended by an ordinary read-only borrow proceeding, revalidated, "
                  "once the borrow returns, waiting writes to the same slot proceeding in the order they began waiting",
    "F-34.3-230": "a `Warning` forwarded with `pass` or `outer` by a handler within a transaction aborting the "
                  "transaction and reaching an outside handler as a non-resumable reconstruction",
    "F-34.3-277": "a weak reference to an allocation that only a variable still to be read designates not being "
                  "cleared by a forced collection, and the later read answering the allocation",
    "F-34.3-302": "instance enumeration answering no instance for a cancellation capability, a read-write shared "
                  "reference, a safe callable, and an actor reference, to an execution that holds one, to the "
                  "execution that created it, and to every other, and an iteration over all objects yielding none of "
                  "them",
    "F-34.3-327": "an actor whose termination has been established and whose receiver held the only reference to an "
                  "object of a shared region: a weak reference of another process to that object reading as cleared "
                  "after a forced collection",
    "F-34.3-329": "an allocation made unreachable only by a tentative write: its weak reference yielding it inside "
                  "the transaction, and still uncleared after the transaction aborts",
    "F-34.3-334": "an attempt whose weak-reference read yielded a referent that nothing else reaches, with a "
                  "collection forced while the attempt is live: the weak reference not cleared, the attempt not "
                  "discarded on this account, and the referent held by what the transaction publishes",
    "F-34.3-585": "the same actor with an initializer that names no cancellation point and returns a valid receiver: in "
                  "whichever order a run produces, the initialization handle cancelled or complete with the actor "
                  "reference, and not failed, cancelled where the turn did not start or a VM scheduling safe point "
                  "delivered the request, and complete where the initializer returned first; and in every case no "
                  "message turn starting after the closing point (§15.7), a request accepted before the termination "
                  "settling with the actor-termination failure where its turn had not started by then, and otherwise "
                  "as its turn ends, and a later send failing before acceptance",
    "F-34.3-688": "a cancellation request recorded while a cleanup block of a transaction attempt runs, the attempt "
                  "then being discarded: the request delivered at the first cancellation point that the new attempt "
                  "reaches outside a cleanup block, or before the new attempt begins",
    "F-34.3-737": "an offer pending at task-scope body exit: after a normal return of the body the offer abandoned "
                  "and the child failing; after a failure of the body, with the child in an offer wait outside "
                  "every cleanup block, the offer withdrawn and the child ending as cancelled; and implicit join "
                  "delivering none",
    "F-34.3-821": "a weak reference that read as cleared before the save reading as cleared in the restoration, and a "
                  "weak reference whose referent a variable still designates yielding it there",
    "F-34.3-888": "integer literals with an exponent: `1e3 == 1000`, `100e-2 == 1`, `25e-1 == 2.5`, "
                  "`1e-10001 == 0.0`, `0e-5 == 0.0`, and `0e-1 == 0` true, `1e1000` accepted, and a literal "
                  "that denotes an integer and whose exponent exceeds the stated bound rejected when it is "
                  "compiled",
    "F-34.3-893": "an undeclared read, an outbox instruction, and a freezing primitive in a turn, each within a "
                  "handler for `Exception` of the turn’s own code: the turn recorded as rejected for the first, "
                  "the instruction recorded and the graph frozen for the others",
    "X-27.6.10-02": "After child acceptance but before application execution → An individually accepted child records a "
                    "safe resource failure, settles, and returns its authority. An invocation of a collection or "
                    "reduction settles as cancelled, and its operation reports an operation-level failure (§27.6.7)",
}


def stabilize(generated: list[Requirement], existing: dict[str, dict]) -> list[Requirement]:
    """Identifiers never change meaning (docs/maintain/conformance.md): a generated bullet keeps the ID of
    the matrix row of its family that carries its text, and a bullet the matrix does not know yet
    gets its family's next free number, in document order. The extractors number by position, so
    a revision that inserts a bullet would otherwise renumber every bullet after it. A row of
    ``REWORDED`` is known by its new text. A row whose text the specification no longer has keeps
    its ID, and `--check` reports it until it is marked `withdrawn`."""
    known: dict[tuple[str, str], list[str]] = {}
    top: dict[str, int] = {}
    for id_ in sorted(existing):
        family, _, number = id_.rpartition("-")
        if family in NUMBERED and number.isdigit():
            text = REWORDED.get(id_, existing[id_].get("text", ""))
            known.setdefault((family, text), []).append(id_)
            top[family] = max(top.get(family, 0), int(number))
    fresh: list[Requirement] = []
    for req in generated:
        family = req.id.rpartition("-")[0]
        if family not in NUMBERED:
            continue
        ids = known.get((family, req.text))
        if ids:
            req.id = ids.pop(0)
        else:
            fresh.append(req)
    for req in fresh:
        family = req.id.rpartition("-")[0]
        top[family] = top.get(family, 0) + 1
        req.id = f"{family}-{top[family]:0{NUMBERED[family]}d}"
    return generated


def load_existing() -> dict[str, dict]:
    return load_entries(MATRIX)


def merge(generated: list[Requirement], existing: dict[str, dict]) -> list[Requirement]:
    merged: list[Requirement] = []
    seen = set()
    for req in generated:
        seen.add(req.id)
        old = existing.get(req.id)
        if old:
            req.stage = int(old.get("stage", 0))
            req.tests = list(old.get("tests", []))
            req.status = str(old.get("status", "missing"))
            req.notes = str(old.get("notes", ""))
            req.awaits = str(old.get("awaits", ""))
        merged.append(req)
    for id_, old in existing.items():  # hand-added entries survive regeneration
        if id_ not in seen:
            merged.append(requirement_from_entry(old))
    return merged


def statement_section(text: str) -> str | None:
    """The statement's section of ``docs/maintain/conformance.md``: from ``STATEMENT_HEADING`` to the next
    top-level (``## ``) heading; ``None`` when the document has no such section."""
    lines = text.splitlines()
    start = next((i for i, line in enumerate(lines) if line.strip() == STATEMENT_HEADING), None)
    if start is None:
        return None
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
    return "\n".join(lines[start:end])


def listed_ids(section: str, heading: str) -> list[str] | None:
    """The identifiers the bullets under ``heading`` (a ``### `` heading of the statement's
    section) name — the first backticked identifier of every ``- `` line up to the next heading
    —; ``None`` when the heading is missing."""
    lines = section.splitlines()
    start = next((i for i, line in enumerate(lines) if line.strip() == heading), None)
    if start is None:
        return None
    ids: list[str] = []
    for line in lines[start + 1:]:
        if line.startswith("#"):
            break
        if line.lstrip().startswith("- "):
            found = ID_RE.search(line)
            if found:
                ids.append(found.group(1))
    return ids


def listed_awaited(section: str, heading: str) -> list[tuple[str, int]] | None:
    """The ``(name, number of rows)`` of every bullet under ``heading``; ``None`` when the heading is
    missing. A bullet of another form counts as its text with -1 rows, so that the check reports it."""
    lines = section.splitlines()
    start = next((i for i, line in enumerate(lines) if line.strip() == heading), None)
    if start is None:
        return None
    listed: list[tuple[str, int]] = []
    for line in lines[start + 1:]:
        if line.startswith("#"):
            break
        if line.startswith("- "):
            found = AWAITED_RE.match(line)
            listed.append((found.group(1), int(found.group(2))) if found else (line[2:60], -1))
    return listed


def check_awaited(existing: dict[str, dict], section: str) -> list[str]:
    """The statement's lists of the facilities left out and of the known deviations against the rows
    of stages 9 and 10: the same names, each with its number of rows, no row of them ``passing``."""
    problems: list[str] = []
    for heading, stage in ((LEFT_OUT_HEADING, OPTIONAL_STAGE), (DEVIATIONS_HEADING, DEVIATION_STAGE)):
        expected: dict[str, int] = {}
        for id_, e in existing.items():
            if int(e.get("stage", 0)) != stage or e.get("status") == "withdrawn":
                continue
            for name in conditions(str(e.get("awaits", ""))) or [""]:  # a row counts for each thing it awaits
                expected[name] = expected.get(name, 0) + 1
            if e.get("status") == "passing":
                problems.append(f"{id_} is passing at stage {stage}: give it the stage whose gate requires it")
        listed = listed_awaited(section, heading)
        if listed is None:
            problems.append(f"the statement has no list {heading!r} (ADR-021 A.2)")
            continue
        names = [name for name, _ in listed]
        for name in sorted({n for n in names if names.count(n) > 1}):
            problems.append(f"the statement lists {name!r} twice under {heading!r}")
        for name, count in listed:
            if name not in expected:
                problems.append(f"the statement lists {name!r} under {heading!r} but no stage {stage} row awaits it")
            elif count != expected[name]:
                problems.append(f"the statement gives {name!r} {count} row(s) under {heading!r}, the matrix "
                                f"{expected[name]}")
        for name in sorted(set(expected) - set(names)):
            problems.append(f"the statement does not list {name!r} under {heading!r}: {expected[name]} stage "
                            f"{stage} row(s) await it")
        if stage == DEVIATION_STAGE and expected and NOT_FULL_CONFORMANCE not in " ".join(section.split()):
            problems.append(f"the matrix has known deviations: the statement must say that ManyTalk "
                            f"{NOT_FULL_CONFORMANCE!r}")
    return problems


def check_conditions(existing: dict[str, dict]) -> list[str]:
    """A test applies only where every condition of its mark is met. A condition that names something a
    stage-9 row awaits, a facility or a variant of a path, is not met: the row is at stage 9 itself and
    awaits it, whatever else it names."""
    problems: list[str] = []
    live = {id_: e for id_, e in existing.items() if e.get("status") != "withdrawn"}
    left_out = {name for e in live.values() if e.get("stage") == OPTIONAL_STAGE
                for name in conditions(str(e.get("awaits", "")))}
    for id_, e in live.items():
        awaited = conditions(str(e.get("awaits", ""))) if e.get("stage") == OPTIONAL_STAGE else []
        for condition in conditions(str(e.get("applies_to", ""))):
            for name in {condition, condition.partition(": ")[2]} & left_out:
                if name not in awaited:
                    problems.append(f"{id_} applies only with {name!r}, which is left out: it belongs to stage "
                                    f"{OPTIONAL_STAGE} and awaits it")
    return problems


def check_statement(existing: dict[str, dict], text: str) -> list[str]:
    """ADR-021 A.2's check of the staged-conformance statement against the matrix, as amended: the
    section exists; its list of the rows of stages 7 and 8 names exactly the identifiers of every
    row of the stages ``FLAG_STAGES`` — Level 0's, behind the session flag: restricted
    (``--level0``) and broader (``--level0=broad``) —, each ``missing``, ``planned`` or ``passing``
    (``FLAG_ROW_STATUSES``); its lists of the facilities left out and of the known deviations agree
    with the rows of stages 9 and 10 (``check_awaited``); its list of the withdrawn rows names
    exactly the ``withdrawn`` rows; and every row the statement carries (``STATEMENT_ROWS``) is in
    the matrix and named in the section — so a row moving in or out of the statement fails
    ``scripts/check.sh``."""
    section = statement_section(text)
    if section is None:
        return [f"docs/maintain/conformance.md has no section {STATEMENT_HEADING!r} (ADR-021 A.2)"]
    problems: list[str] = []
    flag_rows = {id_ for id_, e in existing.items() if int(e.get("stage", 0)) in FLAG_STAGES}
    withdrawn_rows = {id_ for id_, e in existing.items() if e.get("status") == "withdrawn"}
    flag_what = "stage " + " or ".join(str(stage) for stage in FLAG_STAGES)
    for heading, expected, what in ((FLAG_ROWS_HEADING, flag_rows, flag_what),
                                    (WITHDRAWN_ROWS_HEADING, withdrawn_rows, "withdrawn")):
        listed = listed_ids(section, heading)
        if listed is None:
            problems.append(f"the statement has no list {heading!r} (ADR-021 A.2)")
            continue
        for id_ in sorted(set(listed) - expected):
            problems.append(f"the statement lists {id_} under {heading!r} but the matrix has no such {what} row")
        for id_ in sorted(expected - set(listed)):
            problems.append(f"the statement does not list the {what} row {id_} under {heading!r}")
        for id_ in sorted({i for i in listed if listed.count(i) > 1}):
            problems.append(f"the statement lists {id_} twice under {heading!r}")
        if heading == FLAG_ROWS_HEADING:
            for id_ in listed:
                status = existing.get(id_, {}).get("status")
                if id_ in existing and status not in FLAG_ROW_STATUSES:
                    problems.append(f"the statement lists {id_} as passing behind the flag but the row is {status}")
    problems += check_awaited(existing, section)
    for id_ in STATEMENT_ROWS:
        if id_ not in existing:
            problems.append(f"the statement's row {id_} is missing from the matrix")
        if f"`{id_}`" not in section:
            problems.append(f"the statement's section does not name its row {id_}")
    return problems


def check(generated: list[Requirement], existing: dict[str, dict],
          conformance_text: str | None = None) -> int:
    problems: list[str] = []
    gen_by_id = {r.id: r for r in generated}
    for r in generated:
        old = existing.get(r.id)
        if old is None:
            problems.append(f"missing from matrix: {r.id} ({r.text[:60]}…)")
            continue
        if old.get("text") != r.text:
            problems.append(f"text drift: {r.id}\n    matrix: {old.get('text')}\n    spec:   {r.text}")
        if old.get("source") != r.source:
            problems.append(f"source drift: {r.id} matrix={old.get('source')} spec={r.source}")
        if (old.get("class", ""), old.get("applies_to", "")) != (r.class_, r.applies_to):
            problems.append(f"class drift: {r.id} matrix={old.get('class', '')!r} ({old.get('applies_to', '')}) "
                            f"spec={r.class_!r} ({r.applies_to})")
    for id_, old in existing.items():
        if id_ not in gen_by_id and id_.startswith(GENERATED_PREFIXES) and old.get("status") != "withdrawn":
            problems.append(f"orphan: {id_} is not in the specification and not marked withdrawn")
        status = old.get("status", "missing")
        if status not in STATUSES:
            problems.append(f"bad status {status!r} on {id_}")
        if status in ("planned", "passing", "failing") and not old.get("tests"):
            problems.append(f"{id_} has status {status} but no tests")
        stage = old.get("stage", 0)
        if not isinstance(stage, int) or not 0 <= stage <= DEVIATION_STAGE:
            problems.append(f"{id_} has invalid stage {stage!r}")
        elif status != "withdrawn" and bool(old.get("awaits")) != (stage in AWAITING_STAGES):
            problems.append(f"{id_} has stage {stage} and {'an' if old.get('awaits') else 'no'} awaits field: the "
                            f"rows of stages {OPTIONAL_STAGE} and {DEVIATION_STAGE}, and only they, name what they "
                            f"wait for")
    problems += check_conditions(existing)
    merged = merge(generated, existing)
    if not COVERAGE.exists() or COVERAGE.read_text(encoding="utf-8") != render_coverage(merged):
        problems.append("docs/maintain/coverage.md is stale; run tools/spec_matrix.py")
    if conformance_text is None:
        conformance_text = CONFORMANCE_DOC.read_text(encoding="utf-8") if CONFORMANCE_DOC.exists() else ""
    problems += check_statement(existing, conformance_text)
    for p in problems:
        print(f"spec_matrix: {p}", file=sys.stderr)
    if problems:
        print(f"spec_matrix: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    print(f"spec_matrix: {len(existing)} requirements consistent with the specification")
    return 0


def main(argv: list[str]) -> int:
    if "--help" in argv or "-h" in argv:
        print(__doc__.strip())
        return 0
    existing = load_existing()
    generated = stabilize(generate(), existing)
    if "--check" in argv:
        return check(generated, existing)
    merged = merge(generated, existing)
    MATRIX.parent.mkdir(parents=True, exist_ok=True)
    # LF on every platform: Python's text mode would write CRLF on Windows (ADR-024 B.7).
    MATRIX.write_text(render_matrix(merged), encoding="utf-8", newline="\n")
    COVERAGE.write_text(render_coverage(merged), encoding="utf-8", newline="\n")
    counts = {}
    for r in merged:
        key = r.id.split("-")[0]
        counts[key] = counts.get(key, 0) + 1
    summary = ", ".join(f"{k}: {v}" for k, v in sorted(counts.items()))
    print(f"spec_matrix: wrote {len(merged)} requirements ({summary}) to {MATRIX.relative_to(ROOT)} "
          f"and {COVERAGE.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
