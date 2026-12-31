"""Tests for tools/spec_matrix.py: the class marks of §34.3, the reworded bullets, the fields the merge
keeps; and the staged-conformance statement's check (ADR-021 A.2; WS-D7.1; ADR-022 A.3, slice M8.0;
ADR-028 A.4, slice M9.0; the Foundation revision of 2026-12-24): the section of docs/maintain/conformance.md
lists exactly the rows of stages 7 and 8 — Level 0's, behind the flag (restricted's and broader's):
missing, planned or passing —, exactly what the rows of stages 9 and 10 await, none of them passing,
and exactly the withdrawn rows, and names the statement's own rows; the seeded rows include the
statement's and R-1-01; and the repository's statement is consistent with its matrix and with the
image's record."""

from __future__ import annotations

import contextlib
import io
import re
import unittest

from helpers import GATE_STATUSES, REPO

import matrixlib
import spec_matrix

ROWS = spec_matrix.STATEMENT_ROWS


def entry(id_: str, stage: int, status: str, awaits: str = "") -> dict:
    row = {"id": id_, "stage": stage, "status": status, "text": f"requirement {id_}"}
    return row | ({"awaits": awaits} if awaits else {})


def matrix(**overrides: dict) -> dict[str, dict]:
    rows = {
        "F-34.3-001": entry("F-34.3-001", 1, "passing"),
        "F-34.3-127": entry("F-34.3-127", 8, "missing"),
        "F-34.3-191": entry("F-34.3-191", 7, "missing"),
        "F-34.3-199": entry("F-34.3-199", 9, "missing", "replay"),
        "F-34.3-277": entry("F-34.3-277", 10, "missing", "finalizers"),
        "F-34.3-292": entry("F-34.3-292", 10, "missing", "finalizers"),
        "E-33.6-13": entry("E-33.6-13", 4, "withdrawn"),
        "R-4.22.11-01": entry("R-4.22.11-01", 6, "withdrawn"),
    }
    for rid in ROWS:
        rows[rid] = entry(rid, 1, "passing")
    rows.update(overrides)
    return rows


def section(flag=("F-34.3-191", "F-34.3-127"), left_out=(("replay", 1),),
            deviations=(("finalizers", 2),), claim=spec_matrix.NOT_FULL_CONFORMANCE,
            withdrawn=("E-33.6-13", "R-4.22.11-01"), rows=ROWS,
            flag_heading=spec_matrix.FLAG_ROWS_HEADING, left_out_heading=spec_matrix.LEFT_OUT_HEADING,
            deviations_heading=spec_matrix.DEVIATIONS_HEADING,
            withdrawn_heading=spec_matrix.WITHDRAWN_ROWS_HEADING) -> str:
    lines = [
        "# Conformance", "",
        "## Stage 6 plan", "",
        "text with a stray `F-34.3-001` identifier that is not a list.", "",
        spec_matrix.STATEMENT_HEADING, "",
        f"The statement: it {claim}. A table:", "",
        "| Left out | Specification | Rejected | Test | Expected in |",
        "|---|---|---|---|---|",
    ]
    lines += [f"| a facility | §x | refused | `{rid}` | M10 |" for rid in rows]
    lines += ["", flag_heading, ""]
    lines += [f"- `{rid}` (stage 7) — text" for rid in flag]
    for heading, awaited in ((left_out_heading, left_out), (deviations_heading, deviations)):
        lines += ["", heading, ""]
        lines += [f"- **{name}** (§x): {count} row{'s' if count != 1 else ''} — text" for name, count in awaited]
    lines += ["", withdrawn_heading, ""]
    lines += [f"- `{rid}` — the revision of 2026-10-19" for rid in withdrawn]
    lines += ["", "## Adding a requirement test", "",
              "- `F-34.3-999` in another section is not part of the statement.", ""]
    return "\n".join(lines)


