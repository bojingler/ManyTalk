"""Tests for tools/gc_checks.py, the collector's correctness checks in the release gate's step 1d
(ADR-032 G.4; slice WS-H6.2): the machine's counts — 1, 4, 8, the cores less one and the logical
processors less one where that is more: 1, 4, 8, 15 on the release machine, 1, 4, 8, 63, 127 on
the owner's Windows machine —; a gc-log's collections read as WS-R1P.1 compared them, the first
one's carved words left out for the aligned comparison; the aligned comparison's verdict — every
count equal to the oracle over all its collections, a difference, a count of collections, an
oracle that does not repeat itself and a failed run each a problem —; the determinism test's
verdict seed by seed; the suite's selection, every TestCase subclass of the corpus less the
excluded; ``cargo test``'s result lines summed; and the command line, run end to end against a
stand-in ``manytalk`` that writes gc-logs and results files — since slice WS-FC4 the frozen code
region's setting (``--gc-frozen-code``, ADR-033 H.3) stated on every run, the oracle's among them,
or on none, the environment's variable never inherited."""

from __future__ import annotations

import contextlib
import io
import json
import os
import re
import shlex
import stat
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

from helpers import REPO, TOOLS  # noqa: F401  (puts tools/ on sys.path)

import gc_checks
import machine

GIB = 2 ** 30
# The release machine (ADR-021 E.6, D39) and the owner's Windows machine (ADR-024, D52), as
# test_machine.py has them.
RELEASE = machine.Facts("macOS", "Apple M4 Max", 16, 16, 1, 16, 128 * GIB, "Mac16,6", 12, 4)
OWNERS = machine.Facts("Windows", "AMD Ryzen Threadripper PRO 9985WX 64-Cores", 64, 128, 2, 64, 274175221760)


def record(n: int, cause: str = "requested", used: int = 1000, copied: int = 500, top: int = 600,
           weak: int = 0, ephemerons: int = 0, symbols: int = 0, threads: int | None = None) -> str:
    line = (f"gc-log: n={n} cause={cause} pause_ns=123 used_words={used} copied_words={copied} "
            f"to_top_words={top} threshold_after_words=2000 workers=1 weak_cleared={weak} "
            f"ephemerons_cleared={ephemerons} symbols_dropped={symbols} planned=1")
    if threads is not None:
        line += f" threads={threads} prep_ns=1 roots_ns=1"
    return line


def gc_log(*lines: str) -> str:
    return "gc-log: command test --image x\n" + "\n".join(lines) + "\n"


