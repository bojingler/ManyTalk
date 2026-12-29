"""Tests for tools/machine.py, the machine's facts for the gates, the baseline check and the benches
(ADR-024 C.2 item 5, F.3; the owner's decision D52; slice WS-N1.2): ``top``'s second sample read as
the owner's quiet rule reads it; ``/proc/stat``'s busy and total time; the Windows reading summed
over the processor groups; the gates' test threads — cargo's default where it fits in three
quarters of the memory at 4 GiB a thread, the bound otherwise: on the release machine nothing, on
the owner's machine 47 —; the description naming each count for what it counts; the command line
on the machine the tests run on; and since slice WS-P3.1 (ADR-025 B.2, C.1) the topology — read
from a stand-in ``/sys`` of the owner's Linux machine (cpu N and N + 64 one core's threads, eight L3
slices) and from ``GetLogicalProcessorInformationEx`` records of the owner's Windows machine (a
core's threads next to each other, two groups of 64) —, the placements named on each, never one
system's numbering assumed on the other, and ``topology``'s command line."""

from __future__ import annotations

import contextlib
import io
import json
import struct
import unittest

from helpers import TOOLS  # noqa: F401  (puts tools/ on sys.path)

import machine

GIB = 2 ** 30
# The release machine (ADR-021 E.6, D39) and the owner's Windows machine (ADR-024, D52), as
# machine.py reads them.
RELEASE = machine.Facts("macOS", "Apple M4 Max", 16, 16, 1, 16, 128 * GIB, "Mac16,6", 12, 4)
OWNERS = machine.Facts("Windows", "AMD Ryzen Threadripper PRO 9985WX 64-Cores", 64, 128, 2, 64, 274175221760)


class ReadingTests(unittest.TestCase):
    def test_tops_second_sample(self):
        text = ("Processes: 600 total\nCPU usage: 30.0% user, 10.0% sys, 60.0% idle\n"
                "Processes: 601 total\nCPU usage: 2.50% user, 1.25% sys, 96.25% idle\n")
        self.assertAlmostEqual(machine.top_usage(text), 3.75)
        # User and sys that disagree with idle by more than a point: 100 − idle.
        self.assertAlmostEqual(machine.top_usage("CPU usage: 2.0% user, 1.0% sys, 90.0% idle\n"), 10.0)
        self.assertIsNone(machine.top_usage("no such line\n"))
        # Every core busy: top's rounded shares may sum above 100 (slice WS-K22).
        self.assertEqual(machine.top_usage("CPU usage: 60.21% user, 40.19% sys, 0.0% idle\n"), 100.0)

    def test_proc_stat(self):
        self.assertEqual(machine.proc_stat_times("cpu  10 0 5 80 5 0 0 0 0 0\ncpu0 1 2 3 4\n"), (15, 100))
        self.assertIsNone(machine.proc_stat_times("intr 1 2 3\n"))

    def test_the_windows_reading_sums_the_processor_groups(self):
        # (idle, kernel, user) seconds per group, two readings: group 0 idle, group 1 half busy; the
        # kernel time includes the idle time, as GetSystemTimes reports it.
        first = [(100.0, 100.0, 0.0), (100.0, 100.0, 0.0)]
        second = [(228.0, 228.0, 0.0), (164.0, 196.0, 32.0)]
        self.assertAlmostEqual(machine.usage_of(first, second), 25.0)
        # The calling group alone would have read 0 %: what one GetSystemTimes call answers.
        self.assertAlmostEqual(machine.usage_of(first[:1], second[:1]), 0.0)
        self.assertIsNone(machine.usage_of(first, first))


