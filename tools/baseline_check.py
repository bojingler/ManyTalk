#!/usr/bin/env python3
"""Check that the §34.4 baseline is present and measured on the tree being released (ADR-021 E.1,
E.3, E.6, J.1 step 5; D37, question 3; D38; slice WS-D7.2; the warm numbers beside the checks,
slice WS-P2.1, ADR-022 J row 2; the reshuffle beside them, slice WS-P4.1, ADR-026 C.2; the
bodies' durations, D171, slice WS-J5b; the binding arm, the JIT off, and D38's 2.5× for 0.8,
D172, slice WS-J5c; the JIT on from 0.9, D206, and 2.5× for 0.9 too, D208, slice WS-R090). The
release gate's step 5.

The section's contract, which P1.1's pass and P1.3's release-candidate pass of
``crates/mt-conformance/benches/RESULTS.md`` satisfy:

1. **The section** is the *last* level-2 heading whose text contains ``§34.4 baseline``
   (``## The §34.4 baseline, pass 1 (M7.0 base 4ff745d)``, ``## ManyTalk 0.1: the §34.4
   baseline``); it runs to the next level-2 heading.
2. **The commit** it was measured on: one line before the section's first ``###`` heading that
   starts with ``**Commit:**`` and names the commit, its hash in backticks (``**Commit:**
   `4ff745d` (the M7.0 base)``); without such a line, the one hex word of 7 to 40 digits inside
   the heading's parentheses (``(M7.0 base 4ff745d)``). The commit must resolve in the
   repository, be an ancestor of ``HEAD``, and ``git diff <commit>`` against the working tree
   must show no change to ``**/*.rs``, ``**/Cargo.*``, ``corpus/`` or ``web/`` — Markdown
   excluded, since ``RESULTS.md`` itself lies under ``crates/``; otherwise the check says
   **re-measure** and fails (J.1: a baseline measured on another tree is not this release's).
   A release that keeps an earlier baseline by the administrator's decision (0.8.1 and 0.8.2:
   D182, D198; 0.9.0 to 0.9.3: D207, D213, D215, D217; 0.10.1 and 0.10.2: D258, D260;
   0.11.1 to 0.11.3: D275, D280, D286) fails here alone;
   its rerun of the three checks (``--with-benches``, item 7) must hold. The tool knows no
   exception: the gate's reader compares the one failure with the decision.
3. **The categories**: a table whose header's first cell is ``§34.4 category``, one row per
   category of E.1, its first cell beginning (case aside, emphasis stripped) with the category's
   name — ``explicit scheduling overhead``, ``context establishment``, ``ownership checks``,
   ``transaction tracking``, ``speculative bookkeeping``, ``conflict recovery``, ``fallback
   progress``, ``result and failure publication``, ``garbage collection``. A row is empty — a
   failure — when no cell after the first holds more than a dash, or when a cell holds
   ``PENDING``, ``TODO`` or ``TBD``; the ``fallback progress`` row must say ``not applicable``
   (Level 0 is disabled, A.2).
4. **The checks**: a table whose header's first cell is ``check`` with a column ``measured``, with a
   row for each of the two ratified numbers and the owner's target, found by its first cell — ``10
   µs bodies outside a transaction`` (at least 8× on 15 workers, ADR-018 G.5), ``100 µs bodies
   inside one transaction`` (at least 7×, ADR-020 Q.2) and ``10 µs bodies inside one transaction``
   (at least 5×: the owner's target of 8×, M4 parity by D37 question 3, was not reached, and by D38
   the value measured after slice A11.4, 6.04×, is 0.1's check, less the margin the ratified checks
   keep; at least 2.5× in the 0.8 and 0.9 series, item 7) —, the number being the first ``N.NN×`` of its
   ``measured`` cell. Each is reported as a check; a missing row or a number under its criterion
   fails. A column whose header begins with ``warm`` (slice WS-P2.1; ADR-022 J row 2: ``family_costs
   --only scaling --warm``, three operations in one process, the first discarded) is reported beside
   each check, its first ``N.NN×``, and never checked: the criterion stays the cold number's until
   the owner decides (D40, question 4). A column whose header begins with ``reshuffle`` (slice
   WS-P4.1; ADR-026 C.2: the candidate's reshuffle, its layout L1 — the same commit built with ``-C
   metadata=placement-N`` — measured beside the shipped build, L0) is reported the same way, its
   first ``N.NN×``, and never checked (the owner's decision D62, question 3); the ``measured`` cell
   may then hold ``L0 (L1)``, its first ``N.NN×`` the shipped build's, which the criterion binds. A
   section without either column reports the cold numbers alone, as before.
5. **The machine** the checks bind (D39, the owner's decision of 2026-10-28; ADR-022 J row 10,
   slice WS-D8.1): one paragraph before the section's first ``###`` heading that starts with
   ``**Machine:**`` and names the release machine as the bench reads it from ``sysctl`` —
   ``hw.model`` ``Mac16,6``, ``hw.perflevel0.physicalcpu`` ``12`` and
   ``hw.perflevel1.physicalcpu`` ``4``, each key and value in backticks —; a section without one
   fails. The tool reads the same three keys on the machine it runs on (``--this-machine
   MODEL:P:E`` stands in for them): there the checks bind as items 1 to 4 say; on another machine
   — or one whose keys cannot be read — the recorded checks still bind, being the release
   machine's numbers, while the regression rows ``--with-benches`` reruns are reported as data,
   not verdicts, and the step passes with the note "not the release machine (D39)". A machine
   that is no Mac (ADR-024 C.2, item 5, F.1; slice WS-N1.2) is never the release machine: the note
   names it as ``tools/machine.py`` describes it — the owner's Windows machine "AMD Ryzen
   Threadripper PRO 9985WX 64-Cores (Windows): 64 cores, 128 logical processors in 2 processor
   groups of up to 64 …".

6. **The bodies' durations** (from 0.8 on; the administrator's decision D171, slice WS-J5b; §34.4,
   E.3, E.6): G.5's bodies are sized by their duration in the arm being read, no longer by fixed
   iteration counts — L = 50 was "10 µs" as 0.1's interpreter ran it, 5.19 µs after T0 and 0.51 µs
   under the JIT, so the checks' ratios had drifted to other bodies than the checks name. A section
   whose heading opens with ManyTalk 0.8 or later (``## ManyTalk 0.8: …``; a version named later
   in the heading is not read) — or opens with no version, unless it names a milestone's base
   before M10 (``pass 1 (M7.0 base 4ff745d)``) — has, in its checks tables, a column whose header
   begins with ``L`` (the iterations per body chosen) and one, not the first, whose header begins
   with ``body`` (``body, µs``: the body's duration in the run whose ``measured`` number binds, its
   inline loop's ms × 1000 / K); a check whose ``body`` cell holds a number outside its nominal
   duration (10 µs, 100 µs) ± 10 % — every number is guarded, the shipped arm's and any other arm's
   or layout's beside it (``10.04 (9.97)``), every arm being calibrated —, or that records no L or
   no duration, fails, and the report says so plainly; so does a checks table without the columns.
   Every checks table of the section is guarded (a table per arm, in any order); the criteria read
   the last one, as before. Sections before 0.8 are read as before. The bench's rows
   (``--with-benches``) carry the same two columns (``| … | speed-up over the inline loop | L |
   body, µs | … |``) and are guarded alike: on the release machine a row outside its nominal ±
   10 %, or a table without the columns, fails; elsewhere it is reported as data.
7. **The binding arm**, by series (ADR-036 F): the checks bind with the JIT **off** in the 0.8
   series (``MANYTALK_JIT=off``; the administrator's decision D172, slice WS-J5c: with the JIT on
   0.8.0 read G.5 at 7.20×) and with the JIT **on**, as the release ships, from 0.9 on
   (``MANYTALK_JIT=on``; the administrator's decision D206, slice WS-R090: main since WS-J6 meets
   all three with it). Two things are read, each in an arm of its own, and the report names both:

   - *The recorded section*, by the version its heading opens with (read as item 6 reads it; a
     heading without one as from 0.9 on). The criteria read the last checks table (item 4), so such
     a section has one checks table, each ``measured`` cell with the binding arm's number first and
     the other arm's in parentheses (0.8.0's ``10.19× (7.20×)``: the JIT off, then on): the criteria
     read the first ``N.NN×``, and item 6's guard reads every number of the ``body, µs`` cell, both
     arms'. The tool does not tell the arms apart in the table — the column's header stays
     ``measured``, and a number's arm is the convention's, as L1's parenthesis was by D62 —, so the
     section's text names them, and the report says which arm binds.
   - *The bench's rerun*, by the release of the tree it runs on, the workspace version of
     ``--repo``'s ``Cargo.toml`` (without one the section's version): a release may keep an earlier
     baseline (D182), and its rerun binds in its own arm, not in the baseline's. The bench runs in
     that arm (``--with-benches`` below), and its output's header must name it (``- JIT:
     `MANYTALK_JIT=on` …``, the line every spawning bench prints since 0.8): an output naming
     another setting, the default among them, or without the line, is not the binding arm's, a
     failure on the release machine and data elsewhere.

   **D38's check** is at least 5×, but for the series ``D38_BY_SERIES`` names, read by the same two
   versions: at least 2.5× in the 0.8 series — a heading that opens with ManyTalk 0.8 (``##
   ManyTalk 0.8: …``, ``## ManyTalk 0.8.1: …``) or a tree of that version — by D172 as amended,
   D38's own rule: the bench row that ``--with-benches`` reruns read 2.93× with the JIT off (its
   runs 2.85 to 3.08×; the cold doits 3.02×), less D38's margin (about 0.83, 5× under 6.04×), 2.43×,
   rounded to the half: 2.5×; a known limit whose cause ADR-021's and ADR-036's notes record. At
   least 2.5× in the 0.9 series too, read with the JIT on (the administrator's decision D208, slice
   WS-R090; WS-P15 read 3.43×), in the 0.10 series (D242) and in the 0.11 series (D263): 5× stays an
   open target, bound to no release. Every other series, and a heading without a version, keep 5×,
   unless a new decision adds a row.

``--with-benches`` reruns the regression rows: ``cargo build --release -p manytalk`` and
``MANYTALK_JIT=on cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling
--brackets off`` (G.5's program, medians of 3; unbracketed since slice WS-D9.3, the gate's choice —
the brackets of ADR-027 C.2 nearly doubled the step, the kit's finding 7, ADR-028 M row 4d —, the
section's quiet readings before and after it marking a disturbed run as before; the bench in the
arm that binds the tree's release, item 7: ``MANYTALK_JIT=on`` in its environment, on a tree of the
0.8 series ``MANYTALK_JIT=off``, stated so that the header names it, and no other ``MANYTALK_JIT*``
setting of the caller's inherited; nor ``MANYTALK_GC_STRESS``, ``MANYTALK_GC_FROZEN_CODE`` or
``MANYTALK_METHOD_CACHE_SETS``, so that the rerun reads the shipped settings of the collector and of
the method cache), on a quiet machine — total CPU usage (user + sys of the
second sample of ``top -l 2 -n 0 -s 2``; elsewhere as ``tools/machine.py cpu`` reads it, on Windows
every processor group's) below 5 %, the owner's rule, waited for up to ``--quiet-wait`` seconds —
and under the measuring lock: the tool waits while the lock file exists (polling every 2 s), creates
it with its pid inside, and removes it afterwards. The lock file is ``--lock FILE`` or
``$MT_MEASURING_LOCK``; without either no lock is taken. The bench's 15-worker rows give the same
three numbers (window 16 for the two inside a transaction), each reported as a check against its
criterion on the release machine and as data elsewhere (item 5); a run the bench marked (CPU usage
of 5 % or more before or after it) is reported as marked. ``--bench-output FILE`` reads a saved
bench output instead of running it; an output of ``--warm`` has the table "The checks warm" too,
whose 15-worker rows are reported beside the checks, never checked (D40, question 4).

Usage:
    tools/baseline_check.py [RESULTS.md] [--repo DIR] [--with-benches] [--bench-output FILE]
                            [--lock FILE] [--quiet-wait S] [--this-machine MODEL:P:E]

Exit codes: 0 the baseline is present, measured on this tree and every check that binds here
holds; 1 otherwise; 2 a bad argument. Standard library only.
"""

