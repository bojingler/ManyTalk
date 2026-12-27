"""Tests for tools/stage_plan.py: a stage's plan against the matrix (stages 3 to 8 here; stage
2 through tools/stage2_plan.py in test_stage2_plan.py)."""

from __future__ import annotations

import re
import unittest
from collections import Counter
from unittest import mock

from helpers import GATE_STATUSES, REPO, ToolCase, req
from test_stage2_plan import entry, render_plan

import matrixlib
import stage_plan
import test_spec_matrix

STAGE3 = stage_plan.vocabulary(3)

# ADR-028 N.2, N.3 (slice WS-D9.1): the stage-8 skeletons. Every test of these classes is one of
# stage 8's — a row's test or a not-row's —, and in the three classes of stage 7 that gained legs
# the stage-8 tests are the ones named; the stage-7 check counts the others.
STAGE8_CLASSES = (
    "Conformance-LevelZero/LevelZeroPrefixTest.class.st",
    "Conformance-LevelZero/Level0SegmentTest.class.st",
    "Conformance-Exhaustion/ConformanceLevel0ExhaustionTest.class.st",
    "Examples-ProgrammingModel/Example20Level0SuffixRecovery.class.st",
)
STAGE8_LEGS = {
    "Conformance-LevelZero/Level0ProgressTest.class.st": (
        "testABusyWriterInvalidatingEverySegmentCompletesWithTheSiteSuppressed",
        "testABufferedWriteReachesAPollingPeer",
        "testOneWorkerAnswersTheOraclesDigestOverTheChainsKinds",
        "testSpeculativeAccessesDoNotDiscardATransactionForever",
    ),
    "Conformance-LevelZero/Level0WorkloadTest.class.st": (
        "testTheStoresKindAnswersTheOraclesDigest",
        "testTheSharedKindAnswersTheOraclesDigest",
        "testTheRecoveredKindAnswersTheOraclesDigest",
        "testTheInterferingWorkloadKeepsItsInvariants",
    ),
    "Conformance-LevelZero/Level0DiagnosticsTest.class.st": (
        "testTheChainsCountsAgreeAndCountAReleasedSegment",
        "testResetLevelZeroPredictorMakesASuppressedMethodACandidateAgain",
    ),
}
TEST_HEADER_RE = re.compile(r"^\w+ >> (test\w+) \[$", re.MULTILINE)


def test_methods(path) -> dict[str, list[str]]:
    """The test methods of a Tonel class file, by selector: each method's statements, the comments,
    the pragma lines and the temporaries — on one line or continued over several, as WS-K17's
    busy-writer test declares them — left out, one per line."""
    text = path.read_text(encoding="utf-8")
    methods: dict[str, list[str]] = {}
    headers = list(TEST_HEADER_RE.finditer(text))
    for index, header in enumerate(headers):
        end = headers[index + 1].start() if index + 1 < len(headers) else len(text)
        body = re.sub(r'"[^"]*"', "", text[header.end():end].split("\n{ #category")[0])
        statements: list[str] = []
        in_temporaries = False
        for line in body.splitlines():
            line = line.strip()
            if not line:
                continue
            if in_temporaries:
                in_temporaries = not line.endswith("|")
                continue
            if line.startswith("|"):
                in_temporaries = len(line) == 1 or not line.endswith("|")
                continue
            if not line.startswith("<"):
                statements.append(line)
        methods[header.group(1)] = statements
    return methods


def stage8_tests() -> dict[str, list[str]]:
    """Every stage-8 test, ``Class>>selector`` (the file's stem as the class), with its statements."""
    tests: dict[str, list[str]] = {}
    for name in STAGE8_CLASSES + tuple(STAGE8_LEGS):
        path = REPO / "corpus" / name
        methods = test_methods(path)
        selectors = STAGE8_LEGS.get(name, tuple(methods))
        for selector in selectors:
            tests[f"{path.name.removesuffix('.class.st')}>>{selector}"] = methods.get(selector, [])
    return tests


def actor_entry(id_: str, form: str = "sunit", **overrides) -> dict:
    """A well-formed stage-3 entry."""
    row = entry(id_, form=form, package="Conformance-Actors", facility="actor-exclusion",
                streams=["WS-A4", "WS-D3"])
    if form == "interleaving":
        row["checkpoints"] = ["actorTurnEnded"]
    row.update(overrides)
    return row