class TestThreadTests(unittest.TestCase):
    def test_cargos_default_stays_where_it_fits(self):
        count, why = machine.test_threads(RELEASE, environ={})
        self.assertIsNone(count)
        self.assertIn("cargo's default, 16 test threads (available_parallelism)", why)

    def test_the_owners_machine_gets_47(self):
        count, why = machine.test_threads(OWNERS, environ={})
        self.assertEqual(count, 47)
        self.assertIn("cargo's default, 64 (available_parallelism), would ask about 256 GiB", why)

    def test_rust_test_threads_is_cargos_default_where_set(self):
        self.assertEqual(machine.test_threads(RELEASE, environ={"RUST_TEST_THREADS": "40"})[0], 24)
        self.assertIsNone(machine.test_threads(OWNERS, environ={"RUST_TEST_THREADS": "8"})[0])
        self.assertEqual(machine.test_threads(OWNERS, environ={"RUST_TEST_THREADS": "x"})[0], 47)

    def test_at_least_one_thread_and_the_parameters(self):
        small = machine.Facts("Linux", "x", 8, 8, 1, 8, 2 * GIB)
        self.assertEqual(machine.test_threads(small, environ={})[0], 1)
        self.assertEqual(machine.test_threads(OWNERS, per_thread_gib=8, environ={})[0], 23)
        self.assertEqual(machine.test_threads(OWNERS, share=0.5, environ={})[0], 31)


class DescriptionTests(unittest.TestCase):
    def test_every_count_is_named(self):
        self.assertEqual(OWNERS.describe(),
                         "AMD Ryzen Threadripper PRO 9985WX 64-Cores (Windows): 64 cores, 128 logical processors in "
                         "2 processor groups of up to 64 (available_parallelism 64); 255 GiB of memory")
        self.assertEqual(RELEASE.describe(),
                         "Apple M4 Max (macOS, Mac16,6): 16 cores (12 performance, 4 efficiency), 16 logical "
                         "processors (available_parallelism 16); 128 GiB of memory")

    def test_this_machine(self):
        facts = machine.facts()
        self.assertTrue(facts.processor)
        self.assertGreaterEqual(facts.logical, facts.parallelism)
        self.assertGreaterEqual(facts.parallelism, 1)
        self.assertGreater(facts.memory, 0)
        self.assertGreaterEqual(facts.groups, 1)


class CommandLineTests(unittest.TestCase):
    @staticmethod
    def run_main(*argv: str) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = machine.main(list(argv))
        return code, out.getvalue(), err.getvalue()

    def test_describe_name_and_test_threads(self):
        facts = machine.facts()
        self.assertEqual(self.run_main("describe")[1].strip(), facts.describe())
        self.assertEqual(self.run_main()[1].strip(), facts.describe())
        self.assertEqual(self.run_main("name")[1].strip(), facts.processor)
        code, out, err = self.run_main("test-threads", "--explain")
        self.assertEqual(code, 0)
        expected, _ = machine.test_threads(facts)
        self.assertEqual(out.strip(), "" if expected is None else str(expected))
        self.assertIn("machine: ", err)

    def test_the_soaks_sessions(self):
        # One session for every 16 logical processors: the release machine's soaks run as before.
        self.assertEqual(machine.soak_jobs(RELEASE), 1)
        self.assertEqual(machine.soak_jobs(OWNERS), 8)
        self.assertEqual(machine.soak_jobs(machine.Facts("Linux", "x", 4, 4, 1, 4, 8 * GIB)), 1)
        self.assertEqual(machine.soak_jobs(machine.Facts("Linux", "x", 512, 512, 1, 256, 999 * GIB)), 16)
        self.assertEqual(self.run_main("soak-jobs")[1].strip(), str(machine.soak_jobs(machine.facts())))

    def test_the_cpu_usage(self):
        code, out, err = self.run_main("cpu", "--interval", "0.3")
        if code == 1:
            self.assertIn("cannot be read here", err)
            return
        self.assertEqual(code, 0, err)
        self.assertTrue(0.0 <= float(out) <= 100.0, out)