from __future__ import annotations

import argparse
import os
import re
import signal
import subprocess
import sys
import time
from collections.abc import Mapping
from dataclasses import dataclass, field, replace
from pathlib import Path

import machine as machine_facts

ROOT = Path(__file__).resolve().parent.parent
RESULTS = ROOT / "crates" / "mt-conformance" / "benches" / "RESULTS.md"

# ADR-021 E.1's nine categories (§34.4), in E.1's order, as the first cell of their row begins.
CATEGORIES = (
    "explicit scheduling overhead",
    "context establishment",
    "ownership checks",
    "transaction tracking",
    "speculative bookkeeping",
    "conflict recovery",
    "fallback progress",
    "result and failure publication",
    "garbage collection",
)
NOT_APPLICABLE = "fallback progress"
PLACEHOLDERS = re.compile(r"\b(PENDING|TODO|TBD)\b")
DASH_ONLY = re.compile(r"^[\s\-–—−]*$")
SECTION = re.compile(r"^## (?!#).*§34\.4 baseline")
COMMIT_LINE = re.compile(r"^\*\*Commit:?\*\*:?\s*`?([0-9a-fA-F]{7,40})`?(?![0-9a-zA-Z])")
HEX_WORD = re.compile(r"(?<![0-9A-Za-z])[0-9a-f]{7,40}(?![0-9A-Za-z])")
SPEED_UP = re.compile(r"(\d+(?:\.\d+)?)\s*[×x]")
# Where the baseline was measured: a change to these since the commit asks for a re-measure.
MEASURED_PATHS = (":(glob)**/*.rs", ":(glob)**/Cargo.*", ":(glob)corpus/**", ":(glob)web/**",
                  ":(exclude,glob)**/*.md")
BENCH = ("cargo", "bench", "-p", "mt-conformance", "--bench", "family_costs", "--",
         "--runs", "3", "--only", "scaling", "--brackets", "off")