SECTION_34_3 = [
    "### 34.3 Required interaction tests", "",
    "- a bullet of the explanations before the first group is no test;", "",
    "| Feature | Status | Defined in |", "|---|---|---|", "| Replay | Optional capability | §32 |",
    "| Condition waits | Optional capability | §16.9 |", "| Finalizers | Optional capability | §28.4 |", "",
    "| Path | Used by an implementation that | Events its tests force | Defined in |", "|---|---|---|---|",
    "| Internal retry | discards an attempt | a retry | §16.5 |", "| Collection timing | reclaims | a collection | §29 |",
    "", "| Path | Variant | Used by an implementation that | Choice left by |", "|---|---|---|---|",
    "| Internal retry | Kept waiting attempt | keeps an attempt | §4.14.2 |",
    "| Collection timing | Actor collection | collects actors | §4.12.4 |", "",
    f"#### {spec_matrix.FIRST_GROUP}", "",
    "- **B** a test of the first group;", "",
    "#### Actors", "",
    "- **I** (internal retry: kept waiting attempt) an `I` test;",
    "- **F** (condition waits) an F test, with a (parenthesis) of its own;",
    "- **I** (collection timing: actor collection; condition waits) an I test with two conditions;", "",
    "### 34.4 Next", "", "- not a test",
]


