#!/usr/bin/env python3
"""Restricted Level 0's differential check across sessions (ADR-022 F.2-F.4, K.4; slice WS-D8.2).

The oracle of restricted Level 0 is the reference executor without the session flag (§21.4,
§34.2; ADR-022 A.2): every program's committed projection under ``--level0`` must refine it, so a
difference in what a program or a test can tell — a workload's digest, a test's outcome or its
failure's message — is a defect of Level 0 by definition, never of the oracle (F.2). This tool
compares the two at the level of sessions; ``Conformance-LevelZero.Level0WorkloadTest`` compares
them inside one process. Three commands::

    tools/level0_diff.py results --pair ORACLE[,ORACLE...] FLAGGED[,FLAGGED...] [--pair ...]
        [--traces] [--trace-tests FILE] [--require-passing TEXT]...
                     compare results files of manytalk test --coverage (the stage-7 gate's step 4,
                     scripts/stage7-gate.sh): every test of each pair's flagged files against the
                     worst outcome of its oracle files
    tools/level0_diff.py tests [--manytalk PATH] [--image PATH] [--filter TEXT]...
        [--seed N | --seeds A..B] [--workers N] [--timeout S] [--test-budget K] [--out DIR]
        [--traces] [--trace-tests FILE] [--require-passing TEXT]...
                     run a test selection under --reference (the oracle), --reference --level0 and
                     --parallel --level0, each with --coverage into DIR, and compare them
    tools/level0_diff.py workloads [--manytalk PATH] [--image PATH] [--seeds A..B]
        [--workers N]... [--expression TEMPLATE] [--timeout S] [--form restricted|broad]... [--jobs N]
                     evaluate a workload program per seed — (Level0Workload seed: N) digest by
                     default — with manytalk run under --reference without the flag (the oracle)
                     and with the flag under --reference and --parallel (each --workers count, 1
                     and the default by default), and compare the digests
    tools/level0_diff.py trace [LOG...] [--manytalk PATH] [--image PATH] [--seed N | --seeds A..B]
        [--filter TEXT]... [--out DIR] [--allow-vacuous]
                     broader Level 0's trace check (ADR-028 K.2; slice WS-D9.2): check the logs the
                     level0-trace binary wrote (MANYTALK_LEVEL0_TRACE), or — without LOG — run the
                     trace selection under that binary with --reference --level0=broad over the
                     seeds and check its log

Since slice WS-D9.2 (ADR-028 K.3) ``tests`` and ``workloads`` take ``--form restricted|broad``,
repeatable — the flag's forms the flagged runs use, ``--level0`` and ``--level0=broad``, each
against the same oracle; ``restricted`` alone by default, the stage-7 gate's comparison unchanged —
and ``results`` compares any pair, broad runs included (a test that runs only under
``--level0=broad`` skips in the oracle with "needs manytalk --level0=broad …", which does not
bind).

Since slice WS-J1c the same oracle judges the JIT (ADR-036 B.8: the reference executor stays the
interpreter and the oracle, so a difference under ``--jit on`` is the JIT's defect), the
differential ``scripts/check.sh`` runs::

    tools/level0_diff.py results --complete-pair ORACLE FLAGGED [--selected-pair ORACLE FLAGGED
        --selection TEXT...] [--jit-stats FILE]... [--jit-count FILE COUNT MIN]...
        [--jit-sum FILES COUNT MIN]...
                     as --pair, and the flagged files ran every test the oracle's did (a whole
                     suite against a whole suite), or every one the run's selection selects (the
                     soak's); --jit-stats names a MANYTALK_JIT_STATS file of a flagged run with the
                     JIT on, each of whose lines must count methods compiled and entries into
                     compiled code, so that a run that ran interpreted is no vacuous agreement, and
                     --jit-count asks a line for at least MIN of a count a setting moves (flushes,
                     exit_stress), so that a setting dropped or refused is none either, or since
                     slice WS-J3b3 of the entries into code compiled for attempts
                     (attempt_entries), so that a suite whose attempts ran interpreted is none;
                     since slice WS-K85 check.sh's exit stress runs in shards, its flagged side
                     their files (FLAGGED as A.json,B.json), and --jit-sum FILES COUNT MIN asks
                     the shards' lines summed for a count the suite moves somewhere, not in each
                     shard (attempt_entries)
    tools/level0_diff.py workloads --form jit ...
                     the workload under --workers N --jit on (each --workers count; 1 and the
                     default by default) against the oracle; no form under --reference, which
                     runs no compiled code (B.8), and no attempt asked of a flagged run, which
                     runs no Level 0 (D.4 (b)): instead each flagged run compiled and entered
                     compiled code; every run starts without JIT_SETTINGS
    tools/level0_diff.py rows [--manytalk PATH] [--image PATH] [--iterations N] [--row NAME]... [--jobs N]
                     ADR-036 E.5's rows — platform_costs' interp rows and WS-J0A's block row —
                     as untimed doits at N iterations (default 20 000) that check their result
                     as the timed ones do and answer their final state, Plain's whole state
                     (its Array, its maximum, its OrderedCollection) among them: each row under
                     --reference and under every configuration of JIT_ROW_CONFIGURATIONS (one
                     worker and the default, the exit stress, a 16K code budget, GC stress
                     without the frozen code region), every answer the oracle's, every flagged
                     run compiling and entering compiled code, each setting moving its count
                     (the exit stress's exits in every run, the budget's flushes over the rows),
                     and no setting reported ignored (`manytalk: MANYTALK_… ignored`). Since
                     slice WS-J3b3 five rows run inside an attempt (D.3's mode): `attempt-Plain`,
                     `attempt-loop` and `attempt-SmallInteger`, the rows' loops in WS-J0A's form
                     (temporaries, setup, loop, check and state inside one `Transaction atomic:`,
                     the objects allocated inside), `attempt-older` (Plain's loop storing into
                     objects and an outer temporary made before the attempt, which commits) and
                     `attempt-abort` (the same, the attempt aborted by an error caught outside
                     it, the doit answering the restored state); each of their flagged runs
                     must also enter code compiled for attempts (`attempt_entries` above 0)

The rules of a comparison (F.2, K.4):

- *Outcomes.* A test's status under the flag is its status in the oracle, and a failure's or a
  skip's message is the oracle's once the seed prefix (``[seed 7] ``) is dropped — the oracle runs
  one seed where a soak runs many. Two oracle skips do not bind: a test that runs only under the
  flag (``Level0Case >> requireLevelZero``: "needs manytalk --level0 …") and a test that needs the
  build's feature (``needs feature fault-injection``) may pass under the flag, and must not fail
  there. A flagged test the oracle's files never ran is reported: every flagged selection is
  compared with an oracle that ran it.
- *Traces* (``--traces``). For the single-process scripted tests — a script fixes the order of
  every arrival when one process makes them all, so Level 0 must leave that order alone, the
  attempts it interleaves being invisible to the program (F.2) — the pass trace the results file
  records (``checkpoints``: a failing entry's, and since WS-D8.2 a passing single-seed scripted
  test's) is compared flag on against off with the runtime-internal ``level0…`` names left out
  (ADR-022 L1.1's departure 10: every attempt's arrivals are recorded), and without the end of a turn
  that an actor had begun before the test. The tests are named in
  ``conformance/level0-trace-tests.toml``: the results file names no process and no role, so the
  list is how a test is recognised as single-process (F.2's explicit list). A trace is compared in
  a pair of single-seed runs of one executor and one seed; a listed test without a trace in such a
  pair is reported. A multi-process test's arrivals may reorder under the flag — the attempt entry
  shifts the seeded draws —, a legal difference (§21.5), which is why no other trace is compared.
- *Required passes* (``--require-passing TEXT``): every flagged test whose name contains TEXT
  passed — K.4's "every Level0WorkloadTest passing", whose digests are compared inside it —, but
  for a test the file's form does not run: skipped with "needs manytalk --level0 …" (since slice
  WS-D9.2 a broad leg under ``--level0``, ADR-028 N.1), it is not required there.
- *Workloads.* A workload's digest under the flag is the oracle's for the same seed, under every
  executor; the flagged runs attempted (accepted + dropped > 0) — under ``--level0=broad`` they
  opened segments too (ADR-028 K.3) —, so that the comparison is never vacuous, and the oracle
  considered no candidate at all (F.6: the flag off never does).
- *Traces of the projection* (``trace``; ADR-028 K.2). The level0-trace binary logs every access of
  the shared cells created during a command, in projection order under the reference executor —
  an ordinary access at its execution, a chain's read before its first buffered write too, every
  later read and write of a segment at its release, nothing of a recovered segment —, one line
  ``PID SEQ KIND LOCATION VALUE AT`` per event (``KIND`` ``init``, ``read``, ``write`` or ``final``;
  ``AT`` ``exec`` or ``release``; ``mt_interp::level0_trace``). The check: every read returns the
  latest earlier ``write`` or ``init`` of its location (a read of a location without an ``init``
  is an error, not "initial"); every process's sequence numbers increase through the log (program
  order, §23.7.2); no value is written twice to a location (the trace workloads write unique
  values, so a repeated write shows); a ``final`` value is its location's last write; and, unless
  ``--allow-vacuous``, some event was placed at a release. An ``init`` starts its location afresh
  (an identity hash a dead storage had may come back), and a ``# level0-trace:`` header starts a
  command afresh (its pids are its own).

Exit status: 0 when nothing disagrees, 1 on a disagreement (or a missing trace, a required test
that did not pass, a vacuous or failed run), 2 on invalid input. Every disagreement is printed as
``level0_diff: DISAGREEMENT …`` and the last line says ``level0_diff: differential check
passed: …`` or ``… FAILED: …``. Standard library only (Python 3.11+ for ``tomllib``).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from collections.abc import Iterator
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

import proctree

REPO = Path(__file__).resolve().parent.parent
TRACE_TESTS = REPO / "conformance" / "level0-trace-tests.toml"
# The skips of the oracle that do not bind (the module's docstring, "Outcomes").
LEVEL0_SKIP = "needs manytalk --level0"
FEATURE_SKIP = "needs feature fault-injection"
SEED_PREFIX = re.compile(r"^\[seed \d+\] ")
LEVEL0_CHECKPOINT = "level0"
SEVERITY = {"skipped": 0, "passed": 1, "failed": 2, "error": 3}
DEFAULT_WORKLOAD = "(Level0Workload seed: {seed}) digest"
# The program a workload's expression runs in (manytalk run --eval): the expression's digest, the
# candidates the session considered, the attempts it resolved (accepted + dropped) and since slice
# WS-D9.2 the segments it opened over it, RuntimeDiagnostics levelZero's fields 2, 4, 5 and 16
# (ADR-022 N.1, ADR-028 R.1), answered as one String, 'candidates attempted segments digest'.
WORKLOAD_PROGRAM = (
    "| before digest after candidates attempted segments | "
    "before := RuntimeDiagnostics levelZero. "
    "digest := [ {expression} ] value. "
    "after := RuntimeDiagnostics levelZero. "
    "candidates := (after at: 2) - (before at: 2). "
    "attempted := (after at: 4) + (after at: 5) - (before at: 4) - (before at: 5). "
    "segments := (after at: 16) - (before at: 16). "
    "candidates printString , ' ' , attempted printString , ' ' , segments printString , ' ' , "
    "(digest isString ifTrue: [ digest ] ifFalse: [ digest printString ])"
)
# The flag's forms (ADR-022 A.1, ADR-028 A.2) and the command-line flag of each.
FORMS = {"restricted": "--level0", "broad": "--level0=broad"}
# The trace selection (ADR-028 K.2, N.4 step 4): the tests whose runs the level0-trace binary's log
# is checked over — the prefix rows, Example 20 and the interfering workload's leg.
TRACE_SELECTION = (
    "Conformance-LevelZero.LevelZeroPrefixTest",
    "Examples-ProgrammingModel.Example20Level0SuffixRecovery",
    "Conformance-LevelZero.Level0WorkloadTest>>testTheInterferingWorkloadKeepsItsInvariants",
)
TRACE_ENV = "MANYTALK_LEVEL0_TRACE"
TRACE_HEADER = "# level0-trace: "
TRACE_KINDS = ("init", "read", "write", "final")
# The JIT's form (ADR-036 B.8, D.4 (b); slice WS-J1c): flagged runs under --jit on and the parallel
# executor alone, never under --reference; its counts (MANYTALK_JIT_STATS) prove that a run compiled
# methods and ran them (the counts `compiled` and `entries`, both above 0), and a setting it claims
# the counts it moves (the review of ee8c30a9, finding 1: a quantum run interpreted after compiling
# passed on `compiled` alone).
JIT_FLAGS = ["--jit", "on"]
JIT_STATS_ENV = "MANYTALK_JIT_STATS"
JIT_STATS_COUNT = re.compile(r"\b([a-z_]+)=(\d+)\b")
JIT_RAN = ("compiled", "entries")
# The binary's notice for a setting it reports and ignores (`manytalk: MANYTALK_JIT_CODE_BUDGET
# ignored: …`): a run that claims a setting it did not get fails.
IGNORED_SETTING = re.compile(r"^manytalk: (MANYTALK_[A-Z0-9_]+) ignored", re.MULTILINE)
# The settings a run inherits that would change what it compares: each run of the rows and the JIT's
# workloads starts without them and sets only its configuration's.
JIT_SETTINGS = ("MANYTALK_JIT", "MANYTALK_JIT_STRESS", "MANYTALK_JIT_CODE_BUDGET", JIT_STATS_ENV,
                "MANYTALK_JIT_CODE_LIMIT", "MANYTALK_JIT_CENSUS", "MANYTALK_GC_STRESS",
                "MANYTALK_GC_FROZEN_CODE", "MANYTALK_METHOD_CACHE_SETS")


def row_doit(temps: str, setup: str, n: str, body: str, check: str, state: str) -> str:
    """A row's loop as platform_costs' ``timed_loop`` writes it, untimed: its ``check`` signals an
    Error on a wrong result as the timed doit's does, and the doit answers ``state``, its final
    state, instead of the milliseconds."""
    return (f"| n {temps} | n := {n}. {setup} 1 to: n do: [ :i | {body} ]. "
            f"({check}) ifFalse: [ Error signal: 'level0_diff: a wrong result' ]. {state}")


# ADR-036 E.5's rows (slice WS-J1c): platform_costs' `interp` rows — their bodies, setups and checks
# verbatim from crates/mt-conformance/benches/platform_costs.rs, `Plain` tx_costs' loop
# (tools/tests/test_level0_diff.py compares the two) — and WS-J0A's `block` row, each answering its
# final state; `garbage` at a fortieth of the iterations, as the bench's 100 000 against 4 000 000.
# `{n}` is the iteration count. The timed doits check their results in part and `Plain`'s not at
# all (WS-J0C's review): here `Plain` checks its maximum, its OrderedCollection and every slot of
# its Array, and answers all three.
def attempt_doit(temps: str, setup: str, n: str, body: str, check: str, state: str) -> str:
    """A row's loop in WS-J0A's form inside an attempt (slice WS-J3b3; ADR-036 D.3): the body,
    its setup, its check and its final state inside one ``Transaction atomic:``, the row's
    temporaries the attempt's block's and its objects allocated inside, the doit answering what
    the attempt answers."""
    return (f"| n | n := {n}. Transaction atomic: [ | {temps} | {setup} 1 to: n do: [ :i | {body} ]. "
            f"({check}) ifFalse: [ Error signal: 'level0_diff: a wrong result' ]. {state} ]")


# The rows that run inside an attempt take their loops from these (slice WS-J3b3).
LOOP_ROW = ("var x", "x := 0.", "{n}", "x := i", "x = n", "{ n. x }")
SMALLINTEGER_ROW = ("var x", "x := 0.", "{n}", "x := x + i", "x = (n * (n + 1) // 2)", "{ n. x }")
PLAIN_ROW = ("a oc var m", "a := Array new: 100. oc := OrderedCollection new. m := 0.", "{n}",
             "a at: i \\\\ 100 + 1 put: i. m := m max: (a at: i \\\\ 100 + 1). oc addLast: i. "
             "oc size > 10 ifTrue: [ oc removeFirst ]",
             "(m = n and: [ oc asArray = ((n - 9) to: n) asArray ]) and: [ (1 to: 100) allSatisfy: "
             "[ :k | (a at: k) = (n - ((n - k + 1) \\\\ 100)) ] ]",
             "{ n. m. a. oc asArray }")
# `Plain`'s loop over objects made before the attempt: its stores into the OrderedCollection's
# instance variables and its outer temporary `m` (a Context older than the attempt) go through the
# store helper and the undo log (ADR-019 C.2, C.3); the attempt commits.
ATTEMPT_OLDER = (f"| n a oc var m r | n := {{n}}. {PLAIN_ROW[1]} r := Transaction atomic: [ "
                 f"1 to: n do: [ :i | {PLAIN_ROW[3]} ]. m ]. "
                 f"(r = n and: [ {PLAIN_ROW[4]} ]) ifFalse: [ Error signal: 'level0_diff: a wrong result' ]. "
                 f"{{ n. r. m. a. oc asArray }}")
# The same loop over objects made before the attempt, the OrderedCollection holding 1 to 10, the
# attempt then aborted by an error caught outside it: the doit answers the restored state — `m` 0,
# the Array's slots nil, the collection 1 to 10 — which an inline store without its undo entry
# would leave changed.
ATTEMPT_ABORT = (f"| n a oc var m r | n := {{n}}. {PLAIN_ROW[1]} 1 to: 10 do: [ :k | oc addLast: k ]. "
                 f"r := [ Transaction atomic: [ 1 to: n do: [ :i | {PLAIN_ROW[3]} ]. 1 / 0 ] ] "
                 "on: ZeroDivide do: [ :e | e return: #aborted ]. "
                 "((r = #aborted and: [ m = 0 ]) and: [ oc asArray = (1 to: 10) asArray and: [ a allSatisfy: "
                 "[ :x | x isNil ] ] ]) ifFalse: [ Error signal: 'level0_diff: a wrong result' ]. "
                 "{ n. r. m. a. oc asArray }")
JIT_ROWS = {
    "loop": row_doit(*LOOP_ROW),
    "send": row_doit("var x", "x := 0.", "{n}", "x := i yourself", "x = n", "{ n. x }"),
    "SmallInteger": row_doit(*SMALLINTEGER_ROW),
    "Float": row_doit("var f", "f := 0.0.", "{n}", "f := f + 1.5", "f = (n * 1.5)", "{ n. f }"),
    "object": row_doit("var x", "x := nil.", "{n}", "x := Message basicNew", "x class == Message",
                       "{ n. x class. x selector. x arguments }"),
    "Array": row_doit("var x", "x := nil.", "{n}", "x := Array new: 16", "x size = 16", "{ n. x }"),
    "garbage": row_doit("var x", "x := nil.", "{n} // 40", "x := Array new: 1000", "x size = 1000",
                        "{ n. x size. x first. x last }"),
    "Plain": row_doit(*PLAIN_ROW),
    "block": row_doit("b var x", "x := 0. b := [ :k | k ].", "{n}", "x := b value: i", "x = n", "{ n. x }"),
    # Slice WS-K90: the inlined nil test over an Array of objects and nils, platform_costs' row.
    "ifNotNil": row_doit("a var x",
                         "x := 0. a := Array new: 16. "
                         "1 to: 16 by: 2 do: [ :k | a at: k put: Message basicNew ].",
                         "{n}", "(a at: i \\\\ 16 + 1) ifNotNil: [ :e | x := x + 1 ]",
                         "x = (n // 2)", "{ n. x. (a collect: [ :e | e class ]) asArray }"),
    # ADR-036 D.3's mode (slice WS-J3b3): the loops inside one attempt, in WS-J0A's form.
    "attempt-Plain": attempt_doit(*PLAIN_ROW),
    "attempt-loop": attempt_doit(*LOOP_ROW),
    "attempt-SmallInteger": attempt_doit(*SMALLINTEGER_ROW),
    "attempt-older": ATTEMPT_OLDER,
    "attempt-abort": ATTEMPT_ABORT,
}
# The rows that run inside an attempt: each run with the JIT on must also enter `InAttempt` code
# (MANYTALK_JIT_STATS' `attempt_entries` above 0), so that an attempt run interpreted — the mode
# refused, the arm of `run_for` lost — is no vacuous agreement (slice WS-J3b3).
ATTEMPT_RAN = ("attempt_entries",)
# The flagged configurations of the rows: (name, options, environment, per run, per configuration),
# each against the oracle under --reference — one worker and the default count, then B.1's exit
# stress, A.4's flush under the smallest code budget, and B.2's collections moving methods (the
# frozen code region off) under GC stress, each on one worker. Beside JIT_RAN, "per run" names what
# each run's line must show — a count above 0, or (NUM, DEN, MIN) a count at least MIN times
# another: the exit stress exits at nearly every entry (0.9999 of them in the rows), so its exits
# are at least 0.9 of the entries — and "per configuration" the counts the configuration's runs
# together must have above 0: under `16K` only the rows with sends flush (`loop` and `SmallInteger`
# compile too little), and GC stress forces collections only in the rows that allocate
# (`gc_stress`, the collections it forced; slice WS-J1c, the reviews of ee8c30a9 and ae6551b6).
STRESS_REACH = ("exit_stress", "entries", 0.9)
JIT_ROW_CONFIGURATIONS = (
    ("--workers 1 --jit on", ["--workers", "1"] + JIT_FLAGS, {}, (), ()),
    ("--parallel --jit on", ["--parallel"] + JIT_FLAGS, {}, (), ()),
    ("--workers 1 --jit on, MANYTALK_JIT_STRESS=exit", ["--workers", "1"] + JIT_FLAGS,
     {"MANYTALK_JIT_STRESS": "exit"}, ("exit_stress", STRESS_REACH), ()),
    ("--workers 1 --jit on, MANYTALK_JIT_CODE_BUDGET=16K", ["--workers", "1"] + JIT_FLAGS,
     {"MANYTALK_JIT_CODE_BUDGET": "16K"}, (), ("flushes",)),
    ("--workers 1 --jit on --gc-frozen-code off, MANYTALK_GC_STRESS=1000",
     ["--workers", "1"] + JIT_FLAGS + ["--gc-frozen-code", "off"], {"MANYTALK_GC_STRESS": "1000"}, (),
     ("gc_stress",)),
)


class InputError(Exception):
    """An unreadable or invalid input: exit status 2."""


@dataclass
class Entry:
    """A test's worst outcome over one or more results files."""

    test: str
    status: str
    message: str
    seeds_run: int | None
    checkpoints: list[str] | None
    source: str


