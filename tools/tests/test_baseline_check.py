"""Tests for tools/baseline_check.py, the release gate's step 5 (ADR-021 J.1, E.1, E.3, E.6; D37,
question 3; slice WS-D7.2), over fixtures: a ``RESULTS.md`` whose §34.4 baseline section follows
the contract — the last level-2 section naming the baseline, its commit in a ``**Commit:**`` line
or in the heading's parentheses, the category table with every category of E.1 filled and
fallback progress "not applicable", the checks table with the two ratified numbers and the
owner's target, and since slice WS-D8.1 the ``**Machine:**`` paragraph naming the release machine
(D39; ADR-022 J row 10) — in a temporary git repository, where the commit must be an ancestor of
HEAD with no change since to ``*.rs``, ``Cargo.*``, ``corpus/`` or ``web/`` (Markdown excluded);
every way the contract can be broken; the parsing of ``family_costs --only scaling``'s rows for
``--with-benches``, verdicts on the release machine and data on another one, where the step passes
with the note "not the release machine (D39)"; since slice WS-J5b each check's body duration from 0.8
on (D171); since slice WS-J5c the binding arm (D172): D38's 2.5× in the 0.8 series, 5× before, the
bench's header naming the JIT off and the rerun's environment carrying ``MANYTALK_JIT=off``; since
slice WS-R090 the JIT on from 0.9 (D206), a recorded section read in its own series' arm and the
rerun in the tree's; and the tool's category list against ADR-021 E.1's table."""

from __future__ import annotations

import contextlib
import io
import os
import re
import subprocess
import sys
import tempfile
import textwrap
import time
import tomllib
import unittest
from pathlib import Path
from unittest import mock

from helpers import REPO

import baseline_check

CATEGORY_ROWS = {
    "explicit scheduling overhead": "a future 4.1 µs on one worker",
    "context establishment": "`childCreate` 1.7 µs",
    "ownership checks": "`Plain` +1 %",
    "transaction tracking": "an empty transaction 0.98 µs",
    "speculative bookkeeping": "a member 1.50 µs",
    "conflict recovery": "a retry 0.12 µs",
    "fallback progress": "not applicable: Level 0 disabled (A.2)",
    "result and failure publication": "a future's result 2.35 µs",
    "garbage collection": "0.35 ms of pause per MB live",
}

CHECK_ROWS = (
    ("G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5)", "**10.17×**", "at least 8×"),
    ("G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2)", "**7.86×**", "at least 7×"),
    ("**the owner's target**: G.5's 10 µs bodies inside one transaction on 15 workers, M4 parity",
     "**6.04×** (window 16; 0.57× under window 0)", "at least 5×"),
)

# The release machine of the fixtures, and the paragraph naming it (contract item 5; D39), as P1.4's
# section of the repository's RESULTS.md writes it: the first line holds two keys, the third key's
# value continues the paragraph.
RELEASE = baseline_check.Machine("Mac16,6", 12, 4)
MACHINE_LINE = ("**Machine:** `hw.model` `Mac16,6`, `hw.perflevel0.physicalcpu` `12`, `hw.perflevel1.physicalcpu`\n"
                "`4` — the release machine as the benches read it from `sysctl`.")
OTHER = baseline_check.Machine("Mac15,14", 24, 8)


WARM_CELLS = ("10.48× (8 workers: 6.80×)", "8.95×", "5.91×")
# ADR-026 C.2 (slice WS-P4.1): the candidate's reshuffle, its layout L1, beside each check.
RESHUFFLE_CELLS = ("10.02×", "7.91× (window 16)", "6.11×")
# Contract item 6 (D171; slice WS-J5b): each check's L and its body's measured duration, µs, the
# columns `L` and `body, µs` after `measured`; bound from 0.8 on, and in a heading naming no version.
BODY_CELLS = (("977", "10.04"), ("9921", "99.80 (101.20)"), ("977", "9.96"))


def section(heading: str, commit_line: str | None = None, rows: dict[str, str] | None = None,
            checks: tuple = CHECK_ROWS, fallback: str | None = None,
            machine_line: str | None = MACHINE_LINE, warm: tuple[str, ...] | None = None,
            reshuffle: tuple[str, ...] | None = None,
            bodies: tuple[tuple[str, str], ...] | None = BODY_CELLS) -> str:
    """A §34.4 baseline section in the shape of P1.1's (ADR-021 E.3), with P1.4's machine line;
    with ``warm``, its checks table has a warm column after the criterion (slice WS-P2.1's shape),
    one cell a check; with ``reshuffle``, a reshuffle column after it (ADR-026 C.2's shape); with
    ``bodies`` (by default), the columns ``L`` and ``body, µs`` after ``measured`` (D171's shape,
    slice WS-J5b), one pair of cells a check."""
    rows = dict(CATEGORY_ROWS if rows is None else rows)
    if fallback is not None:
        rows["fallback progress"] = fallback
    lines = [heading, "", "The pass's preamble.", ""]
    if commit_line is not None:
        lines += [commit_line, ""]
    if machine_line is not None:
        lines += [machine_line, ""]
    lines += ["### The categories at a glance", "", "| §34.4 category | program | this pass | last recorded |",
              "|---|---|---|---|"]
    for name, measured in rows.items():
        if isinstance(measured, tuple):  # every cell after the first given
            lines.append(f"| {name} | " + " | ".join(measured) + " |")
            continue
        program = "—" if name == "fallback progress" else "`a_bench`"
        lines.append(f"| {name} | {program} | {measured} | — |")
    lines += ["", "### The two ratified numbers and the owner's target", ""]
    header = ["check", "measured"] + ([] if bodies is None else ["L", "body, µs"]) + ["criterion"]
    if warm is not None:
        header.append("warm: operations 2 and 3 of three in one process")
    if reshuffle is not None:
        header.append("reshuffle: the candidate at L1 (`-C metadata=placement-1`)")
    header.append("WS-F4.3 (cf05b81)")
    lines += ["| " + " | ".join(header) + " |", "|---|" + "---:|" * (len(header) - 1)]
    for index, (name, measured, criterion) in enumerate(checks):
        cells = ([name, measured] + ([] if bodies is None else list(bodies[index])) + [criterion]
                 + ([] if warm is None else [warm[index]])
                 + ([] if reshuffle is None else [reshuffle[index]]) + ["1.00×"])
        lines.append("| " + " | ".join(cells) + " |")
    lines.append("")
    return "\n".join(lines)


def results(*sections: str) -> str:
    return "\n".join(["# Bench results", "", "## Method", "", "Quiet machines.", "", *sections,
                      "## Commands", "", "```", "## not a heading inside a fence", "```", ""])


class Repository:
    """A temporary git repository with a crate, a corpus, a web directory and RESULTS.md."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "user.name", "baseline test")
        self.write("Cargo.toml", "[workspace]\n")
        self.write("crates/a/src/lib.rs", "pub fn a() {}\n")
        self.write("crates/a/Cargo.toml", "[package]\nname = \"a\"\n")
        self.write("corpus/K/K.class.st", "Class { #name : #K }\n")
        self.write("corpus/README.md", "the corpus\n")
        self.write("web/app.js", "export {};\n")
        self.write("RESULTS.md", "# Bench results\n")
        self.commit("the measured tree")
        self.measured = self.head()

    def git(self, *args: str) -> str:
        return subprocess.run(["git", "-C", str(self.root), *args], check=True, capture_output=True,
                              text=True).stdout.strip()

    def write(self, rel: str, text: str) -> None:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")

    def commit(self, message: str) -> None:
        self.git("add", "-A")
        self.git("commit", "-q", "-m", message)

    def head(self) -> str:
        return self.git("rev-parse", "HEAD")

    def release(self, version: str) -> None:
        """The tree's workspace version, committed: the release whose rerun the bench is."""
        self.write("Cargo.toml", f"[workspace]\nmembers = []\n\n[workspace.package]\nedition = \"2024\"\n"
                                 f"version = \"{version}\"\n\n[profile.release]\ndebug = false\n")
        self.commit(f"the version {version}")

    def check(self, text: str, machine: baseline_check.Machine | None = RELEASE,
              bench_text: str | None = None) -> baseline_check.Report:
        """The contract over ``text`` as RESULTS.md, the tool running on ``machine`` (the release
        machine by default; ``None``: one whose keys cannot be read)."""
        self.write("RESULTS.md", text)
        return baseline_check.check(self.root / "RESULTS.md", self.root, bench_text=bench_text,
                                    read_machine=lambda: machine)


class BaselineCheckTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.repo = Repository(Path(tmp.name))
        self.short = self.repo.measured[:7]

    def assert_passes(self, report: baseline_check.Report) -> None:
        self.assertEqual(report.failures, [], "\n".join(report.lines))

    def assert_fails(self, report: baseline_check.Report, *fragments: str) -> None:
        self.assertTrue(report.failures, "\n".join(report.lines))
        text = "\n".join(report.failures)
        for fragment in fragments:
            self.assertIn(fragment, text)

    def test_a_complete_section_on_the_measured_tree_passes(self):
        text = results(section("## ManyTalk 0.1: the §34.4 baseline", f"**Commit:** `{self.short}` (the release candidate)"))
        report = self.repo.check(text)
        self.assert_passes(report)
        joined = "\n".join(report.lines)
        self.assertIn("from its **Commit:** line", joined)
        self.assertEqual(sum(1 for line in report.lines if line.startswith("category ")), 9)
        self.assertEqual(sum(1 for line in report.lines if line.startswith("recorded check ")), 3)
        self.assertIn("fallback progress: not applicable", joined)

    def test_the_commit_may_stand_in_the_headings_parentheses(self):
        report = self.repo.check(results(section(f"## The §34.4 baseline, pass 1 (M7.0 base {self.short})")))
        self.assert_passes(report)
        self.assertIn("from its heading", "\n".join(report.lines))

    def test_a_section_without_a_commit_fails(self):
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline"))), "names no commit")
        two = section("## The §34.4 baseline", f"**Commit:** `{self.short}`\n**Commit:** `{self.short}`")
        self.assert_fails(self.repo.check(results(two)), "names 2 commits")

    def test_the_last_section_is_the_one_checked(self):
        old = section("## The §34.4 baseline, pass 1 (M7.0 base 0123456)")
        new = section("## ManyTalk 0.1: the §34.4 baseline", f"**Commit:** `{self.short}`")
        self.assert_passes(self.repo.check(results(old, new)))
        self.assert_fails(self.repo.check(results(new, old)), "does not resolve")

    def test_a_change_to_what_was_measured_asks_for_a_re_measure(self):
        text = results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`"))
        for rel, content in (("crates/a/src/lib.rs", "pub fn a() { }\n"), ("crates/a/Cargo.toml", "[package]\n"),
                             ("Cargo.toml", "[workspace]\nmembers = []\n"), ("corpus/K/K.class.st", "Class { }\n"),
                             ("web/app.js", "export const x = 1;\n")):
            with self.subTest(changed=rel):
                original = (self.repo.root / rel).read_text(encoding="utf-8")
                self.repo.write(rel, content)
                self.repo.commit(f"change {rel}")
                self.assert_fails(self.repo.check(text), "re-measure", rel)
                self.repo.write(rel, original)
                self.repo.commit(f"restore {rel}")
        # Markdown — RESULTS.md itself, the corpus's README — and other files do not count, and a
        # commit restoring the measured content leaves nothing changed.
        self.repo.write("corpus/README.md", "the corpus, documented\n")
        self.repo.write("docs/notes.txt", "notes\n")
        self.repo.commit("documents only")
        self.assert_passes(self.repo.check(text))

    def test_an_uncommitted_change_counts_too(self):
        text = results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`"))
        self.repo.write("crates/a/src/lib.rs", "pub fn changed() {}\n")
        self.assert_fails(self.repo.check(text), "re-measure", "crates/a/src/lib.rs")

    def test_a_commit_off_the_history_of_head_asks_for_a_re_measure(self):
        self.repo.git("checkout", "-q", "-b", "side")
        self.repo.write("docs/side.txt", "side\n")
        self.repo.commit("a side commit")
        side = self.repo.head()[:7]
        self.repo.git("checkout", "-q", "main")
        report = self.repo.check(results(section("## The §34.4 baseline", f"**Commit:** `{side}`")))
        self.assert_fails(report, "not an ancestor of HEAD", "re-measure")

    def test_every_category_needs_a_row_that_is_not_empty(self):
        for name in baseline_check.CATEGORIES:
            with self.subTest(missing=name):
                rows = {k: v for k, v in CATEGORY_ROWS.items() if k != name}
                text = results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`", rows=rows))
                self.assert_fails(self.repo.check(text), f"category {name}: no row")
        for empty in (("—", "—", "—"), ("", " ", "-"), ("–", "−", "")):
            with self.subTest(empty=empty):
                rows = dict(CATEGORY_ROWS, **{"garbage collection": empty})
                text = results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`", rows=rows))
                report = self.repo.check(text)
                self.assertIn("category garbage collection: the row is empty", report.failures)
        for placeholder in ("PENDING", "TODO", "TBD"):
            with self.subTest(placeholder=placeholder):
                rows = dict(CATEGORY_ROWS, **{"ownership checks": f"{placeholder}: measured later"})
                text = results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`", rows=rows))
                self.assert_fails(self.repo.check(text), f"ownership checks: the row holds a placeholder ({placeholder})")

    def test_fallback_progress_says_not_applicable(self):
        text = results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`", fallback="0.1 µs"))
        self.assert_fails(self.repo.check(text), "fallback progress: the row does not say")

    def test_a_category_may_carry_e1s_whole_name(self):
        rows = {("transaction tracking: rollback coverage of owner-only storage; conflict detection on shared storage (§3.4.1)"
                 if k == "transaction tracking" else f"**{k}**" if k == "garbage collection" else k): v
                for k, v in CATEGORY_ROWS.items()}
        self.assert_passes(self.repo.check(results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`", rows=rows))))

    def test_the_checks_hold_their_criteria(self):
        commit = f"**Commit:** `{self.short}`"
        under = (CHECK_ROWS[0], ("G.5's 100 µs bodies inside one transaction on 15 workers", "6.90×", "at least 7×"), CHECK_ROWS[2])
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", commit, checks=under))),
                          "Q.2's 100 µs bodies inside one transaction", "6.90× is under 7×")
        target = (CHECK_ROWS[0], CHECK_ROWS[1], ("the owner's target: G.5's 10 µs bodies inside one transaction", "**1.79×**", "at least 5×"))
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", commit, checks=target))),
                          "G.5's 10 µs bodies inside one transaction", "1.79× is under 5×")
        # D38's check: 5× passes, just under it fails (in the 0.8 to 0.11 series 2.5×, D172, D208, D242, D263: below).
        at = (CHECK_ROWS[0], CHECK_ROWS[1], ("the owner's target: G.5's 10 µs bodies inside one transaction", "5.00×", "at least 5×"))
        self.assert_passes(self.repo.check(results(section("## The §34.4 baseline", commit, checks=at))))
        under_d38 = (CHECK_ROWS[0], CHECK_ROWS[1], ("the owner's target: G.5's 10 µs bodies inside one transaction", "4.95×", "at least 5×"))
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", commit, checks=under_d38))),
                          "G.5's 10 µs bodies inside one transaction", "4.95× is under 5×")
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", commit, checks=CHECK_ROWS[1:]))),
                          "G.5's 10 µs bodies outside a transaction", "no row")
        # The micro sign and the Greek mu alike; 100 µs is never 10 µs.
        greek = tuple((n.replace("µ", "μ"), m, c) for n, m, c in CHECK_ROWS)
        self.assert_passes(self.repo.check(results(section("## The §34.4 baseline", commit, checks=greek))))

    def test_a_section_without_warm_columns_reports_the_cold_numbers_alone(self):
        report = self.repo.check(results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`")))
        self.assert_passes(report)
        recorded = [line for line in report.lines if line.startswith("recorded check ")]
        self.assertEqual(len(recorded), 6)  # each check's verdict and its body's guard (D171)
        self.assertFalse(any("warm" in line for line in recorded), recorded)

    def test_a_section_with_warm_columns_reports_them_beside_the_cold_checks(self):
        commit = f"**Commit:** `{self.short}`"
        report = self.repo.check(results(section("## The §34.4 baseline", commit, warm=WARM_CELLS)))
        self.assert_passes(report)
        joined = "\n".join(report.lines)
        self.assertIn("ADR-018 G.5, ratified): 10.17× passes; warm 10.48× beside it (reported, not a criterion: "
                      "D40 question 4)", joined)
        self.assertIn("ADR-020 Q.2, ratified): 7.86× passes; warm 8.95× beside it", joined)
        self.assertIn("6.04× passes; warm 5.91× beside it", joined)
        # The criterion stays the cold number's: a cold number under it fails whatever the warm one.
        under = (CHECK_ROWS[0], CHECK_ROWS[1], ("the owner's target: G.5's 10 µs bodies inside one transaction", "4.80×", "at least 5×"))
        report = self.repo.check(results(section("## The §34.4 baseline", commit, checks=under, warm=WARM_CELLS)))
        self.assert_fails(report, "4.80× is under 5×; warm 5.91× beside it")
        self.assertEqual(len(report.failures), 1, report.failures)
        # A warm number under the criterion fails nothing; a warm cell without a number says so.
        low = ("10.48×", "6.10×", "—")
        report = self.repo.check(results(section("## The §34.4 baseline", commit, warm=low)))
        self.assert_passes(report)
        joined = "\n".join(report.lines)
        self.assertIn("7.86× passes; warm 6.10× beside it", joined)
        self.assertIn("6.04× passes; warm: no speed-up recorded", joined)

    def test_a_reshuffle_column_is_reported_beside_each_check_and_never_checked(self):
        # ADR-026 C.2, the owner's decision D62 (question 3): the candidate's reshuffle (L1) beside
        # the shipped build's number (L0), the measured cell written `L0 (L1)`.
        commit = f"**Commit:** `{self.short}`"
        l0_l1 = (("G.5's 10 µs bodies outside a transaction", "10.17× (10.02×)", "at least 8×"),
                 ("Q.2's 100 µs bodies inside one transaction", "7.86× (7.91×)", "at least 7×"),
                 ("the owner's target: G.5's 10 µs bodies inside one transaction", "6.04× (6.11×)", "at least 5×"))
        report = self.repo.check(results(section("## The §34.4 baseline", commit, checks=l0_l1,
                                                 reshuffle=RESHUFFLE_CELLS)))
        self.assert_passes(report)
        joined = "\n".join(report.lines)
        self.assertIn("ADR-018 G.5, ratified): 10.17× passes; reshuffle 10.02× beside it (reported, not a "
                      "criterion: D62 question 3)", joined)
        self.assertIn("7.86× passes; reshuffle 7.91× beside it", joined)
        self.assertIn("6.04× passes; reshuffle 6.11× beside it", joined)
        # The criterion binds the shipped build (L0): a reshuffle under it fails nothing, an L0 under
        # it fails whatever the reshuffle.
        low = ("7.10×", "6.20×", "—")
        report = self.repo.check(results(section("## The §34.4 baseline", commit, reshuffle=low)))
        self.assert_passes(report)
        self.assertIn("6.04× passes; reshuffle: no speed-up recorded", "\n".join(report.lines))
        under = l0_l1[:2] + (("the owner's target: G.5's 10 µs bodies inside one transaction", "4.80× (5.30×)",
                              "at least 5×"),)
        report = self.repo.check(results(section("## The §34.4 baseline", commit, checks=under,
                                                 reshuffle=RESHUFFLE_CELLS)))
        self.assert_fails(report, "4.80× is under 5×; reshuffle 6.11× beside it")
        self.assertEqual(len(report.failures), 1, report.failures)
        # Beside the warm column: both reported, in that order.
        report = self.repo.check(results(section("## The §34.4 baseline", commit, warm=WARM_CELLS,
                                                 reshuffle=RESHUFFLE_CELLS)))
        self.assert_passes(report)
        self.assertIn("10.17× passes; warm 10.48× beside it (reported, not a criterion: D40 question 4); reshuffle "
                      "10.02× beside it", "\n".join(report.lines))

    def test_from_0_8_each_check_records_its_bodys_duration_within_ten_percent(self):
        # Contract item 6 (the administrator's decision D171, slice WS-J5b; §34.4, E.3, E.6): the
        # first hold on 0.8's candidate read G.5's "10 µs" bodies at 0.51 µs under the JIT and 5.19
        # µs without it, L fixed at 50: the ratios were of other bodies than the checks name.
        commit = f"**Commit:** `{self.short}`"
        heading = f"## ManyTalk 0.8: the §34.4 baseline (release candidate {self.short})"
        report = self.repo.check(results(section(heading, commit)))
        self.assert_passes(report)
        joined = "\n".join(report.lines)
        self.assertIn("recorded check G.5's 10 µs bodies outside a transaction (at least 8× on 15 workers, ADR-018 "
                      "G.5, ratified): each body 10.04 µs (L = 977), within 10 µs ± 10 % (D171)", joined)
        # Every number of the cell is guarded: a second arm or layout in parentheses too.
        self.assertIn("each body 99.8 and 101.2 µs (L = 9921), within 100 µs ± 10 %", joined)
        drifted = (("50", "5.19"), ("500", "50.2"), ("50", "0.51"))
        report = self.repo.check(results(section(heading, commit, bodies=drifted)))
        self.assert_fails(report, "recorded check G.5's 10 µs bodies outside a transaction (at least 8× on 15 "
                          "workers, ADR-018 G.5, ratified): each body took 5.19 µs (L = 50), outside 10 µs ± 10 % "
                          "(9 to 11 µs): the speed-up is not of the bodies the check names",
                          "each body took 50.2 µs (L = 500), outside 100 µs ± 10 % (90 to 110 µs)",
                          "each body took 0.51 µs (L = 50)")
        self.assertEqual(len(report.failures), 3, report.failures)
        # The bounds are inclusive: 9 and 11 µs pass, 8.9 and 11.1 fail; every number of the cell is
        # guarded, whichever arm comes first (every arm is calibrated), not words like `L1`.
        for cell, passes in (("9", True), ("11.0", True), ("8.9", False), ("11.1", False), ("10.20 (5.19)", False),
                             ("9.95 (0.51)", False), ("0.51 (9.95)", False), ("10.20 (9.80)", True),
                             ("10.20 (L1: 9.80)", True), ("10.20 µs; 9.80 µs", True)):
            with self.subTest(cell=cell):
                report = self.repo.check(results(section(heading, commit, bodies=((("977", cell),) + BODY_CELLS[1:]))))
                self.assertEqual(report.failures == [], passes, "\n".join(report.lines))
        # Nothing recorded fails, plainly: a cell without a number, no L, no columns at all.
        report = self.repo.check(results(section(heading, commit, bodies=(("977", "—"),) + BODY_CELLS[1:])))
        self.assert_fails(report, "the body's duration is not recorded (\"—\", L = 977)")
        report = self.repo.check(results(section(heading, commit, bodies=(("", "10.04"),) + BODY_CELLS[1:])))
        self.assert_fails(report, "the body's duration is not recorded (\"10.04\", no L recorded)")
        report = self.repo.check(results(section(heading, commit, bodies=None)))
        self.assert_fails(report, "checks: the table has no column \"L\" and \"body, µs\": from 0.8 on each check "
                          "records the L chosen and its body's measured duration (D171")
        # A later version binds too.
        report = self.repo.check(results(section("## ManyTalk 0.10: the §34.4 baseline", commit, bodies=drifted)))
        self.assert_fails(report, "each body took 5.19 µs")
        # The off arm's cell first: the shipped arm's drifted body behind it fails all the same.
        report = self.repo.check(results(section(heading, commit, bodies=(("96 (977)", "9.95 (0.51)"),) + BODY_CELLS[1:])))
        self.assert_fails(report, "each body took 0.51 µs (L = 96 and 977), outside 10 µs ± 10 %")
        self.assertEqual(len(report.failures), 1, report.failures)

    def test_from_0_8_every_checks_table_is_guarded(self):
        # A table per arm (D171): each is guarded whatever its order, the criteria reading the last.
        commit = f"**Commit:** `{self.short}`"
        heading = f"## ManyTalk 0.8: the §34.4 baseline (release candidate {self.short})"
        drifted = (("50", "0.51"), ("500", "5.0"), ("50", "0.51"))

        def two(first: tuple, second: tuple) -> str:
            text = section(heading, commit, bodies=first)
            table = section(heading, commit, bodies=second).split("### The two ratified numbers and the owner's target")[1]
            return text + "\n### The checks, the other arm" + table

        for first, second in ((drifted, BODY_CELLS), (BODY_CELLS, drifted)):
            with self.subTest(first=first):
                report = self.repo.check(results(two(first, second)))
                self.assert_fails(report, "each body took 0.51 µs (L = 50)", "each body took 5 µs (L = 500)")
                which = "checks table 1 of 2" if first is drifted else "checks table 2 of 2"
                self.assertTrue(all(which in f for f in report.failures), report.failures)
                self.assertEqual(len(report.failures), 3, report.failures)
        report = self.repo.check(results(two(BODY_CELLS, BODY_CELLS)))
        self.assert_passes(report)
        self.assertEqual(sum(1 for line in report.lines if "within" in line and "(checks table" in line), 6)
        # A table without the columns fails even when the other has them.
        report = self.repo.check(results(two(None, BODY_CELLS)))
        self.assert_fails(report, "checks: checks table 1 of 2 has no column \"L\" and \"body, µs\"")

    def test_sections_before_0_8_are_read_as_before(self):
        # Contract item 6 binds from 0.8 on: an earlier version's section, or a milestone's pass,
        # passes without the columns and is not guarded where it has them.
        commit = f"**Commit:** `{self.short}`"
        drifted = (("50", "5.19"), ("500", "50.2"), ("50", "0.51"))
        for heading in ("## ManyTalk 0.7: the §34.4 baseline (release candidate 88b60ca9)",
                        "## ManyTalk 0.2: the §34.4 baseline, pass 1 on the M8.0 base",
                        f"## The §34.4 baseline, pass 1 (M7.0 base {self.short})"):
            for bodies in (None, drifted):
                with self.subTest(heading=heading, bodies=bodies):
                    report = self.repo.check(results(section(heading, commit, bodies=bodies)))
                    self.assert_passes(report)
                    self.assertFalse(any("each body" in line for line in report.lines), report.lines)
        guarded = {"## ManyTalk 0.8: the §34.4 baseline (release candidate 3449b5df)": True,
                   "## ManyTalk 0.8.1: the §34.4 baseline": True,
                   "## ManyTalk 1.0: the §34.4 baseline": True,
                   "## The §34.4 baseline": True,
                   # Only the leading "ManyTalk X.Y:" is read, never a version named later.
                   "## The §34.4 baseline, compared with ManyTalk 0.7 (abc1234)": True,
                   "## Release 0.8: the §34.4 baseline, ManyTalk 0.7's method": True,
                   # Only the milestones' bases before M10 (the passes that exist) are left alone.
                   "## The §34.4 baseline, pass 1 (M10.0 base abc1234)": True,
                   "## ManyTalk 0.7: the §34.4 baseline (release candidate 88b60ca9)": False,
                   "## ManyTalk 0.2: the §34.4 baseline, pass 1 on the M8.0 base (9e0b819)": False,
                   "## The §34.4 baseline, pass 1 (M7.0 base 4ff745d)": False}
        for heading, expected in guarded.items():
            with self.subTest(heading=heading):
                self.assertEqual(baseline_check.guards_bodies(baseline_check.Section(heading, 1, [])), expected)

    def test_in_the_0_8_to_0_11_series_d38s_check_is_2_5x(self):
        # Contract item 7 (the administrator's decision D172 (2), amended "2.5×, by D38's own rule"; slice
        # WS-J5c): in the 0.8 series D38's row binds at 2.5×, the bench row's 2.93× with the JIT off less
        # D38's margin (about 0.83), 2.43×, rounded to the half; in the 0.9 series at 2.5× too (D208; slice
        # WS-R090), in the 0.10 series (D242) and in the 0.11 series (D263); in a series
        # without a row of its own and in a heading without a version at 5×, until a
        # new decision says otherwise.
        commit = f"**Commit:** `{self.short}`"
        d38 = lambda measured: (CHECK_ROWS[0], CHECK_ROWS[1],  # noqa: E731
                                ("the owner's target: G.5's 10 µs bodies inside one transaction", measured, "at least 2.5×"))
        later = f"## ManyTalk 0.8: the §34.4 baseline (release candidate {self.short})"
        before = "## ManyTalk 0.7: the §34.4 baseline (release candidate 88b60ca9)"
        report = self.repo.check(results(section(later, commit, checks=d38("**2.60×** (3.27×)"))))
        self.assert_passes(report)
        self.assertIn("recorded check G.5's 10 µs bodies inside one transaction (at least 2.5× on 15 workers, D172: "
                      "2.5× for 0.8 alone, the bench row's 2.93× less D38's margin (about 0.83), 2.43×, rounded to "
                      "the half; a known limit; 5× the target): 2.60× passes", report.lines)
        report = self.repo.check(results(section(before, commit, checks=d38("**2.60×**"))))
        self.assert_fails(report, "recorded check G.5's 10 µs bodies inside one transaction (at least 5× on 15 workers, "
                          "D38: 6.04× measured after slice A11.4, the owner's 8× not reached): 2.60× is under 5×")
        self.assertEqual(len(report.failures), 1, report.failures)
        # The four series alone: 0.8.1, 0.9, 0.9.1, 0.10, 0.10.1, 0.11 and 0.11.1 bind at 2.5×; 0.12, 1.0 and a
        # heading without a version at 5×.
        for heading, passes in (("## ManyTalk 0.8.1: the §34.4 baseline", True),
                                ("## ManyTalk 0.9: the §34.4 baseline (release candidate abc1234)", True),
                                ("## ManyTalk 0.9.1: the §34.4 baseline", True),
                                ("## ManyTalk 0.10: the §34.4 baseline (release candidate abc1234)", True),
                                ("## ManyTalk 0.10.1: the §34.4 baseline", True),
                                ("## ManyTalk 0.11: the §34.4 baseline", True),
                                ("## ManyTalk 0.11.1: the §34.4 baseline", True),
                                ("## ManyTalk 0.12: the §34.4 baseline", False),
                                ("## ManyTalk 1.0: the §34.4 baseline", False),
                                ("## The §34.4 baseline", False)):
            with self.subTest(heading=heading):
                report = self.repo.check(results(section(heading, commit, checks=d38("2.60×"))))
                self.assertEqual(report.failures == [], passes, "\n".join(report.lines))
                if not passes:
                    self.assert_fails(report, "2.60× is under 5×")
                    self.assertEqual(len(report.failures), 1, report.failures)
        # The bounds: 2.50× passes, 2.45× fails; the other two criteria stay 8× and 7×.
        self.assert_passes(self.repo.check(results(section(later, commit, checks=d38("2.50×")))))
        self.assert_fails(self.repo.check(results(section(later, commit, checks=d38("2.45×")))), "2.45× is under 2.5×")
        criteria = lambda heading: [c.criterion for c in baseline_check.checks_for(  # noqa: E731
            baseline_check.Section(heading, 1, []))]
        self.assertEqual(criteria(later), [8.0, 7.0, 2.5])
        self.assertEqual(criteria(before), [8.0, 7.0, 5.0])
        self.assertEqual(criteria("## ManyTalk 0.9: the §34.4 baseline"), [8.0, 7.0, 2.5])
        self.assertEqual(criteria("## ManyTalk 0.10: the §34.4 baseline"), [8.0, 7.0, 2.5])
        self.assertEqual(criteria("## ManyTalk 0.11: the §34.4 baseline"), [8.0, 7.0, 2.5])
        self.assertEqual(criteria("## ManyTalk 0.12: the §34.4 baseline"), [8.0, 7.0, 5.0])
        self.assertIn("recorded check G.5's 10 µs bodies inside one transaction (at least 2.5× on 15 workers, D208: "
                      "2.5× in the 0.9 series as in 0.8, read with the JIT on; a known limit; 5× an open target, "
                      "bound to no release): 2.60× passes",
                      self.repo.check(results(section("## ManyTalk 0.9: the §34.4 baseline", commit,
                                                      checks=d38("2.60×")))).lines)
        self.assertEqual(criteria("## The §34.4 baseline"), [8.0, 7.0, 5.0])
        self.assertEqual(baseline_check.checks_for(None), baseline_check.CHECKS)
        # Where neither the tree nor a rule says otherwise the bench's row binds at the section's
        # criterion too: 2.60× passes a 0.8 section's rerun.
        bench = BENCH_OUTPUT.replace("| 573.0 | 1.79× |", "| 395.0 | 2.60× |")
        report = self.repo.check(results(section(later, commit)), bench_text=bench)
        self.assert_passes(report)
        self.assertIn("2.60× passes", "\n".join(line for line in report.lines if line.startswith("bench check G.5's 10 µs "
                                                                                                "bodies inside")))
        self.assert_fails(self.repo.check(results(section(before, commit)), bench_text=bench),
                          "bench check G.5's 10 µs bodies inside one transaction", "2.60× is under 5×")

    def test_the_report_says_which_arm_the_recorded_section_is_read_in(self):
        # Contract item 7: a 0.8 section's first number is the JIT-off arm's (D172), one of 0.9 on,
        # or without a version, the JIT-on arm's (D206); before 0.8 the report says nothing of it.
        commit = f"**Commit:** `{self.short}`"
        said = lambda heading: [line for line in self.repo.check(results(section(heading, commit))).lines  # noqa: E731
                                if line.startswith("checks: the recorded section is read with")]
        for heading in (f"## ManyTalk 0.8: the §34.4 baseline (release candidate {self.short})",
                        "## ManyTalk 0.8.1: the §34.4 baseline"):
            with self.subTest(off=heading):
                self.assertEqual(said(heading), [
                    "checks: the recorded section is read with the JIT off (D172, the 0.8 series): each check's "
                    "number is the first N.NN× of its measured cell in the last checks table, the JIT-off arm's, the "
                    "JIT-on arm's beside it in parentheses (the section's convention; the tool does not tell the "
                    "arms apart)"])
        for heading in ("## ManyTalk 0.9: the §34.4 baseline", "## ManyTalk 0.10: the §34.4 baseline",
                        "## ManyTalk 1.0: the §34.4 baseline", "## The §34.4 baseline"):
            with self.subTest(on=heading):
                lines = said(heading)
                self.assertEqual(len(lines), 1, lines)
                self.assertIn("read with the JIT on (D206, from 0.9 on): each check's number is the first N.NN× of its "
                              "measured cell in the last checks table, the JIT-on arm's, the JIT-off arm's beside it",
                              lines[0])
        for heading in ("## ManyTalk 0.7: the §34.4 baseline (release candidate 88b60ca9)",
                        f"## The §34.4 baseline, pass 1 (M7.0 base {self.short})"):
            with self.subTest(neither=heading):
                self.assertEqual(said(heading), [])

    def test_from_0_8_the_benchs_header_names_the_binding_arm(self):
        # Contract item 7: every spawning bench since 0.8 names its JIT setting in its header
        # (`support::jit_setting`); from 0.8 on a rerun's rows bind only when it names the arm that
        # binds the release, `MANYTALK_JIT=off` in the 0.8 series (D172), `MANYTALK_JIT=on` from 0.9 on
        # (D206): the other, the default, or no line, fails on the release machine and is data
        # elsewhere; before 0.8 nothing is said.
        commit = f"**Commit:** `{self.short}`"
        passing = BENCH_OUTPUT.replace("| 573.0 | 1.79× |", "| 195.0 | 5.27× |")
        self.assertIn("- " + JIT_OFF_LINE + "\n", passing)
        texts = {"off": passing, "on": passing.replace(JIT_OFF_LINE, JIT_ON_LINE),
                 "default": passing.replace(JIT_OFF_LINE, JIT_DEFAULT_LINE),
                 "missing": passing.replace("- " + JIT_OFF_LINE + "\n", "")}
        for version, arm, source in (("0.8", "off", "D172, the 0.8 series"), ("0.9", "on", "D206, from 0.9 on"),
                                     ("1.0", "on", "D206, from 0.9 on")):
            recorded = results(section(f"## ManyTalk {version}: the §34.4 baseline (release candidate {self.short})", commit))
            with self.subTest(version=version):
                report = self.repo.check(recorded, bench_text=texts[arm])
                self.assert_passes(report)
                line = JIT_ON_LINE if arm == "on" else JIT_OFF_LINE
                self.assertIn(f"bench check: the binding arm ran, the JIT {arm} ({source}): {line}", report.lines)
            for ran in [ran for ran in texts if ran != arm]:
                with self.subTest(version=version, ran=ran):
                    report = self.repo.check(recorded, bench_text=texts[ran])
                    said = ("bench check: the bench's header names no JIT setting (no line \"- JIT: …\", which every "
                            "spawning bench prints since 0.8): " if ran == "missing" else
                            "bench check: the bench's header does not name the binding arm: \"JIT: `MANYTALK_JIT")
                    self.assert_fails(report, said, f"the checks bind with the JIT {arm}, MANYTALK_JIT={arm} ({source})")
                    self.assertEqual(len(report.failures), 1, report.failures)
                    report = self.repo.check(recorded, machine=OTHER, bench_text=texts[ran])
                    self.assert_passes(report)
                    self.assertTrue(any(line.startswith(said) and "data on this machine" in line
                                        for line in report.lines), report.lines)
        before = results(section("## ManyTalk 0.7: the §34.4 baseline (release candidate 88b60ca9)", commit))
        for ran, bench_text in texts.items():
            with self.subTest(before=ran):
                report = self.repo.check(before, bench_text=bench_text)
                self.assert_passes(report)
                self.assertFalse(any(line.startswith("bench check: ") for line in report.lines), report.lines)

    def test_a_kept_baselines_rerun_binds_in_the_arm_of_the_trees_release(self):
        # Contract item 7 (D206; D182's form of a kept baseline): 0.8.0's section stays the recorded one
        # on a later tree, read with the JIT off at 2.5×, while the rerun on that tree binds in the arm
        # and at the criteria of the tree's own release, its Cargo.toml's workspace version.
        commit = f"**Commit:** `{self.short}`"
        d38 = lambda ratio: BENCH_OUTPUT.replace("| 573.0 | 1.79× |", f"| 300.0 | {ratio}× |")  # noqa: E731
        kept = (CHECK_ROWS[0], CHECK_ROWS[1], ("G.5's 10 µs bodies inside one transaction", "**3.02×** (3.27×)", "at least 2.5×"))
        text = results(section(f"## ManyTalk 0.8: the §34.4 baseline (release candidate {self.short})", commit, checks=kept))
        d38_line = lambda report: next(line for line in report.lines  # noqa: E731
                                       if line.startswith("bench check G.5's 10 µs bodies inside") and "×" in line.split(":")[-1])
        for version, arm, criterion in (("0.8.2", "off", 2.5), ("0.9.0", "on", 2.5), ("0.10.0", "on", 2.5),
                                        ("0.11.0", "on", 2.5), ("0.12.0", "on", 5.0), ("1.0.0", "on", 5.0)):
            with self.subTest(version=version):
                self.repo.release(version)
                series = ".".join(version.split(".")[:2])
                self.assertEqual(baseline_check.tree_series(self.repo.root), tuple(int(n) for n in series.split(".")))
                self.assertEqual(baseline_check.rerun_arm(self.repo.root / "RESULTS.md", self.repo.root), arm)
                right = d38("5.27").replace(JIT_OFF_LINE, JIT_ON_LINE if arm == "on" else JIT_OFF_LINE)
                report = self.repo.check(text, bench_text=right)
                # The version's bump is a change to what was measured: the commit item's "re-measure"
                # is the one failure, as at a release that keeps an earlier baseline.
                self.assertEqual(len(report.failures), 1, report.failures)
                self.assertIn("re-measure", report.failures[0])
                joined = "\n".join(report.lines)
                self.assertIn("checks: the recorded section is read with the JIT off (D172, the 0.8 series)", joined)
                self.assertIn(f"bench check: the rerun is read with the JIT {arm} (", joined)
                self.assertIn(f"by Cargo.toml's workspace version, {series}", joined)
                self.assertIn("(at least 2.5× on 15 workers", next(
                    line for line in report.lines if line.startswith("recorded check G.5's 10 µs bodies inside")))
                self.assertIn(f"(at least {criterion:g}× on 15 workers", d38_line(report))
                wrong = d38("5.27").replace(JIT_OFF_LINE, JIT_OFF_LINE if arm == "on" else JIT_ON_LINE)
                self.assert_fails(self.repo.check(text, bench_text=wrong), "does not name the binding arm")
                under = d38("2.45").replace(JIT_OFF_LINE, JIT_ON_LINE if arm == "on" else JIT_OFF_LINE)
                self.assert_fails(self.repo.check(text, bench_text=under), f"2.45× is under {criterion:g}×")
        # A tree that names no version is read by the section, as before.
        self.repo.write("Cargo.toml", "[workspace]\n")
        self.assertIsNone(baseline_check.tree_series(self.repo.root))
        self.assertEqual(baseline_check.rerun_arm(self.repo.root / "RESULTS.md", self.repo.root), "off")
        report = self.repo.check(text, bench_text=d38("2.60"))
        self.assertIn("bench check: the rerun is read with the JIT off (D172, the 0.8 series), by the section's heading, "
                      "Cargo.toml naming no workspace version", report.lines)
        self.assertIsNone(baseline_check.tree_series(self.repo.root / "nowhere"))
        # Neither: the rules in force, the JIT on.
        self.assertEqual(baseline_check.rerun_arm(self.repo.root / "none.md", self.repo.root), "on")

    def test_no_section_fails(self):
        report = self.repo.check(results())
        self.assert_fails(report, "no level-2 section")

    def test_a_heading_inside_a_fence_is_not_a_section(self):
        fenced = "```\n" + section("## The §34.4 baseline", f"**Commit:** `{self.short}`") + "\n```\n"
        self.assert_fails(self.repo.check(results(fenced)), "no level-2 section")

    def test_the_command_line(self):
        self.repo.write("RESULTS.md", results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`")))
        tool = [sys.executable, "-B", str(REPO / "tools" / "baseline_check.py"), str(self.repo.root / "RESULTS.md"),
                "--repo", str(self.repo.root)]
        code, out = run(tool + ["--this-machine", "Mac16,6:12:4"])
        self.assertEqual(code, 0, out)
        self.assertIn("every check holds", out)
        self.assertIn("the release machine, whose checks bind (D39)", out)
        self.repo.write("crates/a/src/lib.rs", "pub fn changed() {}\n")
        code, out = run(tool + ["--this-machine", "Mac16,6:12:4"])
        self.assertEqual(code, 1, out)
        self.assertIn("re-measure the baseline on this tree", out)
        code, out = run([sys.executable, "-B", str(REPO / "tools" / "baseline_check.py"), "--help"])
        self.assertEqual(code, 0, out)
        self.assertIn("--with-benches", out)
        self.assertIn("--this-machine", out)
        code, out = run(tool + ["--this-machine", "no-cores"])
        self.assertEqual(code, 2, out)

    def test_the_section_names_the_release_machine_and_the_checks_bind_there(self):
        # D39 (ADR-022 J row 10): the machine paragraph's three keys, read across its lines, are
        # the machine the tool runs on: the checks bind.
        report = self.repo.check(results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`")))
        self.assert_passes(report)
        self.assertTrue(report.binding)
        self.assertIn("machine: Mac16,6, 12 performance and 4 efficiency cores (from its **Machine:** paragraph): "
                      "the release machine, whose checks bind (D39)", report.lines)

    def test_on_another_machine_the_rerun_is_data_and_the_step_passes_with_the_note(self):
        # D39: the three regression checks are the release machine's; on another machine — a
        # different model or core count, or keys that cannot be read — a rerun's numbers are data,
        # reported beside the criterion and failing nothing, while the recorded checks still bind.
        text = results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`"))
        for machine in (OTHER, baseline_check.Machine("Mac16,6", 10, 4), None):
            with self.subTest(machine=machine):
                report = self.repo.check(text, machine=machine, bench_text=BENCH_OUTPUT)
                self.assert_passes(report)
                self.assertFalse(report.binding)
                joined = "\n".join(report.lines)
                self.assertIn("machine: not the release machine (D39): the release machine is Mac16,6, 12 performance "
                              "and 4 efficiency cores", joined)
                self.assertIn("bench data G.5's 10 µs bodies inside one transaction (at least 5× on 15 workers, D38: "
                              "6.04× measured after slice A11.4, the owner's 8× not reached): 1.79× — data on this "
                              "machine, not the release machine (D39)", joined)
                # Each check's verdict and its body's guard (contract item 6; D171).
                self.assertEqual(sum(1 for line in report.lines if line.startswith("recorded check ")), 6)
        self.assertIn("this machine cannot be read (sysctl)",
                      "\n".join(self.repo.check(text, machine=None).lines))
        # The same bench output on the release machine is a verdict, and 1.79× fails D38's check.
        self.assert_fails(self.repo.check(text, bench_text=BENCH_OUTPUT),
                          "bench check G.5's 10 µs bodies inside one transaction", "1.79× is under 5×")
        # Recorded numbers under their criteria fail on every machine: they are the release
        # machine's own.
        under = (CHECK_ROWS[0], CHECK_ROWS[1], ("the owner's target: G.5's 10 µs bodies inside one transaction", "4.95×", "at least 5×"))
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`", checks=under)),
                                          machine=OTHER), "4.95× is under 5×")

    def test_a_section_without_its_machine_or_with_a_malformed_one_fails(self):
        commit = f"**Commit:** `{self.short}`"
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", commit, machine_line=None))),
                          "the section names no machine")
        twice = MACHINE_LINE + "\n\n" + MACHINE_LINE
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", commit, machine_line=twice))),
                          "names 2 machines")
        no_model = "**Machine:** `hw.perflevel0.physicalcpu` `12`, `hw.perflevel1.physicalcpu` `4`"
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", commit, machine_line=no_model))),
                          "names no `hw.model`")
        not_counts = "**Machine:** `hw.model` `Mac16,6`, `hw.perflevel0.physicalcpu` `twelve`, `hw.perflevel1.physicalcpu` `4`"
        self.assert_fails(self.repo.check(results(section("## The §34.4 baseline", commit, machine_line=not_counts))),
                          "core counts are not integers")
        # A machine paragraph after the first ### is not the section's.
        late = section("## The §34.4 baseline", commit, machine_line=None) + "\n" + MACHINE_LINE + "\n"
        self.assert_fails(self.repo.check(results(late)), "the section names no machine")

    def test_the_command_line_on_another_machine_passes_with_the_note(self):
        self.repo.write("RESULTS.md", results(section("## The §34.4 baseline", f"**Commit:** `{self.short}`")))
        saved = self.repo.root / "scaling.out"
        saved.write_text(BENCH_OUTPUT, encoding="utf-8", newline="\n")
        tool = [sys.executable, "-B", str(REPO / "tools" / "baseline_check.py"), str(self.repo.root / "RESULTS.md"),
                "--repo", str(self.repo.root), "--bench-output", str(saved)]
        code, out = run(tool + ["--this-machine", "Mac15,14:24:8"])
        self.assertEqual(code, 0, out)
        self.assertIn("baseline_check: the §34.4 baseline is present, measured on this tree, every recorded check "
                      "holds; not the release machine (D39)", out)
        code, out = run(tool + ["--this-machine", "Mac16,6:12:4"])
        self.assertEqual(code, 1, out)
        self.assertIn("1.79× is under 5×", out)


