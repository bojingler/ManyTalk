"""Tests for the pure parts of tools/browser_check.py: the family leg (ADR-020 N.2; slice WS-E7.1,
the window since M6's round 3) — the doit it evaluates with its forced order (slice WS-E8.3), the
predicate it polls with and the reason it gives, the assessment of one processes view under a
window of 0 and under the default window, and the synthetic tree it renders —, the edit leg's
method half (ADR-021 D.1, D.4, D.9; slice WS-E8.1) — the refresh logic of the browser on synthetic
code.changed events, the marker it shows for a compile error, the sources it saves —, and the
inspect leg (ADR-021 D.3, D.9; slice WS-E8.3) — the page's wording it mirrors (checked against
web/mt-inspector.js), the doits it evaluates, its assessments of Inspector views and the synthetic
answers it renders. The browser itself is not started here. Runs from the repository root as
``python3 -m unittest tools/tests/test_browser_check.py`` and under
``python3 -B -m unittest discover -s tools/tests`` (scripts/check.sh)."""

from __future__ import annotations

import copy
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
             "selector": "original"}


def event(kind, klass="ToolSessionEditFixture", side="instance", selector="original", epoch=41):
    return {"kind": kind, "class": klass, "side": side, "selector": selector, "epoch": epoch}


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

    def test_class_and_package_changes_refresh_the_tree(self):
        for kind in bc.CLASS_KINDS:
            with self.subTest(kind=kind):
                self.assertEqual(bc.edit_refresh_plan(SELECTION, event(kind, selector=None, side=None)),
                                 {"lists": "packages", "source": None})
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("classChanged", selector=None, side=None)),
                         {"lists": None, "source": "class"})
        self.assertEqual(bc.edit_refresh_plan(SELECTION, event("classChanged", klass="Integer", selector=None, side=None)),
                         {"lists": None, "source": None})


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
                         "A value: no owner (§4.3). Reference-free.")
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
        self.assertIn("envelope := TransferResult build: [ Array with: #secret7 with: 42 ].", doit)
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
        "badges": ["lifecycle", "lifecycle", "diagnostics"],
        "idLine": "Object ID: not observed — Observe ID asks for it, and observing an ID reserves it for good (§2.5).",
    }


def identity_view() -> dict:
    """An Inspector view for the OrderedCollection of 3 and 4."""
    owner = {"domain": "process", "pid": 9, "actor": None, "referenceFree": False}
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
            (bc.assess_identity_view, identity_view, "owner", lambda v: v["owner"].update(domain="actor")),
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


if __name__ == "__main__":
    unittest.main()