@dataclass
class Results:
    """The entries of one or more results files, each test's worst outcome kept."""

    paths: list[Path]
    runs: list[dict]
    entries: dict[str, Entry] = field(default_factory=dict)

    def label(self) -> str:
        return ", ".join(display(p) for p in self.paths)

    def single_seed(self) -> tuple[str, int] | None:
        """``(mode, seed)`` when every file is a single-seed run of one executor and one seed."""
        keys = {(run.get("mode"), run.get("seed")) for run in self.runs if "seeds" not in run}
        if len(keys) == 1 and len(self.runs) == sum(1 for run in self.runs if "seeds" not in run):
            mode, seed = keys.pop()
            if isinstance(seed, int):
                return mode, seed
        return None


@dataclass
class Report:
    """What a comparison found: the disagreements, and what it compared."""

    problems: list[str] = field(default_factory=list)
    tests: int = 0
    traces: int = 0
    workloads: int = 0
    notes: list[str] = field(default_factory=list)

    def disagree(self, text: str) -> None:
        self.problems.append(text)
        print(f"level0_diff: DISAGREEMENT {text}")

    def merge(self, other: "Report") -> None:
        self.problems += other.problems
        self.tests += other.tests
        self.traces += other.traces
        self.workloads += other.workloads
        self.notes += other.notes


