"""Tests for the pure parts of tools/browser_check.py: the family leg (ADR-020 N.2; slice WS-E7.1,
the window since M6's round 3) — the doit it evaluates with its forced order (slice WS-E8.3), the
predicate it polls with and the reason it gives, the assessment of one processes view under a
window of 0 and under the default window, and the synthetic tree it renders —, the edit leg's
method half (ADR-021 D.1, D.4, D.9; slice WS-E8.1) — the refresh logic of the browser on synthetic
code.changed events, the marker it shows for a compile error, the sources it saves — and its panes
(slice WS-K9: where the class pane's divider puts the boundary, the assessments of a divider's move
and of the method editor alone above its tool bar, the text areas' grips in the style sheet) and its
method menu (ADR-022 J row 7; slice WS-E9.1: the label of a method in an Implementors or Senders
list and the list's heading, checked against web/mt-browser.js, and the methods the leg saves) —, and
the inspect leg (ADR-021 D.3, D.9; slice WS-E8.3) — the page's wording it mirrors (checked against
web/mt-inspector.js), the doits it evaluates, its assessments of Inspector views and the synthetic
answers it renders, its indexed elements a page at a time (slice WS-E9.2) —, and the 0.1.x cuts'
legs of slice WS-E9.2 — the --workers leg's assessment of a reading (the owner's decision D43),
its doit, the page's wording it mirrors, and the flags --cancel and --workers offered —, and the
--attempts leg's Level 0 rendering (ADR-022 N.3; slice WS-E9.2): its assessment of the stubbed
renderings with the flag and without, its synthetic answers and the page's wording of the line;
and since slice WS-N1.2 (ADR-024 C.2, item 3) the browser it drives on Windows — Edge, else Chrome,
MT_BROWSER naming another — and its profile removed; and since slice WS-K12 (ADR-028 O.4 item 8)
the console problems it reports, a failed resource named by its path, the token redacted; and since
slice WS-E10.1 the pane menus' mirrors (which entry applies to a selection, the classes' hierarchy,
the empty protocols merged into the list) and the --menus leg; and since slice WS-E10.2 the --system
leg, offered, and its assessment of a System view's reading. The browser itself is not started
here. Runs from the repository root as
``python3 -m unittest tools/tests/test_browser_check.py`` and under
``python3 -B -m unittest discover -s tools/tests`` (scripts/check.sh)."""

from __future__ import annotations

import copy
import re
import sys
import unittest
from pathlib import Path

if str(Path(__file__).resolve().parent) not in sys.path:
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import helpers  # noqa: E402, F401  (puts tools/ on sys.path)
import browser_check as bc  # noqa: E402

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

    def test_forces_the_second_member_to_complete_ahead_under_a_window(self):
        # ADR-020 K.2's forced order (slice WS-E8.3): under a window above 0 the first member holds
        # after naming its process until the second has completed, so the second is a candidate
        # when position 0 is established; the order is declared before the script is installed,
        # and under a window of 0 neither the declaration nor the hold applies.
        doit = bc.family_doit("7")
        self.assertIn("RuntimeDiagnostics speculationWindow > 0 ifTrue: [ "
                      "script checkpoint: #familyFirstHeld7 for: 'member 7 1' occurrence: 1. "
                      "script checkpoint: #childCompleted for: 'member 7 2' occurrence: 1. "
                      "script order: #childCompleted before: #familyFirstHeld7 ].", doit)
        self.assertIn("(i = 1 and: [ RuntimeDiagnostics speculationWindow > 0 ]) ifTrue: "
                      "[ Checkpoint reach: #familyFirstHeld7 ].", doit)
        self.assertLess(doit.index("#familyFirstHeld7 for:"), doit.index("script install."))
        self.assertLess(doit.index("name: 'member 7 ' , i printString"), doit.index("Checkpoint reach: #familyFirstHeld7"))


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
        self.assertIn("'member 7 3' is running waiting on turn", bc.family_reason(shown, OWNER, MEMBER, NEXT))
        del shown["attempts"][2]
        self.assertFalse(bc.family_seen(shown, OWNER, MEMBER, NEXT))
        self.assertEqual("'member 7 3' is not listed", bc.family_reason(shown, OWNER, MEMBER, NEXT))

    def test_a_promoted_member_is_not_seen_and_the_reason_says_why(self):
        # The race slice WS-E8.3 found: a second member still running at the first establishment is
        # promoted to the head at its turn (ADR-020 J.3); the leg waits for the candidate the doit
        # forces and, should the bound pass, reports this reason.
        shown = view_ahead()
        shown["attempts"][1]["mode"] = "head"
        self.assertFalse(bc.family_seen(shown, OWNER, MEMBER, NEXT))
        reason = bc.family_reason(shown, OWNER, MEMBER, NEXT)
        self.assertIn("'member 7 2' is head where a candidate is expected under window 16", reason)
        self.assertIn("promoted it (ADR-020 J.3)", reason)

    def test_the_reasons_name_the_missing_part_of_the_held_state(self):
        self.assertIsNone(bc.family_reason(view_ahead(), OWNER, MEMBER, NEXT))
        self.assertEqual("the owner's attempt 'family 9' is not listed",
                         bc.family_reason(view_ahead(), "family 9", MEMBER, NEXT))
        shown = view_ahead()
        shown["attempts"][0]["family"]["frontier"] = 0
        self.assertIn("frontier is 0, not 1", bc.family_reason(shown, OWNER, MEMBER, NEXT))
        shown = view_ahead()
        shown["attempts"][1].update(member="running", waitKind=None)
        self.assertIn("'member 7 2' is running waiting on None, not complete waiting on turn",
                      bc.family_reason(shown, OWNER, MEMBER, NEXT))
        shown = view()
        shown["attempts"][1]["mode"] = "candidate"
        self.assertEqual("'member 7 2' is candidate where a head is expected under window 0",
                         bc.family_reason(shown, OWNER, MEMBER, NEXT))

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


SELECTION = {"package": "Web-Tools", "klass": "ToolSessionEditFixture", "side": "instance", "protocol": "fixture",
             "selector": "original", "classHash": None}


def event(kind, klass="ToolSessionEditFixture", side="instance", selector="original", epoch=41):
    return {"kind": kind, "class": klass, "side": side, "selector": selector, "epoch": epoch}


def class_event(kind, klass="ToolSessionEditFixture", epoch=42):
    return {"kind": kind, "class": klass, "side": None, "selector": None, "epoch": epoch}


BROWSER_JS = (Path(__file__).resolve().parents[2] / "web" / "mt-browser.js").read_text(encoding="utf-8")


class EditRefreshPlanTest(unittest.TestCase):
    """The browser's refresh logic on code.changed events (mt-browser.js's refreshPlan, mirrored by
    browser_check.edit_refresh_plan; ADR-021 C.7): exactly what changed is refreshed."""

    def test_a_method_change_of_another_method_refreshes_the_lists_only(self):
        for kind in bc.METHOD_KINDS:
            with self.subTest(kind=kind):
                self.assertEqual(bc.edit_refresh_plan(SELECTION, event(kind, selector="other")),
                                 {"lists": "protocols", "source": None})

    def test_a_change_elsewhere_in_the_tree_is_ignored(self):
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("methodAdded", klass="Integer")),
                         {"lists": None, "source": None})
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("methodChanged", side="class")),
                         {"lists": None, "source": None})
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("globalBound", selector=None, side=None)),
                         {"lists": None, "source": None})

    def test_the_shown_method_changed_elsewhere_reloads_or_marks(self):
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("methodChanged")),
                         {"lists": "protocols", "source": "reload"})
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("methodChanged"), dirty=True),
                         {"lists": "protocols", "source": "mark"})
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("methodRemoved"), dirty=True),
                         {"lists": "protocols", "source": "removed"})

    def test_an_own_change_refreshes_the_lists_only(self):
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("methodChanged"), own=True),
                         {"lists": "protocols", "source": None})
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("methodRemoved"), own=True, dirty=True),
                         {"lists": "protocols", "source": None})

    def test_without_a_shown_method_only_the_lists_refresh(self):
        selection = dict(SELECTION, selector=None)
        self.assertEqual(bc.edit_refresh_plan(selection, event("methodAdded", selector="fresh")),
                         {"lists": "protocols", "source": None})

    def test_class_and_package_changes_elsewhere_refresh_the_tree_keeping_the_pane(self):
        # Slice WS-E8.2: another class's or a package's change refreshes the lists only — the
        # packages, the selected package's classes, the shown class's protocols —, never the pane.
        for kind in bc.CLASS_KINDS:
            with self.subTest(kind=kind):
                self.assertEqual(bc.edit_refresh_plan(SELECTION, class_event(kind, klass="Integer")),
                                 {"lists": "tree", "source": None})
        for kind in bc.PACKAGE_KINDS:
            with self.subTest(kind=kind):
                self.assertEqual(bc.edit_refresh_plan(SELECTION, class_event(kind, klass="ToolSessionEditFixture")),
                                 {"lists": "tree", "source": None}, "a package's name is never the shown class")

    def test_the_shown_class_changed_elsewhere_reloads_or_marks_the_pane(self):
        for kind in ("classChanged", "classVersioned", "classDefined"):
            with self.subTest(kind=kind):
                self.assertEqual(bc.edit_refresh_plan(SELECTION, class_event(kind)), {"lists": "tree", "source": "class"})
                self.assertEqual(bc.edit_refresh_plan(SELECTION, class_event(kind), dirty=True),
                                 {"lists": "tree", "source": "classMark"})
        self.assertEqual(bc.edit_refresh_plan(SELECTION, class_event("classRemoved"), dirty=True),
                         {"lists": "tree", "source": "classRemoved"})

    def test_an_own_class_or_package_change_refreshes_nothing(self):
        # The operation that made it refreshes what it changed itself (mt-browser.js's #defineClass,
        # removeSelectedClass, definePackage, removeSelectedPackage).
        for kind in bc.CLASS_KINDS:
            with self.subTest(kind=kind):
                self.assertEqual(bc.edit_refresh_plan(SELECTION, class_event(kind), own=True), {"lists": None, "source": None})

    def test_a_retired_version_shown_takes_no_event(self):
        # An event names a class by its name, which finds the class bound to it, not the retired
        # version the selection's classHash shows.
        retired = dict(SELECTION, classHash=12345)
        self.assertEqual(bc.edit_refresh_plan(retired, event("methodChanged")), {"lists": None, "source": None})
        self.assertEqual(bc.edit_refresh_plan(retired, class_event("classVersioned")), {"lists": "tree", "source": None})

    def test_the_mirror_names_the_pages_kinds(self):
        for kind in bc.METHOD_KINDS + bc.CLASS_KINDS:
            self.assertIn(f"'{kind}'", BROWSER_JS)
        for source in ("'tree'", "'classMark'", "'classRemoved'", "'class'", "'reload'", "'mark'", "'removed'"):
            self.assertIn(source, BROWSER_JS)


def classification(kind, properties=(), possible=True, subclasses=(), text="the classifier's sentence", reason=None):
    return {"kind": kind, "properties": list(properties), "newVersionPossible": possible,
            "subclasses": list(subclasses), "text": text, "reason": reason}