class CountsTests(unittest.TestCase):
    def test_the_release_machine_and_the_owners_windows_machine(self):
        counts = gc_checks.counts_of(RELEASE)
        self.assertEqual(counts.copies, (1, 4, 8, 15))
        self.assertEqual((counts.cores_less_one, counts.oversubscribed), (15, 32))
        self.assertEqual(counts.words(), "1,4,8,15 15 32")
        counts = gc_checks.counts_of(OWNERS)
        self.assertEqual(counts.copies, (1, 4, 8, 63, 127))
        self.assertEqual(counts.words(), "1,4,8,63,127 63 256")
        self.assertIn("64 cores and 128 logical processors", counts.why)

    def test_a_small_machine_and_one_without_its_cores(self):
        four = machine.Facts("Linux", "x", 4, 8, 1, 8, 16 * GIB)
        self.assertEqual(gc_checks.counts_of(four).words(), "1,3,4,7,8 3 16")
        one = machine.Facts("Linux", "x", None, 1, 1, 1, GIB)
        self.assertEqual(gc_checks.counts_of(one).words(), "1,4,8 1 2")

    def test_the_command_prints_the_machines_line(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(gc_checks.main(["counts"]), 0)
        self.assertEqual(out.getvalue().strip(), gc_checks.counts_of(machine.facts()).words())

    def test_a_list_of_counts(self):
        self.assertEqual(gc_checks.parse_counts("1,4,8,63,127"), [1, 4, 8, 63, 127])
        for bad in ("", "1,,4", "0", "4097", "x"):
            with self.subTest(bad=bad), self.assertRaises(Exception):
                gc_checks.parse_counts(bad)


class ReadingTests(unittest.TestCase):
    def test_a_logs_collections_and_threads(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "a.gclog"
            path.write_text(gc_log(record(0, "runner", used=1000, copied=400, top=500),
                                   record(1, used=900, copied=450, top=520, weak=3, threads=15),
                                   "gc-log: command another"), encoding="utf-8")
            log = gc_checks.read_log(path)
            self.assertEqual(log.collections, [("runner", 1000, 400, 0, 0, 0), ("requested", 400, 450, 3, 0, 0)])
            self.assertEqual(log.threads, [1, 15])
            self.assertEqual(gc_checks.read_log(path, first_carved=False).collections[0][1], None)
            path.write_text("gc-log: n=0 cause=full\n", encoding="utf-8")
            with self.assertRaises(gc_checks.InputError):
                gc_checks.read_log(path)

    def test_a_compaction_by_its_method_field_and_by_its_top_without_it(self):
        # Slice WS-RC2: `method=` decides where a record has it; an earlier build's record is read
        # by its top, the live words for a compaction.
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "m.gclog"
            path.write_text(gc_log(record(0, copied=500, top=500) + " method=copy",
                                   record(1, copied=500, top=520) + " method=compact threads=4",
                                   record(2, copied=500, top=500),
                                   record(3, copied=500, top=600)), encoding="utf-8")
            log = gc_checks.read_log(path)
            self.assertEqual(log.compacted, [False, True, True, False])
            self.assertEqual(log.threads, [1, 4, 1, 1])

    def test_results_without_their_durations(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "r.json"
            path.write_text(json.dumps({"results": [{"test": "A>>t", "status": "pass", "duration_ms": 3,
                                                     "checkpoints": ["x"]}]}), encoding="utf-8")
            self.assertEqual(gc_checks.read_results(path), [{"test": "A>>t", "status": "pass", "checkpoints": ["x"]}])

    def test_cargo_results_summed(self):
        lines = ["running 3 tests", "test result: ok. 84 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out",
                 "   test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured"]
        self.assertEqual(gc_checks.cargo_totals(lines), (119, 0, 1, 2, True))
        self.assertFalse(gc_checks.cargo_totals(["test result: FAILED. 1 passed; 2 failed; 0 ignored"])[4])

    def test_the_heap_tests_with_the_run_chains_left_out_or_alone(self):
        # Slice WS-K84's review: the release gate runs the run chain's three tests alone, after its
        # lanes, and the others in lane 1d beside the stage gates.
        self.assertEqual(gc_checks.heap_tests_argv(None, None), ["cargo", "test", "-p", "mt-heap"])
        self.assertEqual(gc_checks.heap_tests_argv(None, 5),
                         ["cargo", "test", "-p", "mt-heap", "--", "--test-threads", "5"])
        skip = gc_checks.heap_tests_argv("skip", 5)
        self.assertEqual(skip[:5], ["cargo", "test", "-p", "mt-heap", "--"])
        self.assertEqual(skip[5:-2], [w for name in gc_checks.RUN_CHAIN_TESTS for w in ("--skip", name)])
        self.assertEqual(skip[-2:], ["--test-threads", "5"])
        only = gc_checks.heap_tests_argv("only", 5)
        self.assertEqual(only, ["cargo", "test", "-p", "mt-heap", "--lib", "--", *gc_checks.RUN_CHAIN_TESTS,
                                "--exact", "--test-threads", "1"])
        self.assertEqual(len(gc_checks.RUN_CHAIN_TESTS), 3)
        source = (Path(__file__).resolve().parents[2] / "crates/mt-heap/src/shadow_tests.rs").read_text(
            encoding="utf-8")
        for name in gc_checks.RUN_CHAIN_TESTS:
            with self.subTest(name=name):
                self.assertIn(f"#[test]\nfn {name.split('::')[1]}()", source)

    def test_the_run_chains_tests_alone_must_all_have_run(self):
        # Slice WS-K84's re-review: an --exact filter that matches nothing runs no test and passes.
        none = ["running 0 tests", "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 228 filtered out"]
        passed, what = gc_checks.heap_tests_verdict("only", "1,4", 0, none)
        self.assertFalse(passed)
        self.assertIn("0 passed", what)
        self.assertIn("the run chain's 3 tests must have passed", what)
        two = ["test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 226 filtered out"]
        self.assertFalse(gc_checks.heap_tests_verdict("only", "1,4", 0, two)[0])
        three = ["test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 225 filtered out"]
        self.assertTrue(gc_checks.heap_tests_verdict("only", "1,4", 0, three)[0])
        self.assertFalse(gc_checks.heap_tests_verdict("only", "1,4", 101, three)[0])
        # The other parts as before: a status of 0, every binary ok, one at least.
        self.assertTrue(gc_checks.heap_tests_verdict("skip", "1,4", 0, none)[0])
        self.assertTrue(gc_checks.heap_tests_verdict(None, "1,4", 0, three)[0])
        self.assertFalse(gc_checks.heap_tests_verdict(None, "1,4", 0, [])[0])
        self.assertFalse(gc_checks.heap_tests_verdict(
            None, "1,4", 0, ["test result: FAILED. 2 passed; 1 failed; 0 ignored"])[0])

    def test_the_threads_described(self):
        self.assertEqual(gc_checks.describe_threads([15, 15, 14, 1]), "15 threads for 2, 14 for 1, 1 for 1")
        self.assertEqual(gc_checks.describe_threads([1, 1]), "1 thread for 2")
        self.assertEqual(gc_checks.describe_threads([]), "no collection")


class SuiteSelectionTests(unittest.TestCase):
    def corpus(self, root: Path) -> Path:
        files = {
            "Pkg-Tests/BaseCase.class.st": "Class {\n\t#name : #BaseCase,\n\t#superclass : #TestCase,\n"
                                           "\t#category : 'Pkg-Tests'\n}\n",
            "Pkg-Tests/ATest.class.st": "\"A comment.\"\nClass {\n\t#name : #ATest,\n\t#superclass : #BaseCase,\n"
                                        "\t#category : #'Pkg-Tests'\n}\n",
            "Pkg-Tests/Clock.class.st": "Class {\n\t#name : #ClockTest,\n\t#superclass : #TestCase,\n"
                                        "\t#category : 'Pkg-Tests'\n}\n\n"
                                        "{ #category : #tests }\nClockTest >> testFast [\n\t^ 1\n]\n\n"
                                        "{ #category : #tests }\nClockTest >> testTimed [\n\t^ 2\n]\n\n"
                                        "{ #category : #tests }\nClockTest >> testTimedTwice [\n\t^ 3\n]\n\n"
                                        "{ #category : #helpers }\nClockTest >> helper [\n\t^ 4\n]\n",
            "Pkg/Thing.class.st": "Class {\n\t#name : #Thing,\n\t#superclass : #Object,\n\t#category : 'Pkg'\n}\n",
        }
        for name, text in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text, encoding="utf-8")
        return root

    def test_every_test_class_less_the_excluded(self):
        with tempfile.TemporaryDirectory() as tmp:
            corpus = self.corpus(Path(tmp))
            self.assertEqual(gc_checks.suite_classes(corpus), ["Pkg-Tests.ATest", "Pkg-Tests.BaseCase",
                                                               "Pkg-Tests.ClockTest"])
            self.assertEqual(gc_checks.suite_filters(corpus, ["Pkg-Tests.ClockTest"]),
                             ["--filter", "Pkg-Tests.ATest>>", "--filter", "Pkg-Tests.BaseCase>>"])
            with self.assertRaises(gc_checks.InputError):
                gc_checks.suite_filters(corpus, ["Pkg-Tests.Gone"])

    def test_a_test_left_out_of_its_class(self):
        with tempfile.TemporaryDirectory() as tmp:
            corpus = self.corpus(Path(tmp))
            # The class's other tests by name; a selector that begins the excluded one would select
            # it too, so testTimed cannot stay while testTimedTwice goes.
            self.assertEqual(gc_checks.suite_filters(corpus, ["Pkg-Tests.ClockTest>>testTimed"]),
                             ["--filter", "Pkg-Tests.ATest>>", "--filter", "Pkg-Tests.BaseCase>>",
                              "--filter", "Pkg-Tests.ClockTest>>testFast",
                              "--filter", "Pkg-Tests.ClockTest>>testTimedTwice"])
            with self.assertRaises(gc_checks.InputError) as clash:
                gc_checks.suite_filters(corpus, ["Pkg-Tests.ClockTest>>testTimedTwice"])
            self.assertIn("would select the excluded", str(clash.exception))
            with self.assertRaises(gc_checks.InputError):
                gc_checks.suite_filters(corpus, ["Pkg-Tests.ClockTest>>testGone"])
            with self.assertRaises(gc_checks.InputError) as inherited:
                gc_checks.suite_filters(corpus, ["Pkg-Tests.ATest>>testX"])
            self.assertIn("not a direct TestCase subclass", str(inherited.exception))

    def test_the_repositorys_corpus_and_the_gates_exclusions(self):
        # Step 1d's exclusions (scripts/release-gate.sh's gc_aligned_excluded) name tests of the
        # corpus, and the suite keeps the weak objects' and ephemerons' tests. Since slice WS-K26
        # the sixth, the run-time settings' test, whose allocation depends on the run's settings;
        # its class's other tests stay, the compaction's among them. Since 0.5.0's gate the seventh,
        # Mcp-Server.McpEndpointTest, whose helpers serve the endpoint by the monotonic clock; since
        # slice WS-FC2b the eighth, Mcp-Server.McpHttpTest, whose allocations depend on wall time;
        # since 0.8.1's gate the ninth, RandomTest's entropy test (Random new), whose do too; since
        # 0.10.0's rehearsal the tenth, the example of a rule that draws from the entropy; since 0.11's
        # the classes whose connections may have to wait and whose handshakes draw random keys.
        text = (REPO / "scripts" / "release-gate.sh").read_text(encoding="utf-8")
        block = re.search(r"^gc_aligned_excluded=\((.*?)\)$", text, re.MULTILINE | re.DOTALL).group(1)
        excluded = [word for word in shlex.split(block, comments=True) if word != "--exclude"]
        self.assertEqual(len(excluded), 12, excluded)
        filters = gc_checks.suite_filters(REPO / "corpus", excluded)
        inspector = "Kernel-Tests.InspectorPrimitivesTest>>"
        for kept in ("Kernel-Tests.EphemeronTest>>", "Kernel-Tests.WeakIdentitySetTest>>",
                     "Conformance-Actors.ActorCompositionTest>>", "Web-Server.NetSocketTest>>",
                     "Web-Server.SystemTrustTest>>",
                     inspector + "testCollectGarbageCompactingCompactsAndCompactionsReportIt",
                     inspector + "testHeapReportsTheCeilingTheThresholdTheTouchedWordsAndTheSettingsInForce"):
            self.assertIn(kept, filters)
        self.assertFalse([f for f in filters if "HttpServerTest" in f or "ToolSessionTest" in f
                          or "testTheCollectorSettingsChangeAtRunTime" in f
                          or "McpEndpointTest" in f or "McpHttpTest" in f
                          or "testNewDrawsFromTheSystemsEntropy" in f
                          or "Example55RuleWithAnEffect" in f
                          or "NetConnectTest" in f or "NetSecureTest" in f])


def finished(name: str, tmp: Path, text: str, status: int = 0, results: list | None = None) -> gc_checks.Run:
    run = gc_checks.Run(name, [], {}, tmp / f"{name.replace(' ', '-')}.gclog", tmp / f"{name}.out")
    run.log.write_text(text, encoding="utf-8")
    if results is not None:
        run.results = tmp / f"{name.replace(' ', '-')}.json"
        run.results.write_text(json.dumps({"results": results}), encoding="utf-8")
    run.status = status
    run.count_line = "3 tests: 3 passed, 0 failed, 0 errors, 0 skipped (1 s, seed 1)"
    return run


class AlignedTests(unittest.TestCase):
    ORACLE = gc_log(record(0, used=1000, top=600), record(1, used=1600, copied=550, top=700, weak=2))

    def runs(self, tmp: Path, *counts: tuple[str, str, int]) -> list[gc_checks.Run]:
        return [finished("suite-oracle-a", tmp, self.ORACLE), finished("suite-oracle-b", tmp, self.ORACLE),
                *(finished(name, tmp, text, status) for name, text, status in counts)]

    def compare(self, runs) -> tuple[list[str], str]:
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            problems = gc_checks.compare_aligned("suite", runs)
        return problems, out.getvalue()

    def test_every_count_equal_to_the_oracle(self):
        with tempfile.TemporaryDirectory() as tmp:
            # The first collection's carved words start at the load's top: left out.
            first_differs = gc_log(record(0, used=1200, top=800, threads=4),
                                   record(1, used=1800, copied=550, top=900, weak=2, threads=4))
            problems, out = self.compare(self.runs(Path(tmp), ("suite-threads-4", first_differs, 0)))
        self.assertEqual(problems, [])
        self.assertIn("repeats all 2 collections", out)
        self.assertIn("suite-threads-4: equal to the oracle over 2 collections (1050 words copied) of its 2, "
                      "copied by 4 threads for 2", out)

    def test_a_difference_a_count_and_a_failed_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            weak = gc_log(record(0, top=600), record(1, used=1600, copied=550, top=700, weak=1))
            more = gc_log(record(0, top=600), record(1, used=1600, copied=550, top=700, weak=2), record(2))
            problems, out = self.compare(self.runs(Path(tmp), ("suite-threads-4", weak, 0),
                                                   ("suite-threads-8", more, 0), ("suite-threads-15", self.ORACLE, 1)))
        self.assertEqual(len(problems), 3, problems)
        self.assertIn("suite-threads-15 ended with exit status 1", problems[0])
        self.assertIn("suite-threads-4: collection 1 of 2 is ('requested', 1000, 550, 1, 0, 0)", problems[1])
        self.assertIn("suite-threads-8: collection 2 of 3 is", problems[2])
        self.assertIn("suite-threads-4: DIFFERS", out)

    def test_an_oracle_that_does_not_repeat_itself(self):
        with tempfile.TemporaryDirectory() as tmp:
            runs = self.runs(Path(tmp), ("suite-threads-1", self.ORACLE, 0))
            runs[1].log.write_text(gc_log(record(0, top=600), record(1, used=1600, copied=551, top=700)),
                                   encoding="utf-8")
            problems, out = self.compare(runs)
        self.assertEqual(len(problems), 1)
        self.assertIn("the oracle does not repeat itself (collection 1)", problems[0])
        self.assertIn("repeats its first 1 of 2 and 2 collections", out)

    def test_compactions_equal_to_the_oracle_and_a_collection_that_copied(self):
        # ADR-034 E.4 (slice WS-RC1): under --gc-compact always a count's collections are the
        # oracle's copies' — their carved words, live words and counts —, each with its top at its
        # live words; one whose top lies past them copied.
        with tempfile.TemporaryDirectory() as tmp:
            compacted = gc_log(record(0, used=1200, top=500), record(1, used=1500, copied=550, top=550, weak=2))
            copied = gc_log(record(0, used=1200, top=500), record(1, used=1500, copied=550, top=551, weak=2))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                problems = gc_checks.compare_aligned(
                    "suite", self.runs(Path(tmp), ("suite-threads-4", compacted, 0),
                                       ("suite-threads-8", copied, 0)), compact=True)
        self.assertIn("suite-threads-4: equal to the oracle over 2 collections (1050 live words) of its 2, "
                      "2 of them compacted", out.getvalue())
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("suite-threads-8: 1 of its 2 collections copied under --gc-compact always", problems[0])

    def test_a_missing_log_and_no_collection(self):
        with tempfile.TemporaryDirectory() as tmp:
            runs = self.runs(Path(tmp), ("suite-threads-1", self.ORACLE, 0))
            runs[2].log.unlink()
            problems, _ = self.compare(runs)
            self.assertIn("no gc-log from suite-threads-1", problems[-1])
            empty = gc_log()
            runs = [finished("suite-oracle-a", Path(tmp), empty), finished("suite-oracle-b", Path(tmp), empty)]
            problems, _ = self.compare(runs)
            self.assertEqual(problems, ["suite: no collection fell: nothing to compare"])


class DeterminismTests(unittest.TestCase):
    RESULTS = [{"test": "P.C>>testA", "status": "pass", "duration_ms": 1, "checkpoints": ["a", "b"]}]
    LOG = gc_log(record(0, used=1000, top=600), record(1, used=1600, copied=550, top=700))

    def group(self, tmp: Path, seed: int, **changed) -> list[gc_checks.Run]:
        runs = []
        for name, _ in gc_checks.DETERMINISM_RUNS:
            text, results = changed.get(name.replace("-", "_"), (self.LOG, self.RESULTS))
            runs.append(finished(f"seed {seed} {name}", tmp, text, results=results))
        return runs

    def test_seeds_alike_and_seeds_that_differ(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            other_log = gc_log(record(0, used=1000, top=600), record(1, used=1600, copied=551, top=700))
            other_results = [dict(self.RESULTS[0], checkpoints=["b", "a"], duration_ms=9)]
            same_results = [dict(self.RESULTS[0], duration_ms=7)]
            runs = (self.group(tmp, 1, count_up=(self.LOG, same_results))
                    + self.group(tmp, 2, threads=(other_log, self.RESULTS))
                    + self.group(tmp, 3, one_b=(self.LOG, other_results)))
            problems, found = gc_checks.compare_determinism(runs, 15)
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("seed 2 differs at 15 copy threads from one: collection 1 of 2 and 2", problems[0])
        self.assertIn("seed 3 does not repeat itself at one copy thread: its results differ at entry 0 (P.C>>testA)",
                      problems[1])
        tally = found["tally"]
        self.assertEqual((tally["seeds"], tally["one-b"], tally["threads"], tally["count-up"]), (3, 2, 2, 3))
        self.assertEqual((tally["collections"], tally["traces"]), (6, 3))

    def test_a_failed_run_is_a_problem(self):
        with tempfile.TemporaryDirectory() as tmp:
            runs = self.group(Path(tmp), 4)
            runs[2].status = 1
            problems, found = gc_checks.compare_determinism(runs, 15)
        self.assertEqual(len(problems), 1)
        self.assertIn("seed 4 threads ended with exit status 1", problems[0])
        self.assertEqual(found["tally"]["seeds"], 0)


# A stand-in manytalk: `test` writes a results file (--coverage -o) and a gc-log whose collections
# depend on the seed, `verify` a fixpoint line; MANYTALK_GC_THREADS=0 is the oracle; STANDIN_DIFFER
# makes the parallel copy at that count copy one word more.
STANDIN = textwrap.dedent('''\
    #!/usr/bin/env python3
    import json, os, sys
    args = sys.argv[1:]
    seed = int(args[args.index("--seed") + 1]) if "--seed" in args else 1
    threads = int(os.environ.get("MANYTALK_GC_THREADS", "8"))
    compact = os.environ.get("MANYTALK_GC_COMPACT") == "always" and os.environ.get("STANDIN_COPY") != str(threads)
    # STANDIN_DIFFER=N: the run at N threads copies a word more; STANDIN_DIFFER=copy: every run
    # that does not compact.
    differ = os.environ.get("STANDIN_DIFFER")
    extra = 1 if differ == str(threads) or (differ == "copy" and not compact) else 0
    log = os.environ.get("MANYTALK_GC_LOG")
    if log:
        with open(log, "a") as f:
            f.write("gc-log: command " + " ".join(args) + "\\n")
            f.write("gc-log: frozen " + os.environ.get("MANYTALK_GC_FROZEN_CODE", "unset") + "\\n")
            previous = None
            for n in range(3):
                copied = 500 + n + seed + (extra if n == 2 else 0)
                # A compaction's top is its live words; the words carved since are the same.
                top = copied if compact else 600 + 100 * n
                used = 1000 + seed if previous is None else previous + 500 + seed
                previous = top
                line = (f"gc-log: n={n} cause=requested pause_ns=1 used_words={used} "
                        f"copied_words={copied} to_top_words={top} "
                        f"threshold_after_words=2000 workers=1 weak_cleared=0 ephemerons_cleared=0 symbols_dropped=0 planned=1")
                if threads:
                    line += f" threads={threads}"
                f.write(line + "\\n")
    if "-o" in args:
        with open(args[args.index("-o") + 1], "w") as f:
            json.dump({"results": [{"test": "P.C>>testA", "status": "pass", "duration_ms": threads}]}, f)
    if args[0] == "verify":
        print("fixpoint: 3 methods, 2 blocks, 0 differences")
    else:
        print(f"1 tests: 1 passed, 0 failed, 0 errors, 0 skipped (0.1 s, seed {seed})")
''')


class CommandLineTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.manytalk = self.root / "manytalk"
        self.manytalk.write_text(STANDIN, encoding="utf-8", newline="\n")
        self.manytalk.chmod(self.manytalk.stat().st_mode | stat.S_IXUSR)
        (self.root / "corpus" / "P").mkdir(parents=True)
        (self.root / "corpus" / "P" / "C.class.st").write_text(
            "Class {\n\t#name : #C,\n\t#superclass : #TestCase,\n\t#category : 'P'\n}\n", encoding="utf-8")
        self.addCleanup(self.tmp.cleanup)

    def run_main(self, *argv: str, env: dict | None = None) -> tuple[int, str]:
        out = io.StringIO()
        saved = dict(os.environ)
        os.environ.update(env or {})
        try:
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
                status = gc_checks.main(list(argv))
        finally:
            os.environ.clear()
            os.environ.update(saved)
        return status, out.getvalue()

    def common(self, out: str) -> list[str]:
        return ["--manytalk", str(self.manytalk), "--image", str(self.root / "k.mtimage"), "--out",
                str(self.root / out)]

    def test_aligned_end_to_end(self):
        for program in ("suite", "fixpoint"):
            with self.subTest(program=program):
                status, out = self.run_main("aligned", *self.common("al"), "--counts", "1,4", "--program", program,
                                            "--corpus", str(self.root / "corpus"))
                self.assertEqual(status, 0, out)
                self.assertIn(f"gc_checks: passed: the aligned comparison of the {program} against the oracle "
                              f"at 1,4 copy threads (MANYTALK_GC_STRESS=10000)", out)
        status, out = self.run_main("aligned", *self.common("al"), "--counts", "1,4", "--program", "suite",
                                    "--corpus", str(self.root / "corpus"), env={"STANDIN_DIFFER": "4"})
        self.assertEqual(status, 1, out)
        self.assertIn("suite-threads-4: collection 2 of 3", out)
        status, _ = self.run_main("aligned", *self.common("al"), "--counts", "1", "--program", "suite",
                                  "--corpus", str(self.root / "corpus"), "--exclude", "P.Missing")
        self.assertEqual(status, 2)

    def test_aligned_under_always_end_to_end(self):
        # ADR-034 E.4: the counts' runs compact (MANYTALK_GC_COMPACT=always), the oracle copies.
        status, out = self.run_main("aligned", *self.common("alc"), "--counts", "1,4", "--program", "suite",
                                    "--corpus", str(self.root / "corpus"), "--gc-compact", "always")
        self.assertEqual(status, 0, out)
        self.assertIn("suite-threads-4: equal to the oracle over 3 collections", out)
        self.assertIn("3 of them compacted", out)
        self.assertIn("(MANYTALK_GC_STRESS=10000, --gc-compact always)", out)
        status, out = self.run_main("aligned", *self.common("alc"), "--counts", "1,4", "--program", "suite",
                                    "--corpus", str(self.root / "corpus"), "--gc-compact", "always",
                                    env={"STANDIN_COPY": "4"})
        self.assertEqual(status, 1, out)
        self.assertIn("suite-threads-4: 3 of its 3 collections copied under --gc-compact always", out)
        # E.4's determinism under always, flag off: a fifth run copies at one thread, its collection
        # points the compactions' (the stand-in's carved and live words do not depend on the method).
        status, out = self.run_main("determinism", *self.common("detc"), "--threads", "15", "--seeds", "1..2",
                                    "--heap-fixed", "16M", "--gc-compact", "always", "--", "--filter", "P.C")
        self.assertEqual(status, 0, out)
        self.assertIn("under --heap-fixed 16M, --gc-compact always: 2 ran, 2 repeated at one copy thread, 2 alike "
                      "at 15 threads, 2 alike under the count-up, 2 alike to the copy", out)
        status, out = self.run_main("determinism", *self.common("detc"), "--threads", "15", "--seeds", "1..2",
                                    "--gc-compact", "always", "--", "--filter", "P.C", env={"STANDIN_DIFFER": "copy"})
        self.assertEqual(status, 1, out)
        self.assertIn("seed 1 differs between the copy at one thread and the compaction", out)
        # Under a Level 0 form no copy run: a copy's layout reaches Level 0's decisions.
        status, out = self.run_main("determinism", *self.common("detl"), "--threads", "15", "--seeds", "1..2",
                                    "--gc-compact", "always", "--level0", "broad", "--", "--filter", "P.C")
        self.assertEqual(status, 0, out)
        self.assertIn("--gc-compact always, --level0=broad: 2 ran", out)
        self.assertNotIn("alike to the copy", out)

    def frozen_settings(self, out: str) -> set[str]:
        """The frozen region's settings the stand-in's runs under ``out`` saw."""
        return {line.split()[-1] for log in (self.root / out).glob("*.gclog")
                for line in log.read_text(encoding="utf-8").splitlines() if line.startswith("gc-log: frozen ")}

    def test_the_frozen_regions_setting_is_stated_on_every_run_or_none(self):
        # ADR-033 H.3 (slice WS-FC4): --gc-frozen-code reaches every run, the oracle's among them;
        # without it no run inherits the environment's variable (the binary's default decides).
        status, out = self.run_main("aligned", *self.common("alf"), "--counts", "1,4", "--program", "fixpoint",
                                    "--corpus", str(self.root / "corpus"), "--gc-frozen-code", "on",
                                    env={"MANYTALK_GC_FROZEN_CODE": "off"})
        self.assertEqual(status, 0, out)
        self.assertEqual(self.frozen_settings("alf"), {"on"})
        self.assertEqual(len(list((self.root / "alf").glob("*.gclog"))), 4, "the oracle's two runs and the counts'")
        self.assertIn("(MANYTALK_GC_STRESS=10000, --gc-frozen-code on)", out)
        status, out = self.run_main("aligned", *self.common("aln"), "--counts", "1", "--program", "fixpoint",
                                    "--corpus", str(self.root / "corpus"), env={"MANYTALK_GC_FROZEN_CODE": "on"})
        self.assertEqual(status, 0, out)
        self.assertEqual(self.frozen_settings("aln"), {"unset"})
        status, out = self.run_main("determinism", *self.common("detf"), "--threads", "15", "--seeds", "1..2",
                                    "--stress", "1000", "--gc-compact", "always", "--gc-frozen-code", "off", "--",
                                    "--filter", "P.C")
        self.assertEqual(status, 0, out)
        self.assertEqual(self.frozen_settings("detf"), {"off"})
        self.assertEqual(len(list((self.root / "detf").glob("*.gclog"))), 10, "five runs of each seed")
        self.assertIn("--gc-compact always, --gc-frozen-code off: 2 ran", out)
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            gc_checks.main(["aligned", *self.common("al"), "--counts", "1", "--program", "suite",
                            "--gc-frozen-code", "yes"])

    def test_determinism_end_to_end(self):
        status, out = self.run_main("determinism", *self.common("det"), "--threads", "15", "--seeds", "1..3",
                                    "--stress", "1000", "--jobs", "4", "--", "--filter", "P.C", "--filter", "Q")
        self.assertEqual(status, 0, out)
        self.assertIn("seeds 1..3 under the heap rule, MANYTALK_GC_STRESS=1000: 3 ran, 3 repeated at one copy "
                      "thread, 3 alike at 15 threads, 3 alike under the count-up; 9 collections", out)
        self.assertIn("copied at 15 threads by 15 threads for 9; under the count-up by 8 threads for 9", out)
        status, out = self.run_main("determinism", *self.common("det"), "--threads", "15", "--seeds", "1..2",
                                    "--heap-fixed", "16M", "--", "--filter", "P.C", env={"STANDIN_DIFFER": "15"})
        self.assertEqual(status, 1, out)
        self.assertIn("seed 1 differs at 15 copy threads from one: collection 2", out)
        self.assertIn("FAILED: C.3's determinism test over seeds 1..2 under --heap-fixed 16M: 2 problem(s)", out)
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertEqual(gc_checks.main(["determinism", *self.common("det"), "--threads", "2"]), 2)
        self.assertIn("needs its selection", err.getvalue())

    def test_the_tools_command_line_parses(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            gc_checks.main(["determinism", *self.common("det"), "--threads", "2", "--stress", "1",
                            "--heap-fixed", "16M", "--", "x"])
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            gc_checks.main(["aligned", *self.common("al"), "--counts", "1", "--program", "other"])


if __name__ == "__main__":
    unittest.main()