def display(path: Path) -> str:
    try:
        return str(path.resolve().relative_to(REPO))
    except ValueError:
        return str(path)


def load_results(paths: list[Path]) -> Results:
    """The worst outcome of every test over ``paths``, results files of ``manytalk test
    --coverage`` (``docs/maintain/conformance.md``, "Results schema"); at equal severity the entry that ran
    the most seeds wins, and a trace is kept from the entry chosen."""
    results = Results(paths=list(paths), runs=[])
    for path in paths:
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise InputError(f"{path}: {exc}") from exc
        if not isinstance(data, dict) or not isinstance(data.get("results"), list):
            raise InputError(f"{path}: not a results file (an object with 'run' and 'results')")
        if data.get("version", 1) != 1:
            raise InputError(f"{path}: unsupported schema version {data.get('version')!r}")
        run = data.get("run") if isinstance(data.get("run"), dict) else {}
        results.runs.append(run)
        for i, raw in enumerate(data["results"]):
            if not isinstance(raw, dict) or not isinstance(raw.get("test"), str) \
                    or raw.get("status") not in SEVERITY:
                raise InputError(f"{path}: results[{i}] has no test name or a status outside "
                                 f"{', '.join(SEVERITY)}")
            checkpoints = raw.get("checkpoints")
            entry = Entry(raw["test"], raw["status"], raw.get("message") or "", raw.get("seeds_run"),
                          checkpoints if isinstance(checkpoints, list) else None, display(path))
            current = results.entries.get(entry.test)
            if current is None or SEVERITY[entry.status] > SEVERITY[current.status] or (
                    SEVERITY[entry.status] == SEVERITY[current.status]
                    and (entry.seeds_run or 0) > (current.seeds_run or 0)):
                results.entries[entry.test] = entry
    return results


def without_seed(message: str) -> str:
    """A message without its seed prefix, ``[seed 7] `` (manytalk test's, for a failure)."""
    return SEED_PREFIX.sub("", message, count=1)


def outcome(entry: Entry) -> str:
    return entry.status + (f": {without_seed(entry.message)}" if entry.message else "")


def compare_outcomes(oracle: Results, flagged: Results) -> Report:
    """Every flagged test against the oracle's worst outcome (the module's "Outcomes")."""
    report = Report()
    for test, entry in sorted(flagged.entries.items()):
        report.tests += 1
        reference = oracle.entries.get(test)
        if reference is None:
            report.disagree(f"{test}: ran under the flag ({entry.source}) but in none of the oracle's "
                            f"files ({oracle.label()})")
            continue
        unbound = reference.status == "skipped" and (
            reference.message.startswith(LEVEL0_SKIP) or reference.message.startswith(FEATURE_SKIP))
        if unbound:
            if entry.status in ("failed", "error"):
                report.disagree(f"{test}: the oracle skips it ({reference.message}), and under the flag "
                                f"it {outcome(entry)} ({entry.source})")
            continue
        if entry.status != reference.status or without_seed(entry.message) != without_seed(reference.message):
            report.disagree(f"{test}: the oracle {outcome(reference)} ({reference.source}), under the flag "
                            f"{outcome(entry)} ({entry.source})")
    return report