class ClassificationViewTest(unittest.TestCase):
    """What the class pane shows for each classification kind and what Save does with it
    (mt-browser.js's classificationView, mirrored by browser_check.classification_view; ADR-021
    C.4, C.5, D.1; D37 question 12)."""

    def test_no_change_applies_nothing_unless_the_comment_changed(self):
        view = bc.classification_view(classification("noChange"))
        self.assertEqual((view["kind"], view["apply"], view["offer"]), ("noChange", False, False))
        self.assertEqual(view["label"], "No change: the header reads as the class is.")
        view = bc.classification_view(classification("noChange"), comment_changed=True)
        self.assertEqual((view["kind"], view["apply"], view["properties"]), ("ordinary", True, ["comment"]))
        self.assertEqual(view["label"], "An ordinary change (comment): applied in place.")

    def test_an_ordinary_change_applies_in_place(self):
        view = bc.classification_view(classification("ordinary", ["category"]))
        self.assertEqual((view["apply"], view["offer"]), (True, False))
        self.assertEqual(view["label"], "An ordinary change (category): applied in place.")
        self.assertEqual(bc.classification_view(classification("ordinary", ["category"]), True)["properties"],
                         ["category", "comment"])
        self.assertEqual(bc.classification_view(classification("ordinary", ["comment"]), True)["properties"], ["comment"])

    def test_other_instance_variables_apply_in_place(self):
        answer = classification("layoutChanging", ["instanceVariables"])
        view = bc.classification_view({**answer, "changes": {"open": False, "added": ["limit"], "removed": []}})
        self.assertEqual((view["apply"], view["offer"]), (True, False))
        self.assertIn("holds nil in every object that existed", view["label"])
        view = bc.classification_view({**answer, "changes": {"open": False, "added": [], "removed": [{"name": "limit", "objects": 0}]}})
        self.assertEqual((view["apply"], view["offer"], view["label"]), (True, False, ""))

    def test_an_open_question_is_neither_a_refusal_nor_an_offer(self):
        """Create new version is no answer to whether a new variable is an old one (D274)."""
        view = bc.classification_view({**classification("refused", ["instanceVariables"], False),
                                       "changes": {"open": True, "added": ["limit"], "removed": [{"name": "ceiling", "objects": 3}]}})
        self.assertEqual((view["kind"], view["apply"], view["offer"], view["label"]), ("open", False, False, ""))

    def test_the_question_says_how_many_objects_lose_what(self):
        removed = lambda **counts: [{"name": name, "objects": count} for name, count in counts.items()]
        for counts, text in (
            ({"limit": 412}, "412 objects have a value in `limit`. Remove it, and the values are gone."),
            ({"limit": 1}, "1 object has a value in `limit`. Remove it, and the value is gone."),
            ({"limit": 12408, "note": 0}, "12,408 objects have a value in `limit`. Remove it, and the values are gone."),
            ({"limit": 2, "note": 1}, "2 objects have a value in `limit` and 1 object has a value in `note`. Remove them, and the values are gone."),
            ({"limit": None}, "Objects may have a value in `limit`. Remove it, and the values are gone."),
            ({"limit": 0}, None), ({}, None)):
            self.assertEqual(bc.loss_text(removed(**counts)), text)

    def test_the_question_says_which_methods_have_to_come_along(self):
        user = lambda klass, selector, variable, why=None, side="instance": {"class": klass, "side": side, "selector": selector, "variable": variable, "why": why}
        self.assertEqual(bc.users_text([user("A", "fee", "limit")]),
                         "1 method uses `limit`. Correct it here, and it is saved together with the class.")
        self.assertEqual(bc.users_text([user("A", "fee", "limit"), user("A", "fee", "note"), user("B", "fee", "limit", side="class")]),
                         "2 methods use `limit` and `note`. Correct them here, and they are saved together with the class.")
        self.assertEqual(bc.users_text([user("A", "fee", "limit"), user("A", "atMost:", "ceiling", "has an argument that is called `limit`")]),
                         "1 method uses `limit`. 1 method can't take the new name without you. Correct them here, and they are saved together with the class.")

    def test_a_reason_says_what_to_write_instead(self):
        view = bc.classification_view(classification("descriptorChanging", ["instanceVariables"], reason="write b after a"))
        self.assertEqual((view["apply"], view["offer"]), (False, True))
        self.assertTrue(view["label"].startswith("The existing class can't take this change: write b after a. Create new version makes"))
        view = bc.classification_view(classification(
            "descriptorChanging", ["instanceVariables"], False, ["Child"], reason="write b after a",
            text="the existing class can't take this change: write b after a; a new version of a class with subclasses is refused (Child)"))
        self.assertEqual((view["apply"], view["offer"]), (False, False))
        self.assertEqual(view["label"], "The existing class can't take this change: write b after a; "
                                        "a new version of a class with subclasses is refused (Child).")

    def test_a_descriptor_changing_change_offers_a_new_version_when_one_is_possible(self):
        view = bc.classification_view(classification("descriptorChanging", ["fields"]))
        self.assertEqual((view["apply"], view["offer"]), (False, True))
        self.assertTrue(view["label"].startswith("The existing class can't take this change (fields). Create new version"))

    def test_without_a_new_version_the_subclasses_are_named(self):
        view = bc.classification_view(classification("descriptorChanging", ["instanceVariables"], False, ["Child", "Other"]))
        self.assertEqual((view["apply"], view["offer"]), (False, False))
        self.assertTrue(view["label"].endswith("and there is no new version: a new version of a class with subclasses is refused — "
                                               "Child, Other would stay under the retired class."))
        view = bc.classification_view(classification(
            "descriptorChanging", ["instanceVariables"], False,
            text="a descriptor-changing change of Foo (instanceVariables): never applied to the existing class (§28.6.1); "
                 "a new version recompiles the methods from their sources, which this image does not keep (manytalk build --no-sources)"))
        self.assertTrue(view["label"].endswith("and there is no new version: a new version recompiles the methods from their sources, "
                                               "which this image does not keep (manytalk build --no-sources)."))

    def test_a_refused_change_says_why(self):
        view = bc.classification_view(classification("refused", ["name"], False, text="a rename is refused: define the class anew"))
        self.assertEqual((view["apply"], view["offer"]), (False, False))
        self.assertEqual(view["label"], "Refused (name): a rename is refused: define the class anew")

    def test_an_unknown_kind_applies_nothing(self):
        view = bc.classification_view({"kind": "later", "text": "?"})
        self.assertEqual((view["apply"], view["offer"], view["label"]), (False, False, "Not classified (later): ?"))
        self.assertEqual(bc.classification_view(None)["label"], "Not classified (no kind): ")

    def test_the_synthetic_classifications_cover_every_kind(self):
        kinds = {bc.classification_view(answer, comment)["kind"] for _, answer, comment in bc.SYNTHETIC_CLASSIFICATIONS}
        self.assertEqual(kinds, {"noChange", "ordinary", "layoutChanging", "open", "descriptorChanging", "refused"})
        offers = [bc.classification_view(answer, comment)["offer"] for _, answer, comment in bc.SYNTHETIC_CLASSIFICATIONS]
        self.assertEqual(offers.count(True), 1)

    def test_the_mirror_words_the_labels_as_the_page_does(self):
        for fragment in ("No change: the header reads as the class is.", "): applied in place.",
                         "The existing class can't take this change (", "The existing class can't take this change: ",
                         "A new variable holds nil in every object that existed, until something is stored there.",
                         "Create new version makes a new class of this name with this header; the old one is retired, and its objects keep it.",
                         "a new version of a class with subclasses is refused — ", " would stay under the retired class",
                         ", and there is no new version: ", "Refused (", "Not classified (", "'no kind'",
                         " a value in ", "objects may have a value in ", ". Remove ", ", and the ", "'value is' : 'values are'",
                         " can't take the new name without you.", "Correct it here, and it is saved together with the class.",
                         "Correct them here, and they are saved together with the class."):
            self.assertIn(fragment, BROWSER_JS)


class NewClassAndListTest(unittest.TestCase):
    """New class…'s template and the classes list's marks (mt-browser.js's newClassTemplate,
    classDetail and classKey; ADR-021 D.1, C.5)."""

    def test_the_template_is_an_identity_class_of_the_package(self):
        self.assertEqual(bc.new_class_template("My-Package"),
                         "Class {\n\t#name : #MyClass,\n\t#superclass : #IdentityObject,\n\t#instVars : [ ],\n\t#category : 'My-Package'\n}")
        self.assertIn("#category : 'O''Brien'", bc.new_class_template("O'Brien"))
        for line in ("'Class {'", "'\\t#superclass : #IdentityObject,'", "'\\t#instVars : [ ],'"):
            self.assertIn(line, BROWSER_JS)
        self.assertIn(f"const CLASS_COMMENT_HINT = '{bc.CLASS_COMMENT_HINT}';", BROWSER_JS)
        # A comment nobody wrote is saved as none.
        self.assertIn("comment: blank ? null : comment };", BROWSER_JS)
        self.assertIn(f"const NEW_CLASS_NAME = '{bc.NEW_CLASS_NAME}';", BROWSER_JS)

    def test_a_retired_class_is_marked_with_its_version(self):
        self.assertEqual(bc.class_detail({"kind": "identity", "version": 1, "retired": False}), "")
        self.assertEqual(bc.class_detail({"kind": "value", "version": 1, "retired": False}), "value")
        self.assertEqual(bc.class_detail({"kind": "value", "version": 2, "retired": False}), "value · v2")
        self.assertEqual(bc.class_detail({"kind": "value", "version": 1, "retired": True}), "value · v1 retired")
        self.assertEqual(bc.class_detail({"kind": "identity", "retired": True}), "v1 retired")

    def test_a_retired_class_has_a_key_of_its_own(self):
        self.assertEqual(bc.class_key("Point"), "Point")
        self.assertEqual(bc.class_key("Point", 7), "Point@7")
        self.assertIn("`${name}@${classHash}`", BROWSER_JS)

    def test_the_leg_writes_a_value_class_header(self):
        header = bc.value_class_header("BrowserPoint7", "BrowserCheck7", ["x", "y"])
        self.assertIn("\t#superclass : #ValueObject,\n\t#kind : #value,\n\t#fields : [ #x, #y ],", header)
        self.assertTrue(header.endswith("\t#category : 'BrowserCheck7'\n}"))
        self.assertEqual(bc.edit_package_name("7"), "BrowserCheck7")
        self.assertEqual(bc.edit_class_name("7"), "BrowserPoint7")


class CompileErrorMarkerTest(unittest.TestCase):
    """The marker under the editor (mt-browser.js's compileErrorMarker): position, line, caret."""

    def test_marks_the_column_on_its_line_with_the_tabs_kept(self):
        source = bc.broken_method_source("7")
        self.assertEqual(bc.compile_error_marker(source, 2, 4, "undeclared variable bar"),
                         "line 2, column 4: undeclared variable bar\n\t^ bar baz\n\t  ^")

    def test_marks_the_first_line_and_clamps_the_column(self):
        self.assertEqual(bc.compile_error_marker("foo ^ 1", 1, 5, "expression expected"),
                         "line 1, column 5: expression expected\nfoo ^ 1\n    ^")
        self.assertEqual(bc.compile_error_marker("foo", 1, 99, "end of input"),
                         "line 1, column 4: end of input\nfoo\n   ^")
        self.assertEqual(bc.compile_error_marker("foo", 1, None, "x"), "line 1, column 1: x\nfoo\n^")

    def test_without_a_usable_position_the_message_alone(self):
        self.assertEqual(bc.compile_error_marker("foo", None, None, "cannot compile"), "compile error: cannot compile")
        self.assertEqual(bc.compile_error_marker("foo", 3, 1, "late"), "compile error: late")


class EditSourcesTest(unittest.TestCase):
    def test_the_saved_method_names_its_run(self):
        source = bc.edit_method_source("7")
        self.assertTrue(source.startswith("browserCheck7\n\t"))
        self.assertIn("^ 'checked 7'", source)
        self.assertIn("^ 'changed 7'", bc.edit_method_source("7", "changed"))
        self.assertEqual(bc.broken_method_source("7").split("\n")[1], "\t^ bar baz")