class ExtractionTests(unittest.TestCase):
    """The Foundation revision of 2026-12-24: each bullet of §34.3 opens with its class mark."""

    def test_the_marks_give_class_and_applicability(self):
        rows = spec_matrix.foundation_34_3(SECTION_34_3)
        self.assertEqual([(r.id, r.class_, r.applies_to) for r in rows], [
            ("F-34.3-001", "B", ""),
            ("F-34.3-002", "I", "internal retry: kept waiting attempt"),
            ("F-34.3-003", "F", "condition waits"),
            ("F-34.3-004", "I", "collection timing: actor collection; condition waits")])
        self.assertEqual(matrixlib.conditions(rows[3].applies_to),
                         ["collection timing: actor collection", "condition waits"])
        self.assertEqual(matrixlib.conditions(""), [])
        self.assertEqual([r.group for r in rows], [spec_matrix.FIRST_GROUP, "Actors", "Actors", "Actors"])
        self.assertEqual(rows[2].text, "an F test, with a (parenthesis) of its own")

    def refusal(self, bullet: str) -> str:
        """What the tool says of §34.3 with ``bullet`` in place of the test of the first group."""
        lines = [bullet if line.startswith("- **B**") else line for line in SECTION_34_3]
        with self.assertRaises(SystemExit) as refused:
            spec_matrix.foundation_34_3(lines)
        said = str(refused.exception)
        at = lines.index(bullet) + 1
        self.assertTrue(said.startswith(f"spec_matrix: spec/foundation_specification.md:{at}: "), said)
        self.assertTrue(said.endswith(bullet.strip()[:80]), said)
        return said

    def test_a_wrong_mark_is_refused_with_its_line_and_what_is_wrong(self):
        for bullet, wrong in (
                ("- an unmarked bullet;", "a bullet of §34.3 without a class mark"),
                ("- **F** an F test without its feature;", "an F test names its feature after its mark"),
                ("- **I** an I test without its path;", "an I test names its path after its mark"),
                ("- **B** (replay) a B test with a bracket;", "a B test names no path or feature, but (replay)"),
                # The names of the features stand in the section's own table.
                ("- **F** (conditon waits) a misspelt feature;", "'conditon waits' is no feature in the table"),
                ("- **F** (condition waits, finalizers) a comma;",
                 "'condition waits, finalizers' is no feature in the table of §34.3; semicolons separate"),
                ("- **I** (internal retry; finaliser) the second is misspelt;", "'finaliser' is no feature"),
                ("- **F** (Condition waits) a capital;", "'Condition waits' is no feature"),
                # So do the paths and their variants.
                ("- **I** (internal retires) a misspelt path;", "'internal retires' is none in the table"),
                ("- **I** (internal retry:) no variant;", "an empty variant of the path 'internal retry'"),
                ("- **I** (internal retry: ; replay) no variant;", "an empty variant of the path 'internal retry'"),
                ("- **I** (internal retry: actor collection) another path's variant;",
                 "'actor collection' is no variant of the path 'internal retry'"),
                ("- **I** (condition waits) an I test without a path;", "names its path first, and 'condition waits'"),
                ("- **I** (condition waits; internal retry) the path is not first;", "names its path first"),
                ("- **I** (internal retry; collection timing) two paths;", "'collection timing' is condition 2"),
                ("- **F** (collection timing) an F test with a path;", "an F test names no path, but 'collection"),
                ("- **F** (condition waits; ) an empty condition;", "an empty condition in the mark"),
                ("- **F** (; replay) an empty condition;", "an empty condition in the mark"),
                ("- **F** (replay; replay) one twice;", "a condition stands twice")):
            with self.subTest(bullet=bullet):
                self.assertIn(wrong, self.refusal(bullet))

    def test_a_test_that_is_no_bullet_of_the_right_form_is_refused(self):
        # Skipped, it would be a required test that nobody misses.
        for bullet in ("* **B** a star;", "+ **B** a plus;", "• **B** a typographic bullet;", "– **B** a dash;",
                       "-  **B** two spaces;", "-**B** no space;", "  - **B** an indented one;", "1. **B** a number;",
                       "**B** no bullet;", "- **B** "):
            with self.subTest(bullet=bullet):
                self.assertIn("a test of §34.3 that does not begin with", self.refusal(bullet))
        for bullet in ("* a star without a mark;", "- **b** a small letter;", "- **C** no class;",
                       "- **B**no space after the mark;"):
            with self.subTest(bullet=bullet):
                self.assertIn("without a class mark", self.refusal(bullet))
        # What is no list item, and a numbered item without a mark, is text between the tests.
        for line in ("**Before:** a paragraph.", "1. a behaviour that a test lists;", "*A* sentence.", "**Bold** words."):
            lines = SECTION_34_3[:-4] + [line] + SECTION_34_3[-4:]
            with self.subTest(line=line):
                self.assertEqual(len(spec_matrix.foundation_34_3(lines)), 4)

    def test_the_tables_that_name_what_a_mark_may_name_are_required(self):
        for header in ("| Feature |", "| Path | Used by", "| Path | Variant |"):
            lines = [line for line in SECTION_34_3 if not line.startswith(header)]
            with self.subTest(header=header), self.assertRaises(SystemExit) as refused:
                spec_matrix.foundation_34_3(lines)
            self.assertIn("§34.3 has no table", str(refused.exception))

    def test_the_repositorys_tables(self):
        lines = spec_matrix.read_lines(spec_matrix.FOUNDATION)
        features, paths, variants = spec_matrix.named_in_34_3(spec_matrix.section(
            lines, r"^#+ 34\.3 ", r"^#+ 34\.4 ")[1])
        self.assertIn("condition waits", features)
        self.assertEqual(paths, {"internal retry", "provisional execution", "Level 0", "inlining and helping",
                                 "collection timing", "resource-failure injection"})
        self.assertIn(("collection timing", "actor collection"), variants)
        self.assertEqual({path for path, _ in variants} - paths, set())
        # A short name of a mark stands for a feature of the table, and is none itself.
        for short, name in spec_matrix.SHORT_FEATURES.items():
            self.assertIn(name, features)
            self.assertNotIn(short, features)

    def test_a_reworded_bullet_keeps_its_identifier(self):
        existing = matrixlib.load_entries(REPO / "conformance" / "matrix.toml")
        self.assertTrue(spec_matrix.REWORDED)
        for id_ in spec_matrix.REWORDED:
            self.assertIn(id_, existing)
            self.assertNotEqual(existing[id_]["status"], "withdrawn", id_)

    def test_the_repository_numbers_match_its_specification(self):
        existing = matrixlib.load_entries(REPO / "conformance" / "matrix.toml")
        rows = [r for r in spec_matrix.stabilize(spec_matrix.generate(), existing) if r.id.startswith("F-34.3-")]
        self.assertEqual(len(rows), 903)
        self.assertEqual({c: sum(1 for r in rows if r.class_ == c) for c in "BIF"}, {"B": 695, "I": 102, "F": 106})
        self.assertEqual(max(r.id for r in rows), "F-34.3-910")