BUILD = ("cargo", "build", "--release", "-p", "manytalk")
QUIET_CPU = 5.0
# Contract item 5 (D39; ADR-022 J row 10): the machine, as the bench reads it from sysctl.
MACHINE_LINE = re.compile(r"^\*\*Machine:?\*\*:?")
MACHINE_KEYS = ("hw.model", "hw.perflevel0.physicalcpu", "hw.perflevel1.physicalcpu")
NOT_THE_RELEASE_MACHINE = "not the release machine (D39)"
# Contract item 6 (D171; slice WS-J5b): a check's body within its nominal duration ± 10 %, bound
# from 0.8 on; contract item 7 (D172; slice WS-J5c) from 0.8 on too, the JIT on from 0.9 (D206).
BODY_TOLERANCE = 0.10
FROM_0_8 = (0, 8)
JIT_ON_FROM = (0, 9)
# The series of a milestone's pass before 0.1 (``MILESTONE_BASE``), before every rule by series.
BEFORE_0_1 = (0, 0)
# The settings the rerun drops besides every ``MANYTALK_JIT*``: the collector's and the method
# cache's (ADR-039 I), which would change what it reads (as ``tools/level0_diff.py``'s runs drop
# them), so that the shipped settings run.
BENCH_DROPPED = ("MANYTALK_GC_STRESS", "MANYTALK_GC_FROZEN_CODE", "MANYTALK_METHOD_CACHE_SETS")
# The JIT line of a bench's header (`support::jit_setting`, every spawning bench since 0.8: ``- JIT:
# `MANYTALK_JIT=on` for every doit that states no `--jit` (ADR-036 F)``), which says which arm ran.
BENCH_JIT_LINE = re.compile(r"^-\s*(JIT:.*\S)")
# The version a section's heading opens with (``## ManyTalk 0.8: …``, ``## ManyTalk 0.8.1: …``),
# never one named later in it (``…, compared with ManyTalk 0.7``).
LEADING_VERSION = re.compile(r"^## ManyTalk (\d+)\.(\d+)(?:\.\d+)*:")
# The release of the tree the bench reruns on: the workspace version, which `manytalk --version`
# prints (ADR-021 G.2).
WORKSPACE_VERSION = re.compile(r'^\[workspace\.package\]\s*$(?:\n(?!\[).*)*?\nversion\s*=\s*"(\d+)\.(\d+)[^"]*"',
                               re.MULTILINE)
# The milestones' bases the sections before 0.1 measured (``pass 1 (M7.0 base 4ff745d)``): those
# before M10 alone, the ones that exist; any other heading without a leading version is guarded.
MILESTONE_BASE = re.compile(r"\bM([0-9])(?:\.\d+)? base\b")
# A number in a cell, not part of a word (``L1``) or of a longer number.
NUMBER = re.compile(r"(?<![A-Za-z0-9_.])(\d+(?:\.\d+)?)(?![0-9A-Za-z])")
L_HEADER = re.compile(r"^l(?![a-z0-9])")


@dataclass(frozen=True)
class Machine:
    """A machine as the benches read it from ``sysctl`` (``MACHINE_KEYS``): its model and the
    core counts of its two performance levels. D39: the regression checks bind the release
    machine, the one the baseline section names."""
    model: str
    performance: int
    efficiency: int

    def describe(self) -> str:
        return f"{self.model}, {self.performance} performance and {self.efficiency} efficiency cores"

    @staticmethod
    def parse(text: str) -> "Machine":
        """``MODEL:P:E`` (``--this-machine``); ``ValueError`` otherwise."""
        model, performance, efficiency = text.rsplit(":", 2)
        if not model:
            raise ValueError("no model")
        return Machine(model, int(performance), int(efficiency))


@dataclass(frozen=True)
class OtherMachine:
    """A machine that is no Mac, as ``tools/machine.py`` describes it (ADR-024 C.2, item 5): never
    the release machine, whose keys are ``sysctl``'s."""
    description: str

    def describe(self) -> str:
        return self.description


@dataclass(frozen=True)
class Check:
    """One of the two ratified numbers or the check of the owner's target row (E.3; D37, question 3;
    D38; by series ``D38_BY_SERIES``)."""
    key: str
    pattern: re.Pattern
    criterion: float
    source: str
    # The bench's row: the body and the operation of `family_costs --only scaling`.
    body: str
    operation: str
    # The body's nominal duration, µs (contract item 6; D171).
    nominal: float

    def label(self) -> str:
        return f"{self.key} (at least {self.criterion:g}× on 15 workers, {self.source})"


def _body(text: str) -> re.Pattern:
    """A first cell naming G.5's bodies, e.g. ``10 µs bodies outside a transaction``; µ and μ
    and ``us`` alike, not preceded by a digit (``100 µs`` is not ``10 µs``)."""
    return re.compile(r"(?<![\d.])" + text)


CHECKS = (
    Check("G.5's 10 µs bodies outside a transaction", _body(r"10 us bodies outside a transaction"),
          8.0, "ADR-018 G.5, ratified", "10 µs", "outside a transaction", 10.0),
    Check("Q.2's 100 µs bodies inside one transaction", _body(r"100 us bodies inside one transaction"),
          7.0, "ADR-020 Q.2, ratified", "100 µs", "inside, window 16", 100.0),
    Check("G.5's 10 µs bodies inside one transaction", _body(r"10 us bodies inside one transaction"),
          5.0, "D38: 6.04× measured after slice A11.4, the owner's 8× not reached",
          "10 µs", "inside, window 16", 10.0),
)
# Contract item 7: the series in which D38's check binds at another criterion than ``CHECKS``' 5×,
# each with its source — the one place that decides it, for a recorded section and for the rerun on
# a tree alike. 0.8 (the administrator's decision D172 (2), 2026-12-06, amended at 20:58: "2.5×, by
# D38's own rule"; slice WS-J5c): the measured value less D38's margin — the bench row that
# `--with-benches` reruns read 2.93× with the JIT off on 0.8.0's candidate, its runs 2.85 to 3.08×
# (the cold doits 3.02×); less the margin D38 kept at 0.1 (about 0.83, 5× under 6.04×), 2.43×,
# rounded to the half: 2.5× —, a known limit whose cause ADR-021's and ADR-036's notes record. 0.9
# (the administrator's decision D208, 2026-12-22; slice WS-R090): the same 2.5×, read with the JIT on
# (D206; WS-P15 read 3.43×), 5× an open target bound to no release. 0.10 (D242, 2026-12-26): as 0.9.
# 0.11 (D263, 2026-12-30): as 0.10.
# A series without a row, and a heading without a version, keep 5×, unless a new decision adds one.
D38_BY_SERIES = {
    (0, 8): (2.5, "D172: 2.5× for 0.8 alone, the bench row's 2.93× less D38's margin (about "
                  "0.83), 2.43×, rounded to the half; a known limit; 5× the target"),
    (0, 9): (2.5, "D208: 2.5× in the 0.9 series as in 0.8, read with the JIT on; a known limit; 5× an "
                  "open target, bound to no release"),
    (0, 10): (2.5, "D242: 2.5× in the 0.10 series as in 0.9, read with the JIT on; a known limit; 5× an "
                   "open target, bound to no release"),
    (0, 11): (2.5, "D263: 2.5× in the 0.11 series as in 0.10, read with the JIT on; a known limit; 5× an "
                   "open target, bound to no release"),
}


@dataclass
class Report:
    lines: list[str] = field(default_factory=list)
    failures: list[str] = field(default_factory=list)
    # Whether the checks bind where the tool runs: the release machine's (contract item 5, D39).
    binding: bool = True

    def ok(self, text: str) -> None:
        self.lines.append(text)

    def fail(self, text: str) -> None:
        self.lines.append(text)
        self.failures.append(text)


# --- Markdown ---------------------------------------------------------------------------------