def load_trace_tests(path: Path) -> list[str]:
    """The traced tests of ``conformance/level0-trace-tests.toml``, the scripted tests whose
    scripts fix every arrival: one ``[[group]]`` per reason, each with its ``reason`` and its
    ``tests`` (``Package.Class>>selector``), a test listed once."""
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise InputError(f"{path}: {exc}") from exc
    names = []
    for i, group in enumerate(data.get("group", [])):
        if not isinstance(group, dict) or not isinstance(group.get("reason"), str) or not group["reason"].strip():
            raise InputError(f"{path}: group[{i}] needs a reason")
        tests = group.get("tests")
        if not isinstance(tests, list) or not tests or not all(isinstance(t, str) and ">>" in t for t in tests):
            raise InputError(f"{path}: group[{i}] needs tests, names Package.Class>>selector")
        names += tests
    if len(set(names)) != len(names):
        raise InputError(f"{path}: a test is listed twice")
    return names


def program_trace(checkpoints: list[str]) -> list[str]:
    """A pass trace with the runtime-internal ``level0…`` names left out (ADR-022 N.2), and the end of an
    actor's turn that had begun before the test: a turn that the test before it left behind, which ends
    wherever the scheduler puts it."""
    trace, begun = [], 0
    for name in checkpoints:
        if name.startswith(LEVEL0_CHECKPOINT):
            continue
        if name == "actorTurnEnded" and begun == 0:
            continue
        begun += (name == "actorTurnStarted") - (name == "actorTurnEnded")
        trace.append(name)
    return trace


def compare_traces(oracle: Results, flagged: Results, tests: list[str]) -> Report:
    """The listed tests' pass traces flag on against off (the module's "Traces")."""
    report = Report()
    pair = oracle.single_seed(), flagged.single_seed()
    if pair[0] is None or pair[0] != pair[1]:
        report.notes.append(f"no traces compared between {oracle.label()} and {flagged.label()}: not "
                            f"single-seed runs of one executor and one seed")
        return report
    for test in tests:
        if test not in flagged.entries:
            continue
        before, after = oracle.entries.get(test), flagged.entries[test]
        if before is None or before.checkpoints is None or after.checkpoints is None:
            if after.status == "skipped" or (before is not None and before.status == "skipped"):
                continue
            report.disagree(f"{test}: no pass trace to compare in {oracle.label()} and {flagged.label()} "
                            f"(a listed single-process scripted test records one, conformance/"
                            f"level0-trace-tests.toml)")
            continue
        report.traces += 1
        a, b = program_trace(before.checkpoints), program_trace(after.checkpoints)
        if a != b:
            at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            report.disagree(f"{test}: its pass trace under the flag differs from the oracle's at position "
                            f"{at + 1} (the level0 names left out): oracle {' '.join(a[at:at + 4]) or '(end)'}, "
                            f"under the flag {' '.join(b[at:at + 4]) or '(end)'}")
    return report


def require_passing(flagged: list[Results], patterns: list[str]) -> Report:
    """Every test matching a pattern passed in every flagged file that ran it; a pattern that no
    flagged file matched is reported (a selection without the test is no disagreement). A test the
    file's form does not run — skipped with "needs manytalk --level0 …", as a broad leg skips
    under ``--level0`` (ADR-028 N.1's flag ``broad``; slice WS-D9.2) — is not required there."""
    report = Report()
    for pattern in patterns:
        matched = 0
        missed: dict[str, list[Entry]] = {}
        for results in flagged:
            for test, entry in sorted(results.entries.items()):
                if pattern not in test:
                    continue
                if entry.status == "skipped" and entry.message.startswith(LEVEL0_SKIP):
                    continue
                matched += 1
                if entry.status != "passed":
                    missed.setdefault(test, []).append(entry)
        # One disagreement per test, however many flagged files ran it.
        for test, entries in sorted(missed.items()):
            first = entries[0]
            others = f" and {len(entries) - 1} more file(s)" if len(entries) > 1 else ""
            report.disagree(f"{test}: required to pass under the flag, {outcome(first)} ({first.source}{others})")
        if matched == 0:
            report.disagree(f"no test matching {pattern!r} ran under the flag "
                            f"({', '.join(r.label() for r in flagged)})")
        else:
            print(f"level0_diff: {matched} flagged result(s) of tests matching {pattern!r} checked to pass")
    return report


def compare_pair(oracle: Results, flagged: Results, traces: list[str] | None) -> Report:
    report = compare_outcomes(oracle, flagged)
    if traces is not None:
        report.merge(compare_traces(oracle, flagged, traces))
    print(f"level0_diff: {flagged.label()} against the oracle {oracle.label()}: {report.tests} test(s)"
          + (f", {report.traces} trace(s)" if traces is not None else "")
          + (f", {len(report.problems)} disagreement(s)" if report.problems else ", every outcome the oracle's"))
    for note in report.notes:
        print(f"level0_diff: note: {note}")
    return report


def finish(report: Report) -> int:
    counts = f"{report.tests} test outcome(s), {report.traces} trace(s), {report.workloads} workload run(s)"
    if report.problems:
        print(f"level0_diff: differential check FAILED: {len(report.problems)} disagreement(s) over {counts}")
        return 1
    print(f"level0_diff: differential check passed: {counts} compared, none disagreeing with the oracle")
    return 0


def paths_of(text: str) -> list[Path]:
    paths = [Path(p) for p in text.split(",") if p]
    if not paths:
        raise InputError(f"{text!r} names no results file")
    return paths


def compare_completeness(oracle: Results, flagged: Results, selection: list[str] | None = None) -> Report:
    """``--complete-pair``: every test of the oracle's files ran in the flagged files, so that a
    whole-suite run that stopped early, or ran a part, is no agreement (slice WS-J1c); with
    ``selection`` (``--selected-pair``), every test of the oracle's whose name contains one of its
    texts, as ``manytalk test --filter`` selects (the review of ee8c30a9: the soak's selection)."""
    report = Report()
    expected = {t for t in oracle.entries if selection is None or any(text in t for text in selection)}
    if selection is not None and not expected:
        report.disagree(f"the selection {selection!r} names no test of the oracle ({oracle.label()})")
    missing = sorted(expected - set(flagged.entries))
    if missing:
        shown = ", ".join(missing[:5]) + (f" and {len(missing) - 5} more" if len(missing) > 5 else "")
        report.disagree(f"{len(missing)} test(s) of the oracle ({oracle.label()}) never ran in "
                        f"{flagged.label()}: {shown}")
    return report


def jit_counts(text: str) -> list[dict[str, int]]:
    """The counts of each ``jit-stats:`` line of a MANYTALK_JIT_STATS file, by name (``compiled``,
    ``entries``, ``flushes``, ``exit_stress`` …; docs/use/cli.md, "The JIT")."""
    return [{name: int(value) for name, value in JIT_STATS_COUNT.findall(line.rpartition(": ")[2])}
            for line in text.splitlines() if line.startswith("jit-stats:")]


def short(counts: list[int]) -> str:
    return ", ".join(f"{n:,}".replace(",", " ") for n in counts)