class StagesTests(unittest.TestCase):
    def check(self, **fields) -> str:
        return self.check_row("F-34.3-199", **fields)

    def check_row(self, id_: str, **fields) -> str:
        existing = matrixlib.load_entries(REPO / "conformance" / "matrix.toml")
        existing[id_] = existing[id_] | fields
        generated = spec_matrix.stabilize(spec_matrix.generate(), existing)
        err = io.StringIO()
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
            spec_matrix.check(generated, existing)
        return err.getvalue()

    def test_the_repository_passes(self):
        self.assertEqual(self.check(), "")

    def test_the_rows_of_stages_9_and_10_and_only_they_say_what_they_await(self):
        self.assertIn("F-34.3-199 has stage 9 and no awaits field", self.check(awaits=""))
        self.assertIn("F-34.3-199 has stage 1 and an awaits field", self.check(stage=1))
        self.assertIn("F-34.3-199 has invalid stage 11", self.check(stage=11))

    def test_a_test_applies_only_where_all_its_conditions_are_met(self):
        # F-34.3-859 needs the collection of actors, which ManyTalk has, and condition waits, which it leaves out.
        rows = {"F-34.3-001": entry("F-34.3-001", 9, "missing", "condition waits") | {"applies_to": "condition waits"},
                "F-34.3-002": entry("F-34.3-002", 9, "missing", "kept waiting attempt")
                | {"applies_to": "internal retry: kept waiting attempt"},
                "F-34.3-003": entry("F-34.3-003", 9, "missing", "condition waits; replay")
                | {"applies_to": "condition waits; replay"},
                "F-34.3-004": entry("F-34.3-004", 1, "missing") | {"applies_to": "collection timing"}}
        self.assertEqual(spec_matrix.check_conditions(rows), [])
        both = {"applies_to": "collection timing: actor collection; condition waits"}
        for stage, awaits in ((1, ""), (9, "replay"), (10, "condition waits")):
            rows["F-34.3-859"] = entry("F-34.3-859", stage, "missing", awaits) | both
            self.assertEqual(spec_matrix.check_conditions(rows),
                             ["F-34.3-859 applies only with 'condition waits', which is left out: it belongs to "
                              "stage 9 and awaits it"], (stage, awaits))
        rows["F-34.3-859"] = entry("F-34.3-859", 9, "missing", "condition waits") | both
        self.assertEqual(spec_matrix.check_conditions(rows), [])
        rows["F-34.3-859"] = entry("F-34.3-859", 1, "withdrawn") | both
        self.assertEqual(spec_matrix.check_conditions(rows), [])
        self.assertIn("F-34.3-859 applies only with", self.check_row("F-34.3-859", stage=1, awaits=""))

    def test_a_changed_class_is_drift(self):
        self.assertIn("class drift: F-34.3-199", self.check(**{"class": "B"}))