def normalise(cell: str) -> str:
    """A cell's text for matching: emphasis and code marks dropped, µ and μ as ``u``, spaces
    collapsed, lower case."""
    text = re.sub(r"[*_`]", "", cell).replace("µ", "u").replace("μ", "u")
    return re.sub(r"\s+", " ", text).strip().lower()


def split_row(line: str) -> list[str]:
    """The cells of a Markdown table row (``| a | b |``); an escaped ``\\|`` stays in its cell."""
    body = line.strip()
    if body.startswith("|"):
        body = body[1:]
    if body.endswith("|") and not body.endswith("\\|"):
        body = body[:-1]
    return [cell.replace("\\|", "|").strip() for cell in re.split(r"(?<!\\)\|", body)]


def tables(lines: list[str]) -> list[tuple[list[str], list[list[str]]]]:
    """Every table in ``lines``: its header cells and its rows' cells."""
    found = []
    i = 0
    while i < len(lines):
        line = lines[i].strip()
        if (line.startswith("|") and i + 1 < len(lines)
                and re.match(r"^\|?\s*:?-{3,}", lines[i + 1].strip())):
            header = split_row(line)
            rows = []
            i += 2
            while i < len(lines) and lines[i].strip().startswith("|"):
                rows.append(split_row(lines[i]))
                i += 1
            found.append((header, rows))
        else:
            i += 1
    return found


@dataclass
class Section:
    heading: str
    line: int
    body: list[str]


def outside_fences(lines: list[str]) -> list[bool]:
    """For each line, whether it lies outside a fenced code block (a heading or a table inside
    one — pasted bench output, say — is not the document's)."""
    flags, fence = [], None
    for line in lines:
        stripped = line.lstrip()
        marker = re.match(r"^(`{3,}|~{3,})", stripped)
        if fence is None and marker:
            fence = marker.group(1)[0] * len(marker.group(1))
            flags.append(False)
        elif fence is not None:
            flags.append(False)
            if stripped.startswith(fence) and not stripped[len(fence):].strip():
                fence = None
        else:
            flags.append(True)
    return flags


def find_section(text: str) -> Section | None:
    """The last level-2 section whose heading contains ``§34.4 baseline`` (contract item 1)."""
    lines = text.splitlines()
    outside = outside_fences(lines)
    starts = [i for i, line in enumerate(lines) if outside[i] and SECTION.match(line)]
    if not starts:
        return None
    start = starts[-1]
    end = next((i for i in range(start + 1, len(lines))
                if outside[i] and lines[i].startswith("## ")), len(lines))
    body = [line for line, out in zip(lines[start + 1:end], outside[start + 1:end]) if out]
    return Section(lines[start], start + 1, body)


def section_commit(section: Section) -> tuple[str | None, str]:
    """The commit the section names (contract item 2) and where it was found, or ``None`` and the
    reason."""
    preamble = []
    for line in section.body:
        if line.startswith("###"):
            break
        preamble.append(line)
    named = [m.group(1) for m in (COMMIT_LINE.match(line.strip()) for line in preamble) if m]
    if len(named) > 1:
        return None, f"the section names {len(named)} commits in **Commit:** lines; one is the contract"
    if named:
        return named[0].lower(), "its **Commit:** line"
    words = [w for group in re.findall(r"\(([^()]*)\)", section.heading) for w in HEX_WORD.findall(group)]
    if len(words) == 1:
        return words[0], "its heading"
    if len(words) > 1:
        return None, f"the heading names {len(words)} hex words and there is no **Commit:** line"
    return None, "the section names no commit (a **Commit:** line before its first ###, or a hash in the heading's parentheses)"


def section_machine(section: Section) -> tuple[Machine | None, str]:
    """The machine the section names (contract item 5) — the paragraph before its first ``###``
    heading that starts with ``**Machine:**``, holding each of ``MACHINE_KEYS`` in backticks with
    its value in backticks after it —, or ``None`` and the reason."""
    preamble = []
    for line in section.body:
        if line.startswith("###"):
            break
        preamble.append(line)
    starts = [i for i, line in enumerate(preamble) if MACHINE_LINE.match(line.strip())]
    if not starts:
        return None, ("the section names no machine (a **Machine:** paragraph before its first ###, "
                      "D39; ADR-022 J row 10)")
    if len(starts) > 1:
        return None, f"the section names {len(starts)} machines in **Machine:** paragraphs; one is the contract"
    paragraph = []
    for line in preamble[starts[0]:]:
        if not line.strip():
            break
        paragraph.append(line.strip())
    text = " ".join(paragraph)
    values = {}
    for key in MACHINE_KEYS:
        found = re.search(r"`" + re.escape(key) + r"`\s*`([^`]+)`", text)
        if found is None:
            return None, f"the **Machine:** paragraph names no `{key}` with its value in backticks"
        values[key] = found.group(1).strip()
    try:
        return Machine(values["hw.model"], int(values["hw.perflevel0.physicalcpu"]),
                       int(values["hw.perflevel1.physicalcpu"])), "its **Machine:** paragraph"
    except ValueError:
        return None, "the **Machine:** paragraph's core counts are not integers"


def sysctl(key: str) -> str | None:
    """``sysctl -n key``, or ``None`` where it answers nothing (another system, an older Mac)."""
    try:
        out = subprocess.run(["sysctl", "-n", key], capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.SubprocessError):
        return None
    value = out.stdout.strip()
    return value if out.returncode == 0 and value else None


def this_machine() -> Machine | OtherMachine | None:
    """The machine the tool runs on, read as the benches read it (``MACHINE_KEYS``); on a system
    that is no Mac, as ``tools/machine.py`` describes it (ADR-024 C.2, item 5); ``None`` when a key
    of a Mac, or the other system's facts, cannot be read."""
    if sys.platform != "darwin":
        try:
            return OtherMachine(machine_facts.facts().describe())
        except (OSError, ValueError, AttributeError):
            return None
    values = [sysctl(key) for key in MACHINE_KEYS]
    if any(value is None for value in values):
        return None
    try:
        return Machine(values[0], int(values[1]), int(values[2]))
    except ValueError:
        return None


def check_machine(section: Section, machine: Machine | None, report: Report) -> bool:
    """Contract item 5 (D39): the section names the release machine, compared with ``machine``,
    the one the tool runs on (``None``: unreadable). Answers whether the checks bind here — on the
    release machine, or when the section names none (its failure is reported) —; elsewhere the
    regression rows' rerun is data and the report says "not the release machine (D39)"."""
    recorded, where = section_machine(section)
    if recorded is None:
        report.fail(f"machine: {where}")
        return True
    if machine == recorded:
        report.ok(f"machine: {machine.describe()} (from {where}): the release machine, whose checks bind (D39)")
        return True
    here = "cannot be read (sysctl)" if machine is None else f"is {machine.describe()}"
    report.ok(f"machine: {NOT_THE_RELEASE_MACHINE}: the release machine is {recorded.describe()} (from {where}), "
              f"this machine {here}; a rerun's numbers are data here, not the gate's verdict")
    return False