class CommittedStage3PlanTests(unittest.TestCase):
    def test_committed_plan_matches_the_committed_matrix(self):
        rows = stage_plan.load_plan(REPO / "conformance" / "stage3-plan.toml")
        reqs = stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")
        stage_ids = [r.id for r in reqs if r.stage == 3]
        tests = {r.id: list(r.tests) for r in reqs if r.stage == 3}
        self.assertEqual(stage_plan.check_plan(rows, stage_ids, STAGE3, tests), [])
        self.assertEqual(len(rows), 15)
        report = stage_plan.render_report(rows, STAGE3)
        self.assertIn("15 stage-3 rows planned", report)
        self.assertIn("Conformance-Actors", report)
        self.assertIn("By runtime checkpoint", report)

    def test_committed_plans_pass_check_through_main(self):
        code, out, err = ToolCase.run_main(stage_plan.main, ["--stage", "3", "--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("15 plan entries match the 15 stage-3 rows", out)
        code, out, err = ToolCase.run_main(stage_plan.main, ["--stage", "2", "--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("61 plan entries match the 61 stage-2 rows", out)

    def test_default_plan_paths_and_known_stages(self):
        self.assertEqual(stage_plan.plan_path(3), REPO / "conformance" / "stage3-plan.toml")
        self.assertEqual(sorted(stage_plan.STAGES), [2, 3, 4, 5, 6, 7, 8])
        self.assertEqual(stage_plan.vocabulary(2).checkpoints, ())
        self.assertIn("actorClosing", STAGE3.checkpoints)
        # ADR-018 I: #actorClosed after the closing transition, C-6-009's release point since M4.
        self.assertIn("actorClosed", STAGE3.checkpoints)
        self.assertIn("actorClosed", stage_plan.vocabulary(4).checkpoints)
        with self.assertRaises(KeyError):
            stage_plan.vocabulary(9)


class CommittedStage6PlanTests(unittest.TestCase):
    """ADR-020 A.7, R.1, R.5: slice M6.0 added the stage-6 vocabulary and an empty plan; WS-D6's
    round 1 planned every row — the 50 live ones of R.1 and the withdrawn R-4.22.11-01 — and wrote
    the tests of the conformance packages and F-34.3-059's Rust companion, each skipping until the
    slices of ADR-020 S it names have merged. The counts are R.1's, the withdrawn row counted with
    the examples (WS-C7, sunit); J.5's nine rows carry the flag m6b."""

    M6B = ["E-33.6-24", "E-33.6-25", "F-34.3-003", "F-34.3-058", "F-34.3-064", "F-34.3-078",
           "F-34.3-138", "F-34.3-139", "R-20.11-01"]
    COMPANION = "mt-conformance::tx_rows::members_never_see_mixed_versions"

    def test_the_committed_plan_matches_the_committed_matrix(self):
        rows = stage_plan.load_plan(REPO / "conformance" / "stage6-plan.toml")
        reqs = stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")
        stage6 = stage_plan.vocabulary(6)
        stage_ids = [r.id for r in reqs if r.stage == 6]
        # R-20.13.2-01 left for the known deviations (stage 10) on 2026-12-26: D247.
        self.assertEqual(len(stage_ids), 50)
        # Two withdrawn: R-4.22.11-01 and, since the Foundation revision of 2026-12-24, F-34.3-194.
        self.assertEqual(sum(1 for r in reqs if r.stage == 6 and r.status != "withdrawn"), 48)
        tests = {r.id: list(r.tests) for r in reqs if r.stage == 6}
        self.assertEqual(stage_plan.check_plan(rows, stage_ids, stage6, tests), [])
        self.assertEqual(len(rows), 50)
        self.assertEqual(Counter(r["form"] for r in rows), {"sunit": 20, "interleaving": 30})
        self.assertEqual(Counter(r["streams"][0] for r in rows),
                         {"WS-F4": 17, "WS-A10": 15, "WS-C7": 7, "WS-T3": 5, "WS-T4": 4, "WS-X2": 2})
        self.assertEqual(Counter(r["package"] for r in rows),
                         {"Conformance-ClosedChildren": 24, "Conformance-TransactionLocal": 13,
                          "Examples-ProgrammingModel": 7, "Conformance-Allocation": 6})
        # Every row has its tests linked since WS-D6's round 1 but the examples WS-C7 had still to
        # write and the withdrawn row: WS-C7.1 wrote examples 4 and 26 and filled E-33.6-15's
        # skeleton, WS-C7.2 wrote examples 24 and 25 (M6b), so only the withdrawn rows are left.
        unlinked = sorted(r["id"] for r in rows if not tests[r["id"]])
        self.assertEqual(unlinked, ["F-34.3-194", "R-4.22.11-01"])
        # WS-C7.2: each M6b example lists a test per scripted order (example 24's second order
        # runs its invocations outside a transaction, the contrast §20.12.2 draws).
        plan = {r["id"]: r for r in rows}
        examples = {
            "E-33.6-24": ["laterFailureAwaitsPredecessor", "ordinaryFailureRespondsAtOnce"],
            "E-33.6-25": ["laterFailureFinishesFirst", "laterFailureCancelledFirst"],
        }
        for rid, orders in examples.items():
            self.assertEqual(plan[rid]["orders"], orders)
            self.assertEqual(len(tests[rid]), 2)
        report = stage_plan.render_report(rows, stage6)
        self.assertIn("50 stage-6 rows planned", report)
        self.assertIn("By runtime checkpoint", report)
        self.assertIn("Flagged m6b: 9", report)
        code, out, err = ToolCase.run_main(stage_plan.main, ["--stage", "6", "--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("50 plan entries match the 50 stage-6 rows", out)

    def test_m6b_flags_the_nine_rows_of_j5(self):
        # ADR-020 J.5: the rows that need a member executed before its predecessor's
        # establishment, round 2's; every one an interleaving row.
        rows = stage_plan.load_plan(REPO / "conformance" / "stage6-plan.toml")
        flagged = sorted(r["id"] for r in rows if r.get("m6b"))
        self.assertEqual(flagged, self.M6B)
        self.assertTrue(all(r["form"] == "interleaving" for r in rows if r.get("m6b")))
        live = [r for r in rows if r["id"] != "R-4.22.11-01"]
        self.assertEqual(sum(1 for r in live if not r.get("m6b")), 40)

    def test_f_34_3_059_links_its_rust_companion(self):
        # ADR-020 R.1: F-34.3-059's companion in tx_rows.rs, linked by hand; no other stage-6 row
        # declares one.
        rows = {r["id"]: r for r in stage_plan.load_plan(REPO / "conformance" / "stage6-plan.toml")}
        reqs = {r.id: r for r in stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")}
        self.assertEqual(rows["F-34.3-059"]["companions"], [self.COMPANION])
        self.assertIn(self.COMPANION, reqs["F-34.3-059"].tests)
        self.assertEqual([rid for rid, row in rows.items() if "companions" in row], ["F-34.3-059"])

    def test_the_m6b_flag_is_a_stage6_field_true_when_present(self):
        stage6 = stage_plan.vocabulary(6)
        self.assertEqual(stage6.flags, ("m6b",))
        self.assertEqual(stage_plan.vocabulary(5).flags, ())
        row = entry("F-34.3-003", form="interleaving", package="Conformance-ClosedChildren",
                    facility="ordered-establishment", streams=["WS-F4", "WS-D6"], m6b=True)
        self.assertEqual(stage_plan.check_row(row, stage6), [])
        self.assertIn("Flagged m6b: 1", stage_plan.render_report([row], stage6))
        for bad in (False, "true", 1):
            self.assertIn("F-34.3-003: m6b, when present, is true",
                          stage_plan.check_row(dict(row, m6b=bad), stage6))
        stage5 = entry("F-34.3-090", form="interleaving", package="Conformance-Transactions",
                       facility="shared-memory", streams=["WS-T2", "WS-D5"], m6b=True)
        self.assertIn("F-34.3-090: unknown field 'm6b'", stage_plan.check_row(stage5, stage_plan.vocabulary(5)))

    def test_every_ambiguity_is_settled_or_left_open_and_no_blocker_names_a_slice(self):
        # WS-D6's round 2 (WS-D6.2): every slice of rounds 1 and 2 has merged, so no blocked_by
        # names one; each ambiguity entry states the stance the code takes ("Settled", with the
        # notes that say so) or the question it leaves ("Open"): F-34.3-083's exemption of
        # establishments beneath the transaction's own grant (WS-A10.2's departure 7, which
        # WS-F4.2 left open). Every M6b row's entry names the window its order needs.
        rows = stage_plan.load_plan(REPO / "conformance" / "stage6-plan.toml")
        ambiguous = {r["id"]: r["ambiguity"] for r in rows if "ambiguity" in r}
        self.assertEqual(len(ambiguous), 42)
        for rid, text in ambiguous.items():
            self.assertRegex(text, r"^(Settled|Open)", rid)
        self.assertEqual(sorted(rid for rid, text in ambiguous.items() if text.startswith("Open")),
                         ["F-34.3-083"])
        self.assertEqual([(r["id"], b) for r in rows for b in r["blocked_by"] if re.search(r"WS-[A-Z]\d", b)], [])
        for row in rows:
            if row.get("m6b"):
                with self.subTest(row=row["id"]):
                    self.assertRegex(row["ambiguity"] + row["assertion"], r"window")
        for rid in ("F-34.3-084", "F-34.3-105"):
            self.assertIn("they must result in an error", ambiguous[rid])
        # WS-F4.2's departure 10: the orders whose test asserts less than R.1 say what and why.
        for rid in ("F-34.3-078", "R-20.11-01", "F-34.3-083"):
            self.assertIn("asserts less", ambiguous[rid])

    def test_r_4_22_11_02_passes_with_its_legs(self):
        # ADR-020 R.2 (D35, stream default 15): the required recursive pattern lists its two
        # constructions, E-33.6-14's ordinary partial progress and E-33.6-15's transactional
        # rollback; it stayed planned while slice M6.0's skeleton of the last skipped, and passes
        # since WS-C7.1 filled it, with a second test of the rollback through explicit leases.
        reqs = {r.id: r for r in stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")}
        row = reqs["R-4.22.11-02"]
        self.assertIn(row.status, GATE_STATUSES)
        self.assertEqual(len(row.tests), 5)
        self.assertIn("Examples-ProgrammingModel.Example14PartialProgress>>testAFailedBuilderLeavesWhatItInstalled", row.tests)
        self.assertEqual(sum(1 for t in row.tests if "Example15TransactionalRollback" in t), 2)
        self.assertIn("ADR-020", row.notes)
        self.assertIn("WS-C7.1", row.notes)

    def test_the_stage6_vocabulary(self):
        stage6 = stage_plan.vocabulary(6)
        self.assertIn("ordered-establishment", stage6.facilities)
        self.assertIn("transaction-local-grants", stage6.facilities)
        self.assertEqual(len(stage6.facilities), 10)
        self.assertIn("Conformance-ClosedChildren", stage6.packages)
        self.assertIn("Conformance-TransactionLocal", stage6.packages)
        self.assertEqual(stage6.streams[0], "WS-T3")
        self.assertEqual(len(stage6.streams), 8)
        # ADR-020 P's eight and the thirteen earlier ones its interleavings bind (R.5; WS-A10.2
        # added awaitBeforeAccess).
        self.assertEqual(len(stage6.checkpoints), 21)
        self.assertIn("awaitBeforeAccess", stage6.checkpoints)
        self.assertIn("childEstablished", stage6.checkpoints)
        self.assertIn("familyDoomed", stage6.checkpoints)
        self.assertIn("atomicBeforeCommit", stage6.checkpoints)
        row = entry("F-34.3-221", form="interleaving", package="Conformance-ClosedChildren",
                    facility="nested-transactions", streams=["WS-T3", "WS-D6"],
                    checkpoints=["atomicBeforeCommit", "nestedMerged"])
        self.assertEqual(stage_plan.check_row(row, stage6), [])
        self.assertTrue(stage_plan.check_row(row, stage_plan.vocabulary(5)))


class CommittedStage7PlanTests(unittest.TestCase):
    """ADR-022 K.1, K.2, L.3: slice M8.0 added the stage-7 vocabulary and committed an empty plan;
    WS-D8.1 planned both rows in M8's round 1 — F-34.3-191 (four legs, LevelZeroHashTest) and
    F-34.3-192 (three, LevelZeroRevocationTest), each an interleaving row that runs only under the
    flag (level0) with legs in the deterministic form (deterministic), its tests the skeletons of
    Conformance-LevelZero linked by conformance_sync.py, so both rows were planned until the
    release gate's first run over 1000 seeds (4fe50c8b) recorded them passing (A.4, K.4)."""

    ORDERS = {
        "F-34.3-191": ["hashSurvivesAcceptance", "droppedHashIsGone", "codeChangeDropsAtAcceptance"],
        "F-34.3-192": ["revocationDuringAttempt", "grantAfterInFlightAttempt"],
    }

    def test_the_committed_plan_matches_the_committed_matrix(self):
        rows = stage_plan.load_plan(REPO / "conformance" / "stage7-plan.toml")
        reqs = stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")
        stage7 = stage_plan.vocabulary(7)
        stage_ids = [r.id for r in reqs if r.stage == 7]
        self.assertEqual(stage_ids, ["F-34.3-191", "F-34.3-192"])
        tests = {r.id: list(r.tests) for r in reqs if r.stage == 7}
        self.assertEqual(stage_plan.check_plan(rows, stage_ids, stage7, tests), [])
        plan = {r["id"]: r for r in rows}
        self.assertEqual(sorted(plan), stage_ids)
        for rid, orders in self.ORDERS.items():
            with self.subTest(row=rid):
                row = plan[rid]
                self.assertEqual(row["form"], "interleaving")
                self.assertEqual(row["package"], "Conformance-LevelZero")
                self.assertEqual(row["streams"], ["WS-L", "WS-D8"])
                self.assertEqual(row["orders"], orders)
                self.assertIs(row.get("level0"), True)
                self.assertIs(row.get("deterministic"), True)
                self.assertTrue(row.get("ambiguity", "").strip())
                # K.2: blocked_by names the slices.
                self.assertEqual([b.split(":")[0] for b in row["blocked_by"]], ["WS-L1.1", "WS-L1.2", "WS-D8.2"])
                self.assertGreater(len(tests[rid]), len(orders), "one test per order and the sunit leg")
        self.assertEqual(plan["F-34.3-191"]["facility"], "level0-hashes")
        self.assertEqual(plan["F-34.3-192"]["facility"], "level0-barriers")
        for row in (r for r in reqs if r.stage == 7):
            self.assertIn(row.status, GATE_STATUSES, row.id)
        self.assertTrue(all(t.startswith("Conformance-LevelZero.LevelZeroHashTest>>") for t in tests["F-34.3-191"]))
        self.assertTrue(all(t.startswith("Conformance-LevelZero.LevelZeroRevocationTest>>") for t in tests["F-34.3-192"]))
        report = stage_plan.render_report(rows, stage7)
        self.assertIn("2 stage-7 rows planned", report)
        self.assertIn("Flagged level0: 2", report)
        self.assertIn("Flagged deterministic: 2", report)
        code, out, err = ToolCase.run_main(stage_plan.main, ["--stage", "7", "--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("2 plan entries match the 2 stage-7 rows", out)

    def test_every_stage7_test_skips_until_the_slices_it_names(self):
        # ADR-022 K.2 (skeletons first, ADR-020 S's practice): every test of the package is written
        # with its assertions and skips at its start, on one line, naming the slices it waits for —
        # WS-L1.1 always — with the ADR's section, until the slice that merges the last of them
        # removes the line. Slices WS-L1.1 and WS-L1.2 merged: the 40 tests that named them alone
        # ran; slice WS-D8.2 filled the workloads, added Level0WorkloadTest's four family tests
        # and removed the last lines, the three that named it with the four new ones: every one
        # of the 47 runs.
        # Since slice WS-D9.1 the package holds stage 8's skeletons too (ADR-028 N.2, N.3), which
        # CommittedStage8PlanTests checks: the 47 here are stage 7's. Slice WS-L1a added
        # Level0BarrierTest's row-9 variant with a resumed signal (testAResumedSignalResolvesFirst):
        # 48, every one running. Slice WS-L1c added Level0LibraryTest's test of the library's hot
        # paths inside an accepted attempt: 49. Slice WS-K72 added Level0SharedCopyTest's copy of a
        # shared object, a guard and then inline: 50. Slice WS-K90 added Level0OperandTest's
        # `== nil` and inlined `ifNil:ifNotNil:` of a deferred result: 52. The rule of §1.7.4 on `=`
        # added Level0OperandTest's test of an equality with a deferred operand: 53. Answer plans
        # added Level0BarrierTest's test of an entry that counts each signal once: 54.
        # An error beside a live attempt (ADR-022 C.8 as amended) has Level0ErrorTest's two: 56.
        # A live attempt's bound (H.3 as amended) has Level0ProgressTest's loop without end: 57.
        # A wait beside a live attempt (H.3 as amended) has Level0WaitTest's four: 61.
        # A quota beside a live attempt (C.1 item 3) has Level0ErrorTest's third: 62.
        package = REPO / "corpus" / "Conformance-LevelZero"
        stage8 = set(stage8_tests())
        tests = 0
        running = 0
        for path in sorted(package.glob("*Test.class.st")):
            if f"Conformance-LevelZero/{path.name}" in STAGE8_CLASSES:
                continue
            text = path.read_text(encoding="utf-8")
            for method in re.split(r"\n\{ #category : #tests \}\n", text)[1:]:
                header, _, body = method.partition("\n")
                selector = re.match(r"\w+ >> (\w+)", header).group(1)
                if f"{path.name.removesuffix('.class.st')}>>{selector}" in stage8:
                    continue
                tests += 1
                code = re.sub(r'"[^"]*"', "", body)
                statements = [line.strip() for line in code.splitlines()
                              if line.strip() and not line.strip().startswith(("<", "|"))]
                self.assertTrue(statements, f"{path.name}: {header}")
                if not statements[0].startswith("self skip:"):
                    running += 1
                    continue
                self.assertRegex(statements[0],
                                 r"^self skip: 'needs WS-L1\.1(, WS-L1\.2)?(, WS-D8\.2)? \(ADR-022 L\)'\.$",
                                 f"{path.name}: {header}")
                merged_alone = ("self skip: 'needs WS-L1.1 (ADR-022 L)'.",
                                "self skip: 'needs WS-L1.1, WS-L1.2 (ADR-022 L)'.")
                self.assertNotIn(statements[0], merged_alone,
                                 f"{path.name}: {header} waits for merged slices alone")
        self.assertEqual(tests, 62)
        self.assertEqual(running, 62)

    def test_the_stage7_vocabulary(self):
        # K.1: seven facilities, the new package beside the statement's and the Rust package, the
        # streams of L.2, N.2's seven checkpoints with the seven earlier ones the interleavings
        # bind, the flags level0 and deterministic, and the form differential beside three of the
        # four (no fault-injection row at stage 7).
        stage7 = stage_plan.vocabulary(7)
        self.assertEqual(len(stage7.facilities), 7)
        self.assertIn("deferred-references", stage7.facilities)
        self.assertIn("level0-hashes", stage7.facilities)
        self.assertEqual(stage7.packages, ("Conformance-LevelZero", "Conformance-Statement",
                                           stage_plan.RUST_PACKAGE))
        self.assertEqual(stage7.streams, ("WS-L", "WS-D8", "WS-P2"))
        # N.2's seven and the eight earlier ones the interleavings bind — WS-D8.1 added the forking
        # owner's scopeForkBeforeAcceptance, before which a fork's grant takes effect (F-34.3-192's
        # grant leg; leaseGranted is a sequential-lending grant's, ADR-018 I).
        self.assertEqual(len(stage7.checkpoints), 15)
        self.assertIn("scopeForkBeforeAcceptance", stage7.checkpoints)
        self.assertEqual(stage7.checkpoints[:7], (
            "level0Issued", "level0Started", "level0Completed", "level0Resolving",
            "level0Accepted", "level0Dropped", "level0Rewound"))
        self.assertIn("awaitOutcomeParked", stage7.checkpoints)
        self.assertEqual(stage7.flags, ("level0", "deterministic"))
        self.assertEqual(stage7.forms, ("sunit", "interleaving", "rust-harness", "differential"))
        self.assertEqual(stage_plan.vocabulary(6).forms, stage_plan.FORMS)
        row = entry("F-34.3-191", form="interleaving", package="Conformance-LevelZero",
                    facility="level0-hashes", streams=["WS-L", "WS-D8"],
                    checkpoints=["level0Completed", "level0Accepted"], level0=True, deterministic=True)
        self.assertEqual(stage_plan.check_row(row, stage7), [])
        self.assertTrue(stage_plan.check_row(row, stage_plan.vocabulary(6)))
        differential = entry("F-34.3-191", form="differential", package="Conformance-LevelZero",
                             facility="level0-oracle", streams=["WS-L", "WS-D8"], level0=True)
        self.assertEqual(stage_plan.check_row(differential, stage7), [])
        stage6_differential = entry("F-34.3-221", form="differential",
                                    package="Conformance-ClosedChildren",
                                    facility="closed-children", streams=["WS-T3"])
        self.assertIn("F-34.3-221: form 'differential' is not one of " + ", ".join(stage_plan.FORMS),
                      stage_plan.check_row(stage6_differential, stage_plan.vocabulary(6)))
        self.assertIn("F-34.3-191: unknown field 'level0'",
                      stage_plan.check_row(differential, stage_plan.vocabulary(6)))
        injection = entry("F-34.3-192", form="fault-injection", package="Conformance-LevelZero",
                          facility="level0-barriers", streams=["WS-L"],
                          injection={"point": "afterLevel0EffectPublished", "class": "application"})
        self.assertIn("F-34.3-192: form 'fault-injection' is not one of " + ", ".join(stage7.forms),
                      stage_plan.check_row(injection, stage7))
        self.assertIn("F-34.3-191: level0, when present, is true",
                      stage_plan.check_row(dict(row, level0="yes"), stage7))
        report = stage_plan.render_report([row], stage7)
        self.assertIn("Flagged level0: 1", report)
        self.assertIn("Flagged deterministic: 1", report)


class CommittedStage8PlanTests(unittest.TestCase):
    """ADR-028 N.1, N.2, O.3: slice M9.0 added the stage-8 vocabulary and committed an empty plan;
    WS-D9.1 planned eight of the nine rows in M9's round 1 — F-34.3-127 to F-34.3-130 and R-23.7.5-01
    (LevelZeroPrefixTest), X-27.6.10-06 and the row over rows F-34.3-142
    (ConformanceLevel0ExhaustionTest with the seven other rows' tests of §27.6.10) and E-33.6-20
    (Example20Level0SuffixRecovery) —, each running only under --level0=broad (level0, broad), the
    interleaving rows in the deterministic form, their tests skeletons linked by conformance_sync.py:
    every row planned until the release gate's first run over 1000 seeds (00e6d5a7) recorded it
    passing (A.4, N.4)."""

    ROWS = ["E-33.6-20", "F-34.3-127", "F-34.3-128", "F-34.3-129", "F-34.3-130", "F-34.3-142",
            "R-23.7.5-01", "X-27.6.10-06"]
    ORDERS = {
        "F-34.3-127": ["interferenceAfterValidation"],
        "F-34.3-128": ["interferenceAfterRelease", "dropAfterRelease"],
        "F-34.3-129": ["writeAfterEstablishedRead"],
        "F-34.3-130": ["cancellationDuringResolution"],
        "R-23.7.5-01": ["normativeTransition"],
        "E-33.6-20": ["depositAfterPublishedBalance"],
    }
    # The Foundation revision of 2026-12-24: a row on a transaction's progress that runs only under the
    # flag, missing until the bound on retries of §16.8 is built.
    ADDED = ["F-34.3-432"]
    # N.2's four ambiguity entries.
    AMBIGUOUS = ["F-34.3-130", "F-34.3-142", "X-27.6.10-06", "R-23.7.5-01"]
    # N.2: the slice that merges a test's last mechanism removes its line — WS-L2.1 the prefix
    # rows', WS-L2.4 row 6's (its two, gone since slice WS-L2.4), WS-D9.2 the example's and the
    # not-rows' (with WS-L2.3 where a leg needs the predictor's lessons or its reset; WS-L2.3
    # removed the reset's own and the busy writer's, the last): none is left.
    SKIPS: dict[str, int] = {}

    # E-33.6-20's oracle half runs in every session, inside withoutLevelZeroDo:.
    EVERY_SESSION = {"Example20Level0SuffixRecovery>>testTheReferenceExecutionAnswersTheSame"}

    def test_the_committed_plan_matches_the_committed_matrix(self):
        rows = stage_plan.load_plan(REPO / "conformance" / "stage8-plan.toml")
        reqs = stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")
        stage8 = stage_plan.vocabulary(8)
        stage_ids = [r.id for r in reqs if r.stage == 8]
        self.assertEqual(sorted(stage_ids), sorted(self.ROWS + self.ADDED))
        tests = {r.id: list(r.tests) for r in reqs if r.stage == 8}
        self.assertEqual(stage_plan.check_plan(rows, stage_ids, stage8, tests), [])
        plan = {r["id"]: r for r in rows}
        self.assertEqual(sorted(plan), sorted(self.ROWS + self.ADDED))
        for rid in self.ADDED:
            self.assertEqual((plan[rid]["form"], plan[rid]["level0"], plan[rid]["broad"]), ("sunit", True, True))
        for rid in self.ROWS:
            row = plan[rid]
            with self.subTest(row=rid):
                self.assertIs(row.get("level0"), True)
                self.assertIs(row.get("broad"), True)
                self.assertEqual(row["streams"], ["WS-L", "WS-D9"])
                self.assertEqual(row["blocked_by"][0].split(":")[0], "WS-L2.1")
                self.assertEqual(bool(row.get("ambiguity")), rid in self.AMBIGUOUS)
                if rid in self.ORDERS:
                    self.assertEqual(row["form"], "interleaving")
                    self.assertEqual(row["orders"], self.ORDERS[rid])
                    self.assertIs(row.get("deterministic"), True)
                    self.assertGreaterEqual(len(tests[rid]), len(self.ORDERS[rid]))
                else:
                    self.assertEqual(row["form"], "fault-injection")
                    self.assertEqual(row["injection"], {"point": "afterLevel0EffectPublished",
                                                        "class": "admission"})
                    self.assertNotIn("deterministic", row)
        for row in (r for r in reqs if r.stage == 8):
            self.assertIn(row.status, GATE_STATUSES + (("missing",) if row.id in self.ADDED else ()), row.id)
        prefix = "Conformance-LevelZero.LevelZeroPrefixTest>>"
        for rid in ("F-34.3-127", "F-34.3-128", "F-34.3-129", "F-34.3-130", "R-23.7.5-01"):
            self.assertEqual(plan[rid]["package"], "Conformance-LevelZero")
            self.assertTrue(all(t.startswith(prefix) for t in tests[rid]), rid)
        self.assertEqual(len(tests["F-34.3-130"]), 4)
        self.assertEqual(tests["X-27.6.10-06"], [
            "Conformance-Exhaustion.ConformanceLevel0ExhaustionTest>>testAnAdmissionFailureAfterAPublishedEffectPreservesThePrefix",
            "Conformance-Exhaustion.ConformanceLevel0ExhaustionTest>>testAnApplicationFailureAfterAPublishedEffectIsSignalledAfterIt"])
        self.assertTrue(all(t.startswith("Examples-ProgrammingModel.Example20Level0SuffixRecovery>>")
                            for t in tests["E-33.6-20"]))
        # F.3: F-34.3-142's tests are the tests of §27.6.10's rows — ten since the revision of
        # 2026-12-24 —, its Rust companion row 5's.
        rows_of_27_6_10 = [r for r in reqs if r.id.startswith("X-27.6.10-")]
        self.assertEqual(len(rows_of_27_6_10), 10)
        self.assertEqual(sorted(tests["F-34.3-142"]), sorted({t for r in rows_of_27_6_10 for t in r.tests}))
        self.assertEqual(plan["F-34.3-142"]["companions"], ["mt-conformance::lease_rows::nested_return_allocates_nothing"])
        report = stage_plan.render_report(rows, stage8)
        self.assertIn("9 stage-8 rows planned", report)
        self.assertIn("Flagged broad: 9", report)
        self.assertIn("Flagged deterministic: 6", report)
        code, out, err = ToolCase.run_main(stage_plan.main, ["--stage", "8", "--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("9 plan entries match the 9 stage-8 rows", out)

    def test_every_stage8_test_skips_until_the_slices_it_names(self):
        # ADR-028 N.2 (skeletons first; ADR-022 K.2's practice): every stage-8 test — the rows' and
        # the not-rows' of N.3 — is written with its assertions and skips at its start, on one
        # line, naming the slices it waits for in merge order, with ADR-028's section O, until the
        # slice that merges the last of them removes the line; a test whose line is gone checks the
        # flag first. Counts per line, which each slice that removes lines updates.
        allowed = re.compile(r"^self skip: 'needs (WS-L2\.1|WS-L2\.3)(, WS-L2\.[34])?(, WS-D9\.2)? "
                             r"\(ADR-028 O\)'\.$")
        skips: Counter[str] = Counter()
        tests = stage8_tests()
        for name, statements in tests.items():
            with self.subTest(test=name):
                self.assertTrue(statements, f"{name}: no such test")
                first = statements[0]
                if first.startswith("self skip:"):
                    self.assertRegex(first, allowed)
                    skips[first] += 1
                    first = statements[1]
                if name in self.EVERY_SESSION:
                    continue
                self.assertTrue(first.startswith(("self requireBroadLevelZero", "self requireLevelZero",
                                                  "RuntimeDiagnostics levelZeroMode == #broad")),
                                f"{name} checks the flag first: {first}")
        self.assertEqual(dict(skips), self.SKIPS)
        self.assertEqual(len(tests), 41)

    def test_the_stage8_vocabulary(self):
        # N.1: nine facilities; the Level 0 package, the exhaustion package (row 6 of §27.6.10),
        # the examples, the statement's and the Rust package; the streams of O.2; stage 7's fifteen
        # checkpoints and R.2's three; the flags level0, deterministic and broad; the forms of
        # FORMS — fault-injection among them, which stage 7's left out — with differential and
        # trace.
        stage8 = stage_plan.vocabulary(8)
        self.assertEqual(stage8.facilities, (
            "level0-segments", "level0-tracking", "level0-recovery", "level0-prefix",
            "level0-coordination", "level0-resources", "level0-views", "level0-fallback",
            "level0-statement"))
        self.assertEqual(stage8.packages, ("Conformance-LevelZero", "Conformance-Exhaustion",
                                           "Examples-ProgrammingModel", "Conformance-Statement",
                                           stage_plan.RUST_PACKAGE))
        self.assertEqual(stage8.streams, ("WS-L", "WS-D9", "WS-P6"))
        self.assertEqual(stage8.checkpoints[:15], stage_plan.vocabulary(7).checkpoints)
        self.assertEqual(stage8.checkpoints[15:],
                         ("level0Validated", "level0Published", "level0Recovered"))
        self.assertEqual(stage8.flags, ("level0", "deterministic", "broad"))
        self.assertEqual(stage8.forms, stage_plan.FORMS + ("differential", "trace"))
        row = entry("R-23.7.5-01", form="interleaving", package="Conformance-LevelZero",
                    facility="level0-prefix", streams=["WS-L", "WS-D9"],
                    checkpoints=["level0Validated", "level0Published", "level0Recovered"],
                    level0=True, broad=True, deterministic=True)
        self.assertEqual(stage_plan.check_row(row, stage8), [])
        self.assertIn("R-23.7.5-01: unknown field 'broad'",
                      stage_plan.check_row(row, stage_plan.vocabulary(7)))
        injection = entry("X-27.6.10-06", form="fault-injection", package="Conformance-Exhaustion",
                          facility="level0-resources", streams=["WS-L", "WS-D9"], level0=True,
                          broad=True,
                          injection={"point": "afterLevel0EffectPublished", "class": "admission"})
        self.assertEqual(stage_plan.check_row(injection, stage8), [])
        trace = entry("E-33.6-20", form="trace", package="Examples-ProgrammingModel",
                      facility="level0-recovery", streams=["WS-D9"], level0=True, broad=True)
        self.assertEqual(stage_plan.check_row(trace, stage8), [])
        # Without the stage-8 flag, the stage-7 vocabulary refuses the new form and checkpoints.
        stage7 = stage_plan.vocabulary(7)
        unflagged = lambda e: {k: v for k, v in e.items() if k != "broad"}  # noqa: E731
        self.assertIn("E-33.6-20: form 'trace' is not one of " + ", ".join(stage7.forms),
                      stage_plan.check_row(unflagged(trace), stage7))
        self.assertIn("R-23.7.5-01: checkpoints must be distinct names drawn from "
                      + ", ".join(stage7.checkpoints),
                      stage_plan.check_row(unflagged(row), stage7))
        self.assertIn("R-23.7.5-01: broad, when present, is true",
                      stage_plan.check_row(dict(row, broad="yes"), stage8))
        report = stage_plan.render_report([row, injection, trace], stage8)
        self.assertIn("Flagged broad: 3", report)
        self.assertIn("By runtime checkpoint", report)


class CommittedStage5PlanTests(unittest.TestCase):
    """ADR-019 A.7, Q.1, Q.5: slice M5.0 added the stage-5 vocabulary and an empty plan; WS-D5's
    round 1 planned every row, with the tests of the conformance packages and the Rust row, each
    skipping until the slices it named merged (ADR-019 R) — all of them run since WS-A9.4 —, and
    its round 2 reviewed every ambiguity against what the slices built. The 39 rows are Q.1's 37
    and the two of the Foundation's revision of 2026-10-20 (F-34.3-229, F-34.3-230); the counts are
    Q.1's."""

    def test_the_committed_plan_matches_the_committed_matrix(self):
        rows = stage_plan.load_plan(REPO / "conformance" / "stage5-plan.toml")
        reqs = stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")
        stage5 = stage_plan.vocabulary(5)
        stage_ids = [r.id for r in reqs if r.stage == 5]
        self.assertEqual(len(stage_ids), 39)
        tests = {r.id: list(r.tests) for r in reqs if r.stage == 5}
        self.assertEqual(stage_plan.check_plan(rows, stage_ids, stage5, tests), [])
        self.assertEqual(len(rows), 39)
        self.assertEqual(Counter(r["form"] for r in rows),
                         {"sunit": 26, "interleaving": 10, "fault-injection": 2, "rust-harness": 1})
        self.assertEqual(Counter(r["streams"][0] for r in rows),
                         {"WS-T1": 15, "WS-X1": 9, "WS-A9": 8, "WS-C6": 4, "WS-T2": 3})
        self.assertEqual(Counter(r["package"] for r in rows),
                         {"Conformance-Transactions": 13, "Conformance-SharedAccess": 9,
                          "Conformance-Schemas": 6, "Examples-ProgrammingModel": 4,
                          "Conformance-SafeCallables": 3, "Conformance-Exhaustion": 2,
                          "Conformance-ValueEvolution": 1, "mt-conformance": 1})
        # Every row has its tests linked: since WS-D5's round 1 but the four examples, and since
        # WS-C6.1 (round 2) the examples too.
        unlinked = sorted(r["id"] for r in rows if not tests[r["id"]])
        self.assertEqual(unlinked, [])
        examples = {r["id"]: len(tests[r["id"]]) for r in rows if r["package"] == "Examples-ProgrammingModel"}
        self.assertEqual(examples, {"E-33.6-16": 2, "E-33.6-17": 3, "E-33.6-18": 3, "E-33.6-19": 2})
        report = stage_plan.render_report(rows, stage5)
        self.assertIn("39 stage-5 rows planned", report)
        self.assertIn("By runtime checkpoint", report)
        code, out, err = ToolCase.run_main(stage_plan.main, ["--stage", "5", "--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("39 plan entries match the 39 stage-5 rows", out)

    def test_every_ambiguity_is_settled_or_left_open(self):
        # WS-D5's round 2: each of the 25 entries states whether the slices settled it (the stance
        # the code takes, citing their notes) or what stays open for a later milestone. WS-D6's
        # round 1 settled the four left open for M6's closed children with ADR-020 R.3's legs, and
        # WS-D7.2 the last, F-34.3-187, with M7's declaration route (ADR-021 I): none is open.
        rows = stage_plan.load_plan(REPO / "conformance" / "stage5-plan.toml")
        ambiguous = {r["id"]: r["ambiguity"] for r in rows if "ambiguity" in r}
        self.assertEqual(len(ambiguous), 25)
        for rid, text in ambiguous.items():
            self.assertRegex(text, r"^(Settled|Open)", rid)
        left_open = sorted(rid for rid, text in ambiguous.items() if "Open for M" in text or "Open until M" in text)
        self.assertEqual(left_open, [])
        for rid in ("F-34.3-090", "F-34.3-181", "F-34.3-184", "X-27.6.10-03"):
            self.assertIn("ADR-020 R.3", ambiguous[rid], rid)
        self.assertIn("ADR-021 I", ambiguous["F-34.3-187"])
        self.assertIn("testARunTimeDeclaredSchemaIsValidatedBeforeTheClassExists", ambiguous["F-34.3-187"])

    def test_r_3_4_1_01_links_its_rust_test(self):
        # ADR-019 C.10, Q.1: the row's one test is the Rust harness's, linked by hand; no stage-5
        # row declares a companion.
        rows = {r["id"]: r for r in stage_plan.load_plan(REPO / "conformance" / "stage5-plan.toml")}
        reqs = {r.id: r for r in stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")}
        self.assertEqual(rows["R-3.4.1-01"]["form"], "rust-harness")
        self.assertEqual(list(reqs["R-3.4.1-01"].tests),
                         ["mt-conformance::tx_rows::owner_only_access_records_rollback_state_only"])
        self.assertEqual([rid for rid, row in rows.items() if "companions" in row], [])

    def test_the_stage5_vocabulary(self):
        stage5 = stage_plan.vocabulary(5)
        self.assertIn("rollback-coverage", stage5.facilities)
        self.assertIn("shared-regions", stage5.facilities)
        self.assertIn("Conformance-Transactions", stage5.packages)
        self.assertIn("Conformance-SharedAccess", stage5.packages)
        self.assertEqual(stage5.streams[0], "WS-T1")
        self.assertEqual(len(stage5.checkpoints), 12)
        self.assertIn("atomicBeforeCommit", stage5.checkpoints)
        self.assertIn("sharedWriteBeforeAcceptance", stage5.checkpoints)
        row = entry("F-34.3-090", form="interleaving", package="Conformance-Transactions",
                    facility="shared-memory", streams=["WS-T2", "WS-D5"],
                    checkpoints=["atomicBeforeCommit", "atomicEntered"])
        self.assertEqual(stage_plan.check_row(row, stage5), [])
        self.assertTrue(stage_plan.check_row(row, stage_plan.vocabulary(4)))


class CommittedStage4PlanTests(unittest.TestCase):
    """ADR-018 N, M.4: slice M4.0 added the stage-4 vocabulary and an empty plan; WS-D4 (round
    1) planned every row with its test skeletons. The counts are ADR-018 M.1's, the two rows the
    specification's revision of 2026-10-19 added (F-34.3-193, F-34.3-197) and the nine of its
    default-allocation revision (F-34.3-202 to F-34.3-209, E-33.6-30; slice A9), which withdrew
    nine rows that keep their entries without tests, and the three of the revision observing
    scoped results per child (F-34.3-210 to F-34.3-212)."""

    def test_the_committed_plan_matches_the_committed_matrix(self):
        rows = stage_plan.load_plan(REPO / "conformance" / "stage4-plan.toml")
        reqs = stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")
        stage4 = stage_plan.vocabulary(4)
        stage_ids = [r.id for r in reqs if r.stage == 4]
        self.assertEqual(len(stage_ids), 89)
        tests = {r.id: list(r.tests) for r in reqs if r.stage == 4}
        self.assertEqual(stage_plan.check_plan(rows, stage_ids, stage4, tests), [])
        self.assertEqual(len(rows), 89)
        self.assertEqual(Counter(r["form"] for r in rows),
                         {"sunit": 66, "interleaving": 15, "fault-injection": 8})
        self.assertEqual(Counter(r["streams"][0] for r in rows),
                         {"WS-A6": 8, "WS-A8": 38, "WS-F3": 29, "WS-C5": 14})
        self.assertEqual(Counter(r["package"] for r in rows),
                         {"Conformance-Allocation": 37, "Conformance-Structured": 22,
                          "Examples-ProgrammingModel": 14, "Conformance-Exhaustion": 7,
                          "Conformance-Borrowing": 7, "Conformance-Closures": 2})
        # Every row has its tests linked: the conformance packages' since WS-D4's round 1, the
        # examples and patterns since WS-C5's round 2, the default-allocation rows since slice
        # A9 — but the rows that revision withdrew.
        withdrawn = sorted(r.id for r in reqs if r.stage == 4 and r.status == "withdrawn")
        self.assertEqual(len(withdrawn), 9)
        unlinked = sorted(r["id"] for r in rows if not tests[r["id"]])
        self.assertEqual(unlinked, withdrawn)
        report = stage_plan.render_report(rows, stage4)
        self.assertIn("89 stage-4 rows planned", report)
        self.assertIn("By runtime checkpoint", report)
        code, out, err = ToolCase.run_main(stage_plan.main, ["--stage", "4", "--check"])
        self.assertEqual(code, 0, err)
        self.assertIn("89 plan entries match the 89 stage-4 rows", out)

    def test_the_stage4_vocabulary(self):
        stage4 = stage_plan.vocabulary(4)
        self.assertIn("allocation-leases", stage4.facilities)
        self.assertIn("Conformance-Structured", stage4.packages)
        self.assertEqual(stage4.streams[0], "WS-A6")
        self.assertIn("leaseReturned", stage4.checkpoints)
        row = entry("F-34.3-019", form="interleaving", package="Conformance-Borrowing",
                    facility="borrowing", streams=["WS-A6", "WS-D4"],
                    checkpoints=["scopeForkAccepted", "leaseReturned"])
        self.assertEqual(stage_plan.check_row(row, stage4), [])
        self.assertTrue(stage_plan.check_row(row, STAGE3))

    def test_x_27_6_10_05_links_its_rust_companion(self):
        # ADR-018 M.1: the row is a fault-injection row whose Rust companion is linked by hand.
        rows = {r["id"]: r for r in stage_plan.load_plan(REPO / "conformance" / "stage4-plan.toml")}
        reqs = {r.id: r for r in stage_plan.load_matrix(REPO / "conformance" / "matrix.toml")}
        companion = "mt-conformance::lease_rows::nested_return_allocates_nothing"
        self.assertEqual(rows["X-27.6.10-05"]["form"], "fault-injection")
        self.assertEqual(rows["X-27.6.10-05"]["companions"], [companion])
        self.assertIn(companion, reqs["X-27.6.10-05"].tests)
        self.assertEqual([rid for rid, row in rows.items() if "companions" in row], ["X-27.6.10-05"])


class WhatAGateRecordsTests(unittest.TestCase):
    """ADR-029 K row 7 (slice WS-K13): a stage's gate rewrites its rows' statuses in the committed
    matrix, and a test of the committed plan that pinned the day's status failed the gates of 0.2.0
    and 0.3.0 (36c8d8e2, 700b76a8). So the tests of the committed plans, and `test_spec_matrix`'s of
    R-21.1-01, pass whichever of the two statuses the matrix records (ADR-022 A.4, ADR-028 N.4)."""

    COMMITTED = (CommittedStage3PlanTests, CommittedStage4PlanTests, CommittedStage5PlanTests,
                 CommittedStage6PlanTests, CommittedStage7PlanTests, CommittedStage8PlanTests)

    def outcome(self, status: str, suite: unittest.TestSuite) -> list[str]:
        """The tests of ``suite`` that fail when the matrix records ``status`` for every row a gate
        may record."""
        real_matrix = matrixlib.load_matrix
        real_entries = matrixlib.load_entries

        def rewritten(path=matrixlib.MATRIX):
            rows = real_matrix(path)
            for row in rows:
                if row.status in GATE_STATUSES:
                    row.status = status
            return rows

        def rewritten_entries(path=matrixlib.MATRIX):
            rows = real_entries(path)
            for row in rows.values():
                if row.get("status") in GATE_STATUSES:
                    row["status"] = status
            return rows

        result = unittest.TestResult()
        with mock.patch.object(stage_plan, "load_matrix", rewritten), \
                mock.patch.object(matrixlib, "load_entries", rewritten_entries):
            suite.run(result)
        self.assertEqual(result.skipped, [])
        return [test.id() for test, _ in result.failures + result.errors]

    def test_the_committed_plans_pass_whichever_status_the_gate_recorded(self):
        for status in GATE_STATUSES:
            loader = unittest.TestLoader()
            suite = unittest.TestSuite(loader.loadTestsFromTestCase(c) for c in self.COMMITTED)
            suite.addTest(test_spec_matrix.SeededRowsTests("test_r_21_1_01_reads_off_by_default_behind_the_flag"))
            with self.subTest(status=status):
                self.assertEqual(self.outcome(status, suite), [])

    def test_a_row_the_gate_failed_is_still_refused(self):
        # What the tests keep: a committed row reading `failing` is not accepted.
        test = CommittedStage7PlanTests("test_the_committed_plan_matches_the_committed_matrix")
        real_matrix = matrixlib.load_matrix

        def failing(path=matrixlib.MATRIX):
            rows = real_matrix(path)
            for row in rows:
                if row.stage == 7:
                    row.status = "failing"
            return rows

        result = unittest.TestResult()
        with mock.patch.object(stage_plan, "load_matrix", failing):
            test.run(result)
        self.assertEqual(len(result.failures), 1)
        self.assertIn("failing", result.failures[0][1])


class CompanionTests(unittest.TestCase):
    """A row that is not rust-harness lists an mt-conformance:: test only as a companion its plan
    entry declares; every declared companion is listed in the matrix."""

    companion = "mt-conformance::lease_rows::nested_return_allocates_nothing"
    corpus = "Conformance-Exhaustion.ConformanceStructuredExhaustionTest>>testNested"

    def fault_row(self, **overrides) -> dict:
        return entry("X-27.6.10-05", form="fault-injection", package="Conformance-Exhaustion",
                     facility="exhaustion", streams=["WS-A8", "WS-D4"],
                     injection={"point": "duringNestedLeaseReturn", "class": "admission"}, **overrides)

    def check(self, row: dict, tests: list[str]) -> list[str]:
        return stage_plan.check_plan([row], ["X-27.6.10-05"], stage_plan.vocabulary(4),
                                     {"X-27.6.10-05": tests})

    def test_a_declared_companion_listed_in_the_matrix_passes(self):
        row = self.fault_row(companions=[self.companion])
        self.assertEqual(stage_plan.check_row(row, stage_plan.vocabulary(4)), [])
        self.assertEqual(self.check(row, [self.corpus, self.companion]), [])

    def test_an_undeclared_rust_test_is_refused(self):
        problems = self.check(self.fault_row(), [self.corpus, self.companion])
        self.assertEqual(problems, [f"X-27.6.10-05: only rust-harness rows list mt-conformance:: tests, other "
                                    f"rows their declared companions ({self.companion})"])

    def test_a_declared_companion_the_matrix_does_not_list_is_refused(self):
        problems = self.check(self.fault_row(companions=[self.companion]), [self.corpus])
        self.assertEqual(problems, [f"X-27.6.10-05: declared companion(s) the matrix does not list: {self.companion}"])

    def test_companions_are_distinct_rust_names_and_never_on_rust_harness_rows(self):
        vocab = stage_plan.vocabulary(4)
        for bad in (["Conformance-Exhaustion.X>>testY"], [self.companion, self.companion], [], "x"):
            self.assertIn(f"X-27.6.10-05: companions must be distinct mt-conformance::module::test names",
                          stage_plan.check_row(self.fault_row(companions=bad), vocab))
        rust = entry("F-34.3-030", form="rust-harness", package="mt-conformance", facility="transfer",
                     streams=["WS-F", "WS-D"], companions=[self.companion])
        self.assertIn("F-34.3-030: a rust-harness row's Rust tests are its own, not companions",
                      stage_plan.check_row(rust, stage_plan.vocabulary(2)))

    def test_orders_count_corpus_tests_only(self):
        row = entry("F-34.3-019", form="interleaving", package="Conformance-Borrowing", facility="borrowing",
                    streams=["WS-A6", "WS-D4"], orders=["first", "second"], companions=[self.companion])
        problems = stage_plan.check_plan([row], ["F-34.3-019"], stage_plan.vocabulary(4),
                                         {"F-34.3-019": ["P.C>>testFirst", self.companion]})
        self.assertEqual(problems, ["F-34.3-019: 2 orders but 1 test(s); one test method per order"])


class Stage3PlanCase(ToolCase):
    def setUp(self):
        super().setUp()
        self.reqs = [req("F-34.3-007", stage=3), req("C-6-008", stage=3), req("E-33.6-06", stage=3),
                     req("F-34.3-006", stage=2)]
        self.write_matrix(self.reqs)
        self.plan_path = self.root / "conformance" / "stage3-plan.toml"
        self.good = [
            actor_entry("F-34.3-007"),
            actor_entry("C-6-008", form="interleaving", facility="mailbox-admission",
                        checkpoints=["actorSendBeforeAcceptance", "actorAccepted"]),
            actor_entry("E-33.6-06", package="Examples-ProgrammingModel", facility="actor-composition",
                        ambiguity="an example"),
        ]

    def write_plan(self, rows: list[dict]) -> None:
        self.plan_path.parent.mkdir(parents=True, exist_ok=True)
        self.plan_path.write_text(render_plan(rows), encoding="utf-8", newline="\n")

    def run_plan(self, *extra: str):
        return self.run_main(stage_plan.main, ["--stage", "3", *extra, "--matrix", str(self.matrix_path),
                                               "--plan", str(self.plan_path)])


class Stage3CheckTests(Stage3PlanCase):
    def test_well_formed_plan_passes_and_reports(self):
        self.write_plan(self.good)
        code, out, err = self.run_plan("--check")
        self.assertEqual(code, 0, err)
        self.assertIn("3 plan entries match the 3 stage-3 rows", out)
        code, out, _ = self.run_plan()
        self.assertEqual(code, 0)
        self.assertIn("3 stage-3 rows planned", out)
        self.assertIn("  Conformance-Actors             2", out)
        self.assertIn("  WS-A4                          3 (3)", out)
        self.assertIn("  actorSendBeforeAcceptance      1", out)
        self.assertIn("  actorClosing                   0", out)
        self.assertIn("Ambiguous or partly testable as written: 1", out)

    def test_stage_rows_are_matched_by_stage(self):
        rows = self.good + [actor_entry("F-34.3-006")]
        problems = stage_plan.check_plan(rows, ["F-34.3-007", "C-6-008", "E-33.6-06"], STAGE3)
        self.assertEqual(problems, ["F-34.3-006: planned but not a stage-3 row of the matrix"])
        problems = stage_plan.check_plan(self.good[:1], ["F-34.3-007", "C-6-008"], STAGE3)
        self.assertEqual(problems, ["C-6-008: stage-3 row without a plan entry"])

    def test_stage_vocabulary_is_enforced(self):
        stage2_row = entry("F-34.3-007")
        problems = stage_plan.check_row(stage2_row, STAGE3)
        self.assertTrue(any("facility 'futures-tasks'" in p for p in problems))
        self.assertTrue(any("package 'Conformance-Concurrency'" in p for p in problems))
        self.assertTrue(any("streams must be a non-empty array drawn from WS-A4" in p for p in problems))
        self.assertEqual(stage_plan.check_row(actor_entry("F-34.3-007"), STAGE3), [])
        self.assertIn("F-34.3-007: facility 'actor-exclusion' is not one of " + ", ".join(stage_plan.vocabulary(2).facilities),
                      stage_plan.check_row(actor_entry("F-34.3-007"), stage_plan.vocabulary(2)))

    def test_runtime_checkpoints(self):
        self.assertIn("F-34.3-007: only interleaving rows declare runtime checkpoints",
                      stage_plan.check_row(actor_entry("F-34.3-007", checkpoints=["actorClosing"]), STAGE3))
        bad = actor_entry("C-6-008", form="interleaving", checkpoints=["actorTurnEnded", "beforeLunch"])
        self.assertIn("C-6-008: checkpoints must be distinct names drawn from " + ", ".join(STAGE3.checkpoints),
                      stage_plan.check_row(bad, STAGE3))
        twice = actor_entry("C-6-008", form="interleaving", checkpoints=["actorTurnEnded", "actorTurnEnded"])
        self.assertTrue(stage_plan.check_row(twice, STAGE3))
        self.assertEqual(stage_plan.check_row(actor_entry("C-6-008", form="interleaving"), STAGE3), [])
        without = actor_entry("C-6-008", form="interleaving")
        del without["checkpoints"]
        self.assertEqual(stage_plan.check_row(without, STAGE3), [])
        stage2 = entry("F-34.3-028", form="interleaving", package="Conformance-Transfer", checkpoints=["claimAccepted"])
        self.assertIn("F-34.3-028: stage 2 names no runtime checkpoints",
                      stage_plan.check_row(stage2, stage_plan.vocabulary(2)))

    def test_one_test_method_per_order(self):
        ids = ["F-34.3-007", "C-6-008", "E-33.6-06"]
        tests = {"C-6-008": ["P.C>>testFirstOrder"]}
        self.assertEqual(stage_plan.check_plan(self.good, ids, STAGE3, tests),
                         ["C-6-008: 2 orders but 1 test(s); one test method per order"])
        tests["C-6-008"].append("P.C>>testSecondOrder")
        self.assertEqual(stage_plan.check_plan(self.good, ids, STAGE3, tests), [])
        # A row without tests yet (planned before its tests exist) is not held to the count.
        self.assertEqual(stage_plan.check_plan(self.good, ids, STAGE3, {"C-6-008": []}), [])
        # Through main, against a matrix whose interleaving row lists one test for two orders.
        self.reqs[1].tests = ["P.C>>testFirstOrder"]
        self.reqs[1].status = "planned"
        self.write_matrix(self.reqs)
        self.write_plan(self.good)
        code, _, err = self.run_plan("--check")
        self.assertEqual(code, 1)
        self.assertIn("C-6-008: 2 orders but 1 test(s); one test method per order", err)
        self.assertIn("stage_plan: 1 problem(s)", err)

    def test_stage_is_required_and_known(self):
        with self.assertRaises(SystemExit):
            self.run_main(stage_plan.main, ["--check"])
        with self.assertRaises(SystemExit):
            self.run_main(stage_plan.main, ["--stage", "9", "--check"])

    def test_unreadable_plan(self):
        code, _, err = self.run_plan("--check")
        self.assertEqual(code, 2)
        self.assertIn("stage_plan: cannot read plan", err)


if __name__ == "__main__":
    unittest.main()