def check_jit_stats(paths: list[Path], minimums: list[tuple[Path, str, int]],
                    ratios: list[tuple[Path, str, str, float]] = (),
                    sums: list[tuple[list[Path], str, int]] = ()) -> Report:
    """``--jit-stats``: each file's every line counts methods compiled and entries into compiled
    code (JIT_RAN, both above 0), so that a run with the JIT on that ran interpreted — a flag lost,
    a system without executable memory, a quantum that compiled and then stepped the interpreter —
    agrees vacuously with no gate passing it; ``--jit-count FILE COUNT MIN``: each line of the file
    counts at least MIN of COUNT, the count a setting the run claims moves (``flushes`` for a code
    budget, ``exit_stress`` for the exit stress), so that a setting dropped or refused is no
    agreement either (slice WS-J1c; the review of ee8c30a9, finding 1)."""
    report = Report()
    wanted = [(path, name, 1) for path in paths for name in JIT_RAN] + list(minimums)
    read: dict[Path, list[dict[str, int]] | None] = {}
    for path, name, least in wanted:
        if path not in read:
            try:
                read[path] = jit_counts(path.read_text(encoding="utf-8"))
            except (OSError, UnicodeDecodeError) as exc:
                read[path] = None
                report.disagree(f"{display(path)}: no JIT counts to read ({exc}): did the run set {JIT_STATS_ENV}?")
                continue
            if not read[path]:
                report.disagree(f"{display(path)}: no jit-stats line: the run with the JIT on wrote no counts")
        lines = read[path]
        if not lines:
            continue
        counts = [line.get(name, 0) for line in lines]
        if min(counts) < least:
            report.disagree(f"{display(path)}: {name}={short(counts)}, under the {least} the run claims: "
                            + ("it ran no compiled code, so its agreement is vacuous (ADR-036 C.1: the JIT off, "
                               "the flag lost, or the interpreter stepping compiled methods)" if name in JIT_RAN
                               else "its attempts ran no compiled code, so its agreement says nothing of the "
                               "attempts' (ADR-036 D.3: an attempt run interpreted, the mode refused)"
                               if name in ATTEMPT_RAN
                               else "a setting it claims did not take effect (dropped, or refused and ignored)"))
        else:
            print(f"level0_diff: {display(path)}: {name}={short(counts)} (at least {least})")
    # ``--jit-ratio FILE NUM DEN MIN``: a setting's reach, NUM at least MIN times DEN on each line
    # (the exit stress's exits against the entries: the stress exits at nearly every entry point).
    for path, num, den, least in ratios:
        lines = read.get(path)
        if lines is None and path not in read:
            try:
                lines = read[path] = jit_counts(path.read_text(encoding="utf-8"))
            except (OSError, UnicodeDecodeError) as exc:
                read[path] = None
                report.disagree(f"{display(path)}: no JIT counts to read ({exc})")
                continue
        for line in lines or []:
            a, b = line.get(num, 0), line.get(den, 0)
            if a <= 0 or a < least * b:
                report.disagree(f"{display(path)}: {num}={a} under {least} x {den}={b}: the setting the run "
                                f"claims did not reach its {den}")
            else:
                print(f"level0_diff: {display(path)}: {num}/{den} = {a / b:.5f} (at least {least})")
    # ``--jit-sum FILES COUNT MIN`` (slice WS-K85): a whole suite run in shards, a process and a file
    # each, counts at least MIN of COUNT over every line of its files: a count the suite moves
    # somewhere, not in each shard (the attempts' entries, which only the transaction suites move).
    for group, name, least in sums:
        total, counted = 0, []
        for path in group:
            try:
                counts = [line.get(name, 0) for line in jit_counts(path.read_text(encoding="utf-8"))]
            except (OSError, UnicodeDecodeError) as exc:
                report.disagree(f"{display(path)}: no JIT counts to read ({exc})")
                continue
            total += sum(counts)
            counted += counts
        label = ", ".join(display(path) for path in group)
        if total < least:
            report.disagree(f"{label}: {name}={short(counted)}, summed {total}, under the {least} the run claims: "
                            + ("its attempts ran no compiled code, so its agreement says nothing of the attempts' "
                               "(ADR-036 D.3: an attempt run interpreted, the mode refused)" if name in ATTEMPT_RAN
                               else "a setting it claims did not take effect (dropped, or refused and ignored)"))
        else:
            print(f"level0_diff: {label}: {name}={short(counted)}, summed {total} (at least {least})")
    return report


def ignored_settings(stderr: str) -> list[str]:
    """The settings a run's standard error says the binary ignored (IGNORED_SETTING)."""
    return IGNORED_SETTING.findall(stderr)


def cmd_results(args: argparse.Namespace) -> int:
    traces = load_trace_tests(args.trace_tests) if args.traces else None
    report = Report()
    flagged_files = []
    pairs = ([(o, f, "pair") for o, f in args.pair or []] + [(o, f, "complete") for o, f in args.complete_pair or []]
             + [(o, f, "selected") for o, f in args.selected_pair or []])
    if not pairs:
        raise InputError("results needs --pair, --complete-pair or --selected-pair")
    if args.selected_pair and not args.selection:
        raise InputError("--selected-pair needs the run's selection: --selection TEXT, as its --filter")
    for oracle_text, flagged_text, kind in pairs:
        flagged = load_results(paths_of(flagged_text))
        flagged_files.append(flagged)
        oracle = load_results(paths_of(oracle_text))
        report.merge(compare_pair(oracle, flagged, traces))
        if kind != "pair":
            report.merge(compare_completeness(oracle, flagged, args.selection if kind == "selected" else None))
    report.merge(require_passing(flagged_files, args.require_passing))
    minimums = []
    for path, name, least in args.jit_count:
        if not re.fullmatch(r"[a-z_]+", name) or not least.isdigit() or int(least) < 1:
            raise InputError(f"--jit-count {path} {name} {least}: a count's name and a minimum of 1 or more")
        minimums.append((Path(path), name, int(least)))
    ratios = []
    for path, num, den, least in args.jit_ratio:
        try:
            value = float(least)
        except ValueError:
            value = -1.0
        if not (re.fullmatch(r"[a-z_]+", num) and re.fullmatch(r"[a-z_]+", den) and 0 < value <= 1):
            raise InputError(f"--jit-ratio {path} {num} {den} {least}: two counts' names and a ratio in (0, 1]")
        ratios.append((Path(path), num, den, value))
    sums = []
    for text, name, least in args.jit_sum:
        if not re.fullmatch(r"[a-z_]+", name) or not least.isdigit() or int(least) < 1:
            raise InputError(f"--jit-sum {text} {name} {least}: a count's name and a minimum of 1 or more")
        sums.append((paths_of(text), name, int(least)))
    report.merge(check_jit_stats([path for text in args.jit_stats for path in paths_of(text)], minimums, ratios,
                                 sums))
    return finish(report)


def run_command(argv: list[str], timeout: float, env: dict[str, str] | None = None) -> subprocess.CompletedProcess:
    """Run one manytalk command under a wall-clock limit; a timeout is an input problem. On Windows
    the program is resolved as ``tools/proctree.py`` resolves it — ``target/release/manytalk`` is
    ``manytalk.exe``, a ``#!`` stand-in runs under its interpreter (ADR-024 C.2, item 3)."""
    try:
        return subprocess.run(proctree.args(argv), capture_output=True, text=True, timeout=timeout, env=env)
    except subprocess.TimeoutExpired as exc:
        raise InputError(f"{' '.join(argv)}: no answer within {timeout:g} s") from exc
    except OSError as exc:
        raise InputError(f"{argv[0]}: {exc}") from exc


def in_pool(jobs: int, calls: list) -> Iterator:
    """The answers of ``calls``, in the calls' order, each as it is asked for (slice WS-K85; its
    review): at 1 job each call made then, one at a time, so that the caller reports each run's
    disagreements as it ends, as before ``--jobs``, and an interrupted gate keeps the ones found so
    far; at N, up to N calls at once from the first answer asked for, each answer handed over when
    it and the ones before it are in. A call's exception is raised in its turn, the calls not yet
    started cancelled; so are they when the caller stops asking."""
    if jobs <= 1:
        for call in calls:
            yield call()
        return
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = [pool.submit(call) for call in calls]
        try:
            for future in futures:
                yield future.result()
        finally:
            for future in futures:
                future.cancel()


def jobs_count(text: str) -> int:
    if not text.isdigit() or int(text) < 1:
        raise argparse.ArgumentTypeError(f"{text!r} is not a positive count")
    return int(text)


def seed_range(text: str) -> tuple[int, int]:
    match = re.fullmatch(r"(\d+)\.\.(\d+)", text)
    if match is None or int(match.group(1)) > int(match.group(2)):
        raise argparse.ArgumentTypeError(f"{text!r} is not a seed range A..B with A <= B")
    return int(match.group(1)), int(match.group(2))


def cmd_tests(args: argparse.Namespace) -> int:
    traces = load_trace_tests(args.trace_tests) if args.traces else None
    if traces is not None and args.seeds is not None:
        raise InputError("--traces compares the pass traces of single-seed runs: give --seed N, not --seeds")
    args.out.mkdir(parents=True, exist_ok=True)
    common = [str(args.manytalk), "test"] + (["--image", str(args.image)] if args.image else [])
    for text in args.filter:
        common += ["--filter", text]
    seeds = ["--seeds", f"{args.seeds[0]}..{args.seeds[1]}"] if args.seeds else ["--seed", str(args.seed)]
    budget = ["--test-budget", str(args.test_budget)] if args.test_budget is not None else []
    timeout = ["--timeout", str(args.timeout)] if args.timeout is not None else []
    workers = ["--workers", str(args.workers)] if args.workers else ["--parallel"]
    runs = {"oracle": ["--reference"] + seeds + timeout}
    for form in forms_of(args):
        flag, suffix = FORMS[form], RUN_SUFFIX[form]
        runs[f"reference-{suffix}"] = ["--reference", flag] + seeds + timeout
        runs[f"parallel-{suffix}"] = workers + [flag] + seeds + budget + timeout
    files = {}
    for name, flags in runs.items():
        path = args.out / f"{name}.json"
        path.unlink(missing_ok=True)
        done = run_command(common + flags + ["--coverage", "-o", str(path)], args.limit)
        counts = [line for line in done.stdout.splitlines() if re.match(r"^\d+ tests: ", line)]
        print(f"level0_diff: {name}: {counts[-1] if counts else 'no count line'} (exit {done.returncode})")
        if not path.exists():
            raise InputError(f"{name}: manytalk test wrote no results file ({done.stderr.strip()[:200]})")
        files[name] = path
    oracle = load_results([files["oracle"]])
    report = Report()
    flagged_files = []
    for name in files:
        if name == "oracle":
            continue
        flagged = load_results([files[name]])
        flagged_files.append(flagged)
        report.merge(compare_pair(oracle, flagged, traces if name.startswith("reference-") else None))
    report.merge(require_passing(flagged_files, args.require_passing))
    return finish(report)