class StatementCheckTests(unittest.TestCase):
    def test_a_consistent_statement_has_no_problems(self):
        self.assertEqual(spec_matrix.check_statement(matrix(), section()), [])

    def test_the_section_and_its_lists_are_required(self):
        problems = spec_matrix.check_statement(matrix(), "# Conformance\n\n## Something else\n")
        self.assertEqual(len(problems), 1)
        self.assertIn("has no section", problems[0])
        problems = spec_matrix.check_statement(matrix(), section(left_out_heading="### Other rows"))
        self.assertTrue(any("has no list" in p and "stage 9" in p for p in problems), problems)
        problems = spec_matrix.check_statement(matrix(), section(deviations_heading="### Other rows"))
        self.assertTrue(any("has no list" in p and "stage 10" in p for p in problems), problems)
        problems = spec_matrix.check_statement(matrix(), section(flag_heading="### Rows of stage 7"))
        self.assertTrue(any("has no list" in p and "stages 7 and 8, passing behind the flag" in p
                            for p in problems), problems)
        problems = spec_matrix.check_statement(matrix(), section(withdrawn_heading="### Gone"))
        self.assertTrue(any("has no list" in p and "withdrawn" in p for p in problems), problems)

    def test_the_facilities_left_out_match_the_matrix(self):
        heading = spec_matrix.LEFT_OUT_HEADING
        self.assertEqual(spec_matrix.check_statement(matrix(), section(left_out=())),
                         [f"the statement does not list 'replay' under {heading!r}: 1 stage 9 row(s) await it"])
        self.assertEqual(spec_matrix.check_statement(matrix(), section(left_out=(("replay", 2),))),
                         [f"the statement gives 'replay' 2 row(s) under {heading!r}, the matrix 1"])
        self.assertEqual(spec_matrix.check_statement(matrix(), section(left_out=(("replay", 1), ("replay", 1)))),
                         [f"the statement lists 'replay' twice under {heading!r}"])
        # A name in the other list: nothing awaits it here, and it is missing there.
        problems = spec_matrix.check_statement(
            matrix(), section(left_out=(("replay", 1), ("finalizers", 2)), deviations=()))
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("lists 'finalizers' under", problems[0])
        self.assertIn("no stage 9 row awaits it", problems[0])
        self.assertIn("does not list 'finalizers' under", problems[1])
        # A row that passes leaves the stage: the stage's gate would never require it.
        turned = matrix(**{"F-34.3-199": entry("F-34.3-199", 9, "passing", "replay")})
        self.assertEqual(spec_matrix.check_statement(turned, section()),
                         ["F-34.3-199 is passing at stage 9: give it the stage whose gate requires it"])
        # A row that awaits two facilities counts for each.
        two = matrix(**{"F-34.3-760": entry("F-34.3-760", 9, "missing", "condition waits; replay")})
        self.assertEqual(spec_matrix.check_statement(two, section(left_out=(("condition waits", 1), ("replay", 2)))), [])
        self.assertEqual(len(spec_matrix.check_statement(two, section())), 2)
        # A withdrawn row awaits nothing.
        gone = matrix(**{"F-34.3-199": entry("F-34.3-199", 9, "withdrawn", "replay")})
        self.assertEqual(spec_matrix.check_statement(gone, section(
            left_out=(), withdrawn=("E-33.6-13", "R-4.22.11-01", "F-34.3-199"))), [])

    def test_a_statement_with_deviations_claims_no_full_conformance(self):
        problems = spec_matrix.check_statement(matrix(), section(claim="is a conforming implementation"))
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("the matrix has known deviations", problems[0])
        met = matrix()
        del met["F-34.3-277"], met["F-34.3-292"]
        self.assertEqual(spec_matrix.check_statement(
            met, section(claim="is a conforming implementation", deviations=())), [])
        # Restaged rows move the count.
        fewer = matrix(**{"F-34.3-277": entry("F-34.3-277", 1, "passing")})
        self.assertEqual(spec_matrix.check_statement(fewer, section()),
                         [f"the statement gives 'finalizers' 2 row(s) under {spec_matrix.DEVIATIONS_HEADING!r}, "
                          f"the matrix 1"])

    def test_the_flag_rows_are_listed_apart_and_may_pass_behind_the_flag(self):
        # ADR-022 A.3 (slice M8.0): the rows of stage 7 have their own list, each missing, planned
        # or passing — passing behind the flag once the stage-7 gate ingests them —, and belong to
        # no other list. ADR-028 A.4 (slice M9.0): stage 8's rows, broader Level 0's behind
        # `--level0=broad`, join that list under the same rule.
        for status in spec_matrix.FLAG_ROW_STATUSES:
            gated = matrix(**{"F-34.3-191": entry("F-34.3-191", 7, status),
                              "F-34.3-127": entry("F-34.3-127", 8, status)})
            self.assertEqual(spec_matrix.check_statement(gated, section()), [], status)
        failing = matrix(**{"F-34.3-191": entry("F-34.3-191", 7, "failing")})
        self.assertEqual(spec_matrix.check_statement(failing, section()),
                         ["the statement lists F-34.3-191 as passing behind the flag but the row is failing"])
        failing = matrix(**{"F-34.3-127": entry("F-34.3-127", 8, "failing")})
        self.assertEqual(spec_matrix.check_statement(failing, section()),
                         ["the statement lists F-34.3-127 as passing behind the flag but the row is failing"])
        problems = spec_matrix.check_statement(matrix(), section(flag=("F-34.3-127",)))
        self.assertEqual(problems, [f"the statement does not list the stage 7 or 8 row F-34.3-191 under "
                                    f"{spec_matrix.FLAG_ROWS_HEADING!r}"])
        problems = spec_matrix.check_statement(
            matrix(), section(flag=("F-34.3-191", "F-34.3-127", "F-34.3-199")))
        self.assertIn(f"the statement lists F-34.3-199 under {spec_matrix.FLAG_ROWS_HEADING!r} "
                      f"but the matrix has no such stage 7 or 8 row", problems)
        self.assertEqual((spec_matrix.FLAG_STAGES, matrixlib.AWAITING_STAGES), ((7, 8), (9, 10)))

    def test_the_withdrawn_list_matches_the_matrix(self):
        problems = spec_matrix.check_statement(matrix(), section(withdrawn=("E-33.6-13",)))
        self.assertEqual(problems, [f"the statement does not list the withdrawn row R-4.22.11-01 under "
                                    f"{spec_matrix.WITHDRAWN_ROWS_HEADING!r}"])
        problems = spec_matrix.check_statement(matrix(), section(withdrawn=("E-33.6-13", "R-4.22.11-01", "F-34.3-001")))
        self.assertEqual(problems, [f"the statement lists F-34.3-001 under {spec_matrix.WITHDRAWN_ROWS_HEADING!r} "
                                    f"but the matrix has no such withdrawn row"])

    def test_the_statements_own_rows_are_in_the_matrix_and_named(self):
        without = matrix()
        del without["R-21.1-03"]
        problems = spec_matrix.check_statement(without, section())
        self.assertEqual(problems, ["the statement's row R-21.1-03 is missing from the matrix"])
        problems = spec_matrix.check_statement(matrix(), section(rows=ROWS[:-1]))
        self.assertEqual(problems, ["the statement's section does not name its row R-21.1-11"])

    def test_list_parsing_takes_the_first_identifier_of_each_bullet_only(self):
        text = section()
        sec = spec_matrix.statement_section(text)
        self.assertIsNotNone(sec)
        self.assertNotIn("F-34.3-999", sec)
        self.assertEqual(spec_matrix.listed_ids(sec, spec_matrix.FLAG_ROWS_HEADING),
                         ["F-34.3-191", "F-34.3-127"])
        self.assertEqual(spec_matrix.listed_awaited(sec, spec_matrix.LEFT_OUT_HEADING), [("replay", 1)])
        self.assertEqual(spec_matrix.listed_awaited(sec, spec_matrix.DEVIATIONS_HEADING), [("finalizers", 2)])
        self.assertEqual(spec_matrix.listed_awaited("### A\n- `F-34.3-199` — a row\n", "### A"),
                         [("`F-34.3-199` — a row", -1)])
        self.assertIsNone(spec_matrix.listed_awaited(sec, "### Nothing"))
        self.assertEqual(spec_matrix.listed_ids(sec, spec_matrix.WITHDRAWN_ROWS_HEADING),
                         ["E-33.6-13", "R-4.22.11-01"])
        self.assertIsNone(spec_matrix.listed_ids(sec, "### Nothing"))
        self.assertIsNone(spec_matrix.statement_section("## Other\n"))


