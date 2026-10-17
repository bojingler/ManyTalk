#!/usr/bin/env python3
"""Turn the specification's required tests into the conformance matrix.

Reads ``spec/foundation_specification.md`` and ``spec/companion.md`` and extracts every
normative test bullet into a stable requirement identifier (see ``docs/conformance.md``):

* ``F-34.3-nnn``    Foundation §34.3 "Required interaction tests" bullets, in document order
* ``C-6-nnn``       Companion §6 bullets after "Conformance tests must additionally cover"
* ``X-27.6.10-nn``  Foundation §27.6.10 resource-exhaustion injection table rows
* ``E-33.6-nn``     Foundation §33.6 required executable programming-model examples
* ``R-<section>-nn`` normative examples seeded below, plus any hand-added entries in the matrix

Usage:
    tools/spec_matrix.py            regenerate conformance/matrix.toml (preserving the hand-maintained
                                    fields stage, tests, status, notes) and docs/coverage.md
    tools/spec_matrix.py --check    verify matrix and coverage against the specification; exit 1 on drift

Standard library only (Python 3.11+ for ``tomllib``).
"""

from __future__ import annotations

import re
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FOUNDATION = ROOT / "spec" / "foundation_specification.md"
COMPANION = ROOT / "spec" / "companion.md"
MATRIX = ROOT / "conformance" / "matrix.toml"
COVERAGE = ROOT / "docs" / "coverage.md"

STATUSES = ("missing", "planned", "passing", "failing", "withdrawn")
GENERATED_PREFIXES = ("F-34.3-", "C-6-", "X-27.6.10-", "E-33.6-")

# Normative examples and scenarios that are tests in their own right but are not bullets.
# (id, group, text, regex locating the heading line in the Foundation)
SEEDED = [
    ("R-17.2-01", "normative-examples",
     "Normative example: transactional assignment to an outer lexical variable — each retry restarts "
     "from 0, success leaves 1, final abort leaves 0",
     r"^### 17\.2 "),
    ("R-20.11-01", "normative-examples",
     "Required stale-failure example: a candidate failure of C1 under a recorded C0 summary is "
     "discarded after C0 actually succeeds; no aggregation, parent handler or sibling cancellation",
     r"^## 20\.11 "),
    ("R-20.13.2-01", "normative-examples",
     "Required executable counterexample: transaction order does not override the accepted disjoint "
     "plan; answers = #(#denied #updated) and (storage at: 2) = 99 with all grants accepted before "
     "either callback begins",
     r"^### 20\.13\.2 "),
    ("R-23.7.5-01", "normative-examples",
     "Normative transition example: whole-candidate validation, published x := 4 preserved, suffix "
     "recovered with anotherInput = 20 and no repeated or retracted effect",
     r"^### 23\.7\.5 "),
    ("R-34.3-01", "normative-examples",
     "Required illustrative outcome: transaction-local read-only borrow by A versus an otherwise "
     "authorized ordinary write by B — behaviours 1 to 5",
     r"^### Required illustrative outcome"),
    ("R-4.22.11-01", "normative-examples",
     "Required recursive corpus pattern: TreeBuilder with descendant allocation leases; depth "
     "exhaustion rejected before child acceptance; ordinary partial progress; transactional rollback",
     r"^### 4\.22\.11 "),
    ("R-4.22.12.5-01", "normative-examples",
     "Explicit local fallback pattern when remainingRedelegationDepth = 0, selected before acceptance "
     "of the alternative operation",
     r"^### 4\.22\.12\.5 "),
    ("R-4.23.9-01", "normative-examples",
     "Required partitioned-initialization example with temporary disjoint ranges, including rejection "
     "of an out-of-range access by one callback",
     r"^### 4\.23\.9 "),
    ("R-33.5-01", "normative-examples",
     "Transfer-result construction helper TransferResult build: creates a fresh region, executes "
     "locally under its allocation domain, seals a transfer unit, is forbidden in transactions",
     r"^## 33\.5 "),
]


@dataclass
class Requirement:
    id: str
    group: str
    text: str
    source: str
    stage: int = 0
    tests: list[str] = field(default_factory=list)
    status: str = "missing"
    notes: str = ""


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


def foundation_34_3(lines: list[str]) -> list[Requirement]:
    start, body = section(lines, r"^### 34\.3 ", r"^### 34\.4 ")
    reqs: list[Requirement] = []
    group, in_code, n = "general", False, 0
    for off, line in enumerate(body):
        if line.startswith("```"):
            in_code = not in_code
            continue
        if in_code:
            continue
        heading = re.match(r"^### (.+)$", line)
        if heading and off > 0:
            group = heading.group(1).strip()
            continue
        bullet = re.match(r"^\s*- (.+)$", line)
        if bullet:
            n += 1
            reqs.append(Requirement(f"F-34.3-{n:03d}", group, clean(bullet.group(1)),
                                    rel(FOUNDATION, start + off + 1)))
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
    start, body = section(lines, r"^### 27\.6\.10 ", r"^(---|## |### )")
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
    start, body = section(lines, r"^### 33\.6 ", r"^## 34\. ")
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