# The JIT line of a bench's header since 0.8 (`support::jit_setting`; contract item 7): the 0.8
# series' binding arm's (D172), the one's from 0.9 on (D206), and the default's, the JIT on too but
# not stated.
JIT_OFF_LINE = "JIT: `MANYTALK_JIT=off` for every doit that states no `--jit` (ADR-036 F)"
JIT_ON_LINE = "JIT: `MANYTALK_JIT=on` for every doit that states no `--jit` (ADR-036 F)"
JIT_DEFAULT_LINE = ("JIT: `MANYTALK_JIT` unset, the default: on under the parallel executor where the binary "
                    "compiles, the reference executor interpreted (ADR-036 F)")

# `family_costs --only scaling`'s output since slice WS-J5b (D171): the columns `L` and `body, µs`
# after the speed-up, the bench's `- doit:` lines between its rows; its header's JIT line the 0.8
# series' binding arm's, as `--with-benches` runs it there (D172).
BENCH_OUTPUT = textwrap.dedent("""
    # ADR-020 Q: closed child transactions

    - JIT: `MANYTALK_JIT=off` for every doit that states no `--jit` (ADR-036 F)

    ## scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`

    | body | workers | operation | inline loop, ms | elapsed, ms | speed-up over the inline loop | L | body, µs | µs per invocation, (elapsed − inline) / K |
    |---|---:|---|---:|---:|---:|---:|---:|---:|
    - doit: 753e5d0d5d0cfaed argv=1667 env=4092
    | 10 µs | 1 | outside a transaction (M4) | 1027.0 | 1091.0 | 0.94× | 977 | 10.27 | 0.61 |
    - doit: 0935cf49189f50fd argv=1667 env=4092
    | 10 µs | 15 | outside a transaction (M4) | 1027.0 | 101.0 | 10.17× | 977 | 10.27 | - |
    | 10 µs | 15 | inside, window 0 | 1027.0 | 1902.0 | 0.54× | 977 | 10.27 | - |
    | 10 µs | 15 | inside, window 16 | 1027.0 | 573.0 | 1.79× | 977 | 10.27 | - |
    - doit: 4bbe8fdc615bd63d argv=1667 env=4092
    | 100 µs | 15 | outside a transaction (M4) | 1013.0 | 84.0 | 12.06× | 9921 | 101.30 | - |
    | 100 µs | 15 | inside, window 0 | 1013.0 | 400.0 | 2.53× | 9921 | 101.30 | - |
    | 100 µs | 15 | inside, window 16 | 1013.0 | 129.0 | 7.86× | 9921 | 101.30 | - |

    _scaling (Q.1, Q.2): CPU usage (user + sys) 4.2 % before, 6.2 % after; load 3.10 before, 3.40 after; 300.0 s — **marked: CPU usage 5 % or more, repeat**_
    """)