class SeededRowsTests(unittest.TestCase):
    def test_the_seeded_rows_include_the_statements_and_the_two_roots(self):
        ids = [id_ for id_, _, _, _ in spec_matrix.SEEDED]
        self.assertIn("R-1-01", ids)
        for rid in ROWS:
            self.assertIn(rid, ids)
        self.assertEqual(len(ids), len(set(ids)))

    def test_the_repository_statement_is_consistent_with_the_matrix(self):
        existing = matrixlib.load_entries(REPO / "conformance" / "matrix.toml")
        text = spec_matrix.CONFORMANCE_DOC.read_text(encoding="utf-8")
        self.assertEqual(spec_matrix.check_statement(existing, text), [])
        for rid in ROWS:
            self.assertEqual(existing[rid]["stage"], 1, rid)
        self.assertEqual(existing["R-1-01"]["stage"], 1)

    def test_the_images_record_names_what_the_matrix_awaits(self):
        # R-21.1-10: StagedConformance's leftOut and deviations are the names the rows of stages 9 and
        # 10 await, in the order of docs/maintain/conformance.md's two lists.
        source = (REPO / "corpus" / "System" / "StagedConformance.class.st").read_text(encoding="utf-8")
        section_ = spec_matrix.statement_section(spec_matrix.CONFORMANCE_DOC.read_text(encoding="utf-8"))
        for field, heading in (("leftOut", spec_matrix.LEFT_OUT_HEADING),
                               ("deviations", spec_matrix.DEVIATIONS_HEADING)):
            stated = re.search(rf"^\t\t{field}: #\((.*?)\)[;\n]", source, re.M | re.S)
            self.assertIsNotNone(stated, field)
            names = re.findall(r"#'([^']+)'", stated.group(1))
            self.assertEqual(names, [name for name, _ in spec_matrix.listed_awaited(section_, heading)], field)

    def test_r_21_1_01_reads_off_by_default_behind_the_flag(self):
        # ADR-022 A.3 (slice WS-D8.1): the identifier keeps its meaning — every execution without
        # the flag is the reference language's —, its text "Level 0 disabled" becoming "Level 0 off
        # by default, behind --level0" in the seeded row and the matrix, its notes saying what
        # changed and when; the stage-7 rows behind the flag, their tests linked, were `planned`
        # until the release gate's first run over 1000 seeds (4fe50c8b) recorded them `passing`
        # (A.3, A.4, K.4); a gate may record that again, so the status is read (ADR-029 K row 7).
        seeded = next(text for id_, _, text, _ in spec_matrix.SEEDED if id_ == "R-21.1-01")
        self.assertTrue(seeded.startswith("Level 0 off by default, behind --level0:"), seeded)
        self.assertNotIn("Level 0 disabled", seeded)
        # ADR-028 A.4 (slice WS-D9.1): both forms behind the one flag, the record's three answers.
        self.assertIn("--level0 (--level0=restricted) for restricted Level 0 and --level0=broad for "
                      "broader Level 0", seeded)
        self.assertIn("#disabled without the flag, #restricted with --level0 and #broad with "
                      "--level0=broad", seeded)
        existing = matrixlib.load_entries(REPO / "conformance" / "matrix.toml")
        row = existing["R-21.1-01"]
        self.assertEqual(row["text"], seeded)
        self.assertIn("WS-D8.1", row["notes"])
        self.assertIn("2026-10-29", row["notes"])
        self.assertIn("WS-D9.1", row["notes"])
        self.assertIn("Conformance-Statement.StagedConformanceTest>>testLevelZeroIsOffByDefaultAndHasOneEntryPoint",
                      row["tests"])
        for rid in ("F-34.3-191", "F-34.3-192"):
            self.assertIn(existing[rid]["status"], GATE_STATUSES, rid)
            self.assertTrue(existing[rid]["tests"], rid)


if __name__ == "__main__":
    unittest.main()
