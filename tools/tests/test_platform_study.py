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
import io
import json
import os
import subprocess
import sys
import tempfile
import textwrap
import unittest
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
            self.assertEqual(json.loads(runs[0]["stdout"])["argv"][-2:], ["--tries", "1"])
            self.assertEqual(lines[-1]["outcome"], "done")
            self.assertFalse((tmp / "MEASURING").exists())

    def test_a_busy_machine_holds_nothing(self):
        # D55: a floor of 1.5 % — quiet under the owner's 5 % — is not quiet on Linux, whose limit
        # is 1 %; --quiet-limit 2 lets the same floor hold.
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            binaries = self.stand_ins(tmp)
            study = ps.Study("T", "a stand-in set", (ps.bench("T.bench", "stub"),))
            code, lines, _ = self.run_hold(study, self.args(tmp, quiet_wait=0.0), binaries, [1.5, 1.5, 1.5])
            self.assertEqual(code, 1)
            self.assertEqual([line["kind"] for line in lines], ["end"])
            self.assertEqual(lines[-1]["outcome"], "not quiet")
            self.assertFalse((tmp / "MEASURING").exists(), "the lock released")
            code, lines, _ = self.run_hold(study, self.args(tmp, out=str(tmp / "out2"), quiet_wait=0.0,
                                                            quiet_limit=2.0), binaries, [1.5, 1.5, 1.5, 1.5, 1.5])
            self.assertEqual(code, 0)
            self.assertEqual(lines[0]["quiet_limit"]["source"], "--quiet-limit")
            self.assertEqual(json.loads(lines[1]["stdout"])["argv"][-1], "2.00")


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