# The output before slice WS-J5b: L fixed, no `L` or `body, µs` column.
OLD_BENCH_OUTPUT = textwrap.dedent("""
    | body | workers | operation | inline loop, ms | elapsed, ms | speed-up over the inline loop | µs per invocation, (elapsed − inline) / K |
    |---|---:|---|---:|---:|---:|---:|
    | 10 µs | 15 | outside a transaction (M4) | 1027.0 | 101.0 | 10.17× | - |
    | 10 µs | 15 | inside, window 16 | 1027.0 | 573.0 | 1.79× | - |
    | 100 µs | 15 | inside, window 16 | 1013.0 | 129.0 | 7.86× | - |
    """)

# `family_costs --only scaling --warm`'s table after the cold rows (slice WS-P2.1).
WARM_TABLE = textwrap.dedent("""
    ### The checks warm: three operations in one process, the first discarded

    | check | workers | inline loop, ms | first operation, ms | operations 2 and 3, ms | cold: the first operation's speed-up | warm: speed-up of operations 2 and 3 | cold: the row above |
    |---|---:|---:|---:|---:|---:|---:|---:|
    | G.5's 10 µs bodies outside a transaction | 8 | 980.0 | 150.0 | 148.0 | 6.53× | 6.62× | 6.45× |
    | Q.2's 100 µs bodies inside one transaction | 8 | 970.0 | 160.0 | 158.0 | 6.06× | 6.14× | - |
    | G.5's 10 µs bodies inside one transaction | 8 | 980.0 | 230.0 | 225.0 | 4.26× | 4.36× | - |
    | G.5's 10 µs bodies outside a transaction | 15 | 1027.0 | 101.0 | 98.0 | 10.17× | 10.48× | 10.17× |
    | Q.2's 100 µs bodies inside one transaction | 15 | 1013.0 | 129.0 | 120.0 | 7.85× | 8.44× | 7.86× |
    | G.5's 10 µs bodies inside one transaction | 15 | 1027.0 | 573.0 | 560.0 | 1.79× | 1.83× | 1.79× |
    """)