def check_categories(section: Section, report: Report) -> None:
    """Contract item 3: every category of E.1 has a row that is not empty."""
    table = next((rows for header, rows in tables(section.body)
                  if header and normalise(header[0]) == "§34.4 category"), None)
    if table is None:
        report.fail("categories: no table whose first column is \"§34.4 category\"")
        return
    for category in CATEGORIES:
        row = next((r for r in table if normalise(r[0]).startswith(category)), None)
        if row is None:
            report.fail(f"category {category}: no row")
            continue
        rest = row[1:]
        placeholder = next((c for c in rest if PLACEHOLDERS.search(c)), None)
        if placeholder is not None:
            report.fail(f"category {category}: the row holds a placeholder ({PLACEHOLDERS.search(placeholder).group(1)})")
        elif all(DASH_ONLY.match(c) for c in rest):
            report.fail(f"category {category}: the row is empty")
        elif category == NOT_APPLICABLE:
            if any("not applicable" in c.lower() for c in rest):
                report.ok(f"category {category}: not applicable (Level 0 disabled, ADR-021 A.2), as the row says")
            else:
                report.fail(f"category {category}: the row does not say \"not applicable\" (ADR-021 E.1)")
        else:
            report.ok(f"category {category}: {shorten(' | '.join(c for c in rest if not DASH_ONLY.match(c)))}")


def check_recorded(section: Section, report: Report) -> None:
    """Contract items 4, 6 and 7: the two ratified numbers and the owner's target, as the section's
    last checks table records them, against the criteria that bind the section (D38's by its series,
    ``D38_BY_SERIES``), and from 0.8 on the arm the section is read in and each check's body
    durations in every checks table of the section (D171: a table per arm is guarded whatever its
    order)."""
    checks = checks_for(section)
    found = []
    for header, rows in tables(section.body):
        names = [normalise(h) for h in header]
        if names and names[0] == "check" and "measured" in names:
            found.append((names.index("measured"), warm_column(names), reshuffle_column(names), rows,
                          body_column(names), l_column(names)))
    if not found:
        report.fail("checks: no table whose first column is \"check\" with a column \"measured\"")
        return
    measured_at, warm_at, reshuffle_at, rows, _, _ = found[-1]
    if from_0_8(section):
        arm = binding_arm(section_series(section))
        report.ok(f"checks: the recorded section is read with the JIT {arm} ({arm_source(arm)}): each "
                  f"check's number is the first N.NN× of its measured cell in the last checks table, the "
                  f"JIT-{arm} arm's, the JIT-{'on' if arm == 'off' else 'off'} arm's beside it in "
                  "parentheses (the section's convention; the tool does not tell the arms apart)")
    for check in checks:
        row = next((r for r in rows if check.pattern.search(normalise(r[0]))), None)
        if row is None or measured_at >= len(row):
            report.fail(f"recorded check {check.label()}: no row")
            continue
        match = SPEED_UP.search(row[measured_at])
        if match is None:
            report.fail(f"recorded check {check.label()}: no speed-up in \"{row[measured_at]}\"")
            continue
        beside = warm_beside(row[warm_at] if warm_at is not None and warm_at < len(row) else None,
                             warm_at is not None)
        beside += reshuffle_beside(row[reshuffle_at] if reshuffle_at is not None and reshuffle_at < len(row)
                                   else None, reshuffle_at is not None)
        verdict(report, f"recorded check {check.label()}", float(match.group(1)), check, beside)
    if guards_bodies(section):
        for index, (_, _, _, rows, body_at, l_at) in enumerate(found):
            guard_table(report, rows, body_at, l_at, index, len(found), checks)


def guard_table(report: Report, rows: list[list[str]], body_at: int | None, l_at: int | None,
                index: int, count: int, checks: tuple[Check, ...] = CHECKS) -> None:
    """Contract item 6 over one checks table (``index`` of ``count`` in the section): its columns
    ``L`` and ``body, µs``, and every check's row in it guarded (D171; §34.4, E.3, E.6), each check
    labelled with the criterion that binds the section (``checks``)."""
    which = "the table" if count == 1 else f"checks table {index + 1} of {count}"
    if body_at is None or l_at is None:
        missing = " and ".join(name for name, at in (("\"L\"", l_at), ("\"body, µs\"", body_at)) if at is None)
        report.fail(f"checks: {which} has no column {missing}: from 0.8 on each check records the L "
                    "chosen and its body's measured duration (D171; §34.4, E.3, E.6)")
        return
    for check in checks:
        row = next((r for r in rows if check.pattern.search(normalise(r[0]))), None)
        if row is None:
            if count > 1:
                report.fail(f"recorded check {check.label()}: no row in {which}")
            continue
        where = "" if count == 1 else f" ({which})"
        guard_body(report, f"recorded check {check.label()}{where}", check,
                   row[body_at] if body_at < len(row) else "", row[l_at] if l_at < len(row) else "",
                   binding=True)


def warm_column(names: list[str]) -> int | None:
    """The index of a checks table's warm column — its header begins with ``warm`` (slice
    WS-P2.1; ADR-022 J row 2) — or ``None``."""
    return next((i for i, name in enumerate(names) if name.startswith("warm")), None)


def reshuffle_column(names: list[str]) -> int | None:
    """The index of a checks table's reshuffle column — its header begins with ``reshuffle`` (slice
    WS-P4.1; ADR-026 C.2) — or ``None``."""
    return next((i for i, name in enumerate(names) if name.startswith("reshuffle")), None)


def body_column(names: list[str]) -> int | None:
    """The index of a table's body-duration column — its header, not the first, begins with
    ``body`` (``body, µs``; contract item 6, D171) — or ``None``."""
    return next((i for i, name in enumerate(names) if i > 0 and name.startswith("body")), None)


def l_column(names: list[str]) -> int | None:
    """The index of a table's L column — its header begins with ``L`` followed by no letter or
    digit (``L``, ``L, iterations per body``; contract item 6, D171) — or ``None``."""
    return next((i for i, name in enumerate(names) if i > 0 and L_HEADER.match(name)), None)


def section_series(section: Section) -> tuple[int, int] | None:
    """The series a section is read under (contract items 6 and 7; D171, D172, D206): the version
    its heading opens with (``## ManyTalk 0.8: …``, ``## ManyTalk 0.8.1: …``; a version named later
    in it is not read); ``BEFORE_0_1`` for a heading that opens with no version and names a
    milestone's base before M10 (``pass 1 (M7.0 base 4ff745d)``, the passes before 0.1); ``None``
    for any other heading without a version, every such section being written under the rules in
    force."""
    found = LEADING_VERSION.match(section.heading)
    if found is not None:
        return int(found.group(1)), int(found.group(2))
    return BEFORE_0_1 if MILESTONE_BASE.search(section.heading) is not None else None


def tree_series(repo: Path) -> tuple[int, int] | None:
    """The series of the tree in ``repo``, its ``Cargo.toml``'s workspace version — the release the
    bench's rerun is of (contract item 7) —, or ``None`` where it names none."""
    try:
        found = WORKSPACE_VERSION.search((repo / "Cargo.toml").read_text(encoding="utf-8"))
    except OSError:
        return None
    return (int(found.group(1)), int(found.group(2))) if found is not None else None


def rerun_series(repo: Path, section: Section | None) -> tuple[tuple[int, int] | None, str]:
    """The series whose arm and criteria bind the bench's rerun (contract item 7) and where it was
    read: the tree's, since a release may keep an earlier baseline (D182); without a workspace
    version the section's; without either the rules in force."""
    series = tree_series(repo)
    if series is not None:
        return series, f"Cargo.toml's workspace version, {series[0]}.{series[1]}"
    if section is not None:
        return section_series(section), "the section's heading, Cargo.toml naming no workspace version"
    return None, "the rules in force, neither Cargo.toml nor a section naming a version"


