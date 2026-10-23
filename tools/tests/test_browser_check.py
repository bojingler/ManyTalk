"""Tests for the pure parts of tools/browser_check.py's family leg (ADR-020 N.2; slice WS-E7.1, the
window since M6's round 3): the doit it evaluates, the predicate it polls with, the assessment of
one processes view under a window of 0 and under the default window, and the synthetic tree it
renders. The browser itself is not started here."""

from __future__ import annotations

import copy
import unittest

import helpers  # noqa: F401  (puts tools/ on sys.path)
import browser_check as bc

OWNER, MEMBER, NEXT = "family 7", "member 7 2", "member 7 3"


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


def view_ahead() -> dict:
    """The same view under the default window (ADR-020 J.2–J.3): both later members ran ahead as
    candidates, the second complete and waiting for its establishment, the third awaiting its turn
    at its nested admission; no position is left unstarted."""
    shown = view()
    owner, member = shown["attempts"]
    owner["family"].update(window=16, unstarted=0, members=[42, 43])
    member["mode"] = "candidate"
    shown["attempts"].append(
        {"pid": 43, "name": NEXT, "state": "parked", "waitKind": "turn", "parent": 40, "position": 2,
         "mode": "candidate", "member": "awaitingTurn", "outcome": None, "reexecutions": 0, "grants": 1,
         "depth": 1, "family": None})
    shown["memberRows"][0].update(mode="candidate", badges=["candidate", "provisional"],
                                  memberText="C1 · complete: succeeded candidate provisional")
    shown["memberRows"].append({"name": NEXT, "pid": "43", "depth": "1", "member": "awaitingTurn",
                                "mode": "candidate", "outcome": None, "provisional": None, "parent": "40",
                                "badges": ["candidate"], "grants": "1",
                                "memberText": "C2 · awaiting its turn candidate"})
    shown["familyRows"][0]["text"] = ("family Family of 3 positions, 1 established in logical order (1 succeeded, "
                                      "0 failed, 0 cancelled) · 0 invalidations, 0 re-executions · window 16: "
                                      "candidates may run ahead of the frontier · 0 not started.")
    shown["processes"].append({"pid": 43, "name": NEXT, "inTransaction": True})
    shown["rowOrder"] = ["pid 40", "family 40", "pid 42", "pid 43"]
    return shown


LOCAL_AHEAD = LOCAL + [{"kind": "exclusive", "class": "transactionLocal", "holderPid": 43, "transaction": 39}]


class FamilyDoitTest(unittest.TestCase):
    def test_holds_the_owner_after_the_first_establishment(self):
        doit = bc.family_doit("7")
        self.assertIn("script checkpoint: #childEstablished for: 'family 7' occurrence: 1.", doit)
        self.assertIn("script order: #familyReleased7 before: #childEstablished.", doit)
        self.assertIn("BorrowRequest exclusiveEach:", doit)
        self.assertIn("Processor activeProcess name: 'member 7 ' , i printString.", doit)
        self.assertIn("i = 3 ifTrue: [ #(1 2) parallelCollect: [ :j | j ] ].", doit)
        self.assertIn("ensure: [ script uninstall ]", doit)
        self.assertEqual(doit.count("["), doit.count("]"))


class FamilyAssessmentTest(unittest.TestCase):
    def test_the_held_family_passes_every_check(self):
        self.assertTrue(bc.family_seen(view(), OWNER, MEMBER, NEXT))
        ok, checks = bc.assess_family(view(), OWNER, MEMBER, NEXT, LOCAL)
        self.assertTrue(ok, checks)

    def test_a_member_not_yet_waiting_is_not_seen(self):
        shown = view()
        shown["attempts"][1]["waitKind"] = "checkpoint"
        self.assertFalse(bc.family_seen(shown, OWNER, MEMBER, NEXT))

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
                ok, checks = bc.assess_family(shown, OWNER, MEMBER, NEXT, LOCAL)
                self.assertFalse(ok)
                self.assertFalse(checks[check])
        ok, checks = bc.assess_family(view(), OWNER, MEMBER, NEXT, [dict(LOCAL[0], transaction=None)])
        self.assertFalse(checks["local_grant"])


class FamilyAheadAssessmentTest(unittest.TestCase):
    """The family leg under the default window (ADR-020 J.2–J.3, M6's round 3): a live candidate's
    marking, and a candidate awaiting its turn at its nested admission."""

    def test_the_held_family_passes_every_check(self):
        self.assertTrue(bc.family_seen(view_ahead(), OWNER, MEMBER, NEXT))
        ok, checks = bc.assess_family(view_ahead(), OWNER, MEMBER, NEXT, LOCAL_AHEAD)
        self.assertTrue(ok, checks)

    def test_the_third_member_not_yet_awaiting_its_turn_is_not_seen(self):
        shown = view_ahead()
        shown["attempts"][2]["member"] = "running"
        self.assertFalse(bc.family_seen(shown, OWNER, MEMBER, NEXT))
        del shown["attempts"][2]
        self.assertFalse(bc.family_seen(shown, OWNER, MEMBER, NEXT))

    def test_each_departure_fails_its_own_check(self):
        cases = {
            "family": lambda v: v["attempts"][0]["family"].update(unstarted=1),
            "family_members": lambda v: v["attempts"][0]["family"].update(members=[42]),
            "member": lambda v: v["attempts"][1].update(mode="head"),
            "next_member": lambda v: v["attempts"][2].update(member="running"),
            "tree_rows": lambda v: v.update(rowOrder=["pid 40", "family 40", "pid 43", "pid 42"]),
            "family_row": lambda v: v["familyRows"][0].update(text="Family of 3 positions, 1 established · window 0: one member after another · 1 not started."),
            "member_row": lambda v: v["memberRows"][0].update(badges=["head", "provisional"]),
            "next_row": lambda v: v["memberRows"][1].update(badges=["candidate", "provisional"]),
            "marked": lambda v: v["processes"][1].update(inTransaction=False),
        }
        for check, spoil in cases.items():
            with self.subTest(check=check):
                shown = copy.deepcopy(view_ahead())
                spoil(shown)
                ok, checks = bc.assess_family(shown, OWNER, MEMBER, NEXT, LOCAL_AHEAD)
                self.assertFalse(ok)
                self.assertFalse(checks[check])
        ok, checks = bc.assess_family(view_ahead(), OWNER, MEMBER, NEXT, LOCAL)
        self.assertFalse(checks["local_grant"], "the third member's grant is missing")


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