def load_existing() -> dict[str, dict]:
    if not MATRIX.exists():
        return {}
    data = tomllib.loads(MATRIX.read_text(encoding="utf-8"))
    return {entry["id"]: entry for entry in data.get("requirement", [])}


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
        merged.append(req)
    for id_, old in existing.items():  # hand-added entries survive regeneration
        if id_ not in seen:
            merged.append(Requirement(id_, str(old.get("group", "manual")), str(old["text"]),
                                      str(old.get("source", "")), int(old.get("stage", 0)),
                                      list(old.get("tests", [])), str(old.get("status", "missing")),
                                      str(old.get("notes", ""))))
    return merged


def toml_str(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def render_matrix(reqs: list[Requirement]) -> str:
    out = [
        "# Generated by tools/spec_matrix.py from spec/. Hand-maintained fields: stage, tests, status, notes.",
        "# Do not edit id, group, text or source by hand; rerun the generator after a specification revision.",
        "# status: missing | planned | passing | failing | withdrawn   stage: 0 = unassigned, 1-9 = spec §34 stage",
        "",
    ]
    for r in reqs:
        out += [
            "[[requirement]]",
            f"id = {toml_str(r.id)}",
            f"group = {toml_str(r.group)}",
            f"text = {toml_str(r.text)}",
            f"source = {toml_str(r.source)}",
            f"stage = {r.stage}",
            "tests = [" + ", ".join(toml_str(t) for t in r.tests) + "]",
            f"status = {toml_str(r.status)}",
        ]
        if r.notes:
            out.append(f"notes = {toml_str(r.notes)}")
        out.append("")
    return "\n".join(out)


def render_coverage(reqs: list[Requirement]) -> str:
    def prefix(r: Requirement) -> str:
        return next((p.rstrip("-") for p in GENERATED_PREFIXES if r.id.startswith(p)), "R")

    sections = [("F-34.3", "Foundation §34.3 required interaction tests"),
                ("C-6", "Companion §6 required tests"),
                ("X-27.6.10", "Foundation §27.6.10 exhaustion injections"),
                ("E-33.6", "Foundation §33.6 executable programming-model examples"),
                ("R", "Normative examples and hand-selected requirements")]
    out = ["# Conformance coverage", "",
           "Generated by `tools/spec_matrix.py` from `conformance/matrix.toml`. Do not edit by hand.", "",
           "| Group | Total | Missing | Planned | Passing | Failing | Withdrawn |", "|---|---|---|---|---|---|---|"]
    for key, title in sections:
        rows = [r for r in reqs if prefix(r) == key]
        counts = {s: sum(1 for r in rows if r.status == s) for s in STATUSES}
        out.append(f"| {title} | {len(rows)} | {counts['missing']} | {counts['planned']} | "
                   f"{counts['passing']} | {counts['failing']} | {counts['withdrawn']} |")
    total = len(reqs)
    passing = sum(1 for r in reqs if r.status == "passing")
    out += ["", f"**{passing} of {total} requirements passing.**", ""]
    for key, title in sections:
        rows = [r for r in reqs if prefix(r) == key]
        if not rows:
            continue
        out += [f"## {title}", "", "| ID | Stage | Status | Group | Requirement | Tests |", "|---|---|---|---|---|---|"]
        for r in rows:
            stage = str(r.stage) if r.stage else "—"
            text = r.text.replace("|", "\\|")
            tests = "<br>".join(f"`{t}`" for t in r.tests) if r.tests else "—"
            out.append(f"| `{r.id}` | {stage} | {r.status} | {r.group} | {text} | {tests} |")
        out.append("")
    return "\n".join(out)


def check(generated: list[Requirement], existing: dict[str, dict]) -> int:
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
    for id_, old in existing.items():
        if id_ not in gen_by_id and id_.startswith(GENERATED_PREFIXES) and old.get("status") != "withdrawn":
            problems.append(f"orphan: {id_} is not in the specification and not marked withdrawn")
        status = old.get("status", "missing")
        if status not in STATUSES:
            problems.append(f"bad status {status!r} on {id_}")
        if status in ("planned", "passing", "failing") and not old.get("tests"):
            problems.append(f"{id_} has status {status} but no tests")
        stage = old.get("stage", 0)
        if not isinstance(stage, int) or not 0 <= stage <= 9:
            problems.append(f"{id_} has invalid stage {stage!r}")
    merged = merge(generated, existing)
    if not COVERAGE.exists() or COVERAGE.read_text(encoding="utf-8") != render_coverage(merged):
        problems.append("docs/coverage.md is stale; run tools/spec_matrix.py")
    for p in problems:
        print(f"spec_matrix: {p}", file=sys.stderr)
    if problems:
        print(f"spec_matrix: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    print(f"spec_matrix: {len(existing)} requirements consistent with the specification")
    return 0


def main(argv: list[str]) -> int:
    generated = generate()
    existing = load_existing()
    if "--check" in argv:
        return check(generated, existing)
    merged = merge(generated, existing)
    MATRIX.parent.mkdir(parents=True, exist_ok=True)
    MATRIX.write_text(render_matrix(merged), encoding="utf-8")
    COVERAGE.write_text(render_coverage(merged), encoding="utf-8")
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