class ReferencesMirrorTest(unittest.TestCase):
    """The method menu's list (ADR-022 J row 7; slice WS-E9.1): one method's label and detail and
    the list's heading (mt-browser.js's referenceLabel and referencesHeading, mirrored by
    browser_check.reference_label and references_heading), and the methods the leg saves."""

    def test_a_method_is_labelled_by_its_class_side_and_selector(self):
        row = {"class": "PackageManager", "side": "instance", "selector": "printOn:", "package": "System", "protocol": "printing"}
        self.assertEqual(bc.reference_label(row), {"label": "PackageManager >> printOn:", "detail": "System · printing"})
        self.assertEqual(bc.reference_label(dict(row, side="class", selector="new"))["label"], "PackageManager class >> new")

    def test_a_method_that_went_has_no_detail_to_navigate_by(self):
        row = {"class": "Gone", "side": "instance", "selector": "foo", "package": None, "protocol": None}
        self.assertEqual(bc.reference_label(row), {"label": "Gone >> foo", "detail": ""})
        self.assertEqual(bc.reference_label(dict(row, package="P"))["detail"], "P")

    def test_the_heading_says_what_and_how_many(self):
        self.assertEqual(bc.references_heading("code.implementors", {"selector": "foo", "total": 1}, 1),
                         "Implementors of #foo  ·  1 method")
        self.assertEqual(bc.references_heading("code.senders", {"selector": "foo:", "total": 2}, 2),
                         "Senders of #foo:  ·  2 methods")
        self.assertEqual(bc.references_heading("code.senders", {"selector": "foo", "total": 0}, 0),
                         "Senders of #foo  ·  0 methods")
        self.assertEqual(bc.references_heading("code.implementors", {"selector": "printOn:", "total": 131}, 100),
                         "Implementors of #printOn:  ·  100 of 131 methods")
        self.assertEqual(bc.references_heading("code.implementors", {"selector": "x"}, 3), "Implementors of #x  ·  3 methods")

    def test_the_mirror_follows_the_page(self):
        for line in ("export function referenceLabel(row) {",
                     "label: `${row.class}${side} >> ${row.selector}`,",
                     "export function referencesHeading(operation, answer, shown) {",
                     "const what = operation === 'code.senders' ? 'Senders' : 'Implementors';",
                     "const count = shown >= total ? `${total} method${total === 1 ? '' : 's'}` : `${shown} of ${total} methods`;",
                     f"const REFERENCES_PAGE = {bc.REFERENCES_PAGE};",
                     "selectors: [['Implementors', 'implementors'], ['Senders', 'senders'], null, ['New method…', 'newMethod'], ['Remove method…', 'removeMethod']],",
                     f"selectors: '{bc.METHOD_MENU}' }};",
                     "menu.setAttribute('role', 'menu');",
                     "item.setAttribute('role', 'menuitem');",
                     "button.setAttribute('aria-haspopup', 'menu');"):
            self.assertIn(line, BROWSER_JS)
        self.assertEqual(bc.REFERENCE_ENTRIES, ["Implementors", "Senders"])
        self.assertEqual(bc.METHOD_ENTRIES, ["Implementors", "Senders", "New method…", "Remove method…"])

    def test_the_leg_saves_a_sender_from_a_block_and_a_second_implementor(self):
        caller = bc.edit_caller_source("7")
        self.assertTrue(caller.startswith("browserCaller7\n\t"))
        self.assertIn("collect: [ :each | self browserCheck7 ]", caller)
        self.assertEqual(bc.edit_class_side_source("7").split("\n")[0], "browserCheck7")


class MenusMirrorTest(unittest.TestCase):
    """The pane menus (slice WS-E10.1): which entry applies to a selection, the classes' hierarchy
    and the empty protocols merged into the list (mt-browser.js's menuEnabled, classTree and
    mergeEmptyProtocols, mirrored by browser_check.menu_enabled, class_tree and
    merge_empty_protocols), the menus' entries and buttons checked against the page, the Class
    references list's heading, the --menus leg offered and the classes and methods it makes."""

    NONE = {"package": None, "klass": None, "classHash": None, "protocol": None, "selector": None, "readOnly": False}

    def enabled(self, **state):
        selection = dict(self.NONE, **state)
        return {action: bc.menu_enabled(action, selection) for actions in bc.MENU_ACTIONS.values() for action in actions}

    def test_without_a_selection_only_find_class_and_new_package_apply(self):
        self.assertEqual({action for action, on in self.enabled().items() if on}, {"findClass", "newPackage"})

    def test_a_package_allows_its_removal_export_and_a_new_class(self):
        on = self.enabled(package="My-Package")
        self.assertTrue(on["removePackage"] and on["exportPackage"] and on["newClass"])
        self.assertFalse(on["classReferences"] or on["newProtocol"] or on["newMethod"])
        unpackaged = self.enabled(package="(unpackaged)")
        self.assertFalse(unpackaged["removePackage"] or unpackaged["newClass"])
        self.assertTrue(unpackaged["exportPackage"])

    def test_edit_package_applies_to_a_package_of_the_registry_and_says_why_not(self):
        # slice WS-K45: never (unpackaged), never a package of the kernel under a project
        self.assertTrue(self.enabled(package="My-Package")["editPackage"])
        self.assertFalse(self.enabled(package="(unpackaged)")["editPackage"])
        self.assertFalse(self.enabled(package="Kernel-Objects", kernelPackage=True)["editPackage"])
        self.assertFalse(self.enabled()["editPackage"])
        reason = lambda **state: bc.menu_reason("editPackage", dict(self.NONE, **state))
        self.assertIsNone(reason(package="My-Package"))
        self.assertIn("a package of the kernel", reason(package="Kernel-Objects", kernelPackage=True))
        self.assertIn("ADR-035 B.5", reason(package="Kernel-Objects", kernelPackage=True))
        self.assertIn("no record to edit", reason(package="(unpackaged)"))
        self.assertIn("Select a package", reason())
        self.assertIsNone(bc.menu_reason("removePackage", dict(self.NONE, package="(unpackaged)")))
        self.assertEqual(bc.package_text(["A", "B"], "c"), "requires A B\n\nc")
        self.assertEqual(bc.package_text([], None), "requires (none)\n\n")

    def test_a_bound_class_allows_what_changes_it_and_a_retired_one_only_reading(self):
        bound = self.enabled(package="P", klass="Foo")
        self.assertTrue(all(bound[action] for action in ("classReferences", "newClass", "removeClass", "exportClass", "newProtocol", "newMethod")))
        self.assertFalse(bound["removeProtocol"] or bound["implementors"] or bound["removeMethod"])
        retired = self.enabled(package="P", klass="Foo", classHash=42, protocol="accessing", selector="x")
        self.assertFalse(any(retired[action] for action in ("classReferences", "removeClass", "exportClass", "newProtocol", "removeProtocol",
                                                            "newMethod", "removeMethod")))
        self.assertTrue(retired["implementors"] and retired["senders"])

    def test_a_protocol_and_a_method_allow_their_removal_unless_read_only(self):
        on = self.enabled(package="P", klass="Foo", protocol="accessing", selector="x")
        self.assertTrue(on["removeProtocol"] and on["removeMethod"] and on["implementors"] and on["senders"])
        derived = self.enabled(package="P", klass="Foo", protocol="class initialization", selector="initializeDeclaredBindings", readOnly=True)
        self.assertFalse(derived["removeMethod"])
        self.assertTrue(derived["implementors"] and derived["removeProtocol"])

    def test_the_hierarchy_places_classes_under_their_superclasses(self):
        entries = [{"name": "Alone", "superclass": "IdentityObject", "superclassPackage": "Kernel-Objects"},
                   {"name": "Circle", "superclass": "Shape", "superclassPackage": "P"},
                   {"name": "Root", "superclass": None, "superclassPackage": None},
                   {"name": "Shape", "superclass": "IdentityObject", "superclassPackage": "Kernel-Objects"},
                   {"name": "Shape", "superclass": "IdentityObject", "superclassPackage": "Kernel-Objects", "retired": True},
                   {"name": "Square", "superclass": "Shape", "superclassPackage": "P"},
                   {"name": "Value", "superclass": "ValueObject", "superclassPackage": "Kernel-Objects"}]
        rows = [(row["name"], row["depth"], row["foreign"], row["package"]) for row in bc.class_tree(entries)]
        self.assertEqual(rows, [("Root", 0, False, None), ("IdentityObject", 0, True, "Kernel-Objects"), ("Alone", 1, False, None),
                                ("Shape", 1, False, None), ("Circle", 2, False, None), ("Square", 2, False, None),
                                ("Shape", 1, False, None), ("ValueObject", 0, True, "Kernel-Objects"), ("Value", 1, False, None)])
        self.assertTrue(bc.class_tree(entries)[6]["retired"])
        self.assertEqual(bc.class_tree([]), [])

    def test_empty_protocols_are_inserted_where_they_sort(self):
        protocols = [{"name": "accessing", "selectors": ["x"]}, {"name": "printing", "selectors": ["printOn:"]}]
        merged = bc.merge_empty_protocols(protocols, ["zeta", "drafts", "accessing", "Upper"])
        self.assertEqual([entry["name"] for entry in merged], ["Upper", "accessing", "drafts", "printing", "zeta"])
        self.assertEqual(merged[2], {"name": "drafts", "selectors": [], "empty": True})
        self.assertEqual(merged[1], protocols[0])
        self.assertEqual(bc.merge_empty_protocols(protocols, []), protocols)

    def test_the_class_references_heading_names_the_class(self):
        self.assertEqual(bc.references_heading("code.references", {"name": "Foo", "total": 2}, 2), "References to Foo  ·  2 methods")
        self.assertEqual(bc.references_heading("code.references", {"name": "Foo", "total": 150}, 100),
                         "References to Foo  ·  100 of 150 methods")

    def test_the_mirror_follows_the_page(self):
        for line in ("export function menuEnabled(action, state) {",
                     "export function classTree(entries) {",
                     "export function mergeEmptyProtocols(protocols, empty) {",
                     "return `References to ${answer.name}  ·  ${count}`;",
                     "const at = merged.findIndex((entry) => entry.name > name);",
                     "if (parent !== null && parent !== entry.name && bound.has(parent)) {",
                     "return boundClass && state.selector !== null && state.readOnly !== true;",
                     "return boundClass && state.protocol !== null;",
                     "return realPackage && state.kernelPackage !== true;",
                     "export function menuReason(action, state) {",
                     "return `${UNPACKAGED} holds the classes declared at run time: it has no record to edit`;",
                     "return `${state.package} is a package of the kernel: under a project its record is the release's and is never changed`;",
                     "return `requires ${(requires ?? []).join(' ') || '(none)'}\\n\\n${comment ?? ''}`;",
                     "const PROTOCOLS_KEY = 'manytalk.browser.protocols';",
                     "sessionStorage.setItem(SELECTION_KEY, JSON.stringify({ ...selection, hierarchy }));"):
            self.assertIn(line, BROWSER_JS)
        buttons = re.search(r"const MENU_BUTTONS = \{(.*?)\};", BROWSER_JS).group(1)
        self.assertEqual(dict(re.findall(r"(\w+): '([^']*)'", buttons)), bc.MENU_BUTTONS)
        entries = re.search(r"const MENU_ENTRIES = \{(.*?)\n\};", BROWSER_JS, re.DOTALL).group(1)
        for pane in bc.MENU_ENTRIES:
            listed = re.search(pane + r": \[(.*?)\],?\n", entries + "\n", re.DOTALL).group(1)
            pairs = re.findall(r"\['([^']*)', '([^']*)'\]", listed)
            self.assertEqual([label for label, _ in pairs], bc.MENU_ENTRIES[pane])
            self.assertEqual([action for _, action in pairs], bc.MENU_ACTIONS[pane])

    def test_the_leg_is_offered_and_makes_classes_of_its_own(self):
        import browser_legs
        source = (Path(__file__).resolve().parents[1] / "browser_check.py").read_text(encoding="utf-8")
        self.assertIn("--menus", browser_legs.offered_flags(source))
        self.assertEqual(browser_legs.section_key("--menus"), "menus")
        names = bc.menus_class_names("7")
        self.assertEqual(names, {"shape": "BrowserMenuShape7", "circle": "BrowserMenuCircle7", "alone": "BrowserMenuAlone7"})
        self.assertIn("#superclass : #BrowserMenuShape7,", bc.menus_header(names["circle"], names["shape"], "BrowserMenus7"))
        methods = bc.menus_methods(names)
        self.assertEqual([(klass, protocol) for klass, _, protocol in methods],
                         [(names["circle"], "geometry"), (names["circle"], "geometry"), (names["alone"], "access")])
        self.assertIn("collect: [ :each | BrowserMenuShape7 ]", methods[2][1])


STYLE_CSS = (Path(__file__).resolve().parents[2] / "web" / "style.css").read_text(encoding="utf-8")
HEADER, COMMENT = {"min": 143.0, "base": 24.0}, {"min": 39.0, "base": 24.0}


def rules_with(declaration):
    """The selectors of style.css's rules that hold `declaration`, their whitespace folded."""
    css = re.sub(r"/\*.*?\*/", "", STYLE_CSS, flags=re.DOTALL)
    found = []
    for chunk in css.split("}"):
        if "{" in chunk:
            head, body = chunk.rsplit("{", 1)
            if declaration in body:
                found.append(" ".join(head.split("{")[-1].split()))
    return found