def from_series(series: tuple[int, int] | None, first: tuple[int, int]) -> bool:
    """Whether a rule in force since ``first`` binds ``series`` (``None``: the rules in force)."""
    return series is None or series >= first


def from_0_8(section: Section) -> bool:
    """Whether the section is 0.8's or later, as contract items 6 and 7 read it (D171, D172;
    ``section_series``). Sections before 0.8 are read as before."""
    return from_series(section_series(section), FROM_0_8)


def guards_bodies(section: Section) -> bool:
    """Whether contract item 6 binds the section (D171): from 0.8 on (``from_0_8``); any heading
    that is neither a version before 0.8 nor a milestone's base before M10 is guarded."""
    return from_0_8(section)


def binding_arm(series: tuple[int, int] | None) -> str:
    """The JIT's setting the checks bind with in ``series`` (contract item 7): ``on`` from 0.9 on
    (D206), ``off`` in the 0.8 series (D172) and before it, where nothing compiled."""
    return "on" if from_series(series, JIT_ON_FROM) else "off"


def arm_source(arm: str) -> str:
    """The decision that binds the checks with ``arm``."""
    return "D206, from 0.9 on" if arm == "on" else "D172, the 0.8 series"


def checks_in(series: tuple[int, int] | None) -> tuple[Check, ...]:
    """The checks with the criteria that bind ``series`` (contract items 4 and 7): D38's by
    ``D38_BY_SERIES``, at least 5× elsewhere and without a series."""
    if series not in D38_BY_SERIES:
        return CHECKS
    criterion, source = D38_BY_SERIES[series]
    return CHECKS[:2] + (replace(CHECKS[2], criterion=criterion, source=source),)


def checks_for(section: Section | None) -> tuple[Check, ...]:
    """The checks with the criteria that bind ``section``'s series; ``CHECKS`` without a section."""
    return CHECKS if section is None else checks_in(section_series(section))


def guard_body(report: Report, what: str, check: Check, cell: str, l_cell: str, binding: bool) -> None:
    """Contract item 6 (D171; §34.4, E.3, E.6): the body's recorded durations — every number of
    ``cell``, µs, the shipped arm's and any other arm's or layout's beside it (``10.04 (9.97)``),
    since every arm is calibrated — each within ``check``'s nominal ± 10 %, and an L recorded; a
    failure on the release machine (``binding``), data elsewhere."""
    low, high = check.nominal * (1 - BODY_TOLERANCE), check.nominal * (1 + BODY_TOLERANCE)
    durations, l_found = NUMBER.findall(cell or ""), NUMBER.findall(l_cell or "")
    l_text = f"L = {' and '.join(l_found)}" if l_found else "no L recorded"
    if not durations or not l_found:
        problem = (f"{what}: the body's duration is not recorded (\"{cell}\", {l_text}): from 0.8 on each "
                   f"check's bodies are sized by duration, {check.body} each (D171; §34.4, E.3, E.6)")
        report.fail(problem) if binding else report.ok(problem)
        return
    outside = [float(d) for d in durations if not low <= float(d) <= high]
    if not outside:
        shown = " and ".join(f"{float(d):g}" for d in durations)
        report.ok(f"{what}: each body {shown} µs ({l_text}), within {check.body} ± 10 % (D171)")
        return
    for us in outside:
        problem = (f"{what}: each body took {us:g} µs ({l_text}), outside {check.body} ± 10 % ({low:g} to "
                   f"{high:g} µs): the speed-up is not of the bodies the check names; size the bodies by "
                   "duration in the arm being read and re-measure (D171; §34.4, E.3, E.6)")
        if binding:
            report.fail(problem)
        else:
            report.ok(f"{problem} — data on this machine, {NOT_THE_RELEASE_MACHINE}")


def reshuffle_beside(cell: str | None, has_column: bool) -> str:
    """What a check's line says of its reshuffle: nothing without a reshuffle column, its first
    ``N.NN×`` otherwise — reported, never checked (D62, question 3)."""
    if not has_column:
        return ""
    match = SPEED_UP.search(cell or "")
    if match is None:
        return "; reshuffle: no speed-up recorded"
    return f"; reshuffle {float(match.group(1)):.2f}× beside it (reported, not a criterion: D62 question 3)"


def warm_beside(cell: str | None, has_column: bool) -> str:
    """What a check's line says of its warm number: nothing without a warm column, its first
    ``N.NN×`` otherwise — reported, never checked (D40, question 4)."""
    if not has_column:
        return ""
    match = SPEED_UP.search(cell or "")
    if match is None:
        return "; warm: no speed-up recorded"
    return f"; warm {float(match.group(1)):.2f}× beside it (reported, not a criterion: D40 question 4)"


def verdict(report: Report, what: str, value: float, check: Check, beside: str = "") -> None:
    if value >= check.criterion:
        report.ok(f"{what}: {value:.2f}× passes{beside}")
    else:
        report.fail(f"{what}: {value:.2f}× is under {check.criterion:g}×{beside}")


def shorten(text: str, limit: int = 110) -> str:
    text = re.sub(r"\s+", " ", text)
    return text if len(text) <= limit else text[: limit - 1] + "…"


# --- git ---------------------------------------------------------------------------------------

def git(repo: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)


def check_commit(section: Section, repo: Path, report: Report) -> None:
    """Contract item 2: the commit is an ancestor of HEAD with no change since to what the
    baseline measured."""
    commit, where = section_commit(section)
    if commit is None:
        report.fail(f"commit: {where}")
        return
    if git(repo, "rev-parse", "--is-inside-work-tree").returncode != 0:
        report.fail(f"commit {commit} (from {where}): {repo} is not a git checkout, so the commit cannot be checked")
        return
    resolved = git(repo, "rev-parse", "--verify", "--quiet", f"{commit}^{{commit}}")
    if resolved.returncode != 0:
        report.fail(f"commit {commit} (from {where}) does not resolve in this repository: re-measure")
        return
    full = resolved.stdout.strip()
    if git(repo, "merge-base", "--is-ancestor", full, "HEAD").returncode != 0:
        report.fail(f"commit {commit} (from {where}) is not an ancestor of HEAD: re-measure")
        return
    diff = git(repo, "diff", "--name-only", full, "--", *MEASURED_PATHS)
    if diff.returncode != 0:
        report.fail(f"commit {commit}: git diff failed: {diff.stderr.strip()}")
        return
    changed = [p for p in diff.stdout.splitlines() if p]
    if changed:
        shown = ", ".join(changed[:5]) + (f" and {len(changed) - 5} more" if len(changed) > 5 else "")
        report.fail(f"commit {commit} (from {where}): {len(changed)} file(s) changed since under *.rs, "
                    f"Cargo.*, corpus/ or web/ ({shown}): re-measure")
        return
    report.ok(f"commit {commit} (from {where}): an ancestor of HEAD, nothing measured changed since")


# --- the bench ---------------------------------------------------------------------------------