class BenchOutputTests(unittest.TestCase):
    def test_the_bench_rows_on_15_workers_give_the_three_checks(self):
        report = baseline_check.Report()
        baseline_check.parse_bench(BENCH_OUTPUT, report)
        joined = "\n".join(report.lines)
        self.assertIn("bench check G.5's 10 µs bodies outside a transaction (at least 8× on 15 workers, ADR-018 G.5, ratified): 10.17× passes", joined)
        self.assertIn("bench check Q.2's 100 µs bodies inside one transaction (at least 7× on 15 workers, ADR-020 Q.2, ratified): 7.86× passes", joined)
        self.assertEqual(len(report.failures), 1, joined)
        self.assertIn("G.5's 10 µs bodies inside one transaction", report.failures[0])
        self.assertIn("1.79× is under 5×", report.failures[0])
        self.assertIn("the bench marked the run", joined)

    def test_the_measuring_lock_is_taken_with_the_pid_and_released(self):
        with tempfile.TemporaryDirectory() as tmp:
            lock = Path(tmp) / "MEASURING"
            report = baseline_check.Report()
            self.assertTrue(baseline_check.take_lock(lock, time.monotonic() + 5, report))
            self.assertEqual(lock.read_text().strip(), str(os.getpid()))
            # Held: a second taker waits (polling every 2 s) and gives up at its deadline.
            self.assertFalse(baseline_check.take_lock(lock, time.monotonic() + 1, report))
            baseline_check.release_lock(lock)
            self.assertFalse(lock.exists())
            # Another measurer's lock is never removed.
            lock.write_text("1\n", newline="\n")
            baseline_check.release_lock(lock)
            self.assertTrue(lock.exists())

    def test_a_warm_output_reports_the_warm_rows_beside_the_checks(self):
        report = baseline_check.Report()
        baseline_check.parse_bench(BENCH_OUTPUT + WARM_TABLE, report)
        joined = "\n".join(report.lines)
        warm = [line for line in report.lines if line.startswith("bench warm ")]
        self.assertEqual(len(warm), 3, joined)
        self.assertIn("bench warm G.5's 10 µs bodies outside a transaction (at least 8× on 15 workers, ADR-018 G.5, "
                      "ratified): 10.48×", joined)
        self.assertIn("bench warm Q.2's 100 µs bodies inside one transaction", "\n".join(warm))
        self.assertTrue(all("not a criterion" in line for line in warm), warm)
        # The 15-worker rows, not the 8-worker ones; and the criterion stays the cold rows'.
        self.assertNotIn("6.62×", joined)
        self.assertEqual(len(report.failures), 1, joined)
        self.assertIn("1.79× is under 5×", report.failures[0])
        # Without the table nothing warm is reported.
        cold = baseline_check.Report()
        baseline_check.parse_bench(BENCH_OUTPUT, cold)
        self.assertFalse(any(line.startswith("bench warm ") for line in cold.lines), cold.lines)

    def test_the_bench_rows_body_durations_are_guarded(self):
        # Contract item 6 (D171; slice WS-J5b): each check's row carries its L and its body's
        # duration, read under the table's header across the bench's `- doit:` lines.
        report = baseline_check.Report()
        baseline_check.parse_bench(BENCH_OUTPUT, report)
        joined = "\n".join(report.lines)
        self.assertIn("bench check G.5's 10 µs bodies outside a transaction (at least 8× on 15 workers, ADR-018 G.5, "
                      "ratified): each body 10.27 µs (L = 977), within 10 µs ± 10 % (D171)", joined)
        self.assertIn("each body 101.3 µs (L = 9921), within 100 µs ± 10 %", joined)
        # A body outside its nominal ± 10 %: a failure on the release machine, data elsewhere.
        drifted = BENCH_OUTPUT.replace("| 977 | 10.27 |", "| 50 | 0.51 |")
        report = baseline_check.Report()
        baseline_check.parse_bench(drifted, report)
        failures = [f for f in report.failures if "each body took" in f]
        self.assertEqual(len(failures), 2, report.lines)
        self.assertIn("bench check G.5's 10 µs bodies outside a transaction (at least 8× on 15 workers, ADR-018 G.5, "
                      "ratified): each body took 0.51 µs (L = 50), outside 10 µs ± 10 % (9 to 11 µs)", failures[0])
        report = baseline_check.Report()
        baseline_check.parse_bench(drifted, report, binding=False)
        self.assertEqual(report.failures, [], report.lines)
        self.assertIn("each body took 0.51 µs (L = 50), outside 10 µs ± 10 % (9 to 11 µs): the speed-up is not of "
                      "the bodies the check names; size the bodies by duration in the arm being read and re-measure "
                      "(D171; §34.4, E.3, E.6) — data on this machine, not the release machine (D39)",
                      "\n".join(report.lines))
        # A bench before the slice prints neither column: a failure on the release machine.
        report = baseline_check.Report()
        baseline_check.parse_bench(OLD_BENCH_OUTPUT, report)
        unguarded = [f for f in report.failures if "printed no L or body duration" in f]
        self.assertEqual(len(unguarded), 3, report.lines)
        report = baseline_check.Report()
        baseline_check.parse_bench(OLD_BENCH_OUTPUT, report, binding=False)
        self.assertEqual(report.failures, [], report.lines)

    def test_the_rerun_runs_the_bench_in_the_binding_arm(self):
        # Contract item 7: `--with-benches` reruns the bench in the arm that binds the tree's release —
        # MANYTALK_JIT=on from 0.9 on (D206), off in the 0.8 series (D172) — stated in its environment,
        # with no other MANYTALK_JIT* setting of the caller's, whatever the shell holds.
        for arm, against, source in (("on", "off", "D206, from 0.9 on"), ("off", "on", "D172, the 0.8 series")):
            with self.subTest(arm=arm):
                self.run_in(arm, against, source)
        # The environment alone: any spelling of a MANYTALK_JIT* key is dropped (Windows' keys ignore
        # case), the arm set where nothing was.
        for arm in ("on", "off"):
            self.assertEqual(baseline_check.bench_environment(arm, {"manytalk_jit_stats": "x", "manytalk_gc_stress": "1",
                                                                    "manytalk_jit": "x", "Path": "p"}),
                             {"Path": "p", "MANYTALK_JIT": arm})
            self.assertIn(f"MANYTALK_JIT={arm}", baseline_check.__doc__)

    def run_in(self, arm: str, against: str, source: str) -> None:
        calls = []

        def fake_run(argv, **kwargs):
            calls.append((tuple(argv), kwargs))
            return subprocess.CompletedProcess(argv, 0, stdout="", stderr="")

        caller = {"MANYTALK_JIT": against, "MANYTALK_JIT_STATS": "stats.txt", "MANYTALK_JIT_STRESS": "exit",
                  "MANYTALK_JIT_CODE_BUDGET": "1M", "MANYTALK_GC_STRESS": "10000", "MANYTALK_GC_FROZEN_CODE": "off",
                  "MANYTALK_METHOD_CACHE_SETS": "64", "MT_MEASURING_LOCK_TEST_MARK": "kept"}
        report = baseline_check.Report()
        with mock.patch.dict(os.environ, caller), mock.patch.object(baseline_check, "cpu_usage", return_value=1.0), \
                mock.patch.object(baseline_check.subprocess, "run", side_effect=fake_run):
            self.assertEqual(baseline_check.run_bench(REPO, None, 5.0, report, arm), "")
        self.assertEqual([argv for argv, _ in calls], [baseline_check.BUILD, baseline_check.BENCH])
        environment = calls[1][1]["env"]
        self.assertEqual(environment["MANYTALK_JIT"], arm)
        self.assertEqual(sorted(key for key in environment if key.upper().startswith("MANYTALK_JIT")), ["MANYTALK_JIT"])
        # The collector's settings and the method cache's go too (as tools/level0_diff.py's runs drop
        # them): the shipped ones run.
        self.assertNotIn("MANYTALK_GC_STRESS", environment)
        self.assertNotIn("MANYTALK_GC_FROZEN_CODE", environment)
        self.assertNotIn("MANYTALK_METHOD_CACHE_SETS", environment)
        self.assertEqual(environment["MT_MEASURING_LOCK_TEST_MARK"], "kept")
        self.assertEqual(environment.get("PATH"), os.environ.get("PATH"))
        self.assertIn(f"bench: the binding arm, the JIT {arm} ({source}): MANYTALK_JIT={arm} cargo bench -p "
                      "mt-conformance --bench family_costs -- --runs 3 --only scaling --brackets off (no other "
                      "MANYTALK_JIT* setting, nor MANYTALK_GC_STRESS, MANYTALK_GC_FROZEN_CODE, "
                      "MANYTALK_METHOD_CACHE_SETS, inherited)", report.lines)
        self.assertEqual(report.failures, [], report.lines)

    def test_with_benches_runs_the_arm_the_report_then_asks_for(self):
        # The command line, the bench a stand-in: on a tree of 0.9 whose recorded baseline is 0.8's the
        # bench is run with the JIT on, and the same arm is asked of its header.
        with tempfile.TemporaryDirectory() as tmp:
            repo = Repository(Path(tmp))
            heading = f"## ManyTalk 0.8: the §34.4 baseline (release candidate {repo.measured[:7]})"
            repo.write("RESULTS.md", results(section(heading, f"**Commit:** `{repo.measured[:7]}`")))
            for version, arm in (("0.8.2", "off"), ("0.9.0", "on")):
                with self.subTest(version=version):
                    repo.release(version)
                    ran = []

                    def stand_in(_repo, _lock, _wait, _report, given):
                        ran.append(given)
                        return BENCH_OUTPUT.replace("| 573.0 | 1.79× |", "| 195.0 | 5.27× |").replace(
                            JIT_OFF_LINE, f"JIT: `MANYTALK_JIT={given}` for every doit that states no `--jit` (ADR-036 F)")

                    out = io.StringIO()
                    with mock.patch.object(baseline_check, "run_bench", side_effect=stand_in), \
                            mock.patch.object(baseline_check.signal, "signal"), contextlib.redirect_stdout(out):
                        code = baseline_check.main([str(repo.root / "RESULTS.md"), "--repo", str(repo.root),
                                                    "--with-benches", "--this-machine", "Mac16,6:12:4"])
                    self.assertEqual(ran, [arm])
                    self.assertIn(f"baseline_check: bench check: the binding arm ran, the JIT {arm} (", out.getvalue())
                    # D182's form: the version's bump alone fails, "re-measure".
                    self.assertEqual(code, 1)
                    self.assertIn("baseline_check: FAILED: 1 problem(s); re-measure the baseline on this tree",
                                  out.getvalue())

    def test_a_missing_row_fails(self):
        report = baseline_check.Report()
        baseline_check.parse_bench("\n".join(line for line in BENCH_OUTPUT.splitlines() if "| 100 µs | 15 |" not in line), report)
        self.assertTrue(any("printed no row for 100 µs on 15 workers" in f for f in report.failures), report.lines)


