"""Tests for tools/platform_study.py, the platform study's driver (ADR-025 B.2, C.1, D; slice
WS-P3.1): the sets as ADR-025 names them, on each machine's size; the quiet limit per machine — 1 %
on the owner's Linux and Windows machines, 5 % on the release machine (the owner's decision D55) —
and the readings in busy threads; the variants' alternation; the placements' prefixes (``taskset
-c`` on Linux, ``start /affinity`` on Windows); the lock; the system's state as read on each system
(stand-ins); a ``git archive`` build tree (D.2); the bench executables from cargo's messages; and a
hold end to end over stand-in binaries and readings — the floor, a hold refused over the limit, a
marked run of a suite repeated and a bench's run not, the bench's ``--runs`` and ``--mark-at``, the
environment's size, one JSON line per run, the lock released — and the command line."""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import io
import json
import os
import re
import struct
import subprocess
import sys
import tempfile
import textwrap
import unittest
from dataclasses import replace
from pathlib import Path

from helpers import TOOLS  # noqa: F401  (puts tools/ on sys.path)

import machine
import platform_study as ps

GIB = 2 ** 30
RELEASE = machine.Facts("macOS", "Apple M4 Max", 16, 16, 1, 16, 128 * GIB, "Mac16,6", 12, 4)
LINUX = machine.Facts("Linux", "AMD Ryzen Threadripper PRO 9985WX 64-Cores", 64, 128, 1, 128, 876 * GIB)
WINDOWS = machine.Facts("Windows", "AMD Ryzen Threadripper PRO 9985WX 64-Cores", 64, 128, 2, 64, 255 * GIB)


def linux_topology() -> machine.Topology:
    root = "/sys/devices/system/cpu"
    files = {f"{root}/online": "0-127"}
    for cpu in range(128):
        core = cpu % 64
        k = core // 8
        files[f"{root}/cpu{cpu}/topology/core_cpus_list"] = f"{core},{core + 64}"
        files[f"{root}/cpu{cpu}/cache/index3/level"] = "3"
        files[f"{root}/cpu{cpu}/cache/index3/shared_cpu_list"] = f"{8 * k}-{8 * k + 7},{64 + 8 * k}-{64 + 8 * k + 7}"
    return machine.linux_topology(read=files.get)