def parse_workload_line(stdout: str) -> tuple[int, int, int, str] | None:
    """``(candidates, attempted, segments, digest)`` from manytalk run's printed String, or None."""
    lines = [line for line in stdout.splitlines() if line.strip()]
    if not lines:
        return None
    printed = lines[-1]
    if len(printed) < 2 or printed[0] != "'" or printed[-1] != "'":
        return None
    text = printed[1:-1].replace("''", "'")
    match = re.fullmatch(r"(-?\d+) (-?\d+) (-?\d+) (.*)", text, re.DOTALL)
    if match is None:
        return None
    return int(match.group(1)), int(match.group(2)), int(match.group(3)), match.group(4)


def run_with_jit_stats(argv: list[str], timeout: float, stats: Path,
                       settings: dict[str, str]) -> tuple[subprocess.CompletedProcess, dict[str, int]]:
    """Run one command without JIT_SETTINGS, with ``settings`` alone and the JIT's counts written to
    ``stats`` (emptied first), and answer it with its counts summed over the lines written (one per
    command)."""
    env = {name: value for name, value in os.environ.items() if name not in JIT_SETTINGS}
    env.update(settings)
    stats.write_text("", encoding="utf-8")
    env[JIT_STATS_ENV] = str(stats)
    done = run_command(argv, timeout, env)
    totals: dict[str, int] = {}
    try:
        for line in jit_counts(stats.read_text(encoding="utf-8")):
            for name, value in line.items():
                totals[name] = totals.get(name, 0) + value
    except (OSError, UnicodeDecodeError):
        pass
    return done, totals


def unproven(totals: dict[str, int], wanted: tuple) -> list[str]:
    """What ``totals`` does not show of ``wanted``: a name whose count is not above 0, or a
    ``(NUM, DEN, MIN)`` whose NUM is under MIN times DEN."""
    missing = []
    for want in wanted:
        if isinstance(want, tuple):
            num, den, least = want
            if totals.get(num, 0) < least * totals.get(den, 0) or totals.get(num, 0) <= 0:
                missing.append(f"{num}={totals.get(num, 0)} under {least} x {den}={totals.get(den, 0)}")
        elif totals.get(want, 0) <= 0:
            missing.append(want)
    return missing


def cmd_workloads(args: argparse.Namespace) -> int:
    if "{seed}" not in args.expression:
        raise InputError("--expression needs {seed}, where the seed goes")
    common = [str(args.manytalk), "run"] + (["--image", str(args.image)] if args.image else [])
    report = Report()
    workers = args.workers or [1, 0]
    forms = forms_of(args)
    scratch = tempfile.TemporaryDirectory(prefix="level0-diff-")
    seeds = range(args.seeds[0], args.seeds[1] + 1)
    configurations = {}
    for seed in seeds:
        # The JIT's form alone: its oracle starts without JIT_SETTINGS too, as every flagged run of it.
        configurations[seed] = [("oracle", ["--reference", "--seed", str(seed)],
                                 "oracle-jit" if forms == ["jit"] else None)]
        for form in forms:
            if form == "jit":
                # ADR-036 B.8, D.4 (b): never under --reference, never with Level 0.
                for count in workers:
                    flags = ["--workers", str(count)] if count else ["--parallel"]
                    configurations[seed].append((" ".join(flags + JIT_FLAGS), flags + JIT_FLAGS, form))
                continue
            flag = FORMS[form]
            configurations[seed].append((f"reference {flag}", ["--reference", flag, "--seed", str(seed)], form))
            for count in workers:
                flags = ["--workers", str(count)] if count else ["--parallel"]
                configurations[seed].append((f"{' '.join(flags)} {flag}", flags + [flag], form))

    def run_one(index: int, seed: int, flags: list[str], form: str | None):
        """One configuration's run (slice WS-K85: each with a stats file of its own, so that
        ``--jobs`` runs several at once)."""
        program = WORKLOAD_PROGRAM.replace("{expression}", args.expression.replace("{seed}", str(seed)))
        argv = common + flags + ["--eval", program]
        if form in ("jit", "oracle-jit"):
            return run_with_jit_stats(argv, args.timeout, Path(scratch.name) / f"jit-stats-{index}.txt", {})
        return run_command(argv, args.timeout), None

    calls = [(seed, flags, form) for seed in seeds for _, flags, form in configurations[seed]]
    done_runs = iter(in_pool(args.jobs, [lambda i=i, c=c: run_one(i, *c) for i, c in enumerate(calls)]))
    for seed in seeds:
        answers = {}
        for name, flags, form in configurations[seed]:
            done, totals = next(done_runs)
            if form in ("jit", "oracle-jit"):
                missing = unproven(totals, JIT_RAN) if form == "jit" else []
                if done.returncode == 0 and missing and not args.allow_vacuous:
                    report.disagree(f"workload seed {seed} under {name}: {', '.join(missing)} not above 0: it ran "
                                    f"no compiled code, so the comparison is vacuous (ADR-036 C.1: the JIT off, the "
                                    f"flag lost, or the interpreter stepping compiled methods)")
                for setting in ignored_settings(done.stderr):
                    report.disagree(f"workload seed {seed} under {name}: the binary ignored {setting}")
            parsed = parse_workload_line(done.stdout) if done.returncode == 0 else None
            if parsed is None:
                report.disagree(f"workload seed {seed} under {name}: no digest (exit {done.returncode}: "
                                f"{(done.stderr or done.stdout).strip()[:300]})")
                continue
            answers[name] = (form, parsed)
            report.workloads += 1
        if "oracle" not in answers:
            continue
        candidates, _, _, digest = answers["oracle"][1]
        if candidates != 0:
            report.disagree(f"workload seed {seed}: the oracle considered {candidates} candidate(s); the flag "
                            f"off considers none (ADR-022 F.6)")
        for name, (form, (_, attempted, segments, flagged)) in answers.items():
            if name == "oracle":
                continue
            if flagged != digest:
                at = next((i for i, (x, y) in enumerate(zip(digest, flagged)) if x != y),
                          min(len(digest), len(flagged)))
                report.disagree(f"workload seed {seed}: the digest under {name} differs from the oracle's at "
                                f"character {at + 1}: oracle {digest[at:at + 40]!r}, under the flag "
                                f"{flagged[at:at + 40]!r}")
            if form == "jit":
                # No Level 0 under the JIT's form (D.4 (b)): its non-vacuity is the JIT's counts, above.
                continue
            if attempted <= 0 and not args.allow_vacuous:
                report.disagree(f"workload seed {seed} under {name}: no attempt was accepted or dropped, so the "
                                f"comparison is vacuous (ADR-022 F.2)")
            elif form == "broad" and segments <= 0 and not args.allow_vacuous:
                report.disagree(f"workload seed {seed} under {name}: no segment was opened, so the comparison "
                                f"is vacuous for broader Level 0 (ADR-028 K.3)")
    scratch.cleanup()
    print(f"level0_diff: workloads {args.seeds[0]}..{args.seeds[1]} ({args.expression}): {report.workloads} "
          f"run(s), " + (f"{len(report.problems)} disagreement(s)" if report.problems else "every digest the oracle's"))
    return finish(report)