def linux_sys(cores: int = 64, per_slice: int = 8) -> dict[str, str]:
    """A stand-in ``/sys/devices/system/cpu`` of the owner's Linux machine: cpu N and N + cores one
    core's threads, L3 slices of ``per_slice`` cores (cpus 8k–8k+7 with 64+8k–64+8k+7)."""
    root = "/sys/devices/system/cpu"
    files = {f"{root}/online": f"0-{2 * cores - 1}\n"}
    for cpu in range(2 * cores):
        core = cpu % cores
        k = core // per_slice
        base = f"{root}/cpu{cpu}"
        files[f"{base}/topology/core_cpus_list"] = f"{core},{core + cores}\n"
        for index, level in enumerate(("1", "1", "2")):
            files[f"{base}/cache/index{index}/level"] = level + "\n"
        files[f"{base}/cache/index3/level"] = "3\n"
        files[f"{base}/cache/index3/size"] = "32768K\n"
        first, last = per_slice * k, per_slice * k + per_slice - 1
        files[f"{base}/cache/index3/shared_cpu_list"] = f"{first}-{last},{first + cores}-{last + cores}\n"
    return files


def windows_records(groups: int = 2, per_group: int = 64, per_slice: int = 8) -> bytes:
    """``GetLogicalProcessorInformationEx``'s records (x64) of the owner's Windows machine: a core's
    two threads next to each other in its group, L3 slices of ``per_slice`` cores, ``groups``
    groups of ``per_group`` logical processors."""
    out = b""
    cores_per_group = per_group // 2
    for core in range(groups * cores_per_group):
        group, k = divmod(core, cores_per_group)
        out += struct.pack("<II", 0, 48) + struct.pack("<BB20xH", 1, 0, 1)
        out += struct.pack("<QH6x", 0b11 << (2 * k), group)
    for slice_ in range(groups * cores_per_group // per_slice):
        group, k = divmod(slice_, cores_per_group // per_slice)
        width = 2 * per_slice
        out += struct.pack("<II", 2, 56) + struct.pack("<BBHII18xH", 3, 16, 64, 32 << 20, 0, 1)
        out += struct.pack("<QH6x", ((1 << width) - 1) << (width * k), group)
        out += struct.pack("<II", 2, 56) + struct.pack("<BBHII18xH", 2, 16, 64, 1 << 20, 0, 1)
        out += struct.pack("<QH6x", 0b11 << (width * k), group)
    out += struct.pack("<II", 4, 8 + 24 + 48 * groups) + struct.pack("<HH20x", groups, groups)
    for _ in range(groups):
        out += struct.pack("<BB38xQ", per_group, per_group, (1 << per_group) - 1)
    return out


class TopologyTests(unittest.TestCase):
    def test_cpu_lists(self):
        self.assertEqual(machine.parse_cpu_list("0-7,64-71\n"), list(range(8)) + list(range(64, 72)))
        self.assertEqual(machine.parse_cpu_list(""), [])
        self.assertEqual(machine.parse_cpu_list(None), [])
        self.assertEqual(machine.cpu_list([71, 0, 1, 2, 64, 3, 9]), "0-3,9,64,71")
        self.assertEqual(machine.cpu_list(range(0, 32, 2)), ",".join(str(c) for c in range(0, 32, 2)))

    def test_the_owners_linux_machine(self):
        files = linux_sys()
        topo = machine.linux_topology(read=files.get)
        self.assertEqual((len(topo.cores), topo.logical, len(topo.slices)), (64, 128, 8))
        self.assertEqual(topo.cores[0].cpus, (0, 64))
        self.assertEqual(topo.cores[9], machine.Core((9, 73), 0, 1))
        self.assertEqual(topo.slices[1], tuple(range(8, 16)) + tuple(range(72, 80)))
        self.assertEqual(topo.l3_bytes, 32 << 20)
        self.assertEqual(topo.groups, (tuple(range(128)),))
        lists = {name: machine.cpu_list(p.cpus) for name, p in topo.placements().items()}
        self.assertEqual(lists, {
            "pair-smt": "0,64",
            "pair-slice": "0-1",
            "pair-cross": "0,8",
            "w15-cores": "0-15",
            "w15-smt": "0-7,64-71",
            "w15-spread": "0-1,8-9,16-17,24-25,32-33,40-41,48-49,56-57",
            "w63-cores": "0-63",
            "w63-smt": "0-31,64-95",
            # D56: k workers on k cores, one thread each, against k on k / 2 cores, both threads,
            # each spread evenly over the eight slices.
            "k8-cores": "0,8,16,24,32,40,48,56",
            "k8-smt": "0,8,16,24,64,72,80,88",
            "k16-cores": "0-1,8-9,16-17,24-25,32-33,40-41,48-49,56-57",
            "k16-smt": "0,8,16,24,32,40,48,56,64,72,80,88,96,104,112,120",
            "k32-cores": "0-3,8-11,16-19,24-27,32-35,40-43,48-51,56-59",
            "k32-smt": "0-1,8-9,16-17,24-25,32-33,40-41,48-49,56-57,64-65,72-73,80-81,88-89,96-97,104-105,"
                       "112-113,120-121",
            "k64-cores": "0-63",
            "k64-smt": "0-3,8-11,16-19,24-27,32-35,40-43,48-51,56-59,64-67,72-75,80-83,88-91,96-99,104-107,"
                       "112-115,120-123",
            # The clock probe (ADR-025's amendment, H.2): one processor of each L3 slice; no
            # best-ranked processor where the stand-in names no rank.
            **{f"clock-slice{k}": str(8 * k) for k in range(8)},
        })
        # Linux takes taskset's lists: no mask (Windows' start /affinity) is named there.
        self.assertIsNone(topo.mask(topo.placements()["w15-smt"].cpus))
        self.assertIsNone(topo.to_json()["placements"]["w15-smt"]["mask"])
        self.assertIn("    w15-smt: 0-7,64-71: 15 workers: both threads of 8 cores", "\n".join(topo.describe()))

    def test_the_owners_windows_machine(self):
        cores, caches, groups = machine.parse_logical_processor_information(windows_records())
        self.assertEqual((len(cores), len(caches), len(groups)), (64, 16, 2))
        topo = machine.windows_topology_from(cores, caches, groups)
        self.assertEqual((len(topo.cores), topo.logical, len(topo.slices), len(topo.groups)), (64, 128, 8, 2))
        self.assertEqual(topo.cores[0].cpus, (0, 1))
        self.assertEqual(topo.cores[32], machine.Core((64, 65), 1, 4))
        self.assertEqual(topo.group_bases, (0, 64))
        self.assertEqual(topo.l3_bytes, 32 << 20)
        placements = topo.placements()
        lists = {name: machine.cpu_list(p.cpus) for name, p in placements.items()}
        self.assertEqual(lists["pair-smt"], "0-1")
        self.assertEqual(lists["pair-slice"], "0,2")
        self.assertEqual(lists["pair-cross"], "0,16")
        self.assertEqual(lists["w15-smt"], "0-15")
        self.assertEqual(lists["w63-smt"], "0-63")
        # V2's two placements at 15 workers lie in group 0 and are start /affinity masks there.
        self.assertEqual(topo.mask(placements["w15-cores"].cpus), (0, 0x55555555))
        self.assertEqual(topo.mask(placements["w15-smt"].cpus), (0, 0xFFFF))
        self.assertEqual(topo.mask(placements["w63-smt"].cpus), (0, (1 << 64) - 1))
        # Spread over all eight slices, or one thread on each of 64 cores, spans both groups.
        self.assertIsNone(topo.mask(placements["w15-spread"].cpus))
        self.assertIsNone(topo.mask(placements["w63-cores"].cpus))
        # D56's equal counts lie within group 0, spread evenly over its four slices; 64 workers on
        # 64 cores do not fit one group, on its 32 cores' both threads they are the group whole.
        masks = {name: f"{topo.mask(p.cpus)[1]:x}" for name, p in placements.items() if name.startswith("k")}
        self.assertEqual(masks, {
            "k8-cores": "5000500050005", "k8-smt": "3000300030003",
            "k16-cores": "55005500550055", "k16-smt": "f000f000f000f",
            "k32-cores": "5555555555555555", "k32-smt": "ff00ff00ff00ff",
            "k64-smt": "ffffffffffffffff",
        })
        self.assertTrue(all(topo.mask(p.cpus)[0] == 0 for name, p in placements.items() if name.startswith("k")))
        self.assertNotIn("k64-cores", placements)
        as_json = topo.to_json()["placements"]
        self.assertEqual((as_json["w15-cores"]["group"], as_json["w15-cores"]["mask"]), (0, "55555555"))
        self.assertIsNone(as_json["w63-cores"]["mask"])

    def test_the_numbering_is_read_never_assumed(self):
        # The same named placement is a different list on each system: one core's two threads are
        # 0 and 64 on Linux and 0 and 1 on Windows.
        linux = machine.linux_topology(read=linux_sys().get).placements()
        windows = machine.windows_topology_from(*machine.parse_logical_processor_information(windows_records()))
        self.assertNotEqual(linux["pair-smt"].cpus, windows.placements()["pair-smt"].cpus)
        self.assertNotEqual(linux["w15-cores"].cpus, windows.placements()["w15-cores"].cpus)

    def test_a_small_machine_names_what_it_has(self):
        # Four cores, one slice, no SMT: no pair on one core, none across slices, no worker lists.
        root = "/sys/devices/system/cpu"
        files = {f"{root}/online": "0-3"}
        for cpu in range(4):
            files[f"{root}/cpu{cpu}/topology/core_cpus_list"] = str(cpu)
            files[f"{root}/cpu{cpu}/cache/index0/level"] = "3"
            files[f"{root}/cpu{cpu}/cache/index0/shared_cpu_list"] = "0-3"
        topo = machine.linux_topology(read=files.get)
        self.assertEqual(sorted(topo.placements()), ["clock-slice0", "pair-slice"])
        self.assertIsNone(topo.l3_bytes)
        # A record of another relationship and a cache record of an older system (GroupCount 0) parse.
        numa = struct.pack("<II", 1, 8 + 24) + bytes(24)
        old_cache = struct.pack("<II", 2, 56) + struct.pack("<BBHII18xH", 3, 16, 64, 1 << 25, 0, 0)
        old_cache += struct.pack("<QH6x", 0xF, 0)
        _, caches, _ = machine.parse_logical_processor_information(numa + old_cache)
        self.assertEqual(caches, [(3, 0, 1 << 25, [(0xF, 0)], 16, 64)])

    def test_the_clock_probes_placements_follow_the_ranks(self):
        # ADR-025's amendment, H.2: the best-ranked processor by Linux's prefcore ranking (the
        # lowest of equals), none when every rank is equal; on Windows by SchedulingClass within
        # group 0, the rest of its clock placements within group 0 too.
        files = linux_sys()
        for cpu in range(128):
            files[f"/sys/devices/system/cpu/cpu{cpu}/cpufreq/amd_pstate_prefcore_ranking"] = (
                "236\n" if cpu in (5, 69, 21) else "196\n")
        topo = machine.linux_topology(read=files.get)
        self.assertEqual(machine.cpu_list(topo.placements()["clock-best"].cpus), "5")
        self.assertEqual(topo.to_json()["ranks"]["5"], 236)
        for cpu in range(128):
            files[f"/sys/devices/system/cpu/cpu{cpu}/cpufreq/amd_pstate_prefcore_ranking"] = "196\n"
        self.assertNotIn("clock-best", machine.linux_topology(read=files.get).placements())
        windows = machine.windows_topology_from(*machine.parse_logical_processor_information(windows_records()))
        sets = b""
        for cpu in range(128):
            group, index = divmod(cpu, 64)
            scheduling = 3 if cpu in (70, 9) else 1
            # SYSTEM_CPU_SET_INFORMATION (x64): Size, Type, then the set's 24 bytes — Id, Group, four
            # indices, EfficiencyClass, flags, SchedulingClass in a DWORD, AllocationTag.
            sets += struct.pack("<II", 32, 0) + struct.pack("<IHBBBBBBI8x", 256 + cpu, group, index, index // 2, 0, 0,
                                                            0, 0, scheduling)
        ranks = machine.parse_cpu_sets(sets, windows.group_bases)
        self.assertEqual((ranks[9], ranks[70], len(ranks)), ((9, 3), (70, 3), 128))
        placements = machine.replace(windows, ranks=ranks, rank_source="SchedulingClass").placements()
        self.assertEqual(machine.cpu_list(placements["clock-best"].cpus), "9", "within group 0")
        self.assertEqual([machine.cpu_list(placements[f"clock-slice{k}"].cpus) for k in range(4)],
                         ["0", "16", "32", "48"])
        self.assertNotIn("clock-slice4", placements)

    def test_the_caches_as_each_system_names_them(self):
        # ADR-025's amendment, H.7: the caches as describe reads them on the three systems.
        root = "/sys/devices/system/cpu"
        files = {}
        for index, (level, kind, size, ways, shared) in enumerate((
                (1, "Data", "48K", 12, "0,64"), (1, "Instruction", "32K", 8, "0,64"),
                (2, "Unified", "1024K", 16, "0,64"), (3, "Unified", "32768K", 16, "0-7,64-71"))):
            base = f"{root}/cpu0/cache/index{index}"
            files.update({f"{base}/level": f"{level}\n", f"{base}/type": f"{kind}\n", f"{base}/size": f"{size}\n",
                          f"{base}/ways_of_associativity": f"{ways}\n", f"{base}/coherency_line_size": "64\n",
                          f"{base}/shared_cpu_list": f"{shared}\n"})
        caches = machine.linux_caches(read=files.get)
        self.assertEqual(caches[1], machine.Cache(1, "instruction", 32 << 10, 8, 64, 2))
        self.assertEqual(caches[3], machine.Cache(3, "unified", 32 << 20, 16, 64, 16))
        self.assertEqual(machine.describe_caches(caches),
                         "L1d 48 KiB 12-way shared by 2, L1i 32 KiB 8-way shared by 2, L2 1 MiB 16-way shared by 2, "
                         "L3 32 MiB 16-way shared by 16, 64-byte lines")
        _, records, _ = machine.parse_logical_processor_information(windows_records())
        windows = machine.windows_caches(records)
        self.assertEqual([(c.level, c.size, c.ways, c.line, c.shared) for c in windows],
                         [(2, 1 << 20, 16, 64, 2), (3, 32 << 20, 16, 64, 16)])
        keys = {"hw.cachelinesize": "128", "hw.perflevel0.l1icachesize": "196608",
                "hw.perflevel0.l1dcachesize": "131072", "hw.perflevel0.l2cachesize": "16777216",
                "hw.perflevel0.cpusperl2": "6", "hw.perflevel1.l1dcachesize": "65536"}
        mac = machine.darwin_caches(read=keys.get)
        self.assertEqual([(c.level, c.kind, c.size, c.shared, c.cores) for c in mac], [
            (1, "instruction", 192 << 10, 1, "performance"), (1, "data", 128 << 10, 1, "performance"),
            (2, "unified", 16 << 20, 6, "performance"), (1, "data", 64 << 10, 1, "efficiency")])
        self.assertIn("performance cores: L1i 192 KiB", machine.describe_caches(mac))

    def test_macos_offers_no_placement(self):
        topo = machine.Topology("macOS", tuple(machine.Core((k,)) for k in range(16)), pins=False)
        self.assertEqual(topo.placements(), {})
        self.assertIn("no placements", topo.describe()[-1])

    def test_the_command_line(self):
        code, out, err = CommandLineTests.run_main("topology")
        self.assertEqual(code, 0, err)
        self.assertIn("logical processors", out)
        code, out, err = CommandLineTests.run_main("topology", "--json")
        self.assertEqual(code, 0, err)
        facts = json.loads(out)
        self.assertGreaterEqual(facts["logical"], 1)
        self.assertIn("placements", facts)
        code, out, err = CommandLineTests.run_main("topology", "--placement", "no-such-placement")
        self.assertEqual(code, 1)
        self.assertIn("no placement", err)
        for name, placement in facts["placements"].items():
            code, out, _ = CommandLineTests.run_main("topology", "--placement", name)
            self.assertEqual((code, out.strip()), (0, placement["list"]))


if __name__ == "__main__":
    unittest.main()