class DividerSplitTest(unittest.TestCase):
    """Where the class pane's divider puts the boundary (mt-browser.js's dividerSplit, mirrored by
    browser_check.divider_split; slice WS-K9) and the style sheet's share it sets."""

    def test_the_definition_goes_where_the_pointer_goes(self):
        placed = bc.divider_split(200.0, 400.0, HEADER, COMMENT)
        self.assertEqual((placed["header"], placed["comment"]), (200.0, 200.0))
        self.assertAlmostEqual(placed["split"], 100.0 * (200 - 24) / (400 - 48))

    def test_each_pane_keeps_its_minimum(self):
        self.assertEqual(bc.divider_split(100.0, 400.0, HEADER, COMMENT)["header"], 143.0)
        low = bc.divider_split(390.0, 400.0, HEADER, COMMENT)
        self.assertEqual((low["header"], low["comment"]), (361.0, 39.0))

    def test_without_room_the_definition_keeps_its_minimum(self):
        # The class pane overflows its source pane, which scrolls: both panes at their minimums.
        crowded = bc.divider_split(160.0, 150.0, HEADER, COMMENT)
        self.assertEqual(crowded["header"], 143.0)
        self.assertEqual(crowded["split"], 100.0)

    def test_nothing_laid_out_has_no_split(self):
        self.assertIsNone(bc.divider_split(0.0, 0.0, HEADER, COMMENT)["split"])

    def test_the_style_sheets_default_is_two_to_one(self):
        # The definition grows from its padding by two thirds of the rest, as flex 2 and 1 did.
        growable = 400.0 - 48.0
        self.assertAlmostEqual(bc.divider_split(24.0 + 2 * growable / 3, 400.0, HEADER, COMMENT)["split"], 66.667, places=3)
        self.assertIn("--mt-browser-split: 66.667;\n  --mt-browser-rest: 33.333;", STYLE_CSS)

    def test_the_mirror_follows_the_page(self):
        for line in ("export function dividerSplit(wanted, total, header, comment) {",
                     "const high = Math.max(header.min, total - comment.min);",
                     "const height = Math.min(Math.max(wanted, header.min), high);",
                     "const growable = total - header.base - comment.base;",
                     "this.#classPane.style.setProperty('--mt-browser-split', split.toFixed(3));",
                     "this.#classPane.style.setProperty('--mt-browser-rest', (100 - split).toFixed(3));",
                     "divider.setAttribute('role', 'separator');",
                     "divider.setAttribute('aria-orientation', 'horizontal');"):
            self.assertIn(line, BROWSER_JS)
        for line in ("flex: var(--mt-browser-split) 1 0%;", "flex: var(--mt-browser-rest) 1 0%;", "cursor: row-resize;"):
            self.assertIn(line, STYLE_CSS)
        # two properties, no calc() in a flex factor
        self.assertNotIn("calc(", "".join(re.findall(r"flex:[^;]*;", STYLE_CSS)))


def panes(header, comment, bar=600.0, now=None):
    """A class pane as browser_check.class_panes answers it, the divider's ARIA values those of the
    heights in whole per cents unless `now` says otherwise."""
    state = {"header": dict(HEADER, height=header, lineHeight=19.5, resize="none"),
             "comment": dict(COMMENT, height=comment, lineHeight=19.5, resize="none"), "barTop": bar}
    state["divider"] = {key: round(value) for key, value in bc.divider_values(state).items()}
    state["divider"]["focused"] = True
    if now is not None:
        state["divider"]["now"] = now
    return state


class DividerAssessmentTest(unittest.TestCase):
    """One move of the divider as the --edit leg assesses it (assess_divider_move; slice WS-K9)."""

    def test_the_aria_values_are_the_definitions_share(self):
        self.assertEqual(bc.divider_values(panes(200.0, 200.0)), {"now": 50.0, "min": 35.75, "max": 90.25})
        crowded = bc.divider_values(panes(143.0, 39.0))
        self.assertEqual(crowded["min"], crowded["max"])
        for line in ("const percent = (height) => String(Math.round((100 * height) / panes.total));",
                     "const high = Math.max(low, panes.total - panes.comment.min);",
                     "new ResizeObserver(() => this.#updateDivider()).observe(this.#headerEditor);"):
            self.assertIn(line, BROWSER_JS)

    def test_a_move_that_trades_height_passes(self):
        verdict = bc.assess_divider_move(panes(200.0, 200.0), panes(240.0, 160.0), 240.0)
        self.assertTrue(verdict["ok"], verdict["checks"])
        self.assertEqual(verdict["header"], [200.0, 240.0])

    def test_each_departure_fails_its_own_check(self):
        before = panes(200.0, 200.0)
        departures = {
            "moved": (panes(200.0, 200.0), 200.0),
            "opposite": (panes(240.0, 200.0, bar=640.0), 240.0),
            "where": (panes(220.0, 180.0), 240.0),
            "minimums": (panes(370.0, 30.0), 370.0),
            "bar_kept": (panes(240.0, 160.0, bar=610.0), 240.0),
            "aria": (panes(240.0, 160.0, now=50), 240.0),
        }
        for check, (after, expected) in departures.items():
            with self.subTest(check=check):
                verdict = bc.assess_divider_move(before, after, expected)
                self.assertFalse(verdict["ok"])
                self.assertFalse(verdict["checks"][check])


def method(editor_top, editor_height, bar_height=43.0, viewport=713.0, resize="none", gap=0.0):
    """The method view as browser_check.method_panes answers it: the bar `gap` pixels under the editor."""
    bar_top = editor_top + editor_height + gap
    return {"editor": {"top": editor_top, "bottom": editor_top + editor_height, "height": editor_height, "resize": resize},
            "bar": {"top": bar_top, "bottom": bar_top + bar_height, "height": bar_height, "resize": "visible"},
            "viewport": viewport}


class LoneEditorAssessmentTest(unittest.TestCase):
    """The method editor alone above its tool bar as the --edit leg assesses it when the window grows
    (assess_lone_editor; slice WS-K9)."""

    def test_the_editor_takes_the_new_height_and_the_bar_stays_at_the_bottom(self):
        verdict = bc.assess_lone_editor(method(375.0, 254.0), method(375.0, 404.0, viewport=863.0), 150)
        self.assertTrue(verdict["ok"], verdict["checks"])
        back = bc.assess_lone_editor(method(375.0, 404.0, viewport=863.0), method(375.0, 254.0), -150)
        self.assertTrue(back["ok"], back["checks"])

    def test_each_departure_fails_its_own_check(self):
        before = method(375.0, 254.0)
        departures = {
            "no_grip": method(375.0, 404.0, viewport=863.0, resize="vertical"),
            "editor_fills": method(375.0, 254.0, viewport=863.0),
            "bar_height_kept": method(375.0, 394.0, bar_height=53.0, viewport=863.0),
            "bar_under_editor": method(375.0, 394.0, viewport=863.0, gap=10.0),
            "bar_at_bottom": method(375.0, 384.0, viewport=863.0),
        }
        for check, after in departures.items():
            with self.subTest(check=check):
                verdict = bc.assess_lone_editor(before, after, 150)
                self.assertFalse(verdict["ok"])
                self.assertFalse(verdict["checks"][check])


class GripTest(unittest.TestCase):
    """A handle only where it works and trades space (slice WS-K9): the package pane's comment, a
    form field and no growing flex item, keeps its grip; every other text area has none."""

    def test_only_the_package_comment_keeps_a_grip(self):
        self.assertEqual(set(bc.TEXT_AREA_GRIPS), set(bc.TEXT_AREAS))
        self.assertEqual([name for name, grip in bc.TEXT_AREA_GRIPS.items() if grip != "none"], ["packageComment"])
        self.assertEqual(rules_with("resize: vertical"), [".mt-browser-package-comment"])
        self.assertEqual(sorted(rules_with("resize: none")),
                         sorted([".mt-workspace-text", ".mt-browser-editor", ".mt-browser-export-text",
                                 ".mt-browser-question-source", ".mt-browser-header, .mt-browser-comment"]))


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


INSPECTOR_JS = (Path(__file__).resolve().parents[2] / "web" / "mt-inspector.js").read_text(encoding="utf-8")


class InspectorMirrorTest(unittest.TestCase):
    """The page's wording the --inspect leg compares with (mt-inspector.js's kindLabel,
    describeDescriptor and ownerSentence, mirrored by browser_check; ADR-021 D.3, slice WS-E8.3)."""

    def test_kinds_are_named_as_the_page_names_them(self):
        self.assertEqual([bc.inspector_kind_label(kind) for kind in ("identity", "value", "class", "protocol")],
                         ["identity object", "value", "class", "protocol object"])
        self.assertEqual(bc.inspector_kind_label("later"), "later")
        self.assertEqual(bc.inspector_kind_label(None), "")
        for label in bc.INSPECTOR_KIND_LABELS.values():
            self.assertIn(f"'{label}'", INSPECTOR_JS)

    def test_a_descriptor_is_one_line_with_its_domain(self):
        self.assertEqual(bc.inspector_descriptor_text({"version": 1, "fields": ["numerator", "denominator"],
                                                       "equalityKey": ["numerator", "denominator"], "domain": "numeric"}),
                         "version 1 · fields numerator, denominator · equality key numerator, denominator · numeric domain")
        self.assertEqual(bc.inspector_descriptor_text({"version": 2, "fields": [], "equalityKey": [], "domain": 41}),
                         "version 2 · fields none · equality key none · nominal domain 41")
        self.assertEqual(bc.inspector_descriptor_text(None), "")

    def test_the_owner_sentences_follow_the_domain(self):
        self.assertEqual(bc.inspector_owner_sentence({"domain": "process", "pid": 12, "actor": None, "referenceFree": False}),
                         "Owned by process 12.")
        self.assertEqual(bc.inspector_owner_sentence({"domain": "actor", "pid": None, "actor": 99, "referenceFree": False}),
                         "Owned by the actor whose reference hash is 99 (the referenceHash of the Processes view's Actors).")
        self.assertEqual(bc.inspector_owner_sentence({"domain": "value", "pid": None, "actor": None, "referenceFree": True}),
                         "A value: no owner. Reference-free.")
        self.assertEqual(bc.inspector_owner_sentence({"domain": "later"}), "Owned by the domain later.")
        self.assertEqual(bc.inspector_owner_sentence(None), "")
        for domain in ("shared", "image", "value", "runtime", "readOnly", "escrow", "discarded", "retired"):
            with self.subTest(domain=domain):
                sentence = bc.inspector_owner_sentence({"domain": domain})
                self.assertIn(sentence.replace("'", "\\'"), INSPECTOR_JS, "the page says the same")


class InspectDoitTest(unittest.TestCase):
    def test_the_foreign_holder_holds_an_actors_alias(self):
        doit = bc.foreign_holder_doit("7")
        self.assertIn("Actor spawn: ToolSessionInspectFixture with: (ActorSpec named: 'inspect keeper 7')", doit)
        self.assertIn("envelope := ToolSessionInspectFixture argumentFor: [ Array with: #secret7 with: 42 ].", doit)
        self.assertLess(doit.index("root := envelope root."), doit.index("keeper send: #keep: with: envelope."))
        self.assertIn("(keeper request: #yourself) value.", doit)
        self.assertTrue(doit.endswith("ToolSessionInspectFixture holding: root"))
        self.assertEqual(doit.count("["), doit.count("]"))

    def test_the_shared_object_lives_in_a_region_another_process_created(self):
        doit = bc.shared_object_doit("7")
        self.assertTrue(doit.startswith("[ | shared | shared := SharedRegion create."))
        self.assertIn("shared allocateDuring: [ OrderedCollection new add: #shared7; add: 2; yourself ]", doit)
        self.assertTrue(doit.endswith("] future value"))
        self.assertEqual(doit.count("["), doit.count("]"))