def cmd_rows(args: argparse.Namespace) -> int:
    """ADR-036 E.5's rows at ``--iterations``, each under --reference and every configuration of
    JIT_ROW_CONFIGURATIONS: the same answer, the final state, from every run (slice WS-J1c)."""
    unknown = [name for name in args.row if name not in JIT_ROWS]
    if unknown:
        raise InputError(f"no row {', '.join(unknown)}: the rows are {', '.join(JIT_ROWS)}")
    if args.iterations < 100:
        raise InputError("--iterations takes 100 or more: Plain's check reads every slot of its Array")
    common = [str(args.manytalk), "run"] + (["--image", str(args.image)] if args.image else [])
    report = Report()
    together: dict[str, dict[str, int]] = {}
    with tempfile.TemporaryDirectory(prefix="level0-diff-") as scratch:
        rows = args.row or list(JIT_ROWS)
        runs_of = {}
        for row in rows:
            ran = JIT_RAN + (ATTEMPT_RAN if row.startswith("attempt-") else ())
            runs_of[row] = [("oracle", ["--reference"], {}, False, ())] + [
                (n, f, e, True, ran + each) for n, f, e, each, _ in JIT_ROW_CONFIGURATIONS]
        calls = [(row, flags, settings) for row in rows for _, flags, settings, _, _ in runs_of[row]]
        # Each run with a stats file of its own (slice WS-K85), so that ``--jobs`` runs several at once.
        done_runs = iter(in_pool(args.jobs, [
            lambda i=i, row=row, flags=flags, settings=settings: run_with_jit_stats(
                common + flags + ["--eval", JIT_ROWS[row].replace("{n}", str(args.iterations))], args.timeout,
                Path(scratch) / f"jit-stats-{i}.txt", settings)
            for i, (row, flags, settings) in enumerate(calls)]))
        for row in rows:
            answers = {}
            runs = runs_of[row]
            for name, flags, settings, flagged, wanted in runs:
                done, totals = next(done_runs)
                for setting in ignored_settings(done.stderr):
                    report.disagree(f"row {row} under {name}: the binary ignored {setting}")
                lines = [line for line in done.stdout.splitlines() if line.strip()]
                if done.returncode != 0 or not lines:
                    report.disagree(f"row {row} under {name}: no answer (exit {done.returncode}: "
                                    f"{(done.stderr or done.stdout).strip()[:300]})")
                    continue
                missing = unproven(totals, wanted)
                if missing and not args.allow_vacuous:
                    report.disagree(f"row {row} under {name}: {', '.join(missing)} (each wanted above 0), so the run "
                                    f"is not what it claims (ADR-036 C.1: the JIT off, the flag lost, the "
                                    f"interpreter stepping compiled methods, an attempt run interpreted (D.3), "
                                    f"or a setting dropped)")
                for key, value in totals.items():
                    together.setdefault(name, {}).setdefault(key, 0)
                    together[name][key] += value
                answers[name] = lines[-1]
                report.workloads += flagged
            oracle = answers.get("oracle")
            if oracle is None:
                continue
            differing = 0
            for name, answer in answers.items():
                if name != "oracle" and answer != oracle:
                    differing += 1
                    at = next((i for i, (x, y) in enumerate(zip(oracle, answer)) if x != y),
                              min(len(oracle), len(answer)))
                    report.disagree(f"row {row}: the final state under {name} differs from the oracle's at "
                                    f"character {at + 1}: oracle {oracle[max(0, at - 20):at + 40]!r}, under the "
                                    f"flag {answer[max(0, at - 20):at + 40]!r}")
            if not differing and len(answers) == len(runs):
                print(f"level0_diff: row {row} at {args.iterations} iterations: {len(answers) - 1} configuration(s), "
                      f"every final state the oracle's ({oracle[:60]}{'…' if len(oracle) > 60 else ''})")
    # The counts a configuration's runs move together: under 16K only the rows with sends flush.
    for name, _, _, _, together_wanted in JIT_ROW_CONFIGURATIONS:
        for key in together_wanted:
            value = together.get(name, {}).get(key, 0)
            if value <= 0 and not args.allow_vacuous:
                report.disagree(f"the rows under {name}: {key}=0 over every row run, so the setting it claims did "
                                f"not take effect (dropped, or refused and ignored)")
            else:
                print(f"level0_diff: the rows under {name}: {key}={value} over the rows")
    return finish(report)


# A flagged form's suffix in the tests command's results file names: restricted keeps M8's names.
RUN_SUFFIX = {"restricted": "level0", "broad": "broad"}


def forms_of(args: argparse.Namespace) -> list[str]:
    """The flag's forms a command's flagged runs use, in a fixed order, each once (the JIT's,
    ``jit``, the workloads command's alone)."""
    chosen = args.form or ["restricted"]
    return [form for form in [*FORMS, "jit"] if form in chosen]


@dataclass
class TraceReport:
    """What the trace check found over one or more logs."""

    problems: list[str] = field(default_factory=list)
    events: int = 0
    released: int = 0
    locations: int = 0
    processes: int = 0
    commands: int = 0

    def problem(self, text: str) -> None:
        self.problems.append(text)
        if len(self.problems) <= 50:
            print(f"level0_diff: DISAGREEMENT trace {text}")


def check_trace(lines: list[str], source: str, report: TraceReport) -> None:
    """K.2's checks over one log's lines (the module's "Traces of the projection")."""
    current: dict[str, str] = {}
    written: dict[str, set[str]] = {}
    lifetimes: set[str] = set()
    sequence: dict[str, int] = {}
    processes: set[str] = set()
    command = "(no header)"
    started = False

    def close_command() -> None:
        report.locations += len(lifetimes)
        report.processes += len(processes)

    for number, raw in enumerate(lines, 1):
        line = raw.strip()
        if not line:
            continue
        where = f"{source}:{number}"
        if line.startswith("#"):
            if line.startswith(TRACE_HEADER + "the parallel"):
                report.problem(f"{where}: the parallel executor ran, whose accesses the recorder does not record: "
                               f"the trace check runs under --reference (ADR-028 K.2) [{command}]")
                continue
            if line.startswith(TRACE_HEADER) and not line[len(TRACE_HEADER):].split(" ")[0].isdigit():
                if started:
                    close_command()
                current, written, lifetimes, sequence, processes = {}, {}, set(), {}, set()
                command = line[len(TRACE_HEADER):]
                started = True
                report.commands += 1
            continue
        if not started:
            raise InputError(f"{where}: an event before any '{TRACE_HEADER}' header: not a level0-trace log")
        fields = line.split()
        if len(fields) not in (5, 6) or fields[2] not in TRACE_KINDS or not fields[0].isdigit() \
                or not fields[1].isdigit():
            raise InputError(f"{where}: not an event 'PID SEQ KIND LOCATION VALUE AT': {line!r}")
        pid, seq, kind, location, value = fields[0], int(fields[1]), fields[2], fields[3], fields[4]
        at = fields[5] if len(fields) == 6 else "exec"
        report.events += 1
        report.released += at == "release"
        processes.add(pid)
        if kind != "final":
            last = sequence.get(pid)
            if last is not None and seq <= last:
                report.problem(f"{where}: process {pid}'s event {seq} after its event {last}: program order broken "
                               f"(§23.7.2) [{command}]")
            sequence[pid] = seq if last is None else max(seq, last)
        if kind == "init":
            current[location] = value
            written[location] = set()
            lifetimes.add(f"{location}#{number}")
        elif kind == "write":
            if location not in current:
                report.problem(f"{where}: process {pid} wrote {value} to {location}, which no init declared "
                               f"[{command}]")
            elif value in written[location]:
                report.problem(f"{where}: process {pid} wrote {value} to {location} again: a repeated write "
                               f"[{command}]")
            current[location] = value
            written.setdefault(location, set()).add(value)
        elif kind == "read":
            if location not in current:
                report.problem(f"{where}: process {pid} read {location}, which no init declared [{command}]")
            elif current[location] != value:
                report.problem(f"{where}: process {pid} read {value} at {location}, whose latest write is "
                               f"{current[location]} [{command}]")
        else:
            if location not in current:
                report.problem(f"{where}: a final value of {location}, which no init declared [{command}]")
            elif current[location] != value:
                report.problem(f"{where}: {location} ends with {value}, its last write {current[location]}: a "
                               f"retraction [{command}]")
    if started:
        close_command()


def finish_trace(report: TraceReport, allow_vacuous: bool) -> int:
    counts = (f"{report.events} event(s), {report.released} placed at releases, {report.locations} "
              f"location(s), {report.processes} process(es), {report.commands} command(s)")
    if report.commands == 0:
        report.problem("no level0-trace header in the log(s): was the binary built with --features level0-trace?")
    elif report.released == 0 and not allow_vacuous:
        report.problem("no event was placed at a release: no chain released a write, so the check is vacuous "
                       "(ADR-028 K.2)")
    if len(report.problems) > 50:
        print(f"level0_diff: … {len(report.problems) - 50} more trace problem(s)")
    if report.problems:
        print(f"level0_diff: trace check FAILED: {len(report.problems)} problem(s) over {counts}")
        return 1
    print(f"level0_diff: trace check passed: {counts}")
    return 0