def parse_bench(text: str, report: Report, binding: bool = True, checks: tuple[Check, ...] = CHECKS,
                arm: str | None = None) -> None:
    """The three checks from ``family_costs --only scaling``'s rows on 15 workers: verdicts on
    the release machine (``binding``); elsewhere data, each number reported beside the release
    machine's criterion and nothing failing (contract item 5; D39). ``checks`` carry the criteria
    that bind the rerun (D38's by the tree's series); with ``arm`` (from 0.8 on, contract item 7)
    the header must name its JIT setting as the binding arm, ``MANYTALK_JIT=on`` or ``off``."""
    if arm is not None:
        check_bench_arm(text, report, binding, arm)
    # Each row with the body and L columns of the last table header before it (contract item 6:
    # the bench's `- doit:` lines interrupt its tables, so a row's header is the last one seen).
    rows = []
    columns: tuple[int | None, int | None] = (None, None)
    for line in text.splitlines():
        if line.startswith("|") and not re.match(r"^\|[-:| ]+\|$", line):
            cells = split_row(line)
            names = [normalise(c) for c in cells]
            if names and names[0] == "body" and "workers" in names:
                columns = (body_column(names), l_column(names))
                continue
            if len(cells) >= 6:
                rows.append((cells, columns))
    for check in checks:
        found = next(((r, c) for r, c in rows if r[0] == check.body and r[1] == "15"
                      and r[2].startswith(check.operation)), None)
        row, (body_at, l_at) = found if found is not None else (None, (None, None))
        what = f"bench check {check.label()}" if binding else f"bench data {check.label()}"
        if row is None:
            missing = f"{what}: the bench printed no row for {check.body} on 15 workers, {check.operation}"
            report.fail(missing) if binding else report.ok(missing)
            continue
        match = SPEED_UP.search(row[5])
        if match is None:
            unparsed = f"{what}: no speed-up in \"{row[5]}\""
            report.fail(unparsed) if binding else report.ok(unparsed)
            continue
        if binding:
            verdict(report, what, float(match.group(1)), check)
        else:
            report.ok(f"{what}: {float(match.group(1)):.2f}× — data on this machine, {NOT_THE_RELEASE_MACHINE}")
        if body_at is None or l_at is None:
            unguarded = (f"{what}: the bench printed no L or body duration (columns \"L\" and \"body, µs\"): "
                         "a bench before slice WS-J5b, its bodies not sized by duration (D171)")
            report.fail(unguarded) if binding else report.ok(unguarded)
        else:
            guard_body(report, what, check, row[body_at] if body_at < len(row) else "",
                       row[l_at] if l_at < len(row) else "", binding)
    parse_bench_warm(text, report, checks)
    for line in text.splitlines():
        if "marked: CPU usage" in line:
            report.ok(f"bench: the bench marked the run (CPU usage of 5 % or more before or after it): {shorten(line.strip('_ '), 160)}")


def check_bench_arm(text: str, report: Report, binding: bool, arm: str) -> None:
    """Contract item 7 over a bench output, from 0.8 on: the JIT line of its header (``- JIT:
    `MANYTALK_JIT=on` …``, ``support::jit_setting``, which every spawning bench prints since 0.8)
    names the binding arm, ``arm`` (``on`` by D206, ``off`` by D172); an output whose line names
    another setting — the other arm, or unset and so the default, which the line leaves to the
    build —, or that has no such line, is a failure on the release machine (``binding``) and data
    elsewhere."""
    rule = f"the checks bind with the JIT {arm}, MANYTALK_JIT={arm} ({arm_source(arm)})"
    found = [m.group(1) for m in (BENCH_JIT_LINE.match(line.strip()) for line in text.splitlines()) if m]
    other = next((line for line in found if f"`MANYTALK_JIT={arm}`" not in line), None)
    if found and other is None:
        report.ok(f"bench check: the binding arm ran, the JIT {arm} ({arm_source(arm)}): {shorten(found[0], 120)}")
        return
    if other is None:
        problem = ("bench check: the bench's header names no JIT setting (no line \"- JIT: …\", which every "
                   f"spawning bench prints since 0.8): {rule}")
    else:
        problem = f"bench check: the bench's header does not name the binding arm: \"{shorten(other, 120)}\"; {rule}"
    if binding:
        report.fail(problem)
    else:
        report.ok(f"{problem} — data on this machine, {NOT_THE_RELEASE_MACHINE}")


def parse_bench_warm(text: str, report: Report, checks: tuple[Check, ...] = CHECKS) -> None:
    """The warm numbers of a ``scaling --warm`` output (its table "The checks warm": a first
    column ``check`` naming each check as ``CHECKS`` does, a column ``workers``, a column whose
    header begins with ``warm``), on 15 workers: reported beside the checks, never checked (D40,
    question 4). An output without the table reports nothing."""
    for header, rows in tables(text.splitlines()):
        names = [normalise(h) for h in header]
        warm_at = warm_column(names)
        if not names or names[0] != "check" or warm_at is None or "workers" not in names:
            continue
        workers_at = names.index("workers")
        for check in checks:
            row = next((r for r in rows if normalise(r[0]) == normalise(check.key)
                        and workers_at < len(r) and r[workers_at] == "15"), None)
            match = SPEED_UP.search(row[warm_at]) if row is not None and warm_at < len(row) else None
            if match is not None:
                report.ok(f"bench warm {check.label()}: {float(match.group(1)):.2f}× (operations 2 and 3 of "
                          "three in one process; reported, not a criterion: D40 question 4)")


def cpu_usage() -> float | None:
    """Total CPU usage, user + sys of the second sample of ``top -l 2 -n 0 -s 2`` (the owner's
    reading); on a system that is no Mac as ``tools/machine.py`` reads it (on Windows every
    processor group's ``GetSystemTimes``, ADR-024 C.2 item 5); ``None`` where nothing usable is
    answered."""
    if sys.platform != "darwin":
        return machine_facts.cpu_usage()
    try:
        out = subprocess.run(["top", "-l", "2", "-n", "0", "-s", "2"], capture_output=True,
                             text=True, timeout=30).stdout
    except (OSError, subprocess.SubprocessError):
        return None
    lines = [line for line in out.splitlines() if "CPU usage" in line]
    if not lines:
        return None
    user = re.search(r"([\d.]+)% user", lines[-1])
    sys_ = re.search(r"([\d.]+)% sys", lines[-1])
    if not (user and sys_):
        return None
    return float(user.group(1)) + float(sys_.group(1))


def take_lock(lock: Path, deadline: float, report: Report) -> bool:
    """Waits while the measuring lock exists (polling every 2 s), then creates it with this
    process's pid inside; ``False`` when the deadline passed first."""
    while time.monotonic() < deadline:
        try:
            fd = os.open(lock, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o644)
        except FileExistsError:
            time.sleep(2)
            continue
        with os.fdopen(fd, "w", newline="\n") as f:
            f.write(f"{os.getpid()}\n")
        report.ok(f"bench: took the measuring lock {lock}")
        return True
    return False


def release_lock(lock: Path) -> None:
    try:
        if lock.read_text().strip() == str(os.getpid()):
            lock.unlink()
    except OSError:
        pass


def bench_environment(arm: str, base: Mapping[str, str] | None = None) -> dict[str, str]:
    """The bench's environment (contract item 7): ``base`` (the process's own by default) less every
    ``MANYTALK_JIT*`` setting and those of ``BENCH_DROPPED``, with ``MANYTALK_JIT`` set to ``arm``,
    the binding arm, whatever the caller's shell holds or the release gate, which unsets the JIT's
    settings at its start, leaves: stated even where it is the shipped default, so that the bench's
    header names it, and the collector and the method cache run their shipped settings."""
    source = os.environ if base is None else base
    environment = {key: value for key, value in source.items()
                   if not key.upper().startswith("MANYTALK_JIT") and key.upper() not in BENCH_DROPPED}
    environment["MANYTALK_JIT"] = arm
    return environment