def value_view() -> dict:
    """An Inspector view as browser_check.inspect_view answers it for 3/4."""
    descriptor = {"version": 1, "fields": ["numerator", "denominator"], "equalityKey": ["numerator", "denominator"],
                  "domain": "numeric"}
    owner = {"domain": "value", "pid": None, "actor": None, "referenceFree": True}
    return {
        "state": "shown", "selectedView": "inspector", "kindBadge": "value",
        "object": {"ref": 1, "className": "Fraction", "printString": "(3/4)", "kind": "value", "identityHash": 5,
                   "hash": 5, "isValue": True, "retired": False, "descriptor": descriptor},
        "summary": {"descriptor": bc.inspector_descriptor_text(descriptor)},
        "fieldRows": [{"name": "numerator", "readable": "true", "ref": "", "cells": ["numerator", "SmallInteger", "3", ""], "button": False},
                      {"name": "denominator", "readable": "true", "ref": "", "cells": ["denominator", "SmallInteger", "4", ""], "button": False}],
        "owner": owner, "ownerText": bc.inspector_owner_sentence(owner),
        "badges": list(bc.INSPECTOR_BADGES),
        "idLine": "Object ID: not observed — Observe ID asks for it, and observing an ID reserves it for good (§2.5).",
    }


def identity_view() -> dict:
    """An Inspector view for the OrderedCollection of 3 and 4, which the session's evaluator actor
    owns (its turns run the evaluations; slice WS-E9.0)."""
    owner = {"domain": "actor", "pid": None, "actor": 77, "referenceFree": False}
    return {
        "state": "shown", "kindBadge": "identity object",
        "object": {"ref": 2, "className": "OrderedCollection", "printString": "an OrderedCollection(3 4)",
                   "kind": "identity", "identityHash": 6, "hash": 7, "isValue": False, "retired": False},
        "fieldRows": [{"name": "array", "readable": "true", "ref": "3", "cells": ["array", "Array", "#(nil nil 3 4)", "Inspect"], "button": True},
                      {"name": "firstIndex", "readable": "true", "ref": "", "cells": ["firstIndex", "SmallInteger", "3", ""], "button": False},
                      {"name": "lastIndex", "readable": "true", "ref": "", "cells": ["lastIndex", "SmallInteger", "4", ""], "button": False}],
        "owner": owner, "ownerText": bc.inspector_owner_sentence(owner),
        "idLine": "Object ID: not observed — Observe ID asks for it, and observing an ID reserves it for good (§2.5).",
    }


def not_readable_view() -> dict:
    """An Inspector view of another principal's object."""
    owner = {"domain": "actor", "pid": None, "actor": 99, "referenceFree": False}
    return {
        "state": "notReadable",
        "refusal": {"tag": "notReadable", "reason": "OwnershipError", "className": "Array", "text": "not readable from this session: …"},
        "lead": "An Array, not readable from this session (OwnershipError): …",
        "summary": {}, "fieldRows": [], "buttons": {"Back": True, "Refresh": True, "Observe ID": False, "Release": True},
        "owner": owner, "ownerText": bc.inspector_owner_sentence(owner),
    }


class InspectAssessmentTest(unittest.TestCase):
    """The --inspect leg's assessments over Inspector views (ADR-021 D.3, D.9)."""

    def test_the_expected_views_pass(self):
        for assess, shown in ((bc.assess_value_view, value_view()), (bc.assess_identity_view, identity_view()),
                              (bc.assess_not_readable_view, not_readable_view())):
            with self.subTest(assess=assess.__name__):
                ok, checks = assess(shown)
                self.assertTrue(ok, checks)

    def test_each_departure_fails_its_own_check(self):
        cases = [
            (bc.assess_value_view, value_view, "kind", lambda v: v.update(kindBadge="identity object")),
            (bc.assess_value_view, value_view, "hash", lambda v: v["object"].update(hash=6)),
            (bc.assess_value_view, value_view, "descriptor", lambda v: v["summary"].update(descriptor="version 1")),
            (bc.assess_value_view, value_view, "fields", lambda v: v["fieldRows"][0].update(button=True)),
            (bc.assess_value_view, value_view, "owner", lambda v: v.update(ownerText="Owned by process 1.")),
            (bc.assess_value_view, value_view, "no_id_unasked", lambda v: v.update(idLine="Object ID: 12")),
            (bc.assess_identity_view, identity_view, "class", lambda v: v["object"].update(descriptor={})),
            (bc.assess_identity_view, identity_view, "fields", lambda v: v["fieldRows"][0].update(button=False)),
            (bc.assess_identity_view, identity_view, "owner", lambda v: v["owner"].update(domain="process", pid=9, actor=None)),
            (bc.assess_not_readable_view, not_readable_view, "refusal", lambda v: v["refusal"].update(reason="AccessSuspended")),
            (bc.assess_not_readable_view, not_readable_view, "nothing_shown", lambda v: v.update(summary={"className": "Array"})),
            (bc.assess_not_readable_view, not_readable_view, "nothing_shown", lambda v: v["buttons"].update({"Observe ID": True})),
            (bc.assess_not_readable_view, not_readable_view, "lead", lambda v: v.update(lead="An Array")),
        ]
        for assess, make, check, spoil in cases:
            with self.subTest(assess=assess.__name__, check=check):
                shown = make()
                spoil(shown)
                ok, checks = assess(shown)
                self.assertFalse(ok)
                self.assertFalse(checks[check])


class SyntheticInspectTest(unittest.TestCase):
    def test_the_synthetic_answers_are_consistent(self):
        answers = bc.SYNTHETIC_INSPECT
        obj = answers["inspect.object"]
        self.assertEqual(obj["kind"], "value")
        self.assertTrue(obj["isValue"] and obj["retired"])
        self.assertIsInstance(obj["descriptor"]["domain"], int, "a nominal domain, by its number")
        self.assertEqual(obj["descriptor"]["fields"], [field["name"] for field in answers["inspect.fields"]])
        unreadable = [field for field in answers["inspect.fields"] if not field["readable"]]
        self.assertEqual([field["ref"] for field in unreadable], [9302])
        self.assertTrue(all(field["printString"] is None for field in unreadable))
        self.assertEqual(set(answers["diag.owner"]) - {"field5"}, {"domain", "pid", "actor", "referenceFree"})
        self.assertEqual(bc.SYNTHETIC_NOT_READABLE["tag"], "notReadable")
        self.assertIn("not readable from this session", bc.SYNTHETIC_NOT_READABLE["text"])


def elements_view(start: int, stop: int, previous: bool, following: bool) -> dict:
    """An Inspector view of browser_check.INSPECT_ELEMENTS showing the page start..stop."""
    rows = [{"index": str(i), "readable": "true", "ref": "", "cells": [str(i), "SmallInteger", str(i), ""], "button": False}
            for i in range(start, stop + 1)]
    return {"elements": {"ref": 4, "size": 150, "from": start, "limit": bc.ELEMENTS_PAGE, "elements": []},
            "elementRows": rows, "pager": {"previous": previous, "next": following},
            "elementsNote": f"150 indexed elements; showing {start}–{stop}, 64 a page, read through basicAt: (§28.1)"}


def nested_view() -> dict:
    """An Inspector view of browser_check.INSPECT_NESTED."""
    return {"elementRows": [{"index": "1", "readable": "true", "ref": "9", "cells": ["1", "OrderedCollection", "an OrderedCollection()", "Inspect"], "button": True},
                            {"index": "2", "readable": "true", "ref": "", "cells": ["2", "SmallInteger", "7", ""], "button": False}]}


class ElementsAssessmentTest(unittest.TestCase):
    """The inspect leg's indexed elements (inspect.elements' paging; slice WS-E9.2)."""

    def pages(self):
        return (elements_view(1, 64, False, True), elements_view(65, 128, True, True), elements_view(129, 150, True, False),
                elements_view(65, 128, True, True), nested_view())

    def test_the_pages_pass(self):
        ok, checks = bc.assess_elements_pages(*self.pages())
        self.assertTrue(ok, checks)

    def test_each_departure_fails_its_own_check(self):
        first, second, third, back, nested = self.pages()
        wrong_end = copy.deepcopy(third)
        wrong_end["pager"]["next"] = True
        self.assertFalse(bc.assess_elements_pages(first, second, wrong_end, back, nested)[1]["last"])
        short = elements_view(1, 63, False, True)
        self.assertFalse(bc.assess_elements_pages(short, second, third, back, nested)[1]["first"])
        flat = copy.deepcopy(nested)
        flat["elementRows"][0]["button"] = False
        self.assertFalse(bc.assess_elements_pages(first, second, third, back, flat)[1]["nested"])

    def test_the_page_is_the_inspectors(self):
        source = (Path(__file__).resolve().parents[2] / "web" / "mt-inspector.js").read_text(encoding="utf-8")
        self.assertIn(f"export const ELEMENTS_PAGE = {bc.ELEMENTS_PAGE};", source)
        self.assertEqual(bc.INSPECTOR_BADGES, ["lifecycle", "lifecycle", "lifecycle", "diagnostics"])


def workers_reading(count: int = 3, busy: int = 5) -> dict:
    """A reading of the Workers leg (browser_check.workers_view) while three members run."""
    members = [{"pid": 60 + i, "name": f"workers check {i}", "state": "running", "steps": 1000 * i, "workers": 1,
                "workerParts": {"running": 1, "attempts": 0, "members": 0}, "self": False} for i in range(1, count + 1)]
    evaluation = {"pid": 50, "name": "session 2 evaluations", "state": "waiting", "steps": 40, "workers": count,
                  "workerParts": {"running": 0, "attempts": 0, "members": count}, "self": False}
    own = {"pid": 7, "name": "session 1", "state": "running", "steps": 9, "workers": 1,
           "workerParts": {"running": 1, "attempts": 0, "members": 0}, "self": True}
    rows = [own, evaluation] + members
    cells = [{"pid": row["pid"], "text": str(row["workers"]) if row["workers"] else "",
              "title": "3 workers run members of its structured operations (diagnostics, §31)" if row is evaluation else "a worker runs it"}
             for row in rows]
    workers = {"executor": "parallel", "total": 15, "busy": busy, "attempts": 0, "spinning": 0, "sleeping": 10,
               "pools": [{"pool": "default", "workers": 15, "busy": busy, "attempts": 0, "spinning": 0, "sleeping": 10}]}
    return {"workers": workers, "processes": rows, "cells": cells,
            "heads": ["Pid", "Name", "Band", "Pool", "State", "Wait", "Steps", "Workers", "Transaction", "Server control"],
            "line": f"Workers: {busy} of 15 busy · 0 polling for work, 10 asleep · the parallel executor: default pool 15 workers, {busy} busy."}


class WorkersAssessmentTest(unittest.TestCase):
    """The Workers leg (the owner's decision D43; slice WS-E9.2)."""

    def test_a_consistent_reading_passes(self):
        ok, checks, count = bc.assess_workers(workers_reading(), "session 2 evaluations")
        self.assertTrue(ok, checks)
        self.assertEqual(count, 3)

    def test_each_departure_fails_its_own_check(self):
        reading = workers_reading()
        reading["processes"][1]["workers"] = 4
        self.assertFalse(bc.assess_workers(reading, "session 2 evaluations")[1]["evaluation"])
        reference = workers_reading()
        reference["workers"]["executor"] = "reference"
        self.assertFalse(bc.assess_workers(reference, "session 2 evaluations")[1]["line"])
        unnamed = workers_reading()
        unnamed["processes"][2]["steps"] = 0
        self.assertFalse(bc.assess_workers(unnamed, "session 2 evaluations")[1]["members"])
        moved = workers_reading()
        moved["heads"] = ["Pid", "Workers", "Name", "Band", "Pool", "State", "Wait", "Steps"]
        self.assertFalse(bc.assess_workers(moved, "session 2 evaluations")[1]["column"])
        self.assertFalse(bc.assess_workers(workers_reading(busy=3), "session 2 evaluations")[1]["busy"])

    def test_the_doit_balances_and_names_its_members(self):
        doit = bc.workers_doit(14, 8000)
        self.assertEqual(doit.count("["), doit.count("]"))
        self.assertIn("(1 to: 14) parallelCollect:", doit)
        self.assertIn("'workers check '", doit)
        self.assertIn("+ 8000", doit)

    def test_the_line_is_the_pages(self):
        source = (Path(__file__).resolve().parents[2] / "web" / "mt-processes.js").read_text(encoding="utf-8")
        self.assertIn("const parts = [`Workers: ${number('busy')} of ${workers.total} busy`];", source)
        self.assertIn("['workers', 'Workers'],", source)