def windows_topology() -> machine.Topology:
    cores = [(1, [(0b11 << (2 * (c % 32)), c // 32)]) for c in range(64)]
    caches = [(3, 0, 32 << 20, [(0xFFFF << (16 * (s % 4)), s // 4)]) for s in range(8)]
    groups = [(64, (1 << 64) - 1), (64, (1 << 64) - 1)]
    return machine.windows_topology_from(cores, caches, groups)


class SetTests(unittest.TestCase):
    def argv(self, study: ps.Study) -> list[tuple[str, str, tuple[str, ...]]]:
        return [(c.id, c.name, c.args) for c in study.commands]

    def test_set_a_is_adr_025s(self):
        a = ps.studies(LINUX)["A"]
        self.assertEqual(self.argv(a), [
            ("A.sched_costs", "sched_costs", ("--only", "futures,contexts,publication", "--workers", "1,15")),
            ("A.family_costs", "family_costs",
             ("--only", "scaling,members,layers,reads,recovery,parks", "--workers", "1,15", "--warm")),
            ("A.tx_costs", "tx_costs", ("--only", "rollback,detection,failures,retry,plain,g5")),
            ("A.tm_costs", "tm_costs", ()),
            ("A.commit_clock", "commit_clock", ()),
            ("A.gc_costs", "gc_costs", ("--only", "heap,roots,rate,serial", "--workers", "1,15")),
            ("A.level0_costs", "level0_costs", ("--only", "attempt,handoff,kernels", "--workers", "1,15")),
        ])
        self.assertFalse(a.variant)

    def test_set_b_scales_to_each_machines_size(self):
        self.assertEqual(ps.scaling_workers(RELEASE), [1, 2, 4, 8, 12, 15])
        self.assertEqual(ps.scaling_workers(LINUX), [1, 2, 4, 8, 12, 15, 31, 63, 127])
        self.assertEqual(ps.scaling_workers(WINDOWS), [1, 2, 4, 8, 12, 15, 31, 63, 127])
        b = ps.studies(RELEASE)["B"]
        self.assertEqual([c.name for c in b.commands], ["family_costs", "sched_costs", "gc_costs", "level0_costs"])
        self.assertEqual(b.commands[1].args, ("--only", "futures,subdivisions", "--workers", "1,2,4,8,12,15"))

    def test_set_c_names_each_machines_default(self):
        # D.3: the reference executor, 15 workers and the default (15, 127, 63) a row of its own.
        ids = {facts.system: [c.id for c in ps.studies(facts)["C"].commands] for facts in (RELEASE, LINUX, WINDOWS)}
        self.assertEqual(ids["macOS"], ["C.reference", "C.workers-15-default"])
        self.assertEqual(ids["Linux"], ["C.reference", "C.workers-15", "C.workers-127-default"])
        self.assertEqual(ids["Windows"], ["C.reference", "C.workers-15", "C.workers-63-default"])
        c = ps.studies(WINDOWS)["C"]
        self.assertTrue(all(command.kind == "suite" and command.one_run for command in c.commands))
        self.assertEqual(c.commands[2].args, ("--workers", "63"))

    def test_the_additions_and_the_variants(self):
        sets = ps.studies(LINUX)
        self.assertEqual(self.argv(sets["additions"]), [
            ("additions.platform_costs", "platform_costs", ()),
            ("additions.strings", "sched_costs", ("--only", "strings")),
        ])
        # Each command of V1 and V2 runs under the placements of its worker count: the 15- and
        # 63-worker lists, and D56's equal counts on cores against hyper-threads.
        v1 = sets["V1"]
        under = {c.id: [x.name for x in v1.configs_of(c)] for c in v1.commands}
        self.assertEqual(under["V1.family_costs-15"], ["free", "w15-cores", "w15-smt", "w15-spread"])
        self.assertEqual(under["V1.gc_costs-63"], ["free", "w63-cores", "w63-smt"])
        self.assertEqual(under["V1.family_costs-k8"], ["k8-cores", "k8-smt"])
        self.assertEqual(under["V1.sched_costs-k64"], ["k64-cores", "k64-smt"])
        self.assertEqual([c.args for c in v1.commands if c.id.endswith("-k32")],
                         [("--only", "scaling", "--workers", "32"), ("--only", "futures", "--workers", "32")])
        v2 = ps.studies(WINDOWS)["V2"]
        under = {c.id: [x.name for x in v2.configs_of(c)] for c in v2.commands}
        self.assertEqual(under["V2.family_costs-15"], ["free", "w15-cores", "w15-smt"])
        self.assertEqual(under["V2.sched_costs-127"], ["free"])
        self.assertEqual(under["V2.sched_costs-k16"], ["k16-cores", "k16-smt"])
        self.assertEqual(under["V2.family_costs-k64"], ["free", "k64-smt"], "64 cores do not fit one group")
        # Every placement a variant names is one the stand-in topologies have.
        for study, topo in ((v1, linux_topology()), (v2, windows_topology())):
            for config in study.configs:
                if config.placement:
                    self.assertIn(config.placement, topo.placements(), (study.name, config.name))
        self.assertEqual(sets["V3"].builds[1].features, ("manytalk/timer-period", "mt-conformance/timer-period"))
        self.assertEqual(sets["V4"].builds[1].features,
                         ("manytalk/zeroed-semispaces", "mt-conformance/zeroed-semispaces"))
        self.assertEqual([b.rustflags for b in sets["V5"].builds],
                         [None, "-C target-cpu=znver5", "-C target-cpu=x86-64-v3"])
        self.assertEqual([b.rustflags for b in ps.studies(RELEASE)["V5"].builds], [None, "-C target-cpu=native"])
        # V6: the tunable, and the default's environment grown by as many bytes.
        default, hugetlb = sets["V6"].configs
        self.assertEqual(hugetlb.env, (("GLIBC_TUNABLES", "glibc.malloc.hugetlb=1"),))
        size = lambda env: sum(len(k) + len(v) for k, v in env)  # noqa: E731
        self.assertEqual(size(default.env), size(hugetlb.env))
        for name in ("V1", "V2", "V3", "V4", "V5", "V6"):
            self.assertTrue(sets[name].variant, name)

    def test_a_variant_alternates_run_by_run(self):
        self.assertEqual(ps.config_order("ab", 0), ["a", "b"])
        self.assertEqual(ps.config_order("ab", 1), ["b", "a"])
        self.assertEqual(ps.config_order("abc", 3), ["c", "b", "a"])


class ReadingTests(unittest.TestCase):
    def test_the_quiet_limit_per_machine(self):
        # The owner's decision D55: below 1 % on the two x86 machines, the owner's 5 % on the Mac
        # and on a system the table does not name; --quiet-limit overrides it.
        self.assertEqual(ps.QUIET_LIMITS, {"macOS": 5.0, "Linux": 1.0, "Windows": 1.0})
        self.assertEqual([ps.quiet_limit(f.system) for f in (RELEASE, LINUX, WINDOWS)], [5.0, 1.0, 1.0])
        self.assertEqual(ps.quiet_limit("FreeBSD"), 5.0)
        self.assertEqual(ps.quiet_limit("Linux", 2.5), 2.5)

    def test_busy_threads(self):
        self.assertEqual(ps.busy_threads(0.78125, 128), 1.0)
        self.assertEqual(ps.busy_threads(5.0, 128), 6.4)
        self.assertEqual(ps.busy_threads(6.25, 16), 1.0)
        self.assertIsNone(ps.busy_threads(None, 16))

    def test_tokens_are_redacted(self):
        self.assertEqual(ps.redact("serving http://127.0.0.1:1/?token=abc123&x=1 and token=z\n"),
                         "serving http://127.0.0.1:1/?token=REDACTED&x=1 and token=REDACTED\n")


class PlacementTests(unittest.TestCase):
    def test_linux_takes_tasksets_lists(self):
        topo = linux_topology()
        self.assertEqual(ps.placement_prefix("w15-smt", topo, windows=False), ["taskset", "-c", "0-7,64-71"])
        self.assertEqual(ps.placement_prefix("w63-cores", topo, windows=False), ["taskset", "-c", "0-63"])
        self.assertEqual(ps.placement_prefix(None, topo, windows=False), [])

    def test_windows_takes_start_affinity_within_a_group(self):
        topo = windows_topology()
        self.assertEqual(ps.placement_prefix("w15-cores", topo, windows=True),
                         ["cmd", "/c", "start", "/b", "/wait", "/affinity", "55555555"])
        self.assertEqual(ps.placement_prefix("w15-smt", topo, windows=True)[-1], "ffff")
        with self.assertRaisesRegex(RuntimeError, "spans the processor groups"):
            ps.placement_prefix("w15-spread", topo, windows=True)

    def test_a_placement_as_a_run_records_it(self):
        self.assertEqual(ps.placement_record("w15-smt", linux_topology(), windows=False),
                         {"name": "w15-smt", "cpus": list(range(8)) + list(range(64, 72)), "list": "0-7,64-71"})
        record = ps.placement_record("w15-cores", windows_topology(), windows=True)
        self.assertEqual(record["mask"], "55555555")
        self.assertIn("as Windows assigned it", record["group"])
        self.assertIsNone(ps.placement_record(None, linux_topology(), windows=False))

    def test_a_placement_the_machine_has_not(self):
        with self.assertRaisesRegex(RuntimeError, "no placement"):
            ps.placement_prefix("w99-cores", linux_topology(), windows=False)
        mac = machine.Topology("macOS", tuple(machine.Core((k,)) for k in range(16)), pins=False)
        with self.assertRaisesRegex(RuntimeError, "macOS pins no thread"):
            ps.placement_prefix("w15-cores", mac, windows=False)


class LockTests(unittest.TestCase):
    def test_taken_waited_for_and_released_only_by_its_holder(self):
        with tempfile.TemporaryDirectory() as tmp:
            lock = Path(tmp) / "MEASURING"
            self.assertTrue(ps.take_lock(lock, 0.0))
            self.assertEqual(lock.read_text().strip(), str(os.getpid()))
            slept = []
            self.assertFalse(ps.take_lock(lock, 0.0, sleep=slept.append), "held: the deadline passed")
            ps.release_lock(lock)
            self.assertFalse(lock.exists())
            lock.write_text("1\n")
            ps.release_lock(lock)
            self.assertTrue(lock.exists(), "another process's lock stays")


class StateTests(unittest.TestCase):
    def test_linux(self):
        cpu = "/sys/devices/system/cpu"
        files = {f"{cpu}/online": "0-1", f"{cpu}/cpu0/cpufreq/scaling_cur_freq": "1220619",
                 f"{cpu}/cpu1/cpufreq/scaling_cur_freq": "5476289",
                 f"{cpu}/cpu0/cpufreq/scaling_governor": "powersave",
                 f"{cpu}/cpu0/cpufreq/energy_performance_preference": "balance_performance",
                 f"{cpu}/cpufreq/boost": "1", "/sys/kernel/mm/transparent_hugepage/enabled": "always [madvise] never",
                 "/sys/devices/system/clocksource/clocksource0/current_clocksource": "tsc",
                 f"{cpu}/vulnerabilities/spectre_v2": "Mitigation: Enhanced / Automatic IBRS"}
        state = ps.linux_state(read=files.get)
        self.assertEqual((state["governor"], state["epp"], state["boost"], state["clocksource"]),
                         ("powersave", "balance_performance", "1", "tsc"))
        self.assertEqual(state["thp"], "always [madvise] never")
        self.assertEqual(state["mhz"], {"min": 1220.619, "median": (1220.619 + 5476.289) / 2, "max": 5476.289,
                                        "cpus": 2})
        self.assertIn("spectre_v2", state["vulnerabilities"])

    def test_windows(self):
        answers = {
            "powercfg": "GUID des Energieschemas: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (Höchstleistung)",
            "Win32_DeviceGuard": json.dumps({"VirtualizationBasedSecurityStatus": 2, "SecurityServicesRunning": [2]}),
            "Get-MpComputerStatus": json.dumps({"RealTimeProtectionEnabled": True}),
        }

        def run(argv, timeout=30.0):
            return next((text for key, text in answers.items() if any(key in a for a in argv)), None)

        state = ps.windows_state(run=run)
        self.assertEqual(state["power_plan"], "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")
        self.assertEqual((state["vbs_status"], state["hvci_running"], state["defender_realtime"]), (2, True, True))
        nothing = ps.windows_state(run=lambda argv, timeout=30.0: None)
        self.assertIsNone(nothing["power_plan"])
        self.assertIsNone(nothing["hvci_running"])

    def test_this_machine(self):
        state = ps.system_state()
        self.assertEqual(state["system"], machine.facts().system)


class BuildTests(unittest.TestCase):
    def test_bench_executables_from_cargos_messages(self):
        lines = "\n".join([
            json.dumps({"reason": "compiler-artifact", "target": {"name": "platform_costs", "kind": ["bench"]},
                        "executable": "/t/release/deps/platform_costs-1a2b"}),
            json.dumps({"reason": "compiler-artifact", "target": {"name": "mt_core", "kind": ["lib"]},
                        "executable": None}),
            "not json",
            json.dumps({"reason": "build-finished", "success": True}),
        ])
        self.assertEqual(ps.bench_executables(lines), {"platform_costs": Path("/t/release/deps/platform_costs-1a2b")})

    def test_a_build_tree_is_a_git_archive(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            git = ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-C", str(repo)]
            subprocess.run(git + ["init", "-q"], check=True)
            (repo / "kept.txt").write_text("tracked\n")
            (repo / "untracked.txt").write_text("left out\n")
            subprocess.run(git + ["add", "kept.txt"], check=True)
            subprocess.run(git + ["commit", "-q", "-m", "one"], check=True)
            commit = subprocess.run(git + ["rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
            tree = Path(tmp) / "builds" / "b0"
            ps.archive_tree(repo, commit, tree)
            self.assertEqual((tree / "kept.txt").read_text(), "tracked\n")
            self.assertFalse((tree / "untracked.txt").exists(), "only the commit's files")
            ps.archive_tree(repo, commit, tree)  # the same commit: left as it is
            (repo / "kept.txt").write_text("changed\n")
            subprocess.run(git + ["commit", "-q", "-am", "two"], check=True)
            other = subprocess.run(git + ["rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
            with self.assertRaisesRegex(RuntimeError, "holds another tree"):
                ps.archive_tree(repo, other, tree)


STUB_BENCH = """#!/usr/bin/env python3
import json, os, sys
print(json.dumps({"argv": sys.argv[1:], "pad": len(os.environ.get("MT_PAD", "")),
                  "x": os.environ.get("MT_X"), "cwd": os.path.basename(os.getcwd())}))
"""

STUB_MANYTALK = """#!/usr/bin/env python3
import json, sys
argv = sys.argv[1:]
out = argv[argv.index("-o") + 1]
with open(out, "w") as f:
    json.dump({"tests": [{"name": "T>>testA", "status": "passed", "duration_ms": 3}]}, f)
print("1 tests: 1 passed; token=secret")
"""


class HoldTests(unittest.TestCase):
    def stand_ins(self, tmp: Path):
        tree = tmp / "tree"
        (tree / "crates" / "mt-conformance").mkdir(parents=True)
        stubs = {}
        for name, text in (("bench_stub", STUB_BENCH), ("manytalk_stub", STUB_MANYTALK)):
            path = tmp / name
            path.write_text(text, encoding="utf-8", newline="\n")
            path.chmod(0o755)
            stubs[name] = path
        binaries = ps.Binaries(tree, stubs["manytalk_stub"], tmp / "kernel.mtimage", {"stub": stubs["bench_stub"]})
        return binaries

    def args(self, tmp: Path, **changes) -> argparse.Namespace:
        values = dict(out=str(tmp / "out"), runs=2, lock=str(tmp / "MEASURING"), builds=None, only=None, pad=7,
                      limit=60.0, build_limit=60.0, settle=0.0, floor_readings=3, tries=2, quiet_wait=1.0,
                      rustc="1.99.1", quick=False, no_build=True, no_hold=False, quiet_limit=None)
        values.update(changes)
        return argparse.Namespace(**values)

    def run_hold(self, study, args, binaries, readings):
        values = iter(readings)
        with contextlib.redirect_stdout(io.StringIO()):
            code = ps.run_study(args, study, LINUX, read_cpu=lambda: next(values),
                                prepare=lambda *a: [binaries] * len(study.builds),
                                rustc=lambda: "rustc 1.99.1 (58cf8f9c3 2026-10-13)",
                                topology=linux_topology, state=lambda: {"system": "stand-in"})
        lines = [json.loads(line) for line in (Path(args.out) / "runs.jsonl").read_text().splitlines()]
        return code, lines, list(values)

    def test_a_hold_end_to_end(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            study = ps.Study("T", "a stand-in set", (ps.bench("T.bench", "stub", "--only", "x", workers="15"),
                                                     ps.suite("T.suite", None)))
            # The floor: three readings of 0.5 %, under Linux's quiet limit of 1 % (D55). The bench
            # runs once (its own --runs 2); the suite twice, each round marked once and repeated.
            readings = [0.5, 0.5, 0.5,
                        0.6, 0.7,             # the bench: quiet
                        0.6, 3.0, 0.6, 0.6,   # the suite, round 0: marked after, repeated, kept quiet
                        2.0, 0.5, 0.5, 0.5]   # round 1: marked before (no settling), repeated
            code, lines, left = self.run_hold(study, self.args(tmp), binaries, readings)
            self.assertEqual(code, 0)
            self.assertEqual(left, [], "every reading taken")
            self.assertEqual([line["kind"] for line in lines], ["hold"] + ["run"] * 5 + ["end"])
            hold = lines[0]
            self.assertEqual((hold["floor"]["median"], hold["quiet_limit"]["percent"]), (0.5, 1.0))
            self.assertEqual(hold["quiet_limit"]["busy"], 1.28)
            self.assertEqual(hold["quiet_limit"]["source"], "QUIET_LIMITS['Linux']")
            self.assertEqual(hold["floor"]["busy"], [0.64, 0.64, 0.64])
            self.assertEqual(hold["state"], {"system": "stand-in"})
            self.assertEqual(hold["topology"]["placements"]["w15-smt"]["list"], "0-7,64-71")
            bench_run = lines[1]
            printed = json.loads(bench_run["stdout"])
            self.assertEqual(printed["argv"], ["--bench", "--runs", "2", "--only", "x", "--mark-at", "1.00"])
            self.assertEqual((printed["pad"], printed["cwd"]), (7, "mt-conformance"))
            self.assertFalse(bench_run["readings"]["marked"])
            self.assertEqual(bench_run["readings"]["busy_after"], 0.9)
            self.assertEqual(bench_run["bench_binary"]["path"], str(binaries.benches["stub"]))
            suite_runs = [(r["round"], r["try"], r["readings"]["marked"]) for r in lines[2:6]]
            self.assertEqual(suite_runs, [(0, 1, True), (0, 2, False), (1, 1, True), (1, 2, False)])
            self.assertIn("token=REDACTED", lines[2]["stdout"])
            self.assertNotIn("secret", (Path(args_out := tmp / "out") / "runs.jsonl").read_text())
            results = json.loads((args_out / lines[3]["results_file"]).read_text())
            self.assertEqual(results["tests"][0]["duration_ms"], 3)
            self.assertFalse((tmp / "MEASURING").exists(), "the lock released")

    def test_a_command_runs_under_the_configurations_it_names(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            study = ps.Study("TV", "a stand-in variant",
                             (ps.bench("TV.one", "stub", configs=("a", "c")), ps.bench("TV.two", "stub", configs=("b",))),
                             configs=(ps.Config("a"), ps.Config("b"), ps.Config("c")))
            code, lines, _ = self.run_hold(study, self.args(tmp, runs=2, floor_readings=0), binaries, [0.1] * 12)
            self.assertEqual(code, 0)
            runs = [(r["round"], r["command"], r["config"]) for r in lines if r["kind"] == "run"]
            self.assertEqual(runs, [(0, "TV.one", "a"), (0, "TV.one", "c"), (0, "TV.two", "b"),
                                    (1, "TV.one", "c"), (1, "TV.one", "a"), (1, "TV.two", "b")])

    def test_a_variant_alternates_and_runs_each_bench_once(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            study = ps.Study("TV", "a stand-in variant", (ps.bench("TV.bench", "stub"),),
                             configs=(ps.Config("a", env=(("MT_X", "1"),)), ps.Config("b", env=(("MT_X", "2"),))))
            code, lines, _ = self.run_hold(study, self.args(tmp, runs=3, floor_readings=0), binaries, [0.1] * 12)
            self.assertEqual(code, 0)
            runs = [line for line in lines if line["kind"] == "run"]
            self.assertEqual([(r["round"], r["config"]) for r in runs],
                             [(0, "a"), (0, "b"), (1, "b"), (1, "a"), (2, "a"), (2, "b")])
            for r in runs:
                printed = json.loads(r["stdout"])
                self.assertEqual(printed["argv"][:3], ["--bench", "--runs", "1"])
                self.assertEqual(printed["x"], {"a": "1", "b": "2"}[r["config"]])
                self.assertEqual(printed["argv"][-1], "1.00", "no floor: the machine's quiet limit")

    def test_the_toolchain_moved_and_a_failing_command(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            study = ps.Study("T", "a stand-in set", (ps.bench("T.bench", "stub"),))
            code, lines, _ = self.run_hold(study, self.args(tmp, rustc="9.9.9"), binaries, [])
            self.assertEqual(code, 1)
            self.assertEqual([line["kind"] for line in lines], ["end"])
            self.assertIn("the toolchain moved", (tmp / "out" / "driver.log").read_text())
            failing = tmp / "failing_stub"
            failing.write_text("#!/usr/bin/env python3\nimport sys\nsys.exit(3)\n", encoding="utf-8", newline="\n")
            failing.chmod(0o755)
            binaries.benches["stub"] = failing
            code, lines, _ = self.run_hold(study, self.args(tmp, out=str(tmp / "out2"), floor_readings=0), binaries,
                                           [0.1, 0.1])
            self.assertEqual(code, 1)
            self.assertEqual([line.get("status") for line in lines if line["kind"] == "run"], [3])
            self.assertEqual(lines[-1]["failures"], 1)


    def test_a_smoke_run_holds_nothing(self):
        # --no-hold: a busy machine's floor recorded, not refused; no lock; no repeat of a marked
        # run, and the benches told --tries 1.
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            study = ps.Study("T", "a stand-in set", (ps.bench("T.bench", "stub"), ps.suite("T.suite", None)))
            args = self.args(tmp, runs=1, no_hold=True)
            code, lines, left = self.run_hold(study, args, binaries, [27.0, 27.5, 26.0, 30.0, 30.0, 30.0, 30.0])
            self.assertEqual((code, left), (0, []))
            hold = lines[0]
            self.assertEqual((hold["measurement"], hold["lock"], hold["floor"]["median"],
                              hold["quiet_limit"]["percent"]), (False, None, 27.0, 1.0))
            runs = [line for line in lines if line["kind"] == "run"]
            self.assertEqual([(r["command"], r["try"], r["readings"]["marked"]) for r in runs],
                             [("T.bench", 1, True), ("T.suite", 1, True)])
            self.assertEqual(json.loads(runs[0]["stdout"])["argv"][-4:], ["--tries", "1", "--settle-limit", "0"])
            self.assertEqual(lines[-1]["outcome"], "done")
            self.assertFalse((tmp / "MEASURING").exists())

    def test_a_follow_up_hold_records_reports_counts_and_the_default_build(self):
        # ADR-025's amendment (H.4, H.7): a reporting suite's MT_PLACEMENT and report file, a
        # bench's `- doit:` lines into its record, the default build checked against S's.
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            for name, text in (("manytalk_stub", STUB_REPORTING_MANYTALK), ("bench_stub", STUB_DOIT_BENCH)):
                (tmp / name).write_text(text, encoding="utf-8", newline="\n")
            study = ps.Study("F", "a stand-in follow-up set",
                             (ps.bench("F.bench", "stub"), ps.suite("F.suite", None, report=True)), rounds=1)
            code, lines, _ = self.run_hold(study, self.args(tmp, runs=None, floor_readings=0), binaries, [0.1] * 8)
            self.assertEqual(code, 0)
            runs = [line for line in lines if line["kind"] == "run"]
            self.assertEqual(runs[0]["doits"], ["00ff cycles:u=12 clock=5400 min=5390 cpus=5 samples=3"])
            self.assertEqual(json.loads(runs[0]["stdout"].splitlines()[0])["argv"][:3], ["--bench", "--runs", "1"])
            self.assertEqual(runs[1]["report"], ["placement: options=shift=00,offset=none,pad=0000 w0.hits=3"])
            # On Windows the check reads the executable's code sections (H.7's D.1), elsewhere its file;
            # a script has no code sections, so the stub stands in with a digest of its own there.
            self.assertEqual(lines[0]["default_check"]["what"], "code sections" if ps.WINDOWS else "file")
            saved = ps.code_digest
            if ps.WINDOWS:
                ps.code_digest = lambda path: {"sha256": "c0de" * 16, "bytes": 4, "sections": {".text": 4}}
            try:
                expected = "c0de" * 16 if ps.WINDOWS else ps.sha256(binaries.manytalk)
                code, lines, _ = self.run_hold(study, self.args(tmp, out=str(tmp / "out2"), runs=None,
                                                                floor_readings=0, expect_default=expected[:12]),
                                               binaries, [0.1] * 8)
                self.assertEqual((code, lines[0]["default_check"]["same"]), (0, True))
                code, lines, _ = self.run_hold(study, self.args(tmp, out=str(tmp / "out3"), runs=None,
                                                                floor_readings=0, expect_default="0f84688a"),
                                               binaries, [0.1] * 8)
            finally:
                ps.code_digest = saved
            self.assertEqual(code, 1)
            self.assertEqual(lines[-1]["outcome"], "the default build is not S's")

    def test_a_command_s_rounds_stop_it_early_unless_runs_are_given(self):
        # D59's arm rows (the integrator): three of their variant's five rounds; `--runs 5` runs
        # every command five times.
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            study = ps.Study("R", "a stand-in variant",
                             (ps.bench("R.all", "stub"), ps.bench("R.arm", "stub", rounds=2)),
                             configs=(ps.Config("a"), ps.Config("b")), rounds=3)
            code, lines, _ = self.run_hold(study, self.args(tmp, runs=None, floor_readings=0), binaries, [0.1] * 40)
            self.assertEqual(code, 0)
            runs = [(line["command"], line["round"]) for line in lines if line["kind"] == "run"]
            self.assertEqual(runs.count(("R.all", 2)), 2)
            self.assertEqual([r for r in runs if r[0] == "R.arm"], [("R.arm", 0)] * 2 + [("R.arm", 1)] * 2)
            code, lines, _ = self.run_hold(study, self.args(tmp, out=str(tmp / "out2"), runs=5, floor_readings=0),
                                           binaries, [0.1] * 80)
            runs = [(line["command"], line["round"]) for line in lines if line["kind"] == "run"]
            self.assertEqual((code, sum(1 for r in runs if r[0] == "R.arm"), max(r[1] for r in runs)), (0, 10, 4))

    def test_a_busy_machine_holds_nothing(self):
        # D55: a floor of 1.5 % — quiet under the owner's 5 % — is not quiet on Linux, whose limit
        # is 1 %; refused after its one retry (ADR-026 B.6 item 2: a settle reading, the floor's
        # three again); --quiet-limit 2 lets the same floor hold.
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            study = ps.Study("T", "a stand-in set", (ps.bench("T.bench", "stub"),))
            code, lines, _ = self.run_hold(study, self.args(tmp, quiet_wait=0.0), binaries, [1.5] * 7)
            self.assertEqual(code, 1)
            self.assertEqual([line["kind"] for line in lines], ["end"])
            self.assertEqual(lines[-1]["outcome"], "not quiet")
            self.assertFalse((tmp / "MEASURING").exists(), "the lock released")
            code, lines, _ = self.run_hold(study, self.args(tmp, out=str(tmp / "out2"), quiet_wait=0.0,
                                                            quiet_limit=2.0), binaries, [1.5, 1.5, 1.5, 1.5, 1.5])
            self.assertEqual(code, 0)
            self.assertEqual(lines[0]["quiet_limit"]["source"], "--quiet-limit")
            self.assertEqual(json.loads(lines[1]["stdout"])["argv"][-1], "2.00")


class LeversDriverTests(unittest.TestCase):
    """ADR-026 B.6 items 2 and 4 (slice WS-P4.1): the floor after the images — a settle of three
    quiet readings after a build or an image write, a part refused as not quiet retried once with
    --no-build, an image written only when its binary or corpus changed —, builds from named
    commits at two layouts, the one-unit builds' check, and the new commands' argument lists."""

    def hold(self, tmp: Path, study, readings, binaries, **changes):
        calls = []

        def prepare(args, *rest):
            calls.append(args.no_build)
            return [binaries] * len(study.builds)

        values = iter(readings)
        args = HoldTests.args(None, tmp, **changes)
        with contextlib.redirect_stdout(io.StringIO()):
            code = ps.run_study(args, study, LINUX, read_cpu=lambda: next(values), prepare=prepare,
                                rustc=lambda: "rustc 1.99.1 (58cf8f9c3 2026-10-13)", topology=linux_topology,
                                state=lambda: {"system": "stand-in"})
        lines = [json.loads(line) for line in (Path(args.out) / "runs.jsonl").read_text().splitlines()]
        return code, lines, list(values), calls

    def test_a_refused_part_retries_once_with_no_build_and_holds(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = HoldTests.stand_ins(None, tmp)
            study = ps.Study("T", "a stand-in set", (ps.bench("T.bench", "stub"),))
            readings = [0.5, 1.5, 1.5,   # the floor: its median not quiet on Linux (D55's 1 %)
                        0.5, 0.5, 0.5,   # the retry's settle: three quiet readings in a row
                        0.5, 0.5, 0.5,   # its floor
                        0.5, 0.5]        # the bench's readings
            code, lines, left, calls = self.hold(tmp, study, readings, binaries, no_build=False)
            self.assertEqual((code, left), (0, []))
            self.assertEqual(calls, [False, True], "prepared again with --no-build")
            hold = lines[0]
            self.assertTrue(hold["retried"])
            self.assertEqual([f["median"] for f in hold["floors"]], [1.5, 0.5])
            self.assertEqual(hold["settle"], [{"readings": [0.5, 0.5, 0.5], "quiet": True, "seconds": 0.0}])
            self.assertIn("floor_s", hold["timing"])

    def test_a_build_or_an_image_write_settles_before_the_floor(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = HoldTests.stand_ins(None, tmp)
            binaries.wrote_image = True
            study = ps.Study("T", "a stand-in set", (ps.bench("T.bench", "stub"),))
            readings = [2.0, 0.5, 3.0, 0.5, 0.5, 0.5,   # the settle: three quiet in a row
                        0.5, 0.5, 0.5, 0.5, 0.5]
            code, lines, left, calls = self.hold(tmp, study, readings, binaries, quiet_wait=60.0)
            self.assertEqual((code, left, calls), (0, [], [True]))
            self.assertEqual(lines[0]["settle"][0]["readings"], [2.0, 0.5, 3.0, 0.5, 0.5, 0.5])
            self.assertFalse(lines[0]["retried"])
            binaries.wrote_image = False
            code, lines, left, _ = self.hold(tmp, study, [0.5] * 5, binaries, out=str(tmp / "out2"))
            self.assertEqual((code, left, lines[0]["settle"]), (0, [], []), "nothing built: no settle")

    @staticmethod
    def runnable(path: Path, body: str, tag: str) -> Path:
        """A stub executable that ``subprocess`` starts directly on any system: a script under its
        shebang, on Windows a batch file that runs it with this interpreter; ``tag`` changes its
        bytes."""
        script = path.with_name(path.name + "-stub.py")
        script.write_text(body, encoding="utf-8", newline="\n")
        if ps.WINDOWS:
            exe = path.with_suffix(".cmd")
            exe.write_text(f'@echo off\r\nrem {tag}\r\n"{sys.executable}" "{script}" %*\r\n', encoding="utf-8",
                           newline="")
            return exe
        path.write_text(f"#!/usr/bin/env python3\n# {tag}\n{body}", encoding="utf-8", newline="\n")
        path.chmod(0o755)
        return path

    def test_an_image_is_written_only_when_its_binary_or_corpus_changed(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            (tmp / "corpus").mkdir()
            (tmp / "corpus" / "A.st").write_text("Object subclass: #A\n")
            body = "import sys\nopen(sys.argv[sys.argv.index('-o') + 1], 'w').write('image')\n"
            binary = self.runnable(tmp / "manytalk", body, "one")
            image = tmp / "target" / "study-kernel.mtimage"
            self.assertTrue(ps.ensure_image(binary, tmp, image, 60))
            self.assertTrue(image.exists() and (tmp / "target" / "study-kernel.mtimage.stamp").exists())
            self.assertFalse(ps.ensure_image(binary, tmp, image, 60), "the same binary and corpus")
            binary = self.runnable(tmp / "manytalk", body, "two")
            self.assertTrue(ps.ensure_image(binary, tmp, image, 60), "the binary changed")
            (tmp / "corpus" / "A.st").write_text("Object subclass: #B\n")
            self.assertTrue(ps.ensure_image(binary, tmp, image, 60), "the corpus changed")
            image.unlink()
            self.assertTrue(ps.ensure_image(binary, tmp, image, 60), "the image gone")

    def test_layouts_trees_and_roles(self):
        base = ps.Build("base-L0", role="base", layout="L0")
        l1 = ps.Build("base-L1", role="base", layout="L1")
        flagged = ps.Build("x-L1", rustflags="-C llvm-args=-align-all-functions=6", role="x", layout="L1")
        self.assertIs(ps.layout_build(base, 3), base)
        self.assertEqual(ps.layout_build(l1, 3).rustflags, "-C metadata=placement-3")
        self.assertEqual(ps.layout_build(flagged, 1).rustflags,
                         "-C llvm-args=-align-all-functions=6 -C metadata=placement-1")
        self.assertEqual(ps.layout_build(l1, None, fn32=True).rustflags, "-C llvm-args=-align-all-functions=5")
        with self.assertRaisesRegex(RuntimeError, "--seed N"):
            ps.layout_build(l1, None)
        names = {ps.tree_name("a" * 40, b) for b in (base, ps.layout_build(l1, 1), ps.layout_build(l1, 2))}
        self.assertEqual(len(names), 3)
        self.assertEqual({len(n) for n in names}, {12}, "one length (D.2)")
        self.assertEqual(ps.tree_name("a" * 40, base), ps.tree_name("a" * 40, ps.Build("other", role="base")),
                         "named by what it builds")
        self.assertNotEqual(ps.tree_name("a" * 40, base), ps.tree_name("b" * 40, base))
        self.assertTrue(ps.is_default_build(base))
        self.assertTrue(ps.is_default_build(ps.Build("default")))
        self.assertFalse(ps.is_default_build(l1))
        self.assertFalse(ps.is_default_build(ps.Build("base-L0", features=("manytalk/x",), role="base", layout="L0")))
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            git = ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-C", str(repo)]
            subprocess.run(git + ["init", "-q"], check=True)
            (repo / "f").write_text("1\n")
            subprocess.run(git + ["add", "f"], check=True)
            subprocess.run(git + ["commit", "-q", "-m", "one"], check=True)
            head = subprocess.run(git + ["rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
            self.assertEqual(ps.resolve_commits(repo, [f"base={head[:8]}", "cgu-all=HEAD"]),
                             {"base": head, "cgu-all": head})
            for bad in ("base", "=HEAD", "base=no-such-commit"):
                with self.assertRaises(RuntimeError):
                    ps.resolve_commits(repo, [bad])

    def test_the_one_unit_check_falls_back_to_fn_32_where_the_seed_moves_nothing(self):
        hot = {"l0": 1600, "moved": 96, "kept": 1600, "fn32": 2112}  # by the stand-in binary's directory
        obtained = []

        def obtain(args, build, tree, image, log, map_file):
            obtained.append(build.rustflags)
            return ps.Binaries(tree, Path("/fn32/manytalk"), image)

        saved = (ps.hot_functions, ps.obtain, ps.archive_tree)
        ps.hot_functions = lambda binary: {"step": {"page_offset": hot[Path(binary).parent.name]}}
        ps.obtain = obtain
        ps.archive_tree = lambda repo, commit, tree: None
        try:
            build = ps.Build("cgu-all-L1", role="cgu-all", layout="L1", one_unit=True)
            args = argparse.Namespace(builds="/b")
            l0 = ps.Binaries(Path("/t"), Path("/l0/manytalk"), Path("/i"))
            moved = ps.Binaries(Path("/t"), Path("/moved/manytalk"), Path("/i"))
            with contextlib.redirect_stdout(io.StringIO()):
                kept = ps.one_unit_check(args, build, moved, l0, "c" * 40, Path("."), None, False)
                self.assertIs(kept, moved)
                self.assertIn("moves step", kept.info["outcome"])
                fallback = ps.one_unit_check(args, build, ps.Binaries(Path("/t"), Path("/kept/manytalk"), Path("/i")),
                                             l0, "c" * 40, Path("."), None, False)
            self.assertEqual(obtained, ["-C llvm-args=-align-all-functions=5"])
            self.assertIn("fn-32", fallback.info["outcome"])
            self.assertEqual(fallback.info["fn32_step"], {"page_offset": 2112})
        finally:
            ps.hot_functions, ps.obtain, ps.archive_tree = saved

    def test_one_unit_is_read_from_the_builds_tree(self):
        """ADR-027 C.3: two stub trees, one and sixteen units; a base and a candidate of the first
        are one-unit, of the second not; a stub whose seed leaves step in place takes fn-32."""
        trees = {"a" * 40: "[profile.release]\nopt-level = 3\ncodegen-units = 1\n",
                 "b" * 40: "[profile.release]\nopt-level = 3\ncodegen-units = 16\n",
                 "c" * 40: "[profile.release]\ncodegen-units = 16\n\n[profile.release.package.mt-interp]\n"
                           "codegen-units = 1\n"}
        with tempfile.TemporaryDirectory() as tmp:
            for k, (commit, text) in enumerate(trees.items()):
                (Path(tmp) / str(k)).mkdir()
                (Path(tmp) / str(k) / "Cargo.toml").write_text(text)
            one, sixteen, crate = (Path(tmp) / str(k) for k in range(3))
            for build in (ps.Build("base-L1", role="base", layout="L1"),
                          ps.Build("candidate-L1", role="candidate", layout="L1")):
                self.assertEqual(ps.tree_one_unit(one, build), {"one_unit": True,
                                                                "from": "Cargo.toml's [profile.release]"})
                self.assertFalse(ps.tree_one_unit(sixteen, build)["one_unit"])
                self.assertTrue(ps.tree_one_unit(crate, build)["one_unit"], "the interpreter's crate alone")
            variable = ps.Build("cgu-1", cargo_env=(("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),))
            self.assertEqual(ps.tree_one_unit(sixteen, variable)["from"], "CARGO_PROFILE_RELEASE_CODEGEN_UNITS")
            self.assertTrue(ps.tree_one_unit(sixteen, variable)["one_unit"])
            # prepare_builds over stub trees: the candidate of the one-unit tree, whose seed leaves
            # step::<Plain> in place, takes fn-32; the sixteen-unit base's L1 stands as reseeded.
            study = ps.lever_study("lever-x", "stub", ps.lever_pair("base") + ps.lever_pair("candidate"),
                                   [ps.bench("G.x", "stub")], ("candidate",))
            made = []

            def archive(repo, commit, tree):
                tree.mkdir(parents=True, exist_ok=True)
                (tree / "Cargo.toml").write_text(trees[commit])

            def obtain(args, build, tree, image, log, map_file):
                made.append((build.name, build.rustflags))
                return ps.Binaries(tree, tree / "manytalk", image, effective=build)

            saved = (ps.hot_functions, ps.obtain, ps.archive_tree)
            ps.hot_functions = lambda binary: {"step": {"page_offset": 1600}}  # the seed moves nothing
            ps.obtain, ps.archive_tree = obtain, archive
            try:
                args = argparse.Namespace(builds=tmp, seed=1, commits={"base": "b" * 40, "candidate": "a" * 40},
                                          no_build=False, map=False, build_limit=60)
                with contextlib.redirect_stdout(io.StringIO()):
                    built = ps.prepare_builds(args, study, Path("."), Path(tmp), None, None)
            finally:
                ps.hot_functions, ps.obtain, ps.archive_tree = saved
            self.assertEqual([b.info["units"]["one_unit"] for b in built], [False, False, True, True])
            self.assertEqual(built[1].effective.rustflags, "-C metadata=placement-1", "sixteen units: reseeded")
            self.assertEqual(built[3].effective.rustflags, "-C llvm-args=-align-all-functions=5",
                             "one unit, the seed moving nothing: fn-32 (B.2)")
            self.assertIn("fn-32", built[3].info["outcome"])

    def test_the_lever_sets_and_an_extra_pair(self):
        cgu = ps.studies(RELEASE)["lever-cgu"]
        self.assertEqual([c.name for c in cgu.configs],
                         ["base-L0", "base-L1", "cgu-all-L0", "cgu-all-L1", "cgu-interp-L0", "cgu-interp-L1"])
        self.assertEqual([(b.role, b.layout, b.one_unit) for b in cgu.builds[2:4]],
                         [("cgu-all", "L0", True), ("cgu-all", "L1", True)])
        build = next(c for c in cgu.commands if c.id == "cgu.build")
        self.assertEqual([c.name for c in cgu.configs_of(build)], ["base-L0", "cgu-all-L0", "cgu-interp-L0"])
        guard = [c.id for c in cgu.commands][:7]
        self.assertEqual(guard, ["G.interp-reference", "G.interp-1", "G.suite-reference", "G.suite-15-default",
                                 "G.tx_costs", "G.family_costs-1-1us", "G.family_costs-1-10us"])
        heap = ps.studies(WINDOWS)["lever-heap"]
        self.assertEqual([c.name for c in heap.configs][-4:], ["zeroed-L0", "zeroed-L1", "heap+switch-L0",
                                                                "heap+switch-L1"])
        self.assertEqual(heap.builds[4].features, ps.ZEROED_FEATURES)
        self.assertEqual(heap.configs[6].run_args, ("--zeroed-semispaces",))
        commit = next(c for c in heap.commands if c.id == "heap.commit")
        self.assertNotIn("heap+switch-L0", [c.name for c in heap.configs_of(commit)], "in-process: no switch")
        self.assertEqual([c.name for c in ps.studies(RELEASE)["lever-heap"].configs],
                         ["base-L0", "base-L1", "heap-L0", "heap-L1"], "the Mac: the guard rows alone")
        self.assertNotIn("lever-timer-segment", [n for n, st in ps.studies(RELEASE).items() if "macOS" in st.systems])
        extra = ps.with_extras(ps.studies(RELEASE)["lever-cache"], ["cache-addr=abc123"])
        self.assertEqual([c.name for c in extra.configs][-2:], ["cache-addr-L0", "cache-addr-L1"])
        self.assertEqual(extra.levers, ("cache", "cache-addr"))
        idle = next(c for c in extra.commands if c.id == "cache.level0-idle-1280")
        self.assertIn("cache-addr-L1", [c.name for c in extra.configs_of(idle)], "the extra runs every row")
        for bad, why in ((["cache=x"], "of that role"), (["Bad=x"], "lower-case"), (["noequals"], "NAME=COMMIT")):
            with self.assertRaisesRegex(RuntimeError, why):
                ps.with_extras(ps.studies(RELEASE)["lever-cache"], bad)
        with self.assertRaisesRegex(RuntimeError, "a lever set's"):
            ps.with_extras(ps.studies(RELEASE)["C"], ["x=y"])

    def test_only_names_a_command_exactly_or_by_a_part(self):
        # plan's groups name ids exactly: `G.family_costs-1` is a part of `G.family_costs-15`'s id,
        # and a hold given it alone must not run the other (the D63 plan's holds put them apart).
        cgu = ps.studies(RELEASE)["lever-cgu"]

        def ids(only):
            return [c.id for c in ps.selected(cgu.commands, only)]

        self.assertEqual(ids("G.family_costs-1-1us"), ["G.family_costs-1-1us"])
        self.assertEqual(ids("G.tx_costs,G.family_costs-1-10us"), ["G.tx_costs", "G.family_costs-1-10us"])
        self.assertEqual(ids("G.family_costs-1-"), ["G.family_costs-1-1us", "G.family_costs-1-10us",
                                                    "G.family_costs-1-100us"], "a part: every match")
        self.assertEqual(ids("interp,cgu"), ["G.interp-reference", "G.interp-1", "cgu.build"])
        self.assertEqual(ids(None), [c.id for c in cgu.commands])
        self.assertEqual(ids("no-such-command"), [])

    def test_the_seed_is_the_first_that_moves_the_dispatch_loop(self):
        offsets = {None: 1600, "-C metadata=placement-1": 1600, "-C metadata=placement-2": 96,
                   "-C metadata=placement-3": 512}
        made = []

        def make(build):
            made.append(build.rustflags)
            return build.rustflags

        def hot(binary):
            return {"step": {"page_offset": offsets[binary]}, "send_at": {"page_offset": 7}}

        with contextlib.redirect_stdout(io.StringIO()):
            found = ps.find_seed(Path("."), Path("/b"), "c" * 40, 8, 60, None, False, hot=hot, make=make)
        self.assertEqual(found["seed"], 2)
        self.assertEqual(made, [None, "-C metadata=placement-1", "-C metadata=placement-2"])
        self.assertEqual([t["moved"] for t in found["tried"]], [False, True])
        offsets["-C metadata=placement-2"] = 1600
        with contextlib.redirect_stdout(io.StringIO()):
            none = ps.find_seed(Path("."), Path("/b"), "c" * 40, 2, 60, None, False, hot=hot, make=make)
        self.assertIsNone(none["seed"])

    def test_the_new_commands_argument_lists(self):
        binaries = ps.Binaries(Path("/t"), Path("/t/manytalk"), Path("/t/k.mtimage"), {"platform_costs": Path("/t/pc")},
                               effective=ps.Build("z", features=("manytalk/zeroed-semispaces",)))
        hold = ps.Hold(LINUX, 1.0, 0.1, None, 0.0, 2, 60.0, 0, 5, False, Path("/o"), None, None, None)
        switch = ps.Config("heap+switch-L0", run_args=("--zeroed-semispaces",))
        self.assertEqual(ps.argv_of(ps.Command("b", "build", "cargo build", (), "-"), binaries, hold, None, True),
                         ["cargo", "build", "--release", "-p", "manytalk", "--features", "zeroed-semispaces"])
        self.assertEqual(ps.argv_of(ps.Command("p", "probe", "manytalk run", ("--eval", "3 + 4"), "reference"),
                                    binaries, hold, None, True, switch),
                         [str(Path("/t/manytalk")), "run", "--reference", "--image", str(Path("/t/k.mtimage")),
                          "--zeroed-semispaces", "--eval", "3 + 4"])
        suite = ps.argv_of(ps.suite("s", 15), binaries, hold, Path("/o/r.json"), True, switch)
        self.assertEqual(suite[-3:], ["--workers", "15", "--zeroed-semispaces"])
        bench = ps.argv_of(ps.bench("x", "platform_costs", "--only", "interp"), binaries, hold, None, True, switch)
        self.assertEqual(bench[bench.index("--doit-flags") + 1], "--zeroed-semispaces")


STUB_REPORTING_MANYTALK = """#!/usr/bin/env python3
import json, os, sys
argv = sys.argv[1:]
out = argv[argv.index("-o") + 1]
with open(out, "w") as f:
    json.dump({"tests": []}, f)
with open(os.environ["MANYTALK_PLACEMENT_REPORT"], "a") as f:
    f.write("placement: options=" + os.environ.get("MT_PLACEMENT", "-") + " w0.hits=3 -- test --image x token=s\\n")
print("0 tests")
"""

STUB_DOIT_BENCH = """#!/usr/bin/env python3
import json, sys
print(json.dumps({"argv": sys.argv[1:]}))
print("- doit: 00ff cycles:u=12 clock=5400 min=5390 cpus=5 samples=3")
"""


def macho_binary(code: bytes) -> bytes:
    """A thin 64-bit Mach-O with one segment holding one section of instructions, ``code``."""
    at = 32 + 72 + 80
    header = struct.pack("<IiiIIII4x", 0xFEEDFACF, 0x0100000C, 0, 2, 1, 72 + 80, 0)
    segment = struct.pack("<II16sQQQQiiII", 0x19, 72 + 80, b"__TEXT", 0, 0, 0, at + len(code), 7, 5, 1, 0)
    section = struct.pack("<16s16sQQIIIIIIII", b"__text", b"__TEXT", 0, len(code), at, 2, 0, 0, 0x80000400, 0, 0, 0)
    return header + segment + section + code


def macho_with_data(code: bytes, data: bytes) -> bytes:
    """A thin 64-bit Mach-O with two segments: ``__TEXT`` holding ``__text`` (instructions, ``code``)
    and ``__DATA`` holding ``__data`` (no instructions, ``data``) — ADR-027 C.7's fixtures."""
    commands = 2 * (72 + 80)
    code_at = 32 + commands
    data_at = code_at + len(code)
    header = struct.pack("<IiiIIII4x", 0xFEEDFACF, 0x0100000C, 0, 2, 2, commands, 0)
    text_segment = struct.pack("<II16sQQQQiiII", 0x19, 72 + 80, b"__TEXT", 0, 0, 0, data_at, 7, 5, 1, 0)
    text = struct.pack("<16s16sQQIIIIIIII", b"__text", b"__TEXT", 0, len(code), code_at, 2, 0, 0, 0x80000400,
                       0, 0, 0)
    data_segment = struct.pack("<II16sQQQQiiII", 0x19, 72 + 80, b"__DATA", 0, 0, data_at, len(data), 3, 3, 1, 0)
    data_section = struct.pack("<16s16sQQIIIIIIII", b"__data", b"__DATA", 0, len(data), data_at, 3, 0, 0, 0,
                               0, 0, 0)
    return header + text_segment + text + data_segment + data_section + code + data


def elf_binary(code: bytes) -> bytes:
    """An ELF64 with a null section, ``.text`` (executable) holding ``code`` and ``.shstrtab``."""
    names = b"\0.text\0.shstrtab\0"
    text_at = 64
    names_at = text_at + len(code)
    headers_at = names_at + len(names)
    ident = b"\x7fELF" + bytes([2, 1, 1]) + bytes(9)
    header = ident + struct.pack("<HHIQQQIHHHHHH", 2, 62, 1, 0, 0, headers_at, 0, 64, 0, 0, 64, 3, 2)
    null = bytes(64)
    text = struct.pack("<IIQQQQIIQQ", 1, 1, 6, 0, text_at, len(code), 0, 0, 16, 0)
    strtab = struct.pack("<IIQQQQIIQQ", 7, 3, 0, 0, names_at, len(names), 0, 0, 1, 0)
    return header + code + names + null + text + strtab


def pe_binary(code: bytes) -> bytes:
    """A PE with no optional header and one code section, ``.text``, holding ``code``."""
    dos = b"MZ" + bytes(58) + struct.pack("<I", 64)
    coff = b"PE\0\0" + struct.pack("<HHIIIHH", 0x8664, 1, 0, 0, 0, 0, 0)
    raw_at = 64 + len(coff) + 40
    section = struct.pack("<8sIIIIIIHHI", b".text", len(code), 0x1000, len(code), raw_at, 0, 0, 0, 0, 0x60000020)
    return dos + coff + section + code


class FollowUpTests(unittest.TestCase):
    """ADR-025's amendment "placement" (H.2 to H.7; slice WS-P3.7): the follow-up's sets and
    builds, the run modes and the choices made from earlier records."""

    def test_the_code_sets_builds_and_rows(self):
        code = ps.studies(LINUX)["code"]
        self.assertEqual([c.name for c in code.configs],
                         ["default", "meta-1", "meta-2", "fn-16", "fn-32", "fn-64", "fn-128", "line-meta-1",
                          "line-all", "cgu-1"])
        self.assertEqual([b.tree for b in code.builds], [f"p{k:02}" for k in range(10)])
        builds = {b.name: b for b in code.builds}
        self.assertIsNone(builds["default"].rustflags)
        self.assertEqual(builds["meta-1"].rustflags, "-C metadata=placement-1")
        self.assertEqual(builds["fn-64"].rustflags, "-C llvm-args=-align-all-functions=6")
        self.assertEqual(builds["line-meta-1"].rustflags, "-C llvm-args=-align-all-functions=6 -C metadata=placement-1")
        self.assertIn("-align-loops=64", builds["line-all"].rustflags)
        self.assertEqual(builds["cgu-1"].cargo_env, (("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),))
        self.assertEqual(builds["fn-16"].drop_if_same, "default")
        self.assertEqual(code.rounds, 3)
        rows = {c.id: [x.name for x in code.configs_of(c)] for c in code.commands}
        self.assertEqual(rows["code.suite"], ["default", "meta-1", "fn-64"])
        self.assertEqual(rows["code.smt"], ["default", "meta-1", "meta-2", "fn-64", "cgu-1"])
        # The release machine's line is 128 bytes and it has no SMT row.
        mac = ps.studies(RELEASE)["code"]
        mac_builds = {b.name: b for b in mac.builds}
        self.assertEqual(mac_builds["line-meta-1"].rustflags,
                         "-C llvm-args=-align-all-functions=7 -C metadata=placement-1")
        self.assertIn("-align-loops=128", mac_builds["line-all"].rustflags)
        self.assertNotIn("code.smt", [c.id for c in mac.commands])
        self.assertEqual([c.name for c in ps.studies(RELEASE)["code2"].configs], ["default", "fn-128", "cgu-1"])
        chosen = ps.studies(LINUX, {"code2": ["line-all", "meta-2"]})["code2"]
        self.assertEqual([c.name for c in chosen.configs], ["default", "fn-64", "cgu-1", "line-all", "meta-2"])

    def test_the_stack_and_data_sets(self):
        items = ps.stage1_items()
        self.assertEqual(len(items), 36)
        self.assertEqual(items[:9], ["pad=0", "pad=2048", "pad=1024", "pad=3072", "pad=512", "pad=2560", "pad=1536",
                                     "pad=3584", "pad=0"])
        self.assertEqual(sorted({int(i[4:]) for i in items}), [128 * k for k in range(32)])
        self.assertEqual([k for k, i in enumerate(items) if i == "pad=0"], [0, 8, 17, 26, 35])
        linux = ps.studies(LINUX, {"stage2": [384, 2944, 1152, 64]})
        stack1 = linux["stack1"]
        self.assertEqual([(c.name, c.placement) for c in stack1.configs], [("aslr-off", "setarch")])
        self.assertEqual(stack1.commands[0].runs, 1)
        self.assertEqual(stack1.builds[0].features, ("manytalk/placement",))
        placements = linux["stack2"].commands[0].args
        self.assertEqual(placements[placements.index("--placements") + 1],
                         "pad=0,pad=384,pad=2944,pad=1152,pad=64,env=1280,env=2560")
        windows = ps.studies(WINDOWS, {"stage2": [384, 2944, 1152, 64]})["stack2"].commands[0].args
        self.assertEqual(windows[windows.index("--placements") + 1], "pad=0,pad=384,pad=2944,pad=1152,pad=64",
                         "the environment reaches no stack on Windows: no sizes there")
        self.assertEqual([c.pad for c in linux["stack2-chase"].configs], [0, 1280, 2560])
        counts = linux["data-counts"]
        suite = counts.commands[1]
        self.assertTrue(suite.report)
        self.assertEqual(dict(suite.env), {"MT_PLACEMENT": "shift=00,offset=none,pad=0000"})
        self.assertEqual([c.name for c in linux["data-random"].configs], ["aslr-on", "aslr-off"])
        self.assertEqual([c.name for c in ps.studies(RELEASE)["data-random"].configs], ["as-is"])
        self.assertEqual([c.name for c in linux["zero"].configs], ["default", "placement"])
        self.assertTrue(linux["clock"].commands[0].sampler)
        self.assertEqual(linux["perf-check"].configs[1].bench_args, ("--perf", ps.PERF_EVENTS))
        # D59 (question 6): V4's pinned builds over the rows V4 did not run — P3.5's items 3 and 4,
        # three rounds of the set's five (the integrator) —, ids `--only` splits by.
        v4 = ps.studies(WINDOWS)["pinned-V4"]
        self.assertEqual([c.name for c in v4.configs], ["fn-64", "line-meta-1", "zeroed-fn-64", "zeroed-line-meta-1"])
        self.assertEqual([c.id for c in v4.commands],
                         ["pinned-V4.interp", "pinned-V4.suite", "pinned-V4.arm-sched", "pinned-V4.arm-tx",
                          "pinned-V4.arm-family", "pinned-V4.arm-retry"])
        self.assertEqual([c.args for c in v4.commands[2:]],
                         [("--only", "futures-demo,futures-loops,publication", "--workers", "1"),
                          ("--only", "rollback,plain"), ("--only", "layers"), ("--only", "retry")])
        self.assertEqual((v4.rounds, [c.rounds for c in v4.commands]), (5, [None, None, 3, 3, 3, 3]))
        self.assertNotIn("pinned-V4-arm", ps.studies(WINDOWS))

    def test_windows_rustflags_begin_with_the_configs(self):
        with tempfile.TemporaryDirectory() as tmp:
            tree = Path(tmp)
            (tree / ".cargo").mkdir()
            (tree / ".cargo" / "config.toml").write_text(
                '[target.x86_64-pc-windows-msvc]\nrustflags = ["-C", "target-feature=+crt-static", '
                '"-C", "link-arg=/STACK:8388608"]\n', encoding="utf-8")
            build = ps.Build("fn-64", rustflags="-C llvm-args=-align-all-functions=6",
                             cargo_env=(("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),))
            env = ps.cargo_env(build, tree, windows=True, target="x86_64-pc-windows-msvc")
            self.assertEqual(env["RUSTFLAGS"], "-C target-feature=+crt-static -C link-arg=/STACK:8388608 "
                                               "-C llvm-args=-align-all-functions=6")
            self.assertEqual(env["CARGO_PROFILE_RELEASE_CODEGEN_UNITS"], "1")
            self.assertNotIn("RUSTFLAGS", ps.cargo_env(ps.Build("default"), tree, windows=True,
                                                       target="x86_64-pc-windows-msvc"),
                             "the default build keeps the config's flags by setting none")
            mapped = ps.cargo_env(ps.Build("default"), tree, windows=True, target="x86_64-pc-windows-msvc",
                                  map_file=True)
            self.assertTrue(mapped["RUSTFLAGS"].endswith("-C link-arg=/MAP"))
            self.assertEqual(ps.cargo_env(build, tree, windows=False)["RUSTFLAGS"], "-C llvm-args=-align-all-functions=6")

    def test_setarch_is_a_linux_placement(self):
        self.assertEqual(ps.placement_prefix("setarch", linux_topology(), windows=False),
                         ["setarch", ps.platform.machine() or "x86_64", "-R"])
        with self.assertRaisesRegex(RuntimeError, "Linux's"):
            ps.placement_prefix("setarch", windows_topology(), windows=True)
        self.assertEqual(ps.placement_record("setarch", None)["name"], "setarch")

    def test_a_bench_gets_the_holds_counts_clock_and_warm_rule(self):
        binaries = ps.Binaries(Path("/t"), Path("/t/manytalk"), Path("/t/k.mtimage"),
                               {"platform_costs": Path("/t/pc")})
        hold = ps.Hold(LINUX, 1.0, 0.1, None, 0.0, 2, 60.0, 0, 5, False, Path("/o"), None, None, None,
                       perf="cycles:u", clock_peak=5420.4, warm_ms=300, runs_given=False)
        fixed = ps.Command("x", "bench", "platform_costs", ("--only", "interp"), "1", runs=1)
        argv = ps.argv_of(fixed, binaries, hold, None, False, ps.Config("perf", bench_args=("--tries", "3")))
        self.assertEqual(argv[:4], [str(Path("/t/pc")), "--bench", "--runs", "1"], "the command's own runs")
        self.assertIn("--perf", argv)
        self.assertEqual(argv[argv.index("--clock-peak") + 1], "5420")
        self.assertEqual(argv[argv.index("--warm-ms") + 1], "300")
        self.assertEqual(argv[-2:], ["--tries", "3"])
        warm_test = ps.Command("w", "bench", "platform_costs", ("--warm-ms", "0,3000"), "1")
        self.assertEqual(ps.argv_of(warm_test, binaries, hold, None, False).count("--warm-ms"), 1,
                         "a command's own --warm-ms wins")
        given = ps.Hold(LINUX, 1.0, 0.1, None, 0.0, 2, 60.0, 0, 4, False, Path("/o"), None, None, None)
        self.assertEqual(ps.argv_of(fixed, binaries, given, None, False)[3], "4", "--runs given wins")
        suite = ps.argv_of(ps.suite("s", None, report=True), binaries, hold, Path("/o/r.json"), False,
                           perf_file=Path("/o/p.csv"))
        self.assertEqual(suite[:9], ["perf", "stat", "-x", ",", "-e", "cycles:u", "-o", str(Path("/o/p.csv")), "--"])

    def test_the_readers_of_binaries_and_of_perf(self):
        code = b"\x90\xc3\x0f\x0b"
        with tempfile.TemporaryDirectory() as tmp:
            for name, data in (("macho", macho_binary(code)), ("elf", elf_binary(code)), ("pe", pe_binary(code))):
                path = Path(tmp) / name
                path.write_bytes(data)
                digest = ps.code_digest(path)
                self.assertEqual((digest["sha256"], digest["bytes"]), (hashlib.sha256(code).hexdigest(), 4), name)
            (Path(tmp) / "text").write_text("no executable")
            self.assertIsNone(ps.code_digest(Path(tmp) / "text"))
        nm = ("0000000100099ec0 t <mt_interp::Interpreter>::send_at::<mt_authority::mode::Plain>\n"
              "000000010010246c t mt_interp::exec::step::<mt_authority::mode::Plain>\n"
              "00000001000fd9dc t mt_interp::exec::step::<mt_interp::transactions::Speculative>\n")
        hot = ps.hot_functions_from_nm(nm, 16384)
        self.assertEqual(hot["step"], {"address": "0x10010246c", "page_offset": 0x246c})
        self.assertEqual(hot["send_at"]["page_offset"], 0x1ec0)
        mapped = ps.hot_functions_from_map(
            " 0001:00012345       _RINvNtCs8IaHl44ZWGx_9mt_interp4exec4stepNtNtCsx_12mt_authority4mode5PlainEB4_ "
            "0000000140013345 f   mt_interp.o\n", 4096)
        self.assertEqual(mapped["step"]["page_offset"], 0x345)
        with tempfile.TemporaryDirectory() as tmp:
            csv = Path(tmp) / "p.csv"
            csv.write_text("# started on …\n\n12345,,cycles:u,1000,100.00,,\n<not counted>,,op_cache:u,0,0.00,,\n")
            self.assertEqual(ps.read_perf_csv(csv), {"cycles:u": 12345.0, "op_cache:u": None})
        table = ("| placement | CPUs | ramp | clock | peak | ns | cycles | interval |\n|---|\n"
                 "| unpinned | 7 | 0.0 | 5420.0 | 5476.0 | 0.170 | 0.92 | 1–2 |\n"
                 "| best | 3 | 0.0 | 5422.0 | 5478.5 | 0.170 | 0.92 | 3–4 |\n")
        self.assertEqual(ps.peak_from_probe(table), 5478.5)

    def test_the_windows_samplers_clock_by_interval(self):
        # Two instances; "0,3" busy through the interval at a ratio of 1.5625 of 3 200 MHz.
        def sample(t, n):
            return (t, {"0,3": (156.25 * n, 100.0 * n, 3200.0, 100.0 * n, 100.0 * n),
                        "0,4": (100.0 * n, 100.0 * n, 3200.0, 1.0 * n, 100.0 * n)})
        samples = [sample(1000 + 500 * k, k + 1) for k in range(6)]
        stdout = "clock-load: place=best start_ms=1400 end_ms=3600 mask=8\n"
        (interval,) = ps.clock_intervals(stdout, samples)
        self.assertEqual((interval["instance"], interval["peak_mhz"], interval["after_mhz"]), ("0,3", 5000.0, 5000.0))
        self.assertEqual(interval["utility"], 1.0)
        parsed = ps.parse_samples("1700000000000 0,3|1|2|3200|4|5;0,4|1|2|3200|4|5\nnot a sample\n")
        self.assertEqual(parsed, [(1700000000000, {"0,3": (1.0, 2.0, 3200.0, 4.0, 5.0),
                                                   "0,4": (1.0, 2.0, 3200.0, 4.0, 5.0)})])
        # PowerShell reads `WriteLine('{0} {1}' -f $t, $x)` as two arguments of WriteLine, the
        # format given one value (a FormatError, no line at all): the format stands in parentheses.
        self.assertIn("WriteLine(('{0} {1}' -f $t, ($rows -join ';')))", ps.WINDOWS_SAMPLER)

    def test_stage_two_and_the_second_session_are_chosen_from_records(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            lines = ["| run | row | executor | configuration | ms | bracket | report | counts and clock |"]
            ms = {0: 100.0, 128: 101.0, 256: 110.0, 384: 99.0, 512: 104.0, 640: 92.0, 768: 100.5}
            k = 0
            for pad, value in ms.items():
                for row in ("loop", "send"):
                    k += 1
                    lines.append(f"| {k} | {row} | reference | pad={pad} | {value} | - | - | - |")
            records = [{"kind": "run", "command": "stack1.interp", "status": 0, "stdout": "\n".join(lines)}]
            def table(build, loop, send):
                return "\n".join([
                    "| row | what | executor | environment | iterations | ms, median (range) | ns | op |",
                    f"| loop | `1 to: n do: [ :i | x := i ]` | reference | 0 bytes | 4000000 | {loop} ({loop}–{loop}) | 1 | - |",
                    f"| send | `x := i yourself` | reference | 0 bytes | 4000000 | {send} ({send}–{send}) | 2 | 3 |"])
            for build, loop, send in (("default", 100, 200), ("meta-1", 103, 204), ("meta-2", 98, 199),
                                      ("fn-64", 120, 240), ("line-all", 107, 215), ("cgu-1", 80, 160)):
                records.append({"kind": "run", "command": "code.interp", "status": 0, "config": build,
                                "stdout": table(build, loop, send)})
            (directory / "runs.jsonl").write_text("\n".join(json.dumps(r) for r in records) + "\n")
            self.assertEqual(ps.stage2_pads(directory), [256, 640, 512, 128])
            self.assertEqual(ps.code2_builds(directory, LINUX), ["line-all", "meta-2"],
                             "the slowest and the fastest beside default, fn-64 and cgu-1")
            with self.assertRaisesRegex(RuntimeError, "no records"):
                ps.stage2_pads(directory / "missing")


def interp_table(rows: dict[tuple[str, str], float]) -> str:
    """An `interp` main table with the given ms per (row, executor)."""
    lines = ["## one core's interpreter throughput (ADR-025 B.2 `interp`): loops through `manytalk run`", "",
             "| row | what | executor | environment | iterations | ms, median (range) | ns per iteration | "
             "ns per operation, over `loop` |", "|---|---|---|---|---:|---:|---:|---:|"]
    for (row, executor), ms in rows.items():
        lines.append(f"| {row} | `x := i`: a store | {executor} | 0 bytes | 1000 | {ms} ({ms}–{ms}) | {ms * 1000} | - |")
    lines += ["", "| row | brackets |", "|---|---|", "| loop, reference | 1.0/1.0 |", "",
              "The section's timed runs: 2 runs, 0 repeated, 0 kept marked; readings 1.0 to 1.0 %."]
    return "\n".join(lines)


class PlanAndKeepTests(unittest.TestCase):
    """ADR-026 B.6 items 3 and 4 (slice WS-P4.1): the holds' model and the levers' verdicts."""

    def test_the_holds_are_projected_and_split(self):
        study = ps.Study("S", "a stand-in variant", (ps.bench("S.bench", "platform_costs"), ps.suite("S.suite", None)),
                         configs=(ps.Config("a"), ps.Config("b", 1)), builds=(ps.Build("a"), ps.Build("b")), rounds=5)
        bench_out = "\n".join(["_x: CPU usage (user + sys) 1.0 % before, 1.0 % after; 2.0 s_"] * 2
                               + ["The section's timed runs: 4 runs, 0 repeated, 0 kept marked; readings 1.0 to 1.0 %."])
        records = [{"kind": "hold", "set": "S", "timing": {"prepare_s": 10.0, "floor_s": 20.0}}]
        for config in ("a", "b"):
            records.append({"kind": "run", "set": "S", "command": "S.bench", "config": config, "status": 0,
                            "seconds": 100.0, "reading_s": {"before": 2.0, "after": 2.0}, "stdout": bench_out,
                            "argv": ["/t/platform_costs-0123456789abcdef", "--bench"]})
            records.append({"kind": "run", "set": "S", "command": "S.suite", "config": config, "status": 0,
                            "seconds": 60.0, "reading_s": {"before": 2.0, "after": 2.0}, "stdout": "",
                            "argv": ["/t/manytalk", "test", "--image", "k", "--coverage", "-o", "r.json"]})
        shares = {"benches": {"platform_costs": 0.5}, "suite": 0.5, "settle_readings": 0.0}
        plan = ps.plan_holds(study, records, "macOS", shares=shares)
        # A bench invocation: 100 s and two readings of 2 s; its four runs' execution (100 − 2 × 10)
        # / 8 = 10 s each, half of them repeated with a reading: 24 s. A suite: 64 s and half again.
        self.assertEqual([(c["id"], c["rounds"], c["seconds"]) for h in plan["holds"] for c in h["commands"]],
                         [("S.bench", 5, 1280.0), ("S.suite", 5, 960.0)])
        self.assertEqual((plan["fixed_s"], len(plan["holds"]), plan["holds"][0]["minutes"]), (30.0, 1, 37.8))
        split = ps.plan_holds(study, records, "macOS", shares=shares, split=30.0)
        self.assertEqual([h["only"] for h in split["holds"]], ["S.bench", "S.suite"])
        self.assertEqual([h["minutes"] for h in split["holds"]], [21.8, 16.5])
        self.assertEqual(ps.plan_holds(study, records, "macOS", runs=2)["holds"][0]["commands"][1]["rounds"], 2)
        # A command split since the records were made takes its share of the run it came from.
        saved = dict(ps.SPLIT_FROM)
        ps.SPLIT_FROM.update({"S.bench-1": ("S.bench", 0.5), "S.bench-2": ("S.bench", 0.5)})
        try:
            split_study = ps.Study("S", "split", (ps.bench("S.bench-1", "platform_costs"),
                                                  ps.bench("S.bench-2", "platform_costs"), ps.suite("S.suite", None)),
                                   configs=study.configs, builds=study.builds, rounds=5)
            shared = ps.plan_holds(split_study, records, "macOS", shares=shares)
            alone = ps.plan_holds(replace(split_study, commands=split_study.commands[1:]), records, "macOS",
                                  shares=shares)
        finally:
            ps.SPLIT_FROM.clear()
            ps.SPLIT_FROM.update(saved)
        # Since ADR-027 C.1 the share takes the bench's part and each half pays the driver's two
        # readings whole: 0.5 × (128 − 4) + 4 = 66 s an invocation.
        self.assertEqual([(c["id"], c["seconds"]) for h in shared["holds"] for c in h["commands"]],
                         [("S.bench-1", 660.0), ("S.bench-2", 660.0), ("S.suite", 960.0)])
        self.assertEqual([(c["id"], c["seconds"]) for h in alone["holds"] for c in h["commands"]],
                         [("S.bench-2", 660.0), ("S.suite", 960.0)], "a sibling's share whatever is left")
        # A set without runs of its own takes the same commands' runs in other sets.
        other = [dict(r, set="O") if r.get("kind") == "run" else r for r in records]
        borrowed = ps.plan_holds(study, other, "macOS", shares=shares)
        self.assertEqual((borrowed["borrowed"], borrowed["minutes"]), (["S.bench", "S.suite"], 37.8))
        self.assertEqual(ps.bench_name(records[1]), "platform_costs")
        self.assertEqual(ps.bench_name(records[2]), "suite")
        windows = {"argv": ["C:\\t\\k1\\target\\release\\deps\\platform_costs-0123456789abcdef.exe"]}
        self.assertEqual(ps.bench_name(windows), "platform_costs", "a Windows record read on the Mac")
        held = [dict(records[1], stdout="3 runs, 1 repeated, 0 kept marked", readings={"before": [2.0, 0.5]}),
                dict(records[2], **{"try": 2, "readings": {"before": [0.5]}})]
        self.assertEqual(ps.repeat_shares(held), {"benches": {"platform_costs": 1 / 3}, "suite": 1.0,
                                                  "settle_readings": 0.5})

    def test_the_levers_verdicts(self):
        records = [{"kind": "hold", "set": "lever-cache", "machine": {"system": "macOS", "model": "Mac16,6"}}]
        # The reference suite: the cache 3 % faster at both layouts, the layouts 0.5 % apart.
        suite = {("base", "L0"): [100.0, 101.0, 100.0], ("base", "L1"): [100.5, 100.5, 101.0],
                 ("cache", "L0"): [97.0, 97.0, 97.5], ("cache", "L1"): [97.5, 97.5, 97.0]}
        # interp's loop 12 % slower under the cache at both layouts, nothing else moving: above 1 + σ
        # (at one layout alone the lever's own layout move would be σ, A.1).
        loops = {("base", "L0"): 50.0, ("base", "L1"): 50.0, ("cache", "L0"): 56.0, ("cache", "L1"): 56.0}
        for (build, layout), values in suite.items():
            for k, seconds in enumerate(values):
                records.append({"kind": "run", "set": "lever-cache", "command": "G.suite-reference",
                                "config": f"{build}-{layout}", "round": k, "status": 0, "seconds": seconds,
                                "argv": ["/t/manytalk", "test", "--coverage"], "kind_of_command": "suite"})
                records.append({"kind": "run", "set": "lever-cache", "command": "G.interp", "config": f"{build}-{layout}",
                                "round": k, "status": 0, "seconds": 9.0, "kind_of_command": "bench",
                                "argv": ["/t/platform_costs-0123456789abcdef"],
                                "stdout": interp_table({("loop", "reference"): loops[(build, layout)]})})
        verdicts = ps.keep_verdicts(records)
        cache = verdicts["macOS lever-cache"]["levers"]["cache"]
        row = cache["rows"]["G.suite-reference | wall, s"]
        self.assertAlmostEqual(row["rho0"], 0.97)
        self.assertAlmostEqual(row["rho1"], 97.5 / 100.5)
        self.assertAlmostEqual(row["sigma"], 0.01, msg="the runs' range, 1 % of the base's L0 median")
        self.assertTrue(cache["i"], "3 % at both layouts, below 1 − σ")
        loop = cache["rows"]["G.interp | one core's interpreter throughput | row: loop / x := i / reference / 0 bytes / "
                             "1000 | ms, median (range)"]
        self.assertAlmostEqual(loop["rho1"], 1.12)
        self.assertEqual(cache["ii_rows_above"], sorted(r for r in cache["rows"] if r.startswith("G.interp")),
                         "the loop's time columns, ms and ns per iteration")
        self.assertFalse(cache["ii"])
        self.assertEqual(ps.lever_family("cache-addr"), "cache")
        self.assertEqual(ps.lever_family("heap+lto"), "heap", "a bare heap+lto reads as the heap's (C.4)")
        self.assertIsNone(ps.lever_family("heap+switch"), "D62's switch is data (ADR-027 A.2)")
        self.assertIsNone(ps.lever_family("candidate"))
        mean = ps.mean_row({"a": {("base", "L0"): [1.0], ("base", "L1"): [1.0], ("x", "L0"): [0.9], ("x", "L1"): [0.9]},
                            "b": {("base", "L0"): [4.0], ("base", "L1"): [4.0], ("x", "L0"): [3.6],
                                  ("x", "L1"): [3.6]}}, "x")
        self.assertAlmostEqual(mean["rho0"], 0.9)
        self.assertEqual(ps.time_columns(["row", "ms, median (range)", "ns per operation, over `loop`",
                                          "speed-up over the inline loop", "elapsed, ms", "runs (ms)"]), [1, 4])
        plain = {"stdout": "## the `Plain` path (C.1): the loop\n| build | runs (ms) | median, ms |\n|---|---|---:|\n"
                           "| this build (/a/builds/k1/target/release/manytalk) | 3083, 3056 | 3083 |\n",
                 "argv": ["/t/tx_costs-0123456789abcdef"], "kind_of_command": "bench"}
        self.assertEqual(ps.row_values(plain), {"the Plain path | build: this build | median, ms": 3083.0},
                         "the binary's path is no part of the row's name")


def timer_and_allocations(per_sleep: float, small_ns: float) -> str:
    """`platform_costs --only timer` and `--only commit`'s tables in their own shapes."""
    return "\n".join([
        "## the timed waits' overshoot (ADR-025 B.2 `timer`)", "",
        "| `SystemClock sleepMillis: 1` × 200 | executor | ms, median (range) | ms per sleep | overshoot per sleep, µs |",
        "|---|---|---:|---:|---:|",
        f"| N2.1's probe | reference | {per_sleep * 200} ({per_sleep * 200}–{per_sleep * 200}) | {per_sleep} | 10 |",
        f"| N2.1's probe | 1 worker | {per_sleep * 200} ({per_sleep * 200}–{per_sleep * 200}) | {per_sleep} | 10 |",
        "", "## commit and first touch (ADR-025 B.2 `commit`)", "",
        "| small allocations (64 bytes, allocated and freed) | threads | per thread | ns per allocation and free, "
        "median (range) |", "|---|---:|---:|---:|",
        f"| the system allocator | 1 | 100000 | {small_ns} ({small_ns}–{small_ns}) |",
        f"| the system allocator | 15 | 100000 | {small_ns} ({small_ns}–{small_ns}) |"])


class TimerAndSegmentRulesTests(unittest.TestCase):
    def test_the_timer_s_probe_and_the_segment_heap_s_allocations(self):
        records = [{"kind": "hold", "set": "lever-timer-segment",
                    "machine": {"system": "Windows", "model": None, "processor": "AMD"}}]
        values = {"base": (15.75, 100.0), "timer": (2.1, 100.0), "segment": (15.75, 60.0)}
        for build, (sleep, small) in values.items():
            for layout in ("L0", "L1"):
                for k in range(3):
                    records.append({"kind": "run", "set": "lever-timer-segment", "command": "ts.timer",
                                    "config": f"{build}-{layout}", "round": k, "status": 0, "seconds": 9.0,
                                    "kind_of_command": "bench", "argv": ["/t/platform_costs-0123456789abcdef"],
                                    "stdout": timer_and_allocations(sleep, small)})
        report = ps.keep_verdicts(records)["Windows lever-timer-segment"]
        self.assertEqual(report["machine"]["model"], "AMD")
        timer = report["levers"]["timer"]
        self.assertEqual(len(timer["probe_ms_a_sleep"]), 4, "both executors at both layouts")
        self.assertTrue(timer["i"], "2.1 ms a sleep, at most 2.5")
        segment = report["levers"]["segment"]
        self.assertFalse(report["levers"]["segment"].get("probe_ms_a_sleep"))
        self.assertIn("i", segment)
        # The commit rows live in ts.timer's output here: the rule reads rows of a commit command.
        self.assertFalse(segment["i"])
        for record in records[1:]:
            record["command"] = "ts.commit-process-spawn"
        segment = ps.keep_verdicts(records)["Windows lever-timer-segment"]["levers"]["segment"]
        self.assertTrue(segment["i"], "the small allocations 40 % faster at both layouts")


def lever_runs(set_name: str, command: str, values: dict[str, float], rounds: int = 3) -> list[dict]:
    """Runs of one command in a lever set, ``values`` a configuration's seconds every round: a suite's
    wall time, or `interp`'s loop under the reference executor for a ``G.interp…`` command."""
    out = []
    for config, value in values.items():
        for k in range(rounds):
            run = {"kind": "run", "set": set_name, "command": command, "config": config, "round": k, "status": 0}
            if command.startswith("G.interp"):
                run.update(seconds=9.0, kind_of_command="bench", argv=["/t/platform_costs-0123456789abcdef"],
                           stdout=interp_table({("loop", "reference"): value}))
            else:
                run.update(seconds=value, kind_of_command="suite", argv=["/t/manytalk", "test", "--coverage"])
            out.append(run)
    return out


def at_both(**builds: float) -> dict[str, float]:
    """Each build's value at L0 and L1 alike."""
    return {f"{b.replace('_', '-')}-{layout}": v for b, v in builds.items() for layout in ("L0", "L1")}


class LeanGuardsTests(unittest.TestCase):
    """The owner's decision D63 (2026-11-05; ADR-026 C.3, C.4): each machine's lever sets, an extra
    pair on some rows alone, and keep's reading of them."""

    def test_each_machine_s_sets_as_d63_runs_them(self):
        win, mac = ps.studies(WINDOWS), ps.studies(RELEASE)

        def ids(st):
            return [c.id for c in st.commands]

        def under(st, cid):
            return [c.name for c in st.configs_of(next(c for c in st.commands if c.id == cid))]

        def rounds(st, cid):
            return next(c for c in st.commands if c.id == cid).rounds

        # The owner's Windows machine: each lever on its own target rows and prices alone.
        self.assertEqual(ids(win["lever-cgu"]), ["G.interp-reference", "G.interp-1", "G.suite-reference", "cgu.build"])
        heap = win["lever-heap"]
        self.assertEqual(ids(heap), ["G.interp-reference", "G.interp-1", "G.suite-reference", "G.tx_costs",
                                     "heap.gc_costs", "heap.commit", "heap.d59-sched", "heap.d59-layers", "heap.charge"])
        self.assertEqual(under(heap, "heap.charge")[-4:], ["zeroed-L0", "zeroed-L1", "heap+switch-L0", "heap+switch-L1"],
                         "the references on every target row of the heap")
        self.assertNotIn("heap+switch-L0", under(heap, "heap.commit"))
        ts = win["lever-timer-segment"]
        self.assertEqual(ids(ts), ["G.suite-reference", "G.suite-63-default", "ts.timer", "ts.commit-process-spawn",
                                   "ts.suite-15"])
        self.assertEqual(under(ts, "ts.timer"), ["base-L0", "base-L1", "timer-L0", "timer-L1"])
        self.assertEqual(under(ts, "G.suite-reference"), ["base-L0", "base-L1", "segment-L0", "segment-L1"])
        self.assertEqual(len(under(ts, "G.suite-63-default")), 6, "the timer's price, the segment heap's target")
        self.assertEqual(ids(win["lever-cache"]), ["G.interp-reference", "G.interp-1", "G.suite-reference",
                                                   "cache.suite-15", "G.suite-63-default", "cache.level0-idle-0",
                                                   "cache.level0-idle-1280", "cache.level0-idle-2560"])
        candidate = win["lever-candidate"]
        self.assertIn("G.family_costs-15-100us", ids(candidate), "the guard rows once, in the candidate's session")
        self.assertEqual((rounds(candidate, "G.family_costs-1-1us"), rounds(candidate, "G.tx_costs")), (3, None))
        # The release machine: the guard rows at three rounds beside the targets at their own, the
        # crate alone on its targets; the heap's rows all A.1 (ii)'s there.
        cgu = mac["lever-cgu"]
        self.assertEqual(ids(cgu)[:7], ["G.interp-reference", "G.interp-1", "G.suite-reference",
                                        "G.suite-15-default", "G.tx_costs", "G.family_costs-1-1us",
                                        "G.family_costs-1-10us"])
        self.assertEqual((rounds(cgu, "G.interp-1"), rounds(cgu, "G.tx_costs"), rounds(cgu, "cgu.build")), (None, 3, 3))
        self.assertEqual(under(cgu, "G.tx_costs"), ["base-L0", "base-L1", "cgu-all-L0", "cgu-all-L1"])
        self.assertIn("cgu-interp-L1", under(cgu, "G.suite-reference"))
        self.assertEqual({rounds(mac["lever-heap"], c) for c in ids(mac["lever-heap"])}, {3})
        cache = mac["lever-cache"]
        self.assertEqual((rounds(cache, "G.suite-15-default"), rounds(cache, "G.family_costs-15-10us")), (None, 3),
                         "15 workers, the Mac's default, a target")
        self.assertEqual(ps.studies(RELEASE)["lever-candidate"].commands, mac["lever-candidate"].commands)

    def test_an_extra_pair_on_some_rows_alone(self):
        heap = ps.with_extras(ps.studies(WINDOWS)["lever-heap"], ["heap-c=abc123"], "G.interp,G.suite-reference")
        for cid, runs in (("G.interp-1", True), ("G.suite-reference", True), ("heap.gc_costs", False),
                          ("G.tx_costs", False)):
            command = next(c for c in heap.commands if c.id == cid)
            self.assertEqual("heap-c-L0" in [c.name for c in heap.configs_of(command)], runs, cid)
        commit = next(c for c in heap.commands if c.id == "heap.commit")
        self.assertNotIn("heap+switch-L0", [c.name for c in heap.configs_of(commit)], "its own skips kept")
        everywhere = ps.with_extras(ps.studies(RELEASE)["lever-heap"], ["heap-c=abc123"])
        self.assertTrue(all("heap-c-L1" in [c.name for c in everywhere.configs_of(c)] for c in everywhere.commands))
        with self.assertRaisesRegex(RuntimeError, "no --extra given"):
            ps.with_extras(ps.studies(WINDOWS)["lever-heap"], [], "G.interp")
        with self.assertRaisesRegex(RuntimeError, "no command"):
            ps.with_extras(ps.studies(WINDOWS)["lever-heap"], ["heap-c=abc123"], "no-such-command")

    def test_keep_reads_the_heap_s_extra_tip_against_zeroed(self):
        hold = {"kind": "hold", "set": "lever-heap", "machine": {"system": "Windows", "processor": "AMD"}}
        # (d) at V4's numbers, (c) 10 % above them on the rows it ran, the collector's row without it.
        records = ([hold] + lever_runs("lever-heap", "G.suite-reference", at_both(base=100.0, zeroed=80.0, heap=80.0,
                                                                                    heap_c=88.0))
                   + lever_runs("lever-heap", "G.interp-reference", at_both(base=50.0, zeroed=40.0, heap=40.0,
                                                                              heap_c=44.0))
                   + lever_runs("lever-heap", "heap.gc_costs", at_both(base=10.0, zeroed=8.0, heap=8.0)))
        levers = ps.keep_verdicts(records)["Windows lever-heap"]["levers"]
        self.assertTrue(levers["heap"]["i"])
        self.assertEqual(len(levers["heap"]["against_zeroed"]), 4, "the suite, interp's two times, the collector")
        tip = levers["heap-c"]
        self.assertEqual(tip["family"], "heap")
        # Since ADR-027 C.4 the heap reads against the base (D62 item 4): (c) at 0.88 of it passes,
        # its remainder against zeroed-semispaces, 1.10, recorded beside it.
        self.assertTrue(tip["i"], "the suite and interp at 0.88 of the base's")
        self.assertEqual({row.split(" | ")[0] for row in tip["against_zeroed"]}, {"G.suite-reference",
                                                                                    "G.interp-reference"})
        self.assertTrue(all(abs(r["rho0"] - 1.1) < 1e-9 for r in tip["against_zeroed"].values()))
        self.assertEqual(tip["ii_commands"], ["G.interp-reference", "G.suite-reference"])
        self.assertNotIn("i", levers["zeroed"], "a reference has no rule of its own")

    def test_keep_reads_the_crate_alone_through_the_whole_build_on_its_other_rows(self):
        hold = {"kind": "hold", "set": "lever-cgu", "machine": {"system": "macOS", "model": "Mac16,6"}}

        def verdicts(tx_whole: float):
            records = ([hold] + lever_runs("lever-cgu", "G.suite-reference", at_both(base=100.0, cgu_all=97.0,
                                                                                       cgu_interp=98.0))
                       + lever_runs("lever-cgu", "G.tx_costs", at_both(base=30.0, cgu_all=tx_whole)))
            return ps.keep_verdicts(records)["macOS lever-cgu"]["levers"]

        levers = verdicts(33.0)
        alone = levers["cgu-interp"]
        self.assertEqual(alone["ii_commands"], ["G.suite-reference"])
        self.assertTrue(alone["ii_own"])
        self.assertEqual(alone["ii_proxy"]["commands"], ["G.tx_costs"])
        self.assertEqual(alone["ii_proxy"]["rows_above"], ["G.tx_costs | wall, s"])
        self.assertFalse(alone["ii"], "the whole build's loss on a row the crate alone did not run")
        self.assertFalse(levers["cgu-all"]["ii"])
        self.assertNotIn("ii_proxy", levers["cgu-all"])
        self.assertTrue(verdicts(29.9)["cgu-interp"]["ii"])


KEEP_FIXTURES = Path(__file__).resolve().parent / "fixtures" / "keep"


def fixture_runs(name: str, command: str, set_name: str = "lever-heap", layouts=("L0",)) -> list[dict]:
    """A fixture's runs, cut from the round's records (`# run CONFIG` blocks of a run's output, the
    tables keep reads; no path, no account), one record each — at L0, or also as L1's stand-in."""
    text = (KEEP_FIXTURES / f"{name}.txt").read_text(encoding="utf-8")
    blocks = re.split(r"^# run (\S+)\n", text, flags=re.M)[1:]
    out = []
    for config, stdout in zip(blocks[::2], blocks[1::2]):
        build = ps.level_of(config)[0]
        for layout in layouts:
            out.append({"kind": "run", "set": set_name, "command": command, "config": f"{build}-{layout}",
                        "round": 0, "status": 0, "kind_of_command": "bench",
                        "argv": ["/t/platform_costs-0123456789abcdef"], "stdout": stdout, "_part": "H"})
    return out


def paired(read: dict) -> bool:
    """Whether every row of a command's reading has values under every configuration of its part."""
    return all(have == read["configs"][part] for part, names in read["present"].items() for have in names.values())


class KeepReadingTests(unittest.TestCase):
    """keep's reading of the benches' tables (ADR-026 B.6 item 4, A.1), on fixtures cut from the
    round's records: a row named by its parameter cells alone (WS-P4.3's findings on `gc_costs`, the
    timer, the process starts and the spawns), the time columns' colon form and the columns that share
    a unit (`commit`'s second semispace and warm writes), code spans stripped, a cell split outside
    them, one try a run (WS-P4.2's finding 3), level0_costs' idle rows (its finding 4), the unpaired
    rows named."""

    def test_gc_costs_rows_are_named_by_their_parameters_and_pair(self):
        # The pause per collection and the live heap are measured, not a row's name: every row of
        # the three configurations pairs (before, each run named its own rows).
        read = ps.command_rows(fixture_runs("gc-costs", "heap.gc_costs"))
        self.assertTrue(paired(read))
        self.assertEqual(len(read["rows"]), 9, "nine heaps, one time column (the pause per MB live)")
        name = next(n for n in read["rows"] if "1000.0 / 7282000 / 15 workers / 5" in n)
        self.assertTrue(name.startswith("garbage collection | graph, MB: 1000.0 / 7282000 / 15 workers / 5"), name)
        self.assertTrue(name.endswith("| ms of pause per MB live"))
        self.assertFalse(any("835.80" in n or "14.45" in n for n in read["rows"]), "no measured cell in a name")

    def test_the_timer_s_waits_by_their_asked_time_and_statistics(self):
        # `asked, ms` is a parameter (the same in every run), `overshoot µs: minimum` a time column in
        # its colon form with its statistics after it; the waits' code spans name their rows.
        read = ps.command_rows(fixture_runs("timer", "ts.timer", "lever-timer-segment"))
        self.assertTrue(paired(read))
        overshoot = [n for n in read["rows"] if n.startswith("the timer | wait:")]
        self.assertEqual(len(overshoot), 9 * 5, "nine waits, the minimum, median, two percentiles, maximum")
        self.assertIn("the timer | wait: thread::park_timeout / 2 / 100 / 0 | 90th percentile", read["rows"])
        self.assertFalse(any(n.endswith("| asked, ms") for n in read["rows"]))
        self.assertIn("the timer | asked, ms", read["constant_times"])
        probe = [n for n in read["rows"] if "N2.1" in n]
        self.assertIn("the timer | SystemClock sleepMillis: 1 × 200: N2.1's probe / 1 worker | ms per sleep", probe)
        self.assertIn("the timer | SystemClock sleepMillis: 1 × 200: N2.1's probe / reference | overshoot per sleep, µs",
                      probe, "`over` a word: overshoot is no derived column")
        self.assertEqual(ps.time_columns(["wait", "asked, ms", "waits", "overshoot µs: minimum", "median (range)",
                                          "90th percentile", "maximum", "early returns"]), [1, 3, 4, 5, 6])

    def test_the_interp_loop_row_with_a_block_in_its_code(self):
        # `[ :i | x := i ]` holds a `|`: the row splits outside its code span and is read (before,
        # it split into one cell too many and the `loop` row was left out unseen).
        self.assertEqual(ps.table_cells("| loop | `[ :i | x := i ]`: a store | reference | 1.0 |"),
                         ["loop", "`[ :i | x := i ]`: a store", "reference", "1.0"])
        read = ps.command_rows(fixture_runs("interp", "G.interp-reference", "lever-cgu"))
        self.assertTrue(paired(read))
        self.assertIn("one core's interpreter throughput | row: loop / 1 to: n do: [ :i ¦ x := i ] / reference / "
                      "0 bytes (inherited) / 4000000 | ms, median (range)", read["rows"], "the loop by its code")
        loops = {n.split(": ")[1].split(" / ")[0] for n in read["rows"] if "| row:" in n}
        self.assertEqual(loops, {"loop", "send", "SmallInteger", "Float", "object", "Array", "garbage", "Plain"})
        self.assertEqual(read["unsplit"], [])

    def test_level0_idle_summary_rows_pair_and_the_cache_reads_them_as_its_price(self):
        # `flag off, ms: median of the sizes (range)` is a time column in its colon form: the summary
        # rows are named by their loop and build (before, by the flag-off time measured).
        runs = fixture_runs("level0-idle", "cache.level0-idle", "lever-cache", layouts=("L0", "L1"))
        read = ps.command_rows(runs)
        self.assertTrue(paired(read))
        summary = sorted(n for n in read["rows"] if "median of the sizes" in n)
        self.assertEqual(len(summary), 5, "five loops' flag-off medians")
        self.assertTrue(all("| row: " in n and " / this build | " in n for n in summary), summary)
        hold = {"kind": "hold", "set": "lever-cache", "machine": {"system": "macOS", "model": "Mac16,6"}}
        cache = ps.keep_verdicts([hold] + runs)["macOS lever-cache"]["levers"]["cache"]
        columns = {row.rsplit(" | ", 1)[1] for row in cache["iii_prices"]}
        self.assertEqual(columns, {"flag off, ms", "flag on, ms", "flag off, ms: median of the sizes (range)"})

    def test_commit_s_columns_that_share_a_unit_and_what_ran_names_the_starts_and_spawns(self):
        # WS-P4.3's finding: `first touch (second semispace)` and `written again (warm)` (V4's warm
        # writes, D62's question 4) share the unit of `µs per MiB, first touch (first semispace)` and
        # are read; `first touch less warm`, a difference, is not. A process start is named by its
        # command, a spawn by its code or its pool's size (before, by their counts alone).
        read = ps.command_rows(fixture_runs("commit-process-spawn", "ts.commit-process-spawn", "lever-timer-segment"))
        self.assertTrue(paired(read))
        heap = [n for n in read["rows"] if n.startswith("commit and first touch | path: the heap's semispaces")]
        self.assertEqual(sorted(n.rsplit(" | ", 1)[1] for n in heap),
                         ["first touch (second semispace)", "written again (warm)",
                          "µs per MiB, first touch (first semispace)", "µs to create"])
        self.assertIn("process start | command: manytalk --version / 40 | ms per start, median (range)", read["rows"])
        self.assertIn("process start | command: manytalk run --image … --eval '0' / 20 | minimum", read["rows"])
        self.assertIn("thread spawn | one thread spawned and joined: thread::spawn(…).join() / 2000 | 90th percentile",
                      read["rows"])
        self.assertIn("thread spawn | a pool of threads: 63 / 20 | µs per thread", read["rows"])
        header = ["path", "MiB", "µs to create", "µs per MiB, first touch (first semispace)",
                  "first touch (second semispace)", "written again (warm)", "first touch less warm"]
        body = [["a", "256", "1.0 (1.0–1.0)", "2.0 (2.0–2.0)", "2.1 (2.1–2.1)", "1.2 (1.2–1.2)", "0.8"],
                ["b", "256", "1.0 (1.0–1.0)", "2.0 (2.0–2.0)", "-", "0.1 (0.1–0.1)", "1.9"]]
        self.assertEqual(ps.time_columns(header, body), [2, 3, 4, 5])
        self.assertEqual(ps.time_columns(header), [2, 3], "without the cells, no unit is shared but a statistic's")

    def test_one_try_a_run(self):
        # A suite run read at the limit and repeated once (WS-P4.2's H01b): the repeat is the run.
        tries = json.loads((KEEP_FIXTURES / "repeated-tries.json").read_text(encoding="utf-8"))
        records = [dict(t, kind="run", set="lever-cgu", _part=t["part"]) for t in tries]
        kept = ps.last_tries(records)
        self.assertEqual([(r["config"], r["round"], r["try"]) for r in kept], [("base-L1", 0, 2), ("cgu-all-L0", 1, 2)])
        read = ps.command_rows(kept)
        self.assertEqual(read["rows"]["wall, s"], {("base", "L1"): [28.877], ("cgu-all", "L0"): [27.355]})
        self.assertEqual(len(ps.last_tries([dict(r, round=None) for r in records])), 4, "no round, no repeat known")

    def test_an_unpaired_row_is_named_not_dropped(self):
        runs = fixture_runs("timer", "ts.timer", "lever-timer-segment", layouts=("L0", "L1"))
        cut = next(r for r in runs if r["config"] == "timer-L1")
        cut["stdout"] = "\n".join(line for line in cut["stdout"].splitlines()
                                  if not line.startswith("| `Condvar::wait_timeout` | 10 |"))
        hold = {"kind": "hold", "set": "lever-timer-segment", "machine": {"system": "Windows", "processor": "AMD"}}
        report = ps.keep_verdicts([hold] + runs)["Windows lever-timer-segment"]
        missing = [u for u in report["unpaired"] if "Condvar::wait_timeout / 10" in u["row"]]
        self.assertEqual(len(missing), 5, "its five statistics")
        self.assertEqual({tuple(u["missing"]) for u in missing}, {("timer-L1",)})
        self.assertEqual(len(report["unpaired"]), 5)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ps.print_verdicts({"Windows lever-timer-segment": report})
        self.assertIn("rows not paired across every configuration of their part: 5", out.getvalue())
        self.assertIn("Condvar::wait_timeout / 10 / 40 / 0", out.getvalue())


class PlanSplitTests(unittest.TestCase):
    """ADR-027 C.1 (slice WS-P5.1; P4.3's finding 1, P4.2's finding 1): a split command's own
    records come before its parent's share — from its own set, then from any set — and a parent
    alone gives each machine's measured share, the driver's readings paid whole. The fixtures are
    modelled on P4.3's candidate session on the owner's Windows machine: C03 ran the reference suite
    (40.5 s an invocation) and the scaling on 1 and 15 workers (85.9 and 64.9 s) in 50.0 minutes,
    where P4.1's smoke had run the scaling as one command (143.9 s)."""

    SHARES = {"benches": {}, "suite": 0.08, "settle_readings": 0.085}
    CONFIGS = ("base-L0", "base-L1", "candidate-L0", "candidate-L1")

    @staticmethod
    def runs(set_name: str, command: str, seconds: float, argv: list[str], configs=CONFIGS, count: int = 1):
        return [{"kind": "run", "set": set_name, "command": command, "config": config, "status": 0, "round": k,
                 "seconds": seconds, "reading_s": {"before": 2.0, "after": 2.0}, "stdout": "", "argv": argv}
                for config in configs for k in range(count)]

    def c03(self) -> ps.Study:
        rows = {c.id: c for c in ps.guard_rows(WINDOWS)}
        builds = ps.lever_pair("base") + ps.lever_pair("candidate")
        return ps.lever_study("lever-candidate", "C03's commands", builds,
                              [rows["G.suite-reference"],
                               # C03's scaling as P4.3 ran it, a command a worker count (before the body split)
                               ps.bench("G.family_costs-1", "family_costs", "--only", "scaling", "--workers", "1",
                                        workers="1", rounds=3),
                               ps.bench("G.family_costs-15", "family_costs", "--only", "scaling", "--workers", "15",
                                        workers="15", rounds=3)],
                              ("candidate",), ("Windows",))

    def suite_runs(self) -> list[dict]:
        return self.runs("lever-cgu", "G.suite-reference", 40.5, ["C:\\k\\manytalk.exe", "test", "--coverage"])

    def test_a_split_command_run_in_a_sibling_set_is_projected_from_it(self):
        family = ["C:\\k\\deps\\family_costs-0123456789abcdef.exe", "--bench"]
        records = (self.suite_runs() + self.runs("lever-heap", "G.family_costs", 143.9, family)
                   + self.runs("lever-cache", "G.family_costs-1", 85.9, family))
        plan = ps.plan_holds(self.c03(), records, "Windows", shares=self.SHARES, fixed=75.0)
        seconds = {c["id"]: c["seconds"] for h in plan["holds"] for c in h["commands"]}
        # Its own runs in the sibling set: 85.9 s and two readings of 2 s and the settle, 12 times.
        self.assertAlmostEqual(seconds["G.family_costs-1"], 12 * (85.9 + 4.0 + 0.085 * 2.0), delta=0.2)
        self.assertEqual(sorted(plan["split_from"]), ["G.family_costs-15"], "only the half without runs")
        self.assertIn("G.family_costs-1", plan["borrowed"])

    def test_a_parent_alone_gives_the_machines_measured_share(self):
        family = ["C:\\k\\deps\\family_costs-0123456789abcdef.exe", "--bench"]
        records = self.suite_runs() + self.runs("lever-heap", "G.family_costs", 143.9, family)
        plan = ps.plan_holds(self.c03(), records, "Windows", shares=self.SHARES, fixed=75.0)
        self.assertEqual(plan["split_from"], {"G.family_costs-1": {"parent": "G.family_costs", "share": 0.597},
                                              "G.family_costs-15": {"parent": "G.family_costs", "share": 0.451}})
        self.assertLess(abs(plan["minutes"] - 50.0) / 50.0, 0.05, plan["minutes"])
        seconds = {c["id"]: c["seconds"] for h in plan["holds"] for c in h["commands"]}
        self.assertAlmostEqual(seconds["G.family_costs-1"], 12 * (0.597 * 143.9 + 4.0 + 0.085 * 2.0), delta=0.2)
        # The even split it replaces projects C03 farther from its 50.0 minutes.
        saved = dict(ps.SPLIT_SHARES)
        ps.SPLIT_SHARES.clear()
        try:
            even = ps.plan_holds(self.c03(), records, "Windows", shares=self.SHARES, fixed=75.0)
        finally:
            ps.SPLIT_SHARES.update(saved)
        self.assertLess(abs(plan["minutes"] - 50.0), abs(even["minutes"] - 50.0), (plan["minutes"], even["minutes"]))
        # Each machine its own shares; a machine without measured ones the even split.
        self.assertEqual(ps.split_source("G.family_costs-1", "macOS"), ("G.family_costs", 0.608))
        self.assertEqual(ps.split_source("G.interp-1", "Linux"), ("G.interp", 0.5))
        self.assertEqual(ps.split_source("G.tx_costs", "Windows"), (None, 1.0))


def with_levers(runs: list[dict], **levers: list[str]) -> list[dict]:
    """``runs`` with each build's levers in its record, as ``--build ROLE:LEVERS=COMMIT`` (or the
    set's own) gives them (ADR-027 C.4)."""
    for run in runs:
        name = ps.level_of(run["config"])[0]
        run["build"] = {"levers": levers.get(name)}
    return runs


class FollowUpsKeepTests(unittest.TestCase):
    """ADR-027 C.4 and C.8 (slice WS-P5.1): a candidate names its levers and keep prints each named
    family's (i) and (iii) beside its (ii); the factorial reads each lever over the other lever's
    pair as well; the heap and thin LTO against the base, zeroed-semispaces beside it as data; the
    codegen unit's twice the build and 80 % share recorded (D64); the round's two sets."""

    def test_a_candidate_is_read_under_each_lever_it_names(self):
        hold = {"kind": "hold", "set": "lever-candidate", "machine": {"system": "Windows", "processor": "AMD"}}
        interp = lever_runs("lever-candidate", "G.interp-reference", at_both(base=50.0, candidate=48.5))
        timer = []
        for config, per_sleep in at_both(base=15.6, candidate=2.0).items():
            for k in range(3):
                timer.append({"kind": "run", "set": "lever-candidate", "command": "ts.timer", "config": config,
                              "round": k, "status": 0, "seconds": 9.0, "kind_of_command": "bench",
                              "argv": ["/t/platform_costs-0123456789abcdef"],
                              "stdout": timer_and_allocations(per_sleep, 50.0)})
        suites = lever_runs("lever-candidate", "ts.suite-15", at_both(base=40.0, candidate=39.5))
        records = [hold] + with_levers(interp + timer + suites, candidate=["cgu", "timer"])
        candidate = ps.keep_verdicts(records)["Windows lever-candidate"]["levers"]["candidate"]
        self.assertIsNone(candidate["family"])
        self.assertIn("a candidate of cgu and timer", candidate["rule"])
        self.assertEqual(sorted(candidate["families"]), ["cgu", "timer"])
        self.assertAlmostEqual(candidate["families"]["cgu"]["interp_mean"]["rho0"], 0.97)
        self.assertTrue(candidate["families"]["cgu"]["i"])
        self.assertTrue(candidate["families"]["timer"]["i"], "N2.1's probe at 2.0 ms a sleep")
        self.assertTrue(all(p["within"] for p in candidate["families"]["timer"]["iii_prices"].values()))
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ps.print_verdicts(ps.keep_verdicts(records))
        self.assertIn("as cgu (ADR-027 C.4): interp's geometric mean: ρ₀ 0.970", out.getvalue())
        self.assertIn("as timer (ADR-027 C.4): N2.1's probe", out.getvalue())

    def test_the_factorial_session_reads_each_lever_over_the_others_pair(self):
        hold = {"kind": "hold", "set": "lever-p5", "machine": {"system": "Windows", "processor": "AMD"}}
        # The heap 4 % on interp alone and on top of thin LTO; thin LTO 3 % on its own, 1 % on top
        # of the heap (what ships with both is the candidate over the heap: below the 2 %).
        interp = lever_runs("lever-p5", "G.interp-reference",
                            at_both(base=50.0, heap=48.0, lto=48.5, candidate=47.5))
        suite = lever_runs("lever-p5", "G.suite-reference",
                           at_both(base=40.0, heap=39.0, lto=39.6, candidate=38.6, zeroed=36.0))
        records = [hold] + with_levers(interp + suite, candidate=["heap", "lto"])
        levers = ps.keep_verdicts(records)["Windows lever-p5"]["levers"]
        heap, lto = levers["heap"], levers["lto"]
        self.assertTrue(heap["i"], "interp at 0.96 of the base's")
        self.assertTrue(lto["i"], "interp at 0.97 of the base's")
        self.assertEqual(sorted(heap["factorial"]), ["lto"])
        over_lto = heap["factorial"]["lto"]
        self.assertEqual((over_lto["pair"], over_lto["over"]), ("candidate", "lto"))
        self.assertAlmostEqual(over_lto["interp_mean"]["rho0"], 47.5 / 48.5)
        self.assertTrue(over_lto["i"], "the heap over thin LTO: 0.979")
        over_heap = lto["factorial"]["heap"]
        self.assertAlmostEqual(over_heap["interp_mean"]["rho0"], 47.5 / 48.0)
        self.assertFalse(over_heap["i"], "thin LTO over the heap: 0.990, under the 2 %")
        # The heap against zeroed-semispaces beside it, data; zeroed itself has no rule.
        self.assertIn("G.suite-reference | wall, s", heap["against_zeroed"])
        self.assertNotIn("i", levers["zeroed"])
        self.assertIn("data", levers["zeroed"]["rule"])
        self.assertEqual(sorted(levers["candidate"]["families"]), ["heap", "lto"])
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ps.print_verdicts(ps.keep_verdicts(records))
        self.assertIn("the factorial (ADR-027 A.1): candidate over lto's pair", out.getvalue())

    def test_the_prices_d64_retired_are_recorded_and_thin_ltos_size(self):
        hold = {"kind": "hold", "set": "lever-lto", "machine": {"system": "macOS", "model": "Mac16,6"}}
        interp = lever_runs("lever-lto", "G.interp-reference", at_both(base=50.0, lto=49.5))
        build = lever_runs("lever-lto", "lto.build", {"base-L0": 20.0, "lto-L0": 45.0})
        for run in interp:
            run["binary"] = {"size": 5063408 if run["config"].startswith("base") else 5200000}
        cgu = lever_runs("lever-cgu", "cgu.build", {"base-L0": 8.0, "cgu-all-L0": 17.0})
        cgu_hold = {"kind": "hold", "set": "lever-cgu", "machine": {"system": "macOS", "model": "Mac16,6"}}
        verdicts = ps.keep_verdicts([hold, cgu_hold] + interp + build + cgu
                                    + lever_runs("lever-cgu", "G.interp-reference", at_both(base=50.0, cgu_all=48.0)))
        lto = verdicts["macOS lever-lto"]["levers"]["lto"]
        self.assertEqual(lto["family"], "lto")
        self.assertFalse(lto["i"], "0.99 of the base's: under A.2's 2 %")
        prices = lto["iii_prices"]
        self.assertAlmostEqual(prices["lto.build | wall, s"]["ratio"], 2.25)
        self.assertEqual(prices["the binary's size at L0"]["bytes"], 5200000)
        cgu_prices = verdicts["macOS lever-cgu"]["levers"]["cgu-all"]["iii_prices"]
        self.assertEqual(cgu_prices["cgu.build | wall, s"], {"ratio": 17.0 / 8.0, "recorded": "D64"})
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ps.print_verdicts(verdicts)
        self.assertIn("cgu.build | wall, s: 2.12 of the base's (recorded, D64)", out.getvalue())
        self.assertIn("the binary's size at L0: 5200000 bytes, 1.027 of the base's (recorded, D64)", out.getvalue())
        self.assertNotIn("twice", out.getvalue())

    def test_a_doit_line_between_a_tables_rows_does_not_end_it(self):
        # ADR-027 C.6: family_costs' scaling prints its header first and its rows as they come, every
        # doit's line between them.
        stdout = "\n".join([
            "## scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`", "",
            "| body | workers | operation | inline loop, ms | elapsed, ms | speed-up over the inline loop |",
            "|---|---:|---|---:|---:|---:|",
            "- doit: a7561fe156498e82 argv=970 env=2598",
            "- doit: eca21c06e89a00cd argv=1017 env=2598",
            "| 1 µs | 1 | outside a transaction (M4) | 96.0 | 140.0 | 0.69× |",
            "- doit: a7561fe156498e82 argv=970 env=2598",
            "| 1 µs | 1 | inside, window 0 | 96.0 | 190.0 | 0.51× |", "",
            "Medians of 3."])
        (_, header, body), = ps.bench_tables(stdout)
        self.assertEqual(len(body), 2)
        self.assertEqual(body[1][2], "inside, window 0")

    def test_a_hold_records_the_levers_a_candidate_names(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = HoldTests.stand_ins(None, tmp)
            study = ps.lever_study("lever-x", "stub", ps.lever_pair("base") + ps.lever_pair("candidate"),
                                   [ps.bench("T.bench", "stub")], ("candidate",), ("Linux",))
            args = HoldTests.args(None, tmp, build=["base=HEAD", "candidate:heap+lto=HEAD"], runs=None)
            code, lines, _ = HoldTests.run_hold(None, study, args, binaries, [0.5] * 200)
        self.assertEqual(code, 0)
        runs = [line for line in lines if line.get("kind") == "run"]
        self.assertEqual({r["config"]: r["build"]["levers"] for r in runs},
                         {"base-L0": None, "base-L1": None, "candidate-L0": ["heap", "lto"],
                          "candidate-L1": ["heap", "lto"]})
        self.assertEqual([b["levers"] for b in lines[0]["builds"]], [None, None, ["heap", "lto"], ["heap", "lto"]])

    def test_the_rounds_sets(self):
        """ADR-027 C.8 as the owner's decisions D70 (fat LTO beside thin) and D71 (the integrator's
        variant E5) have it."""
        p5 = ps.studies(WINDOWS)["lever-p5"]
        self.assertEqual([c.name for c in p5.configs],
                         ["base-L0", "base-L1", "heap-L0", "heap-L1", "lto-L0", "lto-L1", "candidate-L0",
                          "candidate-L1", "lto-fat-L0", "lto-fat-L1", "candidate-fat-L0", "candidate-fat-L1",
                          "zeroed-L0", "switch-L0", "heap+switch-L0"], "the data configurations at L0 alone")
        self.assertEqual(dict(p5.combines), {"candidate": ("heap", "lto"), "candidate-fat": ("heap", "lto-fat")})
        configs = {c.name: c for c in p5.configs}
        self.assertEqual(configs["switch-L0"].run_args, ("--zeroed-semispaces",))
        self.assertEqual(p5.builds[configs["heap+switch-L0"].build].name, "heap-L0")
        self.assertEqual(p5.builds[configs["zeroed-L0"].build].features, ps.ZEROED_FEATURES)
        under = {c.id: [x.name for x in p5.configs_of(c)] for c in p5.commands}
        rounds = {c.id: c.rounds for c in p5.commands}
        thin = ["base-L0", "base-L1", "heap-L0", "heap-L1", "lto-L0", "lto-L1", "candidate-L0", "candidate-L1"]
        pairs = thin + ["lto-fat-L0", "lto-fat-L1", "candidate-fat-L0", "candidate-fat-L1"]
        guards = ["G.interp-reference", "G.interp-1", "G.suite-reference", "G.suite-63-default", "G.tx_costs"] + [
            c.id for c in ps.scaling_rows()]
        for row in guards:
            self.assertEqual((under[row], rounds[row]), (pairs, 3), row)
        for row in ("heap.gc_costs", "heap.d59-sched-demo", "heap.d59-sched-loops-publication", "heap.d59-layers"):
            self.assertEqual((under[row], rounds[row]), (thin, 3), row)
        self.assertEqual((under["heap.commit"], rounds["heap.commit"]), (thin, None), "commit at the set's five")
        self.assertEqual(under["heap.charge"], [c.name for c in p5.configs], "the charge under every one")
        self.assertEqual(under["lto.build"], ["base-L0", "lto-L0", "lto-fat-L0"])
        self.assertEqual(under["data.suite-reference"], ["base-L0", "base-L1", "heap-L0", "heap-L1", "zeroed-L0",
                                                         "switch-L0", "heap+switch-L0"])
        self.assertEqual(ps.split_source("heap.d59-sched-demo", "Windows"), ("heap.d59-sched", 0.87))
        lto = ps.studies(RELEASE)["lever-lto"]
        self.assertEqual(lto.systems, ("macOS",))
        rounds = {c.id: c.rounds for c in lto.commands}
        self.assertEqual({rounds[c] for c in ("G.interp-reference", "G.interp-1", "G.suite-reference",
                                              "G.suite-15-default", "G.tx_costs")}, {3}, "the guard rows at three (D71)")
        self.assertEqual([c.together for c in lto.commands if c.id.startswith("diag.")], ["diag.inline-gap"] * 2)
        self.assertEqual([x.name for x in lto.configs_of(next(c for c in lto.commands
                                                             if c.id == "diag.inline-gap.doit"))],
                         ["base-L0", "v0.2.0-L0"])
        doit = next(c for c in lto.commands if c.id == "diag.inline-gap.doit")
        self.assertEqual(doit.kind, "probe")
        self.assertEqual(doit.args[:3], ("--workers", "15", "--eval"))
        self.assertIn("k := 100000. l := 50.", doit.args[3])
        bench = next(c for c in lto.commands if c.id == "diag.inline-gap.bench")
        self.assertIn("--brackets", bench.args, "unbracketed, as P2.3 and P4.5 ran the scaling")
        # Without --build v0.2.0=… the hold leaves the inline gap's tree and rows out.
        bare = ps.without_unnamed(lto, ["base=K", "lto=measure/lto"])
        self.assertEqual([b.name for b in bare.builds], ["base-L0", "base-L1", "lto-L0", "lto-L1", "lto-fat-L0",
                                                         "lto-fat-L1"])
        self.assertFalse([c.id for c in bare.commands if c.id.startswith("diag.")])
        self.assertIs(ps.without_unnamed(lto, ["base=K", "v0.2.0=v0.2.0"]), lto)
        self.assertEqual(ps.build_levers(["candidate:heap+lto=abc", "base=K"]), {"candidate": ["heap", "lto"]})
        self.assertEqual(ps.build_levers([], p5), {"candidate": ["heap", "lto"], "candidate-fat": ["heap", "lto-fat"]})
        with self.assertRaisesRegex(RuntimeError, "ROLE:LEVER"):
            ps.build_levers(["candidate:=abc"])


class BodySplitTests(unittest.TestCase):
    """The scaling a body a command (the integrator's ruling for ADR-027 C.2, slice WS-P5.1): the
    guard rows, each body's measured share of its worker count's invocation, a chain of splits
    compounded, and keep reading thin and fat LTO side by side (the owner's decision D70)."""

    def test_the_scaling_is_a_command_a_body_and_worker_count(self):
        rows = ps.scaling_rows()
        self.assertEqual([c.id for c in rows], ["G.family_costs-1-1us", "G.family_costs-1-10us",
                                                "G.family_costs-1-100us", "G.family_costs-15-1us",
                                                "G.family_costs-15-10us", "G.family_costs-15-100us"])
        self.assertEqual(rows[1].args, ("--only", "scaling", "--workers", "1", "--bodies", "10"))
        self.assertEqual({c.rounds for c in rows}, {3})
        self.assertEqual(ps.split_chain("G.family_costs-1-10us", "Windows"),
                         [("G.family_costs-1", 0.424), ("G.family_costs", 0.424 * 0.597)])
        self.assertEqual(ps.split_chain("G.family_costs-15-1us", "Linux"),
                         [("G.family_costs-15", 1 / 3), ("G.family_costs", 1 / 6)])
        self.assertEqual(ps.split_chain("G.tx_costs", "macOS"), [])

    def test_a_body_is_projected_from_its_worker_counts_runs_or_from_theirs(self):
        family = ["C:\\k\\deps\\family_costs-0123456789abcdef.exe", "--bench"]
        configs = ("base-L0", "base-L1", "lto-L0", "lto-L1")
        study = ps.lever_study("lever-x", "stub", ps.lever_pair("base") + ps.lever_pair("lto"),
                               ps.scaling_rows()[:3], ("lto",), ("Windows",))
        shares = {"benches": {}, "suite": 0.0, "settle_readings": 0.0}
        records = PlanSplitTests.runs("lever-p5", "G.family_costs-1", 167.3, family, configs)
        plan = ps.plan_holds(study, records, "Windows", shares=shares, fixed=0.0)
        seconds = {c["id"]: c["seconds"] for h in plan["holds"] for c in h["commands"]}
        # Each body: its share of the bench's part, the driver's two readings whole, four builds,
        # three rounds.
        for body, share in (("1", 0.267), ("10", 0.424), ("100", 0.411)):
            self.assertAlmostEqual(seconds[f"G.family_costs-1-{body}us"], 12 * (share * 167.3 + 4.0), delta=0.2)
        self.assertEqual(plan["split_from"]["G.family_costs-1-1us"], {"parent": "G.family_costs-1", "share": 0.267})
        older = PlanSplitTests.runs("lever-heap", "G.family_costs", 300.0, family, configs)
        chained = ps.plan_holds(study, older, "Windows", shares=shares, fixed=0.0)
        self.assertEqual(chained["split_from"]["G.family_costs-1-10us"],
                         {"parent": "G.family_costs", "share": round(0.424 * 0.597, 4)})

    def test_keep_reads_thin_and_fat_lto_side_by_side(self):
        hold = {"kind": "hold", "set": "lever-lto", "machine": {"system": "macOS", "model": "Mac16,6"}}
        records = [hold] + lever_runs("lever-lto", "G.interp-reference", at_both(base=50.0, lto=48.0, lto_fat=47.0))
        report = ps.keep_verdicts(records)["macOS lever-lto"]
        self.assertEqual({n: v["family"] for n, v in report["levers"].items()}, {"lto": "lto", "lto-fat": "lto"})
        forms = report["lto_forms"]
        self.assertEqual(sorted(forms["forms"]), ["lto", "lto-fat"])
        self.assertTrue(forms["forms"]["lto-fat"]["i"])
        self.assertAlmostEqual(forms["fat_over_thin"]["rho0"], 47.0 / 48.0)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ps.print_verdicts({"macOS lever-lto": report})
        self.assertIn("the LTO forms (D70): lto: (i) True, interp's mean 0.960 / 0.960; lto-fat: (i) True", out.getvalue())
        self.assertIn("fat over thin: interp's mean 0.979 / 0.979", out.getvalue())


class RoundHoldsTests(unittest.TestCase):
    """The owner's decision D71 (2026-11-06): from WS-P5.1's smoke runs — the fixture
    ``fixtures/plan/p5.1-smoke.json``, the records reduced to what plan reads, with each machine's
    repeat shares from its earlier holds — plan projects lever-p5 at 15 holds on the owner's Windows
    machine and lever-lto at 5 on the release machine, each at most 48 minutes; the inline gap's two
    programs in one hold; the data configurations read at L0."""

    @classmethod
    def setUpClass(cls):
        cls.fixture = json.loads((Path(__file__).parent / "fixtures" / "plan" / "p5.1-smoke.json").read_text())

    def plan(self, system: str, name: str) -> dict:
        records = self.fixture[system]
        facts = machine.Facts(**next(r for r in records if r.get("kind") == "hold")["machine"])
        return ps.plan_holds(ps.studies(facts)[name], records, system, shares=self.fixture["shares"][system])

    def test_plan_projects_d71s_holds(self):
        windows, release = self.plan("Windows", "lever-p5"), self.plan("macOS", "lever-lto")
        self.assertEqual((len(windows["holds"]), len(release["holds"])), (15, 5))
        for plan in (windows, release):
            self.assertLessEqual(max(h["minutes"] for h in plan["holds"]), 48.0)
            self.assertEqual((plan["missing"], plan["borrowed"]), ([], []))
        self.assertAlmostEqual(windows["minutes"], 588.2, delta=0.5)
        self.assertAlmostEqual(release["minutes"], 198.8, delta=0.5)
        gap = [h["only"] for h in release["holds"] if "diag." in h["only"]]
        self.assertEqual(len(gap), 1, "the inline gap's two programs alternate in one hold")
        self.assertIn("diag.inline-gap.bench,diag.inline-gap.doit", gap[0])

    def test_the_data_configurations_are_read_at_l0(self):
        hold = {"kind": "hold", "set": "lever-p5", "machine": {"system": "Windows", "processor": "AMD"}}
        runs = lever_runs("lever-p5", "data.suite-reference",
                          {"base-L0": 40.0, "base-L1": 40.0, "heap-L0": 30.0, "heap-L1": 30.0, "zeroed-L0": 30.0,
                           "switch-L0": 36.0, "heap+switch-L0": 30.0})
        levers = ps.keep_verdicts([hold] + runs)["Windows lever-p5"]["levers"]
        self.assertEqual(levers["switch"]["rows"], {}, "no ratio of two layouts")
        switch = levers["switch"]["data_l0"]
        self.assertAlmostEqual(switch["base"]["rows"]["data.suite-reference | wall, s"], 0.9)
        self.assertAlmostEqual(switch["zeroed"]["rows"]["data.suite-reference | wall, s"], 1.2)
        self.assertAlmostEqual(levers["heap+switch"]["data_l0"]["heap"]["rows"]["data.suite-reference | wall, s"], 1.0)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ps.print_verdicts(ps.keep_verdicts([hold] + runs))
        self.assertIn("at L0 over zeroed's (data, D71): 1 rows; interp's mean not read, the reference suite 1.200",
                      out.getvalue())


class SameCodeTests(unittest.TestCase):
    """ADR-027 C.7 (slice WS-P5.1): ``same-code`` compares two builds' code sections, symbols, hot
    offsets and images, the files' SHA-256s beside them; Mach-O fixtures that differ in a data
    section pass, in ``__text`` fail."""

    HOT = {"step": {"address": "0x100004120", "page_offset": 4128},
           "send_at": {"address": "0x100007e40", "page_offset": 7744}}
    SYMBOLS = {"_main": ["T", 64], "__ZN9mt_interp4exec4step": ["t", 4096]}

    def run_same(self, tmp: Path, base: bytes, lever: bytes, image_base=b"image", image_lever=b"image",
                 hot_lever=None) -> tuple[dict, str]:
        files = {}
        for role, binary, image in (("base", base, image_base), ("lever", lever, image_lever)):
            (tmp / role).mkdir()
            (tmp / role / "manytalk").write_bytes(binary)
            (tmp / role / "kernel.mtimage").write_bytes(image)
            files[role] = (tmp / role / "manytalk", tmp / role / "kernel.mtimage")
        hot = {files["base"][0]: self.HOT, files["lever"][0]: hot_lever or self.HOT}
        report = ps.same_code(tmp, tmp / "builds", {"base": "a" * 40, "lever": "b" * 40}, 60.0, None,
                              make=lambda role: files[role], symbols=lambda path: dict(self.SYMBOLS),
                              hot=lambda path: hot[path])
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ps.print_same_code(report)
        return report, out.getvalue()

    def test_a_data_section_that_differs_leaves_the_code_the_same(self):
        with tempfile.TemporaryDirectory() as tmp:
            report, out = self.run_same(Path(tmp), macho_with_data(b"\x1f\x20\x03\xd5" * 8, b"line 12"),
                                        macho_with_data(b"\x1f\x20\x03\xd5" * 8, b"line 14"))
        self.assertTrue(report["same"], out)
        self.assertFalse(report["files"]["same"], "the files differ: printed, not checked")
        self.assertEqual(report["checks"]["code"]["base"], report["checks"]["code"]["lever"])
        self.assertIn("differs (printed, not checked)", out)
        self.assertIn("the same code", out)

    def test_a_text_section_that_differs_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            report, out = self.run_same(Path(tmp), macho_with_data(b"\x1f\x20\x03\xd5" * 8, b"line 12"),
                                        macho_with_data(b"\x1f\x20\x03\xd5" * 7 + b"\xc0\x03\x5f\xd6", b"line 12"))
        self.assertFalse(report["same"])
        self.assertFalse(report["checks"]["code"]["same"])
        self.assertTrue(report["checks"]["symbols"]["same"])
        self.assertIn("DIFFERENT: code (exit 1)", out)

    def test_hot_offsets_images_and_symbols_each_decide(self):
        binary = macho_with_data(b"\x1f\x20\x03\xd5" * 8, b"")
        moved = {"step": {"address": "0x100004140", "page_offset": 4160}, "send_at": self.HOT["send_at"]}
        with tempfile.TemporaryDirectory() as tmp:
            report, out = self.run_same(Path(tmp), binary, binary, hot_lever=moved)
        self.assertEqual([k for k, c in report["checks"].items() if not c["same"]], ["hot"])
        with tempfile.TemporaryDirectory() as tmp:
            report, _ = self.run_same(Path(tmp), binary, binary, image_lever=b"another image")
        self.assertEqual([k for k, c in report["checks"].items() if not c["same"]], ["image"])
        # A symbol whose size moved, and one only one side has.
        base = {"_main": ["T", 64], "_f": ["t", 32]}
        lever = {"_main": ["T", 64], "_f": ["t", 48], "_g": ["t", 16]}
        verdict = ps.compare_code({"code": {"sha256": "c"}, "symbols": base, "hot": self.HOT, "image": {"sha256": "i"}},
                                  {"code": {"sha256": "c"}, "symbols": lever, "hot": self.HOT, "image": {"sha256": "i"}})
        self.assertFalse(verdict["same"])
        self.assertEqual(verdict["checks"]["symbols"]["only_lever"], ["_g"])
        self.assertEqual(verdict["checks"]["symbols"]["sized"], [{"name": "_f", "base": ["t", 32], "lever": ["t", 48]}])
        # Nothing read proves nothing.
        empty = {"code": None, "symbols": {}, "hot": {}, "image": None}
        self.assertFalse(any(c["same"] for c in ps.compare_code(empty, empty)["checks"].values()))

    def test_symbols_and_sizes_from_nm_and_from_a_map(self):
        nm = textwrap.dedent("""\
                             U _abort
            0000000100000460 T _main
            00000001000004a0 t __ZN9mt_interp4exec4step17h0123456789abcdefE
            00000001000014a0 t ltmp1
            0000000100008000 S __ZN4core9panicking5panic19LOCATION
        """)
        self.assertEqual(ps.symbols_from_nm(nm), {
            "_main": ["T", 0x40], "__ZN9mt_interp4exec4step17h0123456789abcdefE": ["t", 0x1000],
            "ltmp1": ["t", 0x8000 - 0x14a0], "__ZN4core9panicking5panic19LOCATION": ["S", None]})
        mapped = textwrap.dedent("""\
              Address         Publics by Value              Rva+Base               Lib:Object

             0001:00000000       main                       0000000140001000 f   manytalk.o
             0001:00000100       _RNvNtCs1_9mt_interp4exec4step  0000000140001100 f   mt_interp.o
             0002:00000000       __real_constant            0000000140200000     mt_core.o
        """)
        self.assertEqual(ps.symbols_from_map(mapped), {"main": ["0001", 0x100],
                                                       "_RNvNtCs1_9mt_interp4exec4step": ["0001", 0x1FEF00],
                                                       "__real_constant": ["0002", None]})

    def test_the_command_line_takes_base_and_lever(self):
        code, _ = CommandLineTests.run_main("same-code", "--build", "base=HEAD", "--builds", "/nonexistent")
        self.assertEqual(code, 2)


class CommandLineTests(unittest.TestCase):
    @staticmethod
    def run_main(*argv: str) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            try:
                code = ps.main(list(argv))
            except SystemExit as stop:
                code = stop.code
        return code, out.getvalue()

    def test_sets_dry_run_and_a_bad_set(self):
        code, out = self.run_main("sets", "--json")
        self.assertEqual(code, 0)
        sets = json.loads(out)
        self.assertEqual(list(sets)[:4], ["A", "B", "C", "additions"])
        self.assertEqual(sets["V3"]["configs"], ["default", "timer-period"])
        with tempfile.TemporaryDirectory() as tmp:
            code, out = self.run_main("run", "additions", "--out", tmp, "--dry-run")
            self.assertEqual(code, 0)
            self.assertEqual(out.splitlines(), ["additions.platform_costs [default]: platform_costs",
                                                "additions.strings [default]: sched_costs --only strings"])
            self.assertEqual(self.run_main("run", "Z", "--out", tmp)[0], 2)
        code, out = self.run_main("sets")
        self.assertIn("V6: huge pages", out)


if __name__ == "__main__":
    unittest.main()
