"""Tests for the pure parts of tools/browser_check.py's family leg (ADR-020 N.2; slice WS-E7.1):
the doit it evaluates, the predicate it polls with, the assessment of one processes view and the
synthetic tree it renders. The browser itself is not started here."""

from __future__ import annotations

import copy
import unittest

import helpers  # noqa: F401  (puts tools/ on sys.path)
import browser_check as bc

OWNER, MEMBER = "family 7", "member 7 2"


def view() -> dict:
    """A processes view as browser_check.processes_view answers it while the family leg holds."""
    return {
        "attempts": [
            {"pid": 40, "name": OWNER, "state": "parked", "waitKind": "checkpoint", "member": None, "depth": 0,
             "grants": 0,
             "family": {"owner": 40, "positions": 3, "frontier": 1, "succeeded": 1, "failed": 0, "cancelled": 0,
                        "invalidations": 0, "reexecutions": 0, "window": 0, "unstarted": 1, "doomed": False,
                        "members": [42]}},
            {"pid": 42, "name": MEMBER, "state": "parked", "waitKind": "turn", "parent": 40, "position": 1,
             "mode": "head", "member": "complete", "outcome": "succeeded", "reexecutions": 0, "grants": 1,
             "depth": 1, "family": None},
        ],
        "memberRows": [{"name": MEMBER, "pid": "42", "depth": "1", "member": "complete", "mode": "head",
                        "outcome": "succeeded", "provisional": "true", "parent": "40",
                        "badges": ["head", "provisional"], "grants": "1",
                        "memberText": "C1 · complete: succeeded head provisional"}],
        "familyRows": [{"owner": "40", "depth": "1",
                        "text": "family Family of 3 positions, 1 established in logical order (1 succeeded, 0 failed, "
                                "0 cancelled) · 0 invalidations, 0 re-executions · window 0: one member after "
                                "another · 1 not started."}],
        "processes": [{"pid": 42, "name": MEMBER, "inTransaction": True}],
        "rowOrder": ["pid 40", "family 40", "pid 42"],
    }


LOCAL = [{"kind": "exclusive", "class": "transactionLocal", "holderPid": 42, "transaction": 39}]


class FamilyDoitTest(unittest.TestCase):
    def test_holds_the_owner_after_the_first_establishment(self):
        doit = bc.family_doit("7")
        self.assertIn("script checkpoint: #childEstablished for: 'family 7' occurrence: 1.", doit)
        self.assertIn("script order: #familyReleased7 before: #childEstablished.", doit)
        self.assertIn("BorrowRequest exclusiveEach:", doit)
        self.assertIn("Processor activeProcess name: 'member 7 ' , i printString.", doit)
        self.assertIn("ensure: [ script uninstall ]", doit)
        self.assertEqual(doit.count("["), doit.count("]"))


class FamilyAssessmentTest(unittest.TestCase):
    def test_the_held_family_passes_every_check(self):
        self.assertTrue(bc.family_seen(view(), OWNER, MEMBER))
        ok, checks = bc.assess_family(view(), OWNER, MEMBER, LOCAL)
        self.assertTrue(ok, checks)

    def test_a_member_not_yet_waiting_is_not_seen(self):
        shown = view()
        shown["attempts"][1]["waitKind"] = "checkpoint"
        self.assertFalse(bc.family_seen(shown, OWNER, MEMBER))

    def test_each_departure_fails_its_own_check(self):
        cases = {
            "family": lambda v: v["attempts"][0]["family"].update(frontier=2),
            "family_members": lambda v: v["attempts"][0]["family"].update(members=[]),
            "member": lambda v: v["attempts"][1].update(mode="candidate"),
            "tree_rows": lambda v: v.update(rowOrder=["pid 40", "pid 42", "family 40"]),
            "family_row": lambda v: v["familyRows"][0].update(depth="2"),
            "member_row": lambda v: v["memberRows"][0].update(badges=["head"]),
            "marked": lambda v: v["processes"][0].update(inTransaction=False),
        }
        for check, spoil in cases.items():
            with self.subTest(check=check):
                shown = copy.deepcopy(view())
                spoil(shown)
                ok, checks = bc.assess_family(shown, OWNER, MEMBER, LOCAL)
                self.assertFalse(ok)
                self.assertFalse(checks[check])
        ok, checks = bc.assess_family(view(), OWNER, MEMBER, [dict(LOCAL[0], transaction=None)])
        self.assertFalse(checks["local_grant"])


class SyntheticFamilyTest(unittest.TestCase):
    def test_the_synthetic_tree_is_consistent(self):
        # Every family entry names members whose records name its owner as their parent, the totals
        # count what the records hold, and the stray member's parent is not listed.
        answer = bc.SYNTHETIC_FAMILY_ATTEMPTS
        records = {record["pid"]: record for record in answer["attempts"]}
        families = [record for record in answer["attempts"] if record.get("family")]
        members = [record for record in answer["attempts"] if record.get("member")]
        self.assertEqual(answer["families"], len(families))
        self.assertEqual(answer["members"], len(members))
        self.assertEqual(answer["total"], len(answer["attempts"]))
        for record in families:
            for pid in record["family"]["members"]:
                self.assertEqual(records[pid]["parent"], record["pid"])
        self.assertNotIn(records[9231]["parent"], records)
        tally = {}
        for record in members:
            tally[record["member"]] = tally.get(record["member"], 0) + 1
        self.assertEqual(answer["byMember"], tally)


if __name__ == "__main__":
    unittest.main()