def level0_shown() -> dict:
    """The two stubbed renderings synthetic_level0_rendering reads when the page shows Level 0 as
    ADR-022 N.3 has it (slice WS-E9.2)."""
    heads = ["Pid", "Name", "Kind", "Member", "State", "Wait", "Retries", "Read set", "Redo buffer", "Undo log",
             "Layers", "Local grants"]
    transaction = {"pid": 9301, "name": "synthetic transaction", "state": "parked", "kind": "transaction",
                   "selector": None, "methodClass": None, "slot": None, "kindText": "transaction", "badges": [],
                   "title": "An attempt in progress: what it read and wrote is provisional until it commits"}
    title = "A speculative attempt of restricted Level 0 (ADR-022): the send of {}, issued ahead of its first observation"
    rows = [transaction,
            {"pid": 9302, "name": "synthetic issuer", "state": "issued", "kind": "level0", "selector": "sumTo:",
             "methodClass": "Level0Fixture", "slot": "0", "kindText": "Level 0 Level0Fixture>>sumTo:, slot 0",
             "badges": ["Level 0"], "title": title.format("Level0Fixture>>sumTo:, slot 0")},
            {"pid": 9302, "name": "synthetic issuer", "state": "running", "kind": "level0", "selector": "fixture",
             "methodClass": "Level0Fixture class", "slot": "1",
             "kindText": "Level 0 Level0Fixture class>>fixture, slot 1",
             "badges": ["Level 0"], "title": title.format("Level0Fixture class>>fixture, slot 1")}]
    restricted = {
        "badges": [{"text": "diagnostics", "kind": "diagnostics", "hidden": False},
                   {"text": "Level 0", "kind": "level0", "hidden": False}],
        "line": {"text": bc.LEVEL0_LINE, "hidden": False},
        "note": "1 live transaction: 1 parked; 0 attempts discarded so far; 2 live Level 0 attempts: 1 issued, 1 running.",
        "rows": rows, "heads": heads, "extraHeads": [], "empty": None,
        "levelZero": {**bc.SYNTHETIC_LEVEL0, "text": bc.LEVEL0_LINE, "badge": True},
        "totals": {"total": 3, "level0": 2, "level0ByState": {"issued": 1, "running": 1}},
    }
    disabled = {
        "badges": [{"text": "diagnostics", "kind": "diagnostics", "hidden": False},
                   {"text": "Level 0", "kind": "level0", "hidden": True}],
        "line": {"text": "", "hidden": True},
        "note": "1 live transaction: 1 parked; 0 attempts discarded so far.",
        "rows": [copy.deepcopy(transaction)], "heads": heads, "extraHeads": [], "empty": None,
        "levelZero": {**bc.SYNTHETIC_LEVEL0_OFF, "text": "", "badge": False},
        "totals": {"total": 1, "level0": 0, "level0ByState": {}},
    }
    broad = copy.deepcopy(restricted)
    broad["line"]["text"] = bc.LEVEL0_LINE_BROAD
    broad["levelZero"] = {**bc.SYNTHETIC_LEVEL0_BROAD, "text": bc.LEVEL0_LINE_BROAD, "badge": True}
    return {"restricted": restricted, "disabled": disabled, "broad": broad}


class Level0RenderingAssessmentTest(unittest.TestCase):
    """The --attempts leg's Level 0 rendering (ADR-022 N.3; slice WS-E9.2)."""

    def test_the_expected_renderings_pass(self):
        ok, checks = bc.assess_level0_rendering(level0_shown())
        self.assertTrue(ok, checks)

    def test_each_departure_fails_its_own_check(self):
        cases = {
            "badge": lambda s: s["restricted"]["badges"][1].update(hidden=True),
            "line": lambda s: s["restricted"]["line"].update(text="Restricted Level 0"),
            "note": lambda s: s["restricted"].update(note="3 live transactions: 1 parked, 1 issued, 1 running."),
            "rows": lambda s: s["restricted"]["rows"][1].update(badges=[]),
            "transaction": lambda s: s["restricted"]["rows"][0].update(kindText=""),
            "columns": lambda s: s["restricted"].update(extraHeads=["field18"]),
            "view": lambda s: s["restricted"]["totals"].update(level0=0),
            "off": lambda s: s["disabled"]["line"].update(hidden=False),
            # Slice WS-K12 (ADR-028 O.4): the page before it showed no line under broad.
            "broad": lambda s: s["broad"]["line"].update(text="", hidden=True),
        }
        for check, depart in cases.items():
            shown = level0_shown()
            depart(shown)
            ok, checks = bc.assess_level0_rendering(shown)
            self.assertFalse(ok, check)
            self.assertFalse(checks[check], check)
            self.assertEqual([name for name, passed in checks.items() if not passed], [check])

    def test_the_synthetic_answers_are_consistent(self):
        # The totals count what the records hold, the Level 0 records apart; every field of a
        # record is one the page knows by name (no column of its own).
        answer = bc.SYNTHETIC_LEVEL0_ATTEMPTS
        level0 = [row for row in answer["attempts"] if row.get("kind") == "level0"]
        self.assertEqual(answer["total"], len(answer["attempts"]))
        self.assertEqual(answer["level0"], len(level0))
        tally = {}
        for row in level0:
            tally[row["state"]] = tally.get(row["state"], 0) + 1
        self.assertEqual(answer["level0ByState"], tally)
        self.assertEqual(answer["byState"], {"parked": 1})
        record = bc.SYNTHETIC_LEVEL0
        self.assertEqual(record["dropped"], sum(record[key] for key in record if key.startswith("droppedBy")))
        self.assertEqual(set(bc.SYNTHETIC_LEVEL0_OFF), set(record))
        self.assertEqual(bc.SYNTHETIC_TRANSACTION_ONLY["attempts"], answer["attempts"][:1])

    def test_the_line_is_the_pages(self):
        source = (Path(__file__).resolve().parents[2] / "web" / "mt-processes.js").read_text(encoding="utf-8")
        self.assertIn("return `${form}: ${parts.join(', ')} — the session's counts, "
                      "implementation observations outside the refinement guarantee.`;", source)
        # Each form's opening, as LEVEL0_LINE_PREFIXES has it (slice WS-K12, ADR-028 O.4).
        for mode, prefix in bc.LEVEL0_LINE_PREFIXES.items():
            self.assertIn(f"  {mode}: '{prefix[:-2]}',", source)
        self.assertTrue(bc.LEVEL0_LINE.startswith(bc.LEVEL0_LINE_PREFIXES["restricted"]))
        self.assertEqual(bc.LEVEL0_LINE_BROAD[len(bc.LEVEL0_LINE_PREFIXES["broad"]):],
                         bc.LEVEL0_LINE[len(bc.LEVEL0_LINE_PREFIXES["restricted"]):])
        for key, one, many in [("candidates", "candidate send", "candidate sends"),
                               ("helped", "observation helped", "observations helped"),
                               ("suppressed", "suppressed by the predictor", "suppressed by the predictor")]:
            self.assertIn(f"['{key}', '{one}', '{many}'],", source)
        self.assertIn("['droppedByGuard', 'by a guard'],", source)


LEVEL0_OWNER = "level0 7"


def level0_held_view() -> dict:
    """A processes view as processes_view answers it while the live Level 0 leg holds its attempt
    (ADR-022 N.3; slice WS-E9.2)."""
    record = {"pid": 61, "name": LEVEL0_OWNER, "retries": 0, "state": "issued", "waitKind": None, "reads": 0,
              "redo": 0, "undo": 0, "grants": 0, "layers": 0, "parent": None, "position": None, "mode": None,
              "member": None, "outcome": None, "reexecutions": None, "family": None, "kind": "level0",
              "class": "Level0Fixture class", "selector": "sumTo:", "slot": 0, "depth": 0, "cycle": False}
    return {
        "attempts": [record],
        "processes": [{"pid": 61, "name": LEVEL0_OWNER, "state": "waiting", "waitKind": "level0",
                       "inTransaction": False},
                      {"pid": 12, "name": "session 1", "state": "running", "waitKind": None, "inTransaction": False}],
        "level0Rows": [{"name": LEVEL0_OWNER, "pid": 61, "state": "issued",
                        "kindText": "Level 0 Level0Fixture class>>sumTo:, slot 0", "badges": ["Level 0"]}],
        "levelZero": {"mode": "restricted", "candidates": 3, "attempts": 2, "accepted": 1, "dropped": 0,
                      "liveAttempts": 1, "badge": True,
                      "text": "Restricted Level 0 (serve --level0): 3 candidate sends, 2 attempts issued, …"},
        "attemptTotals": {"total": 1, "level0": 1, "level0ByState": {"issued": 1}},
    }


class Level0HeldAssessmentTest(unittest.TestCase):
    """The live Level 0 leg, attempts.level0 (ADR-022 N.3; slice WS-E9.2)."""

    def test_a_held_attempt_passes(self):
        view = level0_held_view()
        self.assertTrue(bc.level0_held_seen(view, LEVEL0_OWNER))
        ok, checks = bc.assess_level0_held(view, LEVEL0_OWNER)
        self.assertTrue(ok, checks)

    def test_a_held_attempt_under_broad_passes_with_its_forms_line(self):
        # Slice WS-K12 (ADR-028 O.4): under serve --level0=broad the leg runs, the line naming the
        # broader form; a line naming the other form fails the counts.
        view = level0_held_view()
        view["levelZero"].update(mode="broad", text="Broader Level 0 (serve --level0=broad): 3 candidate sends, …")
        ok, checks = bc.assess_level0_held(view, LEVEL0_OWNER)
        self.assertTrue(ok, checks)
        view["levelZero"].update(text="Restricted Level 0 (serve --level0): 3 candidate sends, …")
        ok, checks = bc.assess_level0_held(view, LEVEL0_OWNER)
        self.assertFalse(checks["counts"])

    def test_each_departure_fails_its_own_check(self):
        cases = {
            "record": lambda v: v["attempts"][0].update(selector="fibonacci:"),
            "owner": lambda v: v["processes"][0].update(pid=62),
            "row": lambda v: v["level0Rows"][0].update(badges=[]),
            "badge": lambda v: v["levelZero"].update(badge=False),
            "counts": lambda v: v["levelZero"].update(liveAttempts=0),
            "totals": lambda v: v["attemptTotals"].update(level0ByState={"running": 1}),
        }
        for check, depart in cases.items():
            view = level0_held_view()
            depart(view)
            ok, checks = bc.assess_level0_held(view, LEVEL0_OWNER)
            self.assertFalse(ok, check)
            self.assertEqual([name for name, passed in checks.items() if not passed], [check])

    def test_a_running_attempt_is_not_held_yet(self):
        # Under the parallel executor a helper may still run the attempt while its owner waits.
        view = level0_held_view()
        view["attempts"][0]["state"] = "running"
        self.assertFalse(bc.level0_held_seen(view, LEVEL0_OWNER))
        view = level0_held_view()
        view["attempts"][0]["kind"] = None
        self.assertFalse(bc.level0_held_seen(view, LEVEL0_OWNER))

    def test_the_doit_binds_the_hold_to_its_owner(self):
        doit = bc.level0_held_doit("7")
        self.assertEqual(doit.count("["), doit.count("]"))
        self.assertIn("| RuntimeDiagnostics resetLevelZeroPredictor. script := ScheduleScript named: ", doit)
        self.assertIn("script checkpoint: #level0Completed for: 'level0 7' occurrence: 1. ", doit)
        self.assertIn("script order: #level0Released7 before: #level0Completed. ", doit)
        self.assertIn("[ Array new: 1. Processor activeProcess name: 'level0 7'. Level0Fixture sumTo: 1000 ] future", doit)
        self.assertIn("ensure: [ script uninstall ]", doit)


class CutLegsTest(unittest.TestCase):
    """The --cancel and --workers legs are offered (slice WS-E9.2) and their summaries' sections
    are the ones browser_legs.py reads."""

    def test_the_legs_are_offered(self):
        import browser_legs
        source = (Path(__file__).resolve().parents[2] / "tools" / "browser_check.py").read_text(encoding="utf-8")
        offered = browser_legs.offered_flags(source)
        self.assertTrue({"--cancel", "--workers", "--cancel-evaluation"} <= offered, offered)
        self.assertEqual(browser_legs.section_key("--workers"), "workers")
        self.assertEqual(browser_legs.SERVER_OPTIONS.get("--workers"), ("--parallel",))
        self.assertEqual(browser_legs.SERVER_OPTIONS.get("--attempts"), ("--level0",))
        self.assertEqual(browser_legs.SERVER_OPTIONS.get("--cancel", ()), ())

    def test_session_rows_are_named_after_the_number(self):
        reading = {"processes": [{"name": "session 3", "pid": 9}, {"name": "session 3 evaluations", "pid": 10},
                                 {"name": "session 30", "pid": 11}]}
        self.assertEqual([row["pid"] for row in bc.session_rows(reading, 3)], [9])