def run_bench(repo: Path, lock: Path | None, quiet_wait: float, report: Report, arm: str) -> str | None:
    """Rebuilds the release binary and runs the scaling section on a quiet machine under the
    lock, in the binding arm, ``arm`` (``bench_environment``; contract item 7); answers the bench's
    output, or ``None`` when it could not run."""
    deadline = time.monotonic() + quiet_wait
    cpu = None
    while True:
        if lock is not None and lock.exists():
            if time.monotonic() >= deadline:
                report.fail(f"bench: the measuring lock {lock} stayed held for {quiet_wait:g} s")
                return None
            time.sleep(2)
            continue
        cpu = cpu_usage()
        if cpu is not None and cpu < QUIET_CPU:
            break
        if time.monotonic() >= deadline:
            report.fail(f"bench: the machine was not quiet within {quiet_wait:g} s "
                        f"(CPU usage {cpu if cpu is None else f'{cpu:.1f} %'}; the owner's limit is {QUIET_CPU:g} %)")
            return None
    report.ok(f"bench: a quiet machine, CPU usage {cpu:.1f} %")
    if lock is not None and not take_lock(lock, deadline, report):
        report.fail(f"bench: could not take the measuring lock {lock} within {quiet_wait:g} s")
        return None
    try:
        build = subprocess.run(BUILD, cwd=repo, capture_output=True, text=True)
        if build.returncode != 0:
            report.fail(f"bench: {' '.join(BUILD)} failed: {shorten(build.stderr.strip(), 300)}")
            return None
        report.ok(f"bench: the binding arm, the JIT {arm} ({arm_source(arm)}): MANYTALK_JIT={arm} " + " ".join(BENCH)
                  + " (no other MANYTALK_JIT* setting, nor " + ", ".join(BENCH_DROPPED) + ", inherited)")
        bench = subprocess.run(BENCH, cwd=repo, capture_output=True, text=True, env=bench_environment(arm))
        sys.stdout.write(bench.stdout)
        if bench.returncode != 0:
            report.fail(f"bench: the bench failed with exit status {bench.returncode}: {shorten(bench.stderr.strip(), 300)}")
            return None
        return bench.stdout
    finally:
        if lock is not None:
            release_lock(lock)
            report.ok(f"bench: released the measuring lock {lock}")


# --- main --------------------------------------------------------------------------------------

def check(results: Path, repo: Path, *, bench_text: str | None = None,
          read_machine=this_machine) -> Report:
    """Contract items 1 to 7 over ``results`` (and the bench's output when given, against the
    criteria and the arm that bind the tree's release, item 7), the machine the tool runs on read by
    ``read_machine`` (``sysctl`` by default; a test's stand-in). The report's ``binding`` says
    whether the checks bind here (item 5)."""
    report = Report()
    try:
        text = results.read_text(encoding="utf-8")
    except OSError as error:
        report.fail(f"cannot read {results}: {error.strerror}")
        return report
    section = find_section(text)
    binding = True
    if section is None:
        report.fail(f"{results.name} has no level-2 section whose heading names the §34.4 baseline (ADR-021 E.3)")
    else:
        report.ok(f"section: {section.heading} (line {section.line})")
        check_commit(section, repo, report)
        binding = check_machine(section, read_machine(), report)
        check_categories(section, report)
        check_recorded(section, report)
    report.binding = binding
    if bench_text is not None:
        series, where = rerun_series(repo, section)
        arm = binding_arm(series) if from_series(series, FROM_0_8) else None
        if arm is not None:
            report.ok(f"bench check: the rerun is read with the JIT {arm} ({arm_source(arm)}), by {where}")
        parse_bench(bench_text, report, binding, checks_in(series), arm=arm)
    return report


def rerun_arm(results: Path, repo: Path) -> str:
    """The arm ``--with-benches`` runs the bench in: the one ``check`` then asks of its header
    (``rerun_series``; an unreadable ``results`` is ``check``'s to report)."""
    try:
        section = find_section(results.read_text(encoding="utf-8"))
    except OSError:
        section = None
    return binding_arm(rerun_series(repo, section)[0])


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Check that the §34.4 baseline section of RESULTS.md is complete and measured on "
                    "this tree (ADR-021 J.1 step 5, E.1, E.3, E.6).")
    parser.add_argument("results", nargs="?", default=str(RESULTS), help="RESULTS.md (default: the repository's)")
    parser.add_argument("--repo", default=str(ROOT), help="the git checkout whose HEAD is checked (default: this one)")
    parser.add_argument("--with-benches", action="store_true",
                        help="rerun family_costs --only scaling --runs 3 --brackets off on a quiet machine under the "
                             "measuring lock, in the arm that binds the tree's release: MANYTALK_JIT=on from 0.9 on "
                             "(D206), off in the 0.8 series (D172); no other MANYTALK_JIT* setting inherited, nor "
                             + ", ".join(BENCH_DROPPED))
    parser.add_argument("--bench-output", metavar="FILE", help="read a saved bench output instead of running the bench")
    parser.add_argument("--lock", metavar="FILE", default=os.environ.get("MT_MEASURING_LOCK"),
                        help="the measuring lock file (default $MT_MEASURING_LOCK; none when unset)")
    parser.add_argument("--quiet-wait", metavar="S", type=float, default=1800.0,
                        help="how long to wait for the lock and a quiet machine (default 1800 s)")
    parser.add_argument("--this-machine", metavar="MODEL:P:E",
                        help="the machine to compare with the section's **Machine:** paragraph instead of "
                             "the one sysctl reads (hw.model, hw.perflevel0.physicalcpu, "
                             "hw.perflevel1.physicalcpu; tests)")
    args = parser.parse_args(argv)
    repo = Path(args.repo)
    read_machine = this_machine
    if args.this_machine is not None:
        try:
            given = Machine.parse(args.this_machine)
        except ValueError:
            print(f"baseline_check: --this-machine needs MODEL:P:E, not {args.this_machine!r}", file=sys.stderr)
            return 2
        read_machine = lambda: given  # noqa: E731
    bench_text = None
    pre = Report()
    if args.bench_output:
        try:
            bench_text = Path(args.bench_output).read_text(encoding="utf-8")
        except OSError as error:
            print(f"baseline_check: cannot read {args.bench_output}: {error.strerror}", file=sys.stderr)
            return 2
    elif args.with_benches:
        # A TERM (the gate's limit) ends the run through its finally clauses: the lock is released.
        signal.signal(signal.SIGTERM, lambda signum, frame: sys.exit(128 + signum))
        bench_text = run_bench(repo, Path(args.lock) if args.lock else None, args.quiet_wait, pre,
                               rerun_arm(Path(args.results), repo))
    report = check(Path(args.results), repo, bench_text=bench_text, read_machine=read_machine)
    for line in pre.lines + report.lines:
        print(f"baseline_check: {line}")
    failures = pre.failures + report.failures
    if failures:
        remeasure = any("re-measure" in f for f in failures)
        print(f"baseline_check: FAILED: {len(failures)} problem(s)" + ("; re-measure the baseline on this tree" if remeasure else ""))
        return 1
    if not report.binding:
        print(f"baseline_check: the §34.4 baseline is present, measured on this tree, every recorded check holds; "
              f"{NOT_THE_RELEASE_MACHINE}: a rerun's numbers are data, not the gate's verdict")
        return 0
    print("baseline_check: the §34.4 baseline is present, measured on this tree, every check holds")
    return 0


if __name__ == "__main__":
    sys.exit(main())