class ContractTests(unittest.TestCase):
    def test_the_categories_are_e1s(self):
        text = (REPO / "docs" / "maintain" / "adr" / "ADR-021-m7-first-outcome.md").read_text(encoding="utf-8")
        start = text.index("**E.1 The categories and their programs.**")
        rows = re.findall(r"^\| ([^|]+?) \|", text[start:text.index("**E.2", start)], re.MULTILINE)
        names = [baseline_check.normalise(r) for r in rows if not r.startswith(("§34.4 category", "---"))]
        self.assertEqual(len(names), len(baseline_check.CATEGORIES))
        for name, category in zip(names, baseline_check.CATEGORIES):
            self.assertTrue(name.startswith(category), (name, category))

    def test_the_criteria_are_the_ratified_numbers_and_d38s_check(self):
        self.assertEqual([c.criterion for c in baseline_check.CHECKS], [8.0, 7.0, 5.0])
        # By series D38's alone changes (`D38_BY_SERIES`), the row and its body the same: 2.5× in the 0.8
        # series (D172 as amended), in the 0.9 series (D208), in the 0.10 series (D242) and in the 0.11 series (D263).
        self.assertEqual({series: criterion for series, (criterion, _) in baseline_check.D38_BY_SERIES.items()},
                         {(0, 8): 2.5, (0, 9): 2.5, (0, 10): 2.5, (0, 11): 2.5})
        for series, (criterion, source) in baseline_check.D38_BY_SERIES.items():
            with self.subTest(series=series):
                checks = baseline_check.checks_in(series)
                self.assertEqual(checks[:2], baseline_check.CHECKS[:2])
                self.assertEqual((checks[2].criterion, checks[2].source), (criterion, source))
                self.assertEqual((checks[2].key, checks[2].nominal, checks[2].body, checks[2].operation),
                                 (baseline_check.CHECKS[2].key, baseline_check.CHECKS[2].nominal,
                                  baseline_check.CHECKS[2].body, baseline_check.CHECKS[2].operation))
        self.assertIn("2.43×, rounded to the half", baseline_check.D38_BY_SERIES[(0, 8)][1])
        for series in ((0, 9), (0, 10), (0, 11)):
            self.assertIn("5× an open target, bound to no release", baseline_check.D38_BY_SERIES[series][1])
        self.assertEqual(baseline_check.checks_in(None), baseline_check.CHECKS)

    def test_the_repositorys_release_is_read_from_its_workspace_version(self):
        # Contract item 7: the rerun's arm follows the version `manytalk --version` prints.
        workspace = tomllib.loads((REPO / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
        self.assertEqual(baseline_check.tree_series(REPO), tuple(int(n) for n in workspace.split(".")[:2]))

    def test_the_rerun_is_the_scaling_section_unbracketed(self):
        # ADR-028 M row 4d (slice WS-D9.3; ADR-027's kit finding 7): the release gate's step 5
        # reruns G.5's program with --brackets off, the gate's choice — the brackets nearly
        # doubled the step —, the section's own readings before and after it still marking a run.
        self.assertEqual(baseline_check.BENCH,
                         ("cargo", "bench", "-p", "mt-conformance", "--bench", "family_costs", "--",
                          "--runs", "3", "--only", "scaling", "--brackets", "off"))
        self.assertIn("--brackets off", baseline_check.__doc__)

    def test_the_repositorys_baseline_names_the_release_machine(self):
        # ADR-022 J row 10 (slice WS-D8.1): the last baseline section of the repository's RESULTS.md
        # names the release machine of ADR-021 E.6, the Apple M4 Max with 12 performance and 4
        # efficiency cores, as the benches read it from sysctl.
        text = (REPO / "crates" / "mt-conformance" / "benches" / "RESULTS.md").read_text(encoding="utf-8")
        section = baseline_check.find_section(text)
        self.assertIsNotNone(section)
        machine, where = baseline_check.section_machine(section)
        self.assertEqual(machine, RELEASE, where)
        self.assertEqual(baseline_check.MACHINE_KEYS,
                         ("hw.model", "hw.perflevel0.physicalcpu", "hw.perflevel1.physicalcpu"))

    def test_this_machine_is_read_from_sysctl_or_answers_none(self):
        # A Mac is read from sysctl; another system is described by tools/machine.py (ADR-024 C.2,
        # item 5) and is never the release machine.
        machine = baseline_check.this_machine()
        if sys.platform == "darwin":
            if machine is not None:
                self.assertTrue(machine.model)
                self.assertGreater(machine.performance, 0)
        else:
            self.assertIsInstance(machine, baseline_check.OtherMachine)
            self.assertIn("logical processors", machine.describe())
        self.assertEqual(baseline_check.Machine.parse("Mac16,6:12:4"), RELEASE)
        for bad in ("Mac16,6:12", ":12:4", "Mac16,6:x:4"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                baseline_check.Machine.parse(bad)

    def test_a_machine_that_is_no_mac_is_never_the_release_machine(self):
        # The owner's Windows machine (D52): the step passes with the note, naming the machine.
        text = (REPO / "crates" / "mt-conformance" / "benches" / "RESULTS.md").read_text(encoding="utf-8")
        section = baseline_check.find_section(text)
        other = baseline_check.OtherMachine("AMD Ryzen Threadripper PRO 9985WX 64-Cores (Windows): 64 cores, "
                                            "128 logical processors in 2 processor groups of up to 64")
        self.assertNotEqual(other, RELEASE)
        report = baseline_check.Report()
        self.assertFalse(baseline_check.check_machine(section, other, report))
        self.assertIn("machine: not the release machine (D39): the release machine is Mac16,6, 12 performance and 4 "
                      "efficiency cores (from its **Machine:** paragraph), this machine is AMD Ryzen Threadripper PRO "
                      "9985WX 64-Cores (Windows)", report.lines[0])


def run(argv: list[str]) -> tuple[int, str]:
    result = subprocess.run(argv, capture_output=True, text=True)
    return result.returncode, result.stdout + result.stderr


if __name__ == "__main__":
    unittest.main()