class BrowserOnWindowsTest(unittest.TestCase):
    """ADR-024 C.2, item 3 (slice WS-N1.2): the browser the check drives, and its profile removed."""

    ENV = {"ProgramFiles(x86)": r"C:\Program Files (x86)", "ProgramFiles": r"C:\Program Files",
           "LocalAppData": r"C:\Users\u\AppData\Local"}
    EDGE = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
    CHROME = r"C:\Program Files\Google\Chrome\Application\chrome.exe"

    def test_edge_first_then_chrome_and_mt_browser_names_another(self):
        self.assertEqual(bc.browser_path(windows=True, environ=self.ENV, exists=lambda p: True), self.EDGE)
        self.assertEqual(bc.browser_path(windows=True, environ=self.ENV, exists=lambda p: p == self.CHROME),
                         self.CHROME)
        # Neither found: Edge's path, so that the failure to start names it.
        self.assertEqual(bc.browser_path(windows=True, environ=self.ENV, exists=lambda p: False), self.EDGE)
        self.assertEqual(bc.browser_path(windows=True, environ=dict(self.ENV, MT_BROWSER=r"D:\b\b.exe")), r"D:\b\b.exe")
        self.assertEqual(bc.browser_path(windows=False, environ={}), bc.CHROME)
        self.assertEqual(bc.browser_path(windows=False, environ={"MT_BROWSER": "/opt/chromium"}), "/opt/chromium")

    def test_the_profile_is_removed(self):
        import tempfile
        profile = Path(tempfile.mkdtemp(prefix="mt-chrome-test-"))
        (profile / "Default").mkdir()
        (profile / "Default" / "Preferences").write_text("{}", encoding="utf-8", newline="\n")
        bc.remove_profile(str(profile), seconds=1.0)
        self.assertFalse(profile.exists())



class ConsoleProblemsTest(unittest.TestCase):
    """The console problems a leg reports (ADR-028 O.4 item 8; slice WS-K12): a resource that
    failed to load is named by its path, and no report carries the session token."""

    FAILED = {"method": "Log.entryAdded", "params": {"entry": {
        "source": "network", "level": "error",
        "text": "Failed to load resource: the server responded with a status of 404 (Not Found)",
        "url": "http://127.0.0.1:8796/mt-processes.js?token=s3cr3t-T0KEN&v=2"}}}

    def test_a_failed_resource_is_named_by_its_path_with_the_token_redacted(self):
        (problem,) = bc.problems_of_events([self.FAILED])
        self.assertTrue(problem.startswith("log.error: Failed to load resource"), problem)
        self.assertTrue(problem.endswith("(/mt-processes.js?token=<redacted>&v=2)"), problem)
        self.assertNotIn("s3cr3t", problem)
        self.assertNotIn("127.0.0.1", problem)

    def test_an_entry_without_a_url_and_the_other_kinds_are_reported_as_before(self):
        events = [
            {"method": "Log.entryAdded", "params": {"entry": {"level": "warning", "text": "slow"}}},
            {"method": "Log.entryAdded", "params": {"entry": {"level": "info", "text": "ignored"}}},
            {"method": "Runtime.exceptionThrown", "params": {"exceptionDetails": {"text": "Uncaught"}}},
            {"method": "Runtime.consoleAPICalled",
             "params": {"type": "error", "args": [{"value": "socket"}, {"description": "Error: x"}]}},
            {"method": "Runtime.consoleAPICalled", "params": {"type": "log", "args": [{"value": "ok"}]}},
        ]
        self.assertEqual(["log.warning: slow", "exception: Uncaught", "console.error: socket Error: x"],
                         bc.problems_of_events(events))

    def test_no_report_carries_the_token(self):
        console = {"method": "Runtime.consoleAPICalled", "params": {"type": "error", "args": [
            {"value": "WebSocket ws://127.0.0.1:8796/ws?token=s3cr3t-T0KEN failed"}]}}
        reports = bc.problems_of_events([self.FAILED, console]) + bc.early_problems_of([self.FAILED, console])
        self.assertEqual(4, len(reports))
        for report in reports:
            self.assertNotIn("s3cr3t", report)
            self.assertIn("token=<redacted>", report)
        self.assertEqual("/?token=<redacted>", bc.resource_of("http://127.0.0.1:8796/?token=abc"))
        self.assertEqual("/mt-app.js", bc.resource_of("http://127.0.0.1:8796/mt-app.js"))



def system_reading() -> dict:
    """A System view's reading as browser_check.system_view answers it (slice WS-E10.2)."""
    sections = ("options", "heap", "copyThreads", "counts", "tunables")
    return {
        "data": {
            "wordBytes": 8,
            "options": {"executor": "reference", "seed": 1, "copyThreads": 1500, "compaction": "auto"},
            "heap": {"liveWords": 1376256, "thresholdWords": 4194304},
            "copyThreads": {"steps": [{"threads": 2, "words": 2621440, "nanos": 1200000}]},
            "levelZero": None,
        },
        "shown": {
            "lists": {
                "options": [{"key": key, "text": text} for key, text in [
                    ("executor", "reference (1 worker)"), ("seed", "1"), ("levelZero", "disabled"),
                    ("speculationWindow", "16 positions"), ("ledgerCapacities", "children 65,536"),
                    ("mailboxCapacity", "1,024 messages"), ("ceilingWords", "4 words (32.00 MiB)"),
                    ("copyThreads", "1,500"), ("placement", "spread"), ("compaction", "auto"),
                    ("methodCache", "2,048 sets a worker (by the image's 10,230 methods)")]],
                "heap": [{"key": key, "text": text} for key, text in [
                    ("liveWords", "1,376,256 words (10.50 MiB)"), ("thresholdWords", "4,194,304 words (32.00 MiB)"),
                    ("touchedWords", "5 words (0.00 MiB)"), ("pauseShare", "0.42 %"), ("lastMillis", "1.234 ms")]],
            },
            "sections": {key: True for key in sections},
            "tunables": [{"name": "copyThreads", "value": "1,500"}, {"name": "compaction", "value": "auto"}],
            "steps": 1,
            "levelZero": False,
        },
        "badges": [{"section": key, "badge": "diagnostics"} for key in sections],
    }


class SystemLegTest(unittest.TestCase):
    """The --system leg (slice WS-E10.2): offered, and its assessment of one System view's reading."""

    def test_the_leg_is_offered(self):
        import browser_legs
        source = (Path(__file__).resolve().parents[2] / "tools" / "browser_check.py").read_text(encoding="utf-8")
        self.assertIn("--system", browser_legs.offered_flags(source))
        self.assertEqual(browser_legs.section_key("--system"), "system")
        self.assertIn("mt-system", bc.ELEMENTS)

    def test_a_full_reading_passes(self):
        checks = bc.assess_system_reading(system_reading())
        self.assertTrue(all(checks.values()), checks)

    def test_each_part_is_checked(self):
        def broken(change):
            reading = copy.deepcopy(system_reading())
            change(reading)
            return bc.assess_system_reading(reading)
        self.assertFalse(broken(lambda r: r["shown"]["sections"].update(heap=False))["sections"])
        self.assertFalse(broken(lambda r: r["badges"].pop())["badges"])
        self.assertFalse(broken(lambda r: r["shown"]["lists"]["heap"][0].update(text="1,376,256 words"))["heap"])
        self.assertFalse(broken(lambda r: r["shown"]["lists"]["options"].pop(6))["options"])
        self.assertFalse(broken(lambda r: r["shown"].update(steps=0))["steps"])
        self.assertFalse(broken(lambda r: r["data"].update(levelZero={"mode": "restricted"}))["level0"])
        self.assertFalse(broken(lambda r: r["shown"]["tunables"][0].update(value="2"))["tunables"])
        self.assertFalse(broken(lambda r: r["data"]["options"].update(copyThreads=None))["tunables"])



CHANGES_JS = (Path(__file__).resolve().parents[2] / "web" / "mt-changes.js").read_text(encoding="utf-8")
PROCESSES_JS = (Path(__file__).resolve().parents[2] / "web" / "mt-processes.js").read_text(encoding="utf-8")


class WriterInWordsTest(unittest.TestCase):
    """The banner of a read-only page (app.js's writerInWords): every description that the command gives of the
    process that writes a project, read in its source, is one that the page has words for."""

    def test_every_description_in_the_source_is_known(self):
        serve, mcp = ((Path(__file__).resolve().parents[2] / "crates" / "manytalk" / "src" / name).read_text(encoding="utf-8")
                      for name in ("serve.rs", "mcp.rs"))
        described = re.findall(r'"(manytalk serve[^"]* on port \{port\}[^"]*)"', serve.split("fn writer_description")[1].split("\n}\n")[0])
        starting = re.findall(r'"(manytalk serve[^"]*, starting)"', serve)
        stdio = re.search(r'const STDIO_WRITER: &str =\s*"([^"]*)"', mcp).group(1)
        self.assertEqual((len(described), len(starting)), (2, 2))
        for text in described:
            self.assertEqual(bc.writer_in_words("process 1 — " + text.replace("{port}", "8796"))[0], "ManyTalk on port 8796")
        for text in starting:
            self.assertEqual(bc.writer_in_words("process 1 — " + text)[0], "Another ManyTalk")
        self.assertEqual(bc.writer_in_words("process 1 — " + stdio)[0], "Claude Code")
        self.assertEqual(bc.writer_in_words("another process — another manytalk serving this project")[0], "Another ManyTalk")
        self.assertIn(stdio, " ".join(bc.WRITERS))

    def test_the_banner_speaks_of_the_page(self):
        for writer in bc.WRITERS:
            self.assertNotRegex(bc.read_only_banner(writer), r"(?i)mcp|process \d|attach|token")


