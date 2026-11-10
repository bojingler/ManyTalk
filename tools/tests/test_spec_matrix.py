"""Tests for the staged-conformance statement's check in tools/spec_matrix.py (ADR-021 A.2;
WS-D7.1; ADR-022 A.3, slice M8.0; ADR-028 A.4, slice M9.0): the section of docs/conformance.md lists
exactly the rows of stages 7 and 8 — Level 0's, behind the flag (restricted's and broader's):
missing, planned or passing —, exactly the rows of stage 9 or higher, none of them passing, and
exactly the withdrawn rows, and names the statement's own rows; the seeded rows include the
statement's and R-1-01; and the repository's statement is consistent with its matrix."""

from __future__ import annotations

import unittest

from helpers import GATE_STATUSES, REPO

import matrixlib
import spec_matrix

ROWS = spec_matrix.STATEMENT_ROWS


def entry(id_: str, stage: int, status: str) -> dict:
    return {"id": id_, "stage": stage, "status": status, "text": f"requirement {id_}"}


def matrix(**overrides: dict) -> dict[str, dict]:
    rows = {
        "F-34.3-001": entry("F-34.3-001", 1, "passing"),
        "F-34.3-127": entry("F-34.3-127", 8, "missing"),
        "F-34.3-191": entry("F-34.3-191", 7, "missing"),
        "F-34.3-199": entry("F-34.3-199", 9, "missing"),
        "E-33.6-13": entry("E-33.6-13", 4, "withdrawn"),
        "R-4.22.11-01": entry("R-4.22.11-01", 6, "withdrawn"),
    }
    for rid in ROWS:
        rows[rid] = entry(rid, 1, "passing")
    rows.update(overrides)
    return rows


def section(flag=("F-34.3-191", "F-34.3-127"), later=("F-34.3-199",),
            withdrawn=("E-33.6-13", "R-4.22.11-01"), rows=ROWS,
            flag_heading=spec_matrix.FLAG_ROWS_HEADING, later_heading=spec_matrix.LATER_ROWS_HEADING,
            withdrawn_heading=spec_matrix.WITHDRAWN_ROWS_HEADING) -> str:
    lines = [
        "# Conformance", "",
        "## Stage 6 plan", "",
        "text with a stray `F-34.3-001` identifier that is not a list.", "",
        spec_matrix.STATEMENT_HEADING, "",
        "The statement. A table:", "",
        "| Left out | Specification | Rejected | Test | Expected in |",
        "|---|---|---|---|---|",
    ]
    lines += [f"| a facility | §x | refused | `{rid}` | M10 |" for rid in rows]
    lines += ["", flag_heading, ""]
    lines += [f"- `{rid}` (stage 7) — text" for rid in flag]
    lines += ["", later_heading, ""]
    lines += [f"- `{rid}` (stage n) — text" for rid in later]
    lines += ["", withdrawn_heading, ""]
    lines += [f"- `{rid}` — the revision of 2026-10-19" for rid in withdrawn]
    lines += ["", "## Adding a requirement test", "",
              "- `F-34.3-999` in another section is not part of the statement.", ""]
    return "\n".join(lines)


class StatementCheckTests(unittest.TestCase):
    def test_a_consistent_statement_has_no_problems(self):
        self.assertEqual(spec_matrix.check_statement(matrix(), section()), [])

    def test_the_section_and_its_lists_are_required(self):
        problems = spec_matrix.check_statement(matrix(), "# Conformance\n\n## Something else\n")
        self.assertEqual(len(problems), 1)
        self.assertIn("has no section", problems[0])
        problems = spec_matrix.check_statement(matrix(), section(later_heading="### Other rows"))
        self.assertTrue(any("has no list" in p and "of stage 9" in p for p in problems), problems)
        problems = spec_matrix.check_statement(matrix(), section(flag_heading="### Rows of stage 7"))
        self.assertTrue(any("has no list" in p and "stages 7 and 8, passing behind the flag" in p
                            for p in problems), problems)
        problems = spec_matrix.check_statement(matrix(), section(withdrawn_heading="### Gone"))
        self.assertTrue(any("has no list" in p and "withdrawn" in p for p in problems), problems)

    def test_the_later_rows_list_matches_the_matrix(self):
        problems = spec_matrix.check_statement(matrix(), section(later=()))
        self.assertEqual(problems, [f"the statement does not list the stage 9 or higher row F-34.3-199 under "
                                    f"{spec_matrix.LATER_ROWS_HEADING!r}"])
        problems = spec_matrix.check_statement(
            matrix(), section(later=("F-34.3-199", "F-34.3-001")))
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("but the matrix has no such stage 9 or higher row", problems[0])
        self.assertIn("but the row is passing", problems[1])
        problems = spec_matrix.check_statement(
            matrix(), section(later=("F-34.3-199", "F-34.3-199")))
        self.assertEqual(problems, [f"the statement lists F-34.3-199 twice under {spec_matrix.LATER_ROWS_HEADING!r}"])
        # A later row that turns passing must leave the statement (and the stage it is listed at).
        turned = matrix(**{"F-34.3-199": entry("F-34.3-199", 9, "passing")})
        problems = spec_matrix.check_statement(turned, section())
        self.assertEqual(problems, ["the statement lists F-34.3-199 as left out but the row is passing"])
        # A row re-staged to 9 must enter it.
        restaged = matrix(**{"F-34.3-001": entry("F-34.3-001", 9, "missing")})
        problems = spec_matrix.check_statement(restaged, section())
        self.assertEqual(len(problems), 1)
        self.assertIn("does not list the stage 9 or higher row F-34.3-001", problems[0])
        # ADR-028 A.4 (slice M9.0): a stage-8 row is no longer left out; listed with the later
        # rows it is in the wrong list.
        problems = spec_matrix.check_statement(
            matrix(), section(flag=("F-34.3-191",), later=("F-34.3-127", "F-34.3-199")))
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("does not list the stage 7 or 8 row F-34.3-127", problems[0])
        self.assertIn("lists F-34.3-127 under", problems[1])
        self.assertIn("no such stage 9 or higher row", problems[1])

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
            matrix(), section(flag=("F-34.3-127",), later=("F-34.3-191", "F-34.3-199")))
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("does not list the stage 7 or 8 row F-34.3-191", problems[0])
        self.assertIn("lists F-34.3-191 under", problems[1])
        self.assertIn("no such stage 9 or higher row", problems[1])
        problems = spec_matrix.check_statement(
            matrix(), section(flag=("F-34.3-191", "F-34.3-127", "F-34.3-199"), later=()))
        self.assertIn(f"the statement lists F-34.3-199 under {spec_matrix.FLAG_ROWS_HEADING!r} "
                      f"but the matrix has no such stage 7 or 8 row", problems)
        self.assertEqual((spec_matrix.FLAG_STAGES, spec_matrix.STATEMENT_STAGE), ((7, 8), 9))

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
        self.assertEqual(problems, ["the statement's section does not name its row R-21.1-08"])

    def test_list_parsing_takes_the_first_identifier_of_each_bullet_only(self):
        text = section()
        sec = spec_matrix.statement_section(text)
        self.assertIsNotNone(sec)
        self.assertNotIn("F-34.3-999", sec)
        self.assertEqual(spec_matrix.listed_ids(sec, spec_matrix.FLAG_ROWS_HEADING),
                         ["F-34.3-191", "F-34.3-127"])
        self.assertEqual(spec_matrix.listed_ids(sec, spec_matrix.LATER_ROWS_HEADING), ["F-34.3-199"])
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