def cmd_trace(args: argparse.Namespace) -> int:
    report = TraceReport()
    logs = list(args.logs)
    if not logs:
        args.out.mkdir(parents=True, exist_ok=True)
        log = args.out / "trace.log"
        results = args.out / "trace-results.json"
        log.unlink(missing_ok=True)
        results.unlink(missing_ok=True)
        argv = [str(args.manytalk), "test"] + (["--image", str(args.image)] if args.image else [])
        argv += ["--reference", "--level0=broad"]
        argv += ["--seeds", f"{args.seeds[0]}..{args.seeds[1]}"] if args.seeds else ["--seed", str(args.seed)]
        for text in args.filter or TRACE_SELECTION:
            argv += ["--filter", text]
        argv += ["--coverage", "-o", str(results)]
        env = dict(os.environ, **{TRACE_ENV: str(log)})
        try:
            done = subprocess.run(proctree.args(argv), capture_output=True, text=True, timeout=args.limit, env=env)
        except subprocess.TimeoutExpired as exc:
            raise InputError(f"{' '.join(argv)}: no answer within {args.limit:g} s") from exc
        except OSError as exc:
            raise InputError(f"{argv[0]}: {exc}") from exc
        counts = [line for line in done.stdout.splitlines() if re.match(r"^\d+ tests: ", line)]
        print(f"level0_diff: trace run: {counts[-1] if counts else 'no count line'} (exit {done.returncode})")
        if done.returncode != 0:
            report.problem(f"the run under the recorder ended with exit status {done.returncode}: "
                           f"{(counts[-1] if counts else done.stderr.strip()[:300])}")
        if not log.exists():
            raise InputError(f"the run wrote no log at {log}: is {args.manytalk} built with --features level0-trace?")
        logs = [log]
    for path in logs:
        try:
            lines = Path(path).read_text(encoding="utf-8").splitlines()
        except (OSError, UnicodeDecodeError) as exc:
            raise InputError(f"{path}: {exc}") from exc
        check_trace(lines, display(Path(path)), report)
    return finish_trace(report, args.allow_vacuous)


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="level0_diff.py",
        description="Restricted Level 0's differential check: a test's outcome or a workload's digest under "
                    "--level0 against the reference executor without it, the oracle (ADR-022 F.2-F.4, K.4).")
    commands = parser.add_subparsers(dest="command", required=True)
    traced = argparse.ArgumentParser(add_help=False)
    traced.add_argument("--traces", action="store_true",
                        help="also compare the pass traces of the single-process scripted tests, flag on against off")
    traced.add_argument("--trace-tests", type=Path, default=TRACE_TESTS, metavar="FILE",
                        help="the single-process scripted tests (default: conformance/level0-trace-tests.toml)")
    traced.add_argument("--require-passing", action="append", default=[], metavar="TEXT",
                        help="every flagged test whose name contains TEXT must have passed (repeatable)")
    results = commands.add_parser("results", parents=[traced],
                                  help="compare results files of manytalk test --coverage")
    results.add_argument("--pair", nargs=2, action="append", metavar=("ORACLE", "FLAGGED"),
                         help="comma lists of results files: the oracle's (flag off, --reference) and the flagged "
                              "runs' (repeatable)")
    results.add_argument("--complete-pair", nargs=2, action="append", metavar=("ORACLE", "FLAGGED"),
                         help="as --pair, and the flagged files ran every test the oracle's did: a whole suite "
                              "against a whole suite (repeatable; slice WS-J1c)")
    results.add_argument("--selected-pair", nargs=2, action="append", metavar=("ORACLE", "FLAGGED"),
                         help="as --pair, and the flagged files ran every test of the oracle's that --selection "
                              "selects (repeatable; slice WS-J1c)")
    results.add_argument("--selection", action="append", default=[], metavar="TEXT",
                         help="the --selected-pair runs' selection, each text a manytalk test --filter (repeatable)")
    results.add_argument("--jit-stats", action="append", default=[], metavar="FILE",
                         help="a MANYTALK_JIT_STATS file (comma list) of a flagged run with the JIT on: each line "
                              "must count methods compiled and entries into compiled code (repeatable; slice WS-J1c)")
    results.add_argument("--jit-count", nargs=3, action="append", default=[], metavar=("FILE", "COUNT", "MIN"),
                         help="each line of a MANYTALK_JIT_STATS file counts at least MIN of COUNT (flushes, "
                              "exit_stress, gc_stress …): a setting the run claims took effect (repeatable)")
    results.add_argument("--jit-ratio", nargs=4, action="append", default=[], metavar=("FILE", "NUM", "DEN", "MIN"),
                         help="each line of a MANYTALK_JIT_STATS file counts NUM at least MIN times DEN (the exit "
                              "stress's exit_stress against entries): a setting's reach (repeatable)")
    results.add_argument("--jit-sum", nargs=3, action="append", default=[], metavar=("FILES", "COUNT", "MIN"),
                         help="the lines of MANYTALK_JIT_STATS files (comma-separated: a whole suite run in shards) "
                              "count at least MIN of COUNT summed (repeatable; slice WS-K85)")
    manytalk = argparse.ArgumentParser(add_help=False)
    manytalk.add_argument("--manytalk", type=Path, default=REPO / "target" / "release" / "manytalk", metavar="PATH",
                          help="the binary (default: target/release/manytalk)")
    manytalk.add_argument("--image", type=Path, metavar="PATH", help="the image (default: the binary's lookup)")
    tests = commands.add_parser("tests", parents=[traced, manytalk],
                                help="run a test selection with and without the flag and compare")
    tests.add_argument("--filter", action="append", default=[], metavar="TEXT", help="manytalk test --filter")
    group = tests.add_mutually_exclusive_group()
    group.add_argument("--seed", type=int, default=1, metavar="N", help="a single-seed run (default 1)")
    group.add_argument("--seeds", type=seed_range, metavar="A..B", help="every seed of A..B")
    tests.add_argument("--workers", type=int, metavar="N", help="the flagged parallel run's workers (default: all)")
    tests.add_argument("--timeout", type=int, metavar="S", help="manytalk test --timeout")
    tests.add_argument("--test-budget", type=int, metavar="K", help="the parallel run's --test-budget")
    tests.add_argument("--out", type=Path, default=REPO / "build" / "level0-diff", metavar="DIR",
                       help="where the three results files go (default: build/level0-diff)")
    tests.add_argument("--limit", type=float, default=3600, metavar="S", help="each run's wall-clock limit")
    tests.add_argument("--form", action="append", choices=list(FORMS), metavar="FORM",
                       help="a flagged form, restricted (--level0) or broad (--level0=broad), repeatable "
                            "(default: restricted)")
    workloads = commands.add_parser("workloads", parents=[manytalk],
                                    help="compare a workload program's digest with and without the flag")
    workloads.add_argument("--seeds", type=seed_range, default=(1, 20), metavar="A..B",
                           help="the workload's seeds, one manytalk run per seed and configuration (default 1..20)")
    workloads.add_argument("--workers", type=int, action="append", metavar="N",
                           help="a parallel configuration's workers, repeatable; 0 the default count "
                                "(default: 1 and 0)")
    workloads.add_argument("--expression", default=DEFAULT_WORKLOAD, metavar="TEMPLATE",
                           help="the program's expression with {seed} (default: %(default)s)")
    workloads.add_argument("--timeout", type=float, default=120, metavar="S", help="each run's wall-clock limit")
    workloads.add_argument("--allow-vacuous", action="store_true",
                           help="do not require the flagged runs to have attempted")
    workloads.add_argument("--jobs", type=jobs_count, default=1, metavar="N",
                           help="runs at once (default 1); the report in the seeds' order whatever N (slice WS-K85)")
    workloads.add_argument("--form", action="append", choices=[*FORMS, "jit"], metavar="FORM",
                           help="a flagged form, restricted (--level0), broad (--level0=broad) or since slice "
                                "WS-J1c jit (--jit on under the parallel executor alone), repeatable "
                                "(default: restricted)")
    rows = commands.add_parser("rows", parents=[manytalk],
                               help="ADR-036 E.5's rows' final states under --reference and with the JIT on "
                                    "(slice WS-J1c)")
    rows.add_argument("--iterations", type=int, default=20000, metavar="N",
                      help="each row's iterations, 100 or more (default 20 000; garbage a fortieth)")
    rows.add_argument("--row", action="append", default=[], metavar="NAME",
                      help=f"a row, repeatable (default: every row: {', '.join(JIT_ROWS)})")
    rows.add_argument("--timeout", type=float, default=120, metavar="S", help="each run's wall-clock limit")
    rows.add_argument("--allow-vacuous", action="store_true",
                      help="do not require each flagged run's JIT to have compiled methods")
    rows.add_argument("--jobs", type=jobs_count, default=1, metavar="N",
                      help="runs at once (default 1); the report in the rows' order whatever N (slice WS-K85)")
    trace = commands.add_parser("trace", parents=[manytalk],
                                help="broader Level 0's trace check over the level0-trace binary's logs (ADR-028 K.2)")
    trace.set_defaults(manytalk=REPO / "target" / "l0t" / "release" / "manytalk")
    trace.add_argument("logs", nargs="*", type=Path, metavar="LOG",
                       help="logs to check; without one, run the selection under the recorder and check its log")
    trace_seeds = trace.add_mutually_exclusive_group()
    trace_seeds.add_argument("--seed", type=int, default=1, metavar="N", help="a single-seed run (default 1)")
    trace_seeds.add_argument("--seeds", type=seed_range, metavar="A..B", help="every seed of A..B")
    trace.add_argument("--filter", action="append", default=[], metavar="TEXT",
                       help="manytalk test --filter, repeatable (default: the trace selection, TRACE_SELECTION)")
    trace.add_argument("--out", type=Path, default=REPO / "build" / "level0-trace", metavar="DIR",
                       help="where the log and the results file go (default: build/level0-trace)")
    trace.add_argument("--limit", type=float, default=7200, metavar="S", help="the run's wall-clock limit")
    trace.add_argument("--allow-vacuous", action="store_true",
                       help="do not require an event placed at a release")
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    try:
        args = parse_args(argv)
    except SystemExit as exc:
        return 2 if exc.code not in (0, None) else 0
    try:
        return {"results": cmd_results, "tests": cmd_tests, "workloads": cmd_workloads,
                "rows": cmd_rows, "trace": cmd_trace}[args.command](args)
    except InputError as exc:
        print(f"level0_diff: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