class SeveralWritersTest(unittest.TestCase):
    """The --edit leg's several writers (ADR-035 K.3; slice WS-MV2): the mirrors of the page's pure
    helpers — who made a change (originLabel), the line difference (lineDiff), the compare view's
    sentences (compareView), the marks (markOf), the activity's words (activityText) — and the
    doits the leg evaluates, checked against the page's text where it words them."""

    def test_origins_are_named(self):
        numbers = {"w07a": 5}
        self.assertEqual(bc.origin_label("workspace w07a", numbers=numbers), "Claude, workspace 5")
        self.assertEqual(bc.origin_label("evaluation in workspace w07a", numbers=numbers), "an evaluation in Claude, workspace 5")
        # a handle says nothing to a person: without its number there is no more to say than Claude
        self.assertEqual(bc.origin_label("workspace w99", numbers=numbers), "Claude")
        self.assertEqual(bc.origin_label("browser session 3"), "browser session 3")
        self.assertEqual(bc.origin_label("browser session 3", own_session=3), "this tab")
        self.assertEqual(bc.origin_label("evaluation in browser session 3", own_session=3), "an evaluation in this tab")
        self.assertEqual(bc.origin_label("mcp"), "Claude")
        self.assertEqual(bc.origin_label(None), "a writer that did not say who")
        self.assertEqual(bc.origin_label("recovery"), "the change journal's recovery")
        self.assertEqual(bc.origin_label("disk"), "a file on disk")
        for line in ("return number === null ? 'Claude' : `Claude, workspace ${number}`;", "return Number(session[1]) === ownSession ? 'this tab' : `browser session ${session[1]}`;",
                     "return `an evaluation in ${originLabel(word.slice(evaluation.length), ownSession, numbers)}`;",
                     "return 'a writer that did not say who';", "return 'the change journal\\'s recovery';"):
            self.assertIn(line, CHANGES_JS)

    def test_a_change_on_disk_is_named_as_one_in_the_image(self):
        method = {"class": "Foo", "side": "class", "selector": "bar:"}
        for kind in ("methodAdded", "methodChanged", "methodRemoved", "methodOnDisk"):
            self.assertEqual(bc.change_subject({"kind": kind, **method}), "Foo class >> bar:")
        self.assertEqual(bc.change_subject({"kind": "packageOnDisk", "class": "P"}), "package P")
        self.assertEqual(bc.change_subject({"kind": "classOnDisk", "class": "Foo"}), "Foo")
        self.assertIn("if (METHOD_KINDS.includes(kind) || kind === 'methodOnDisk') {", CHANGES_JS)

    def test_the_line_difference_keeps_what_both_share(self):
        self.assertEqual(bc.line_diff("a\nb\nc", "a\nb\nc"), [("same", "a"), ("same", "b"), ("same", "c")])
        self.assertEqual(bc.line_diff("a\nb", "a\nx\nb"), [("same", "a"), ("add", "x"), ("same", "b")])
        self.assertEqual(bc.line_diff("a\nb\nc", "a\nc"), [("same", "a"), ("del", "b"), ("same", "c")])
        self.assertEqual(bc.line_diff("m\n\t^ 1", "m\n\t^ 2"), [("same", "m"), ("del", "\t^ 1"), ("add", "\t^ 2")])
        self.assertEqual(bc.line_diff(None, "a"), [("add", "a")])
        self.assertEqual(bc.line_diff("a", None), [("del", "a")])
        long_a, long_b = "\n".join(map(str, range(1001))), "\n".join(map(str, range(1001, 2002)))
        diff = bc.line_diff(long_a, long_b)
        self.assertEqual([op for op, _ in diff], ["del"] * 1001 + ["add"] * 1001)
        for line in ("const DIFF_CELLS = 1_000_000;", "} else if (lcs[i + 1][j] >= lcs[i][j + 1]) {",
                     "lcs[i][j] = a[i] === b[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);"):
            self.assertIn(line, CHANGES_JS)

    def test_the_compare_view_says_what_happened_and_offers_the_choices(self):
        view = bc.compare_view("Foo >> bar", "open", "Claude, workspace w2, 10:42")
        self.assertEqual(view["heading"], "Foo >> bar changed by Claude, workspace w2, 10:42 while you edited it")
        self.assertEqual(view["buttons"], ["keep", "theirs", "merge", "close"])
        self.assertEqual(view["titles"]["base"], "Base: what you started from")
        self.assertEqual(bc.compare_view("Foo >> bar", "open", "x", base_absent=True)["heading"], "Foo >> bar exists in the image (x), and your pane is a new one")
        self.assertEqual(bc.compare_view("Foo >> bar", "open", "x", theirs_absent=True)["titles"]["theirs"], "Theirs: removed by x")
        self.assertEqual(bc.compare_view("Foo", "merge", "x")["buttons"], ["close"])
        self.assertEqual(bc.compare_view("Foo", "kept", "x")["heading"], "Saved yours over the version of Foo by x")
        for line in ("heading: `Merging ${subject} with the version by ${who}`,", "buttons: ['keep', 'theirs', 'merge', 'close'],",
                     "? `${subject} was removed by ${who} while you edited it`",
                     ": baseAbsent ? `${subject} exists in the image (${who}), and your pane is a new one` : `${subject} changed by ${who} while you edited it`;",
                     "keep: this.#button('Keep mine',", "theirs: this.#button('Take theirs',", "merge: this.#button('Merge',"):
            self.assertIn(line, BROWSER_JS)

    def test_the_marks_name_who_depends_on_an_item(self):
        marks = {"workspaces": ["workspace w1", "workspace w2"], "packages": {"P": ["workspace w1", "workspace w2"]},
                 "classes": {"Foo": ["workspace w2"]}, "methods": {"Foo instance bar": ["workspace w1"]},
                 "wholeClasses": {}, "wholePackages": {}}
        self.assertEqual(bc.mark_of(marks, "packages", {"value": "P"}), ["workspace w1", "workspace w2"])
        self.assertEqual(bc.mark_of(marks, "classes", {"value": "Foo", "name": "Foo", "package": "P"}), ["workspace w2"])
        self.assertEqual(bc.mark_of(marks, "classes", {"value": "Foo@12", "name": "Foo", "retired": "true"}), [])
        self.assertEqual(bc.mark_of(marks, "selectors", {"klass": "Foo", "side": "instance", "value": "bar"}), ["workspace w1"])
        self.assertEqual(bc.mark_of(marks, "selectors", {"klass": "Foo", "side": "class", "value": "bar"}), [])
        # Slice WS-MV3b (WS-MV2's review): a whole-class registration marks its methods with its own
        # owner, not with every owner of the class — w1's registration of Baz >> other is no mark of
        # Baz >> any —, and the method's own owners and the coarse ones are listed once each.
        marks["classes"]["Baz"] = ["workspace w1", "workspace w2"]
        marks["methods"]["Baz instance other"] = ["workspace w1"]
        marks["wholeClasses"]["Baz"] = ["workspace w2"]
        self.assertEqual(bc.mark_of(marks, "selectors", {"klass": "Baz", "side": "instance", "value": "any"}), ["workspace w2"])
        self.assertEqual(bc.mark_of(marks, "selectors", {"klass": "Baz", "side": "instance", "value": "other"}), ["workspace w1", "workspace w2"])
        marks["packages"]["Q"] = ["workspace w1", "workspace w2"]
        marks["wholePackages"]["Q"] = ["workspace w1"]
        self.assertEqual(bc.mark_of(marks, "classes", {"value": "Qux", "name": "Qux", "package": "Q"}), ["workspace w1"])
        self.assertEqual(bc.mark_of(marks, "selectors", {"klass": "Qux", "side": "instance", "value": "x", "package": "Q"}), ["workspace w1"])
        self.assertEqual(bc.mark_of(None, "packages", {"value": "P"}), [])
        self.assertEqual(bc.mark_of(marks, "protocols", {"value": "accessing"}), [])
        self.assertIn("...of('methods', `${context.klass} ${context.side} ${context.value}`),", BROWSER_JS)
        self.assertIn("...of('wholeClasses', context.klass),", BROWSER_JS)

    def test_the_activity_is_worded(self):
        self.assertEqual(bc.activity_text({"kind": "sessionOpened", "session": 3, "role": "tab"}, 3), "session 3 (this tab) opened")
        self.assertEqual(bc.activity_text({"kind": "workspaceClosed", "session": 5, "role": "mcp"}), "Claude's workspace 5 closed")
        self.assertEqual(bc.activity_text({"kind": "workspaceOpened", "session": 5, "role": "mcp", "name": "5"}), "Claude's workspace 5 opened")
        self.assertEqual(bc.activity_text({"kind": "workspaceOpened", "session": 5, "role": "mcp", "name": "review"}), "Claude's workspace 5 (review) opened")
        self.assertEqual(bc.activity_text({"kind": "evaluationStarted", "session": 4, "role": "tab"}), "an evaluation started in session 4")
        self.assertEqual(bc.activity_text({"kind": "evaluationCancelled", "session": 4, "role": "tab"}), "an evaluation was cancelled in session 4")
        self.assertEqual(bc.activity_text({"kind": "gap", "lost": 2}), "2 more went by unheard: the tables are sampled")
        for line in ("return `an evaluation started in ${who}`;", "return `an evaluation was cancelled in ${who}`;",
                     "const who = `${event.role === 'mcp' ? 'Claude\\'s workspace' : 'session'} ${event.session ?? '?'}"):
            self.assertIn(line, PROCESSES_JS)

    def test_the_leg_floods_more_than_a_views_queue_holds(self):
        doit = bc.flood_doit("BrowserPoint1", "browserFlood1", bc.FLOOD_TIMES)
        self.assertIn("addSelector: #browserFlood1 withMethod: method", doit)
        self.assertIn("removeSelector: #browserFlood1", doit)
        self.assertGreater(2 * bc.FLOOD_TIMES, 256)
        self.assertIn("CodeDependent workspace: 'wcheck1'", bc.marks_doit("K", "m", "wcheck1"))
        self.assertEqual(bc.marks_doit("K", "m", "wcheck1", register=False), "SystemChangeNotifier releaseDependent: 'workspace wcheck1'. true")

    def test_the_edit_leg_requires_edit_packages_follow_ups(self):
        # slice WS-K45b: the follow-ups are a part of the leg's verdict, each removed-package round a
        # package of its own, which the leg removes again
        source = (Path(__file__).resolve().parents[2] / "tools" / "browser_check.py").read_text(encoding="utf-8")
        self.assertIn('"package", "edit_package", "edit_package_more", "define_class"', source)
        names = {bc.edit_removed_package_name("7", each) for each in ("Keep", "Take", "Merge")}
        self.assertEqual(names, {"BrowserGoneKeep7", "BrowserGoneTake7", "BrowserGoneMerge7"})
        for each in ("Keep", "Take", "Merge"):
            self.assertIn(f'{{"name": edit_removed_package_name(suffix, "{each}")}}', source)
        for line in ("if (conflict.theirsRecord === null) {", "async #afterPackageChange(data, who) {",
                     "#restoreUnsavedPackage(name) {", "const UNSAVED_PACKAGE_KEY = 'manytalk.browser.unsavedPackage';"):
            self.assertIn(line, BROWSER_JS)

    def test_a_step_ends_with_its_own_status_or_the_reload_after_a_gap(self):
        # A flush of the change notifier between a class change's advances and its record reports a gap
        # (ADR-035's notes of slice WS-MV1), and the page's reload takes the place of the step's line.
        # One run in a release gate met it: the class was defined and the line told of a gap.
        gap = "Reloaded what the browser shows: the stream of changes had a gap."
        unheard = "Reloaded what the browser shows: 8 changes went by unheard."
        told = "Defined Point in Shapes — wrote Shapes/Point.class.st"
        heard = {"gaps": 1, "statuses": ["Saving…", told, gap, unheard]}
        self.assertTrue(bc.own_status(told, {"gaps": 0, "statuses": [told]}, "Defined Point"))
        for notice in (gap, unheard):
            self.assertTrue(bc.own_status(notice, heard, "Defined Point"))
            self.assertFalse(bc.own_status(notice, {**heard, "gaps": 0}, "Defined Point"), "no gap was reported")
            self.assertFalse(bc.own_status(notice, {"gaps": 1, "statuses": [notice]}, "Defined Point"), "never told")
        self.assertFalse(bc.own_status("Not saved: refused", heard, "Defined Point"), "another line in its place")
        self.assertIn("this.#setStatus(`Reloaded what the browser shows: ${why}.`, 'changed');", BROWSER_JS)
        self.assertIn("'the stream of changes had a gap'", BROWSER_JS)
        self.assertIn("went by unheard`;", BROWSER_JS)
        self.assertIsNone(bc.GAP_NOTICE.fullmatch("Reloaded what the browser shows: the connection to the image opened again."))

    def test_the_edit_leg_requires_the_several_writers(self):
        source = (Path(__file__).resolve().parents[2] / "tools" / "browser_check.py").read_text(encoding="utf-8")
        self.assertIn('"changed_elsewhere", "references", "writers", "remove_method"', source)
        self.assertIn("mt-changes", bc.ELEMENTS)

class WaitLegTests(unittest.TestCase):
    """--wait (D243): the leg looks for the sentences the page writes."""

    def test_the_page_writes_the_sentences_the_leg_looks_for(self):
        web = Path(__file__).resolve().parents[2] / "web"
        written = {name: (web / name).read_text(encoding="utf-8").replace("\\'", "'") for name in ("app.js", "mt-workspace.js", "mt-inspector.js")}
        for name, texts in {"mt-workspace.js": (bc.WAIT_LEAD, bc.WAIT_NOT_RUN, bc.WAIT_REFUSED, bc.WAIT_TIME_UP, bc.WAIT_AWAY,
                                                bc.WAIT_OBJECT_REFUSED, bc.WAIT_BORROWS),
                            "app.js": (bc.WAIT_BANNER, bc.WAIT_BANNER_TIME_UP, bc.WAIT_ELSEWHERE),
                            "mt-inspector.js": (bc.WAIT_INSPECTOR,)}.items():
            for text in texts:
                self.assertIn(f"'{text}'", written[name])
        self.assertIn(f"`{bc.WAIT_NOT_CONNECTED.replace('%d', '${Math.ceil(client.graceMillis / 1000)}')}`", written["mt-workspace.js"])

    def test_a_time_is_read_as_the_page_shows_it(self):
        self.assertEqual([bc.seconds_left(text) for text in ("0:02", "9:58", "1:02:05", None)], [2, 598, 3725, 0])


if __name__ == "__main__":
    unittest.main()
