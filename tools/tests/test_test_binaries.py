"""Tests for tools/test_binaries.py, check.sh's test phase (slice WS-K22; the review of the checks,
C1): cargo's messages give exactly the executables ``cargo test`` runs, in cargo's order, each
named as cargo's ``Running`` line names it and with the cargo line that reruns it; the plan runs
the longest first, a binary without a record before any, estimates a binary at its recorded peak or
at the D52 rule, and admits one beside the running ones only within the jobs and the budget, or
alone; and a run over stand-in executables runs every one — after a failure too — from its
package's directory with cargo's variables and the arguments given, prints each one's output whole
under its Running line, sums libtest's counts, names the failing one with its rerun line, keeps two
binaries whose recorded peaks do not fit together apart, and writes the record."""

from __future__ import annotations

import io
import json
import os
import re
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

from helpers import REPO

import test_binaries as tb

GIB = 2 ** 30


def message(package: str, kind: str, name: str, src: str, executable: str | None, *, test: bool = True,
            root: str = "/w", debug: bool = True) -> str:
    return json.dumps({
        "reason": "compiler-artifact",
        "package_id": f"path+file://{root}/crates/{package}#{package}@0.4.0",
        "manifest_path": f"{root}/crates/{package}/Cargo.toml",
        "target": {"kind": [kind], "crate_types": [kind], "name": name, "src_path": f"{root}/crates/{package}/{src}"},
        "profile": {"opt_level": "0" if debug else "3", "debug_assertions": debug, "test": test},
        "executable": executable, "fresh": True,
    })


MESSAGES = "\n".join([
    '{"reason":"build-script-executed","package_id":"x"}',
    message("mt-heap", "test", "properties", "tests/properties.rs", "/w/target/debug/deps/properties-0123456789abcdef"),
    message("manytalk", "bin", "manytalk", "src/main.rs", "/w/target/debug/manytalk", test=False),
    message("manytalk", "bin", "manytalk", "src/main.rs", "/w/target/debug/deps/manytalk-1111111111111111"),
    message("mt-heap", "lib", "mt_heap", "src/lib.rs", "/w/target/debug/deps/mt_heap-2222222222222222"),
    message("mt-heap", "lib", "mt_heap", "src/lib.rs", None, test=False),
    message("manytalk", "example", "demo", "examples/demo.rs", "/w/target/debug/examples/demo", test=False),
    message("manytalk", "test", "export", "tests/export.rs", "/w/target/release/deps/export-3333333333333333",
            debug=False),
    message("manytalk", "test", "export", "tests/export.rs", "/w/target/debug/deps/export-4444444444444444"),
    "Compiling something (not JSON)",
    '{"reason":"build-finished","success":true}',
])


class MessagesTests(unittest.TestCase):
    def test_the_messages_give_cargos_test_executables_in_cargos_order(self):
        found = tb.binaries_of(MESSAGES)
        self.assertEqual([(b.package, b.kind, b.name, b.profile) for b in found], [
            ("manytalk", "bin", "manytalk", "debug"), ("manytalk", "test", "export", "debug"),
            ("manytalk", "test", "export", "release"),
            ("mt-heap", "lib", "mt_heap", "debug"), ("mt-heap", "test", "properties", "debug")])
        heap = found[3]
        self.assertEqual(heap.label(), "unittests src/lib.rs")
        self.assertEqual(heap.rerun(), "cargo test -p mt-heap --lib")
        self.assertEqual(heap.version, "0.4.0")
        self.assertEqual(found[0].rerun(), "cargo test -p manytalk --bin manytalk")
        self.assertEqual(found[1].label(), "tests/export.rs")
        self.assertEqual(found[1].rerun(), "cargo test -p manytalk --test export")
        self.assertEqual(found[2].rerun(), "cargo test --release -p manytalk --test export")
        self.assertNotEqual(found[1].key, found[2].key)

    def test_both_forms_of_cargos_package_id(self):
        self.assertEqual(tb.package_of("path+file:///w/crates/mt-heap#0.4.0", "/w/crates/mt-heap/Cargo.toml"),
                         ("mt-heap", "0.4.0"))
        self.assertEqual(tb.package_of("path+file:///w/crates/heap#mt-heap@0.4.0", "/w/crates/heap/Cargo.toml"),
                         ("mt-heap", "0.4.0"))


class PlanTests(unittest.TestCase):
    def binaries(self) -> list[tb.Binary]:
        return tb.binaries_of(MESSAGES)

    def test_the_longest_first_and_a_binary_without_a_record_before_any(self):
        found = self.binaries()
        record = {found[0].key: {"seconds": 5.0, "peak_bytes": GIB}, found[3].key: {"seconds": 50.0, "peak_bytes": 2 * GIB},
                  found[4].key: {"seconds": 1.0}}
        plan = tb.plan(found, record, budget=96 * GIB, jobs=4, unknown=64 * GIB)
        self.assertEqual([b.key for b in plan.binaries][2:], [found[3].key, found[0].key, found[4].key])
        self.assertEqual({b.key for b in plan.binaries[:2]}, {found[1].key, found[2].key})
        self.assertEqual(plan.estimate[found[3].key], 2 * GIB)
        self.assertEqual(plan.estimate[found[4].key], 64 * GIB, "a record without a peak: the unknown estimate")
        self.assertEqual(plan.estimate[found[1].key], 64 * GIB)

    def test_a_binary_starts_within_the_jobs_and_the_budget_or_alone(self):
        found = self.binaries()
        record = {b.key: {"seconds": 1.0, "peak_bytes": 60 * GIB} for b in found[:2]}
        record.update({b.key: {"seconds": 1.0, "peak_bytes": GIB} for b in found[2:]})
        plan = tb.plan(found, record, budget=96 * GIB, jobs=3, unknown=64 * GIB)
        heavy_a, heavy_b, light_a, light_b, light_c = found
        self.assertTrue(tb.fits(plan, [], heavy_a), "nothing runs: any binary starts")
        self.assertFalse(tb.fits(plan, [heavy_a], heavy_b), "two of 60 GiB exceed 96 GiB")
        self.assertTrue(tb.fits(plan, [heavy_a], light_a))
        self.assertFalse(tb.fits(plan, [heavy_a, light_a, light_b], light_c), "three jobs at once")
        huge = tb.plan(found, {}, budget=10 * GIB, jobs=3, unknown=64 * GIB)
        self.assertTrue(tb.fits(huge, [], heavy_a), "a binary larger than the budget runs alone")
        self.assertFalse(tb.fits(huge, [heavy_a], light_a))

    def test_the_record_overrides_the_release_machines_table_scaled_to_the_threads(self):
        table = {"a/test/x": {"seconds": 10.0, "peak_bytes": 4 * GIB}, "a/test/y": {"seconds": 2.0, "peak_bytes": GIB}}
        record = {"a/test/y": {"seconds": 3.0, "peak_bytes": 2 * GIB}}
        known = tb.merged(record, table, threads=64, table_threads=16)
        self.assertEqual(known["a/test/x"], {"seconds": 10.0, "peak_bytes": 16 * GIB})
        self.assertEqual(known["a/test/y"], {"seconds": 3.0, "peak_bytes": 2 * GIB})
        self.assertEqual(tb.merged({}, table, threads=8, table_threads=16)["a/test/x"]["peak_bytes"], 4 * GIB,
                         "never scaled down")
        stored, threads = tb.load_table()
        self.assertGreater(threads, 0)
        for key, entry in stored.items():
            with self.subTest(binary=key):
                self.assertRegex(key, r"^[a-z0-9-]+/(lib|bin|test)/[A-Za-z0-9_-]+(@release)?(#shared)?$")
                self.assertGreater(entry["seconds"], 0)

    def test_libtests_counts_are_summed(self):
        text = ("running 3 tests\ntest a ... ok\n\ntest result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; "
                "0 filtered out; finished in 0.01s\n\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; "
                "4 filtered out; finished in 0.2s\n")
        self.assertEqual(tb.counts_of(text), (3, 1, 1, 0, 4))
        self.assertIsNone(tb.counts_of("no result here\n"))

    def test_the_default_threads_and_budget_are_the_machines(self):
        facts = tb.machine.Facts(system="x", processor="p", cores=16, logical=16, groups=1, parallelism=16,
                                 memory=128 * GIB)
        self.assertEqual(tb.default_threads(facts, environ={}), 16)
        self.assertEqual(tb.default_threads(facts, environ={"RUST_TEST_THREADS": "5"}), 5)
        self.assertEqual(tb.machine.MEMORY_SHARE, 0.75)


# A stand-in test binary: prints where it runs and what it was given, records when it ran, and
# fails when its name says so.
STAND_IN = textwrap.dedent('''\
    #!/usr/bin/env python3
    import os, re, sys, time
    name = re.sub(r"-[0-9a-f]{16}(\\.exe)?$", "", os.path.basename(sys.argv[0]))
    marks = os.environ["K22_MARKS"]
    with open(os.path.join(marks, name + ".start"), "w") as f:
        f.write(repr(time.monotonic()))
    print(f"running 1 test")
    print(f"cwd={os.path.basename(os.getcwd())} dir={os.path.basename(os.environ['CARGO_MANIFEST_DIR'])} "
          f"pkg={os.environ['CARGO_PKG_NAME']} args={sys.argv[1:]}")
    time.sleep(float(os.environ.get("K22_SLEEP", "0.3")))
    failing = "failing" in name
    print(f"test {name}::it ... {'FAILED' if failing else 'ok'}")
    print(f"test result: {'FAILED' if failing else 'ok'}. {0 if failing else 1} passed; {1 if failing else 0} failed; "
          f"0 ignored; 0 measured; 0 filtered out; finished in 0.30s")
    with open(os.path.join(marks, name + ".end"), "w") as f:
        f.write(repr(time.monotonic()))
    sys.exit(101 if failing else 0)
''')


class RunTests(unittest.TestCase):
    def run_binaries(self, names: dict[str, str], record: dict, *, budget: float, jobs: int = 4):
        """Runs stand-ins (name -> package) and answers the exit status, the output, the marks'
        directory and the record written."""
        tmp = Path(tempfile.mkdtemp(prefix="test-binaries-"))
        self.addCleanup(lambda: __import__("shutil").rmtree(tmp, ignore_errors=True))
        lines = []
        for name, package in names.items():
            exe = tmp / "target" / "debug" / "deps" / f"{name}-0123456789abcdef"
            exe.parent.mkdir(parents=True, exist_ok=True)
            exe.write_text(STAND_IN, encoding="utf-8", newline="\n")
            exe.chmod(0o755)
            (tmp / "crates" / package).mkdir(parents=True, exist_ok=True)
            lines.append(message(package, "test", name, f"tests/{name}.rs", str(exe), root=str(tmp)))
        binaries = tb.binaries_of("\n".join(lines))
        record_path = tmp / "record.json"
        keyed = {f"{names[k]}/test/{k}": v for k, v in record.items()}
        record_path.write_text(json.dumps({"binaries": keyed}), encoding="utf-8")
        marks = tmp / "marks"
        marks.mkdir()
        out = io.StringIO()
        previous = os.environ.get("K22_MARKS")
        os.environ["K22_MARKS"] = str(marks)
        cwd = os.getcwd()
        os.chdir(tmp)
        try:
            status = tb.run(binaries, ["--quiet-not", "x"], budget=budget, jobs=jobs, unknown=64 * GIB,
                            record_path=record_path, logs=tmp / "logs", out=out)
        finally:
            os.chdir(cwd)
            if previous is None:
                os.environ.pop("K22_MARKS", None)
            else:
                os.environ["K22_MARKS"] = previous
        return status, out.getvalue(), marks, json.loads(record_path.read_text(encoding="utf-8"))["binaries"]

    def interval(self, marks: Path, name: str) -> tuple[float, float]:
        return (float((marks / f"{name}.start").read_text()), float((marks / f"{name}.end").read_text()))

    def test_every_binary_runs_as_cargo_runs_it_and_a_failure_is_named(self):
        names = {"alpha": "mt-a", "failing": "mt-b", "gamma": "mt-a"}
        light = {name: {"seconds": 1.0, "peak_bytes": 2 ** 20} for name in names}
        status, text, marks, record = self.run_binaries(names, light, budget=96 * GIB)
        self.assertEqual(status, 1, text)
        for name, package in names.items():
            with self.subTest(binary=name):
                self.assertTrue((marks / f"{name}.end").exists(), "every binary ran, the failing one's neighbours too")
                self.assertIn(f"cwd={package} dir={package} pkg={package} args=['--quiet-not', 'x']", text)
                block = re.search(rf"     Running tests/{name}\.rs \(target/debug/deps/{name}-0123456789abcdef\)\n"
                                  rf"running 1 test\n.*?\ntest {name}::it \.\.\. (ok|FAILED)\n", text, re.DOTALL)
                self.assertIsNotNone(block, f"{name}'s output whole under its Running line:\n{text}")
                self.assertIn(f"mt-{'b' if name == 'failing' else 'a'}/test/{name}", record)
        self.assertIn("test_binaries: 3 binaries in", text)
        self.assertIn(": 2 passed, 1 failed, 0 ignored, 0 measured, 0 filtered out", text)
        self.assertIn("test_binaries: FAILED: 1 binary; each alone:", text)
        self.assertIn("cargo test -p mt-b --test failing", text)
        summary = text[text.index("every binary, in cargo's order:"):]
        self.assertLess(summary.index("mt-a tests/alpha.rs"), summary.index("mt-a tests/gamma.rs"))
        self.assertLess(summary.index("mt-a tests/gamma.rs"), summary.index("mt-b tests/failing.rs"))
        for entry in record.values():
            self.assertGreater(entry["seconds"], 0)

    def test_binaries_whose_peaks_do_not_fit_together_run_apart(self):
        names = {"heavy1": "mt-a", "heavy2": "mt-a", "light1": "mt-b", "light2": "mt-b"}
        record = {"heavy1": {"seconds": 9.0, "peak_bytes": 60 * GIB}, "heavy2": {"seconds": 8.0, "peak_bytes": 60 * GIB},
                  "light1": {"seconds": 1.0, "peak_bytes": GIB}, "light2": {"seconds": 1.0, "peak_bytes": GIB}}
        status, text, marks, _ = self.run_binaries(names, record, budget=96 * GIB)
        self.assertEqual(status, 0, text)
        h1, h2 = self.interval(marks, "heavy1"), self.interval(marks, "heavy2")
        self.assertTrue(h1[1] <= h2[0] or h2[1] <= h1[0], f"the two heavy binaries overlapped: {h1} {h2}")
        l1 = self.interval(marks, "light1")
        self.assertLess(l1[0], h1[1], "a light binary runs beside a heavy one")


    def test_the_binaries_that_time_themselves_run_last_and_alone(self):
        names = {"pool": "mt-net", "alpha": "mt-a", "beta": "mt-a", "sync_net": "mt-net"}
        light = {name: {"seconds": 1.0, "peak_bytes": 2 ** 20} for name in names}
        status, text, marks, _ = self.run_binaries(names, light, budget=96 * GIB)
        self.assertEqual(status, 0, text)
        self.assertIn("2 of them alone after the others", text)
        shared_end = max(self.interval(marks, n)[1] for n in ("alpha", "beta"))
        pool, sync = self.interval(marks, "pool"), self.interval(marks, "sync_net")
        self.assertGreaterEqual(min(pool[0], sync[0]), shared_end, "after every other binary")
        self.assertTrue(pool[1] <= sync[0] or sync[1] <= pool[0], f"one at a time: {pool} {sync}")
        found = tb.binaries_of("\n".join(message(p, "test", n, f"tests/{n}.rs", f"/w/{n}") for n, p in names.items()))
        self.assertEqual({b.name for b in tb.selected(found, "solo")}, {"pool", "sync_net"})
        self.assertEqual({b.name for b in tb.selected(found, "shared")}, {"alpha", "beta"})
        self.assertEqual(len(tb.selected(found, "all")), 4)


class AtOnceTests(unittest.TestCase):
    """A binary of AT_ONCE runs so many of its tests at a time, or fewer where cargo's default or half the
    machine's hardware threads are fewer."""

    def test_the_node_tests_run_eight_at_a_time_at_most_and_alone_on_a_small_machine(self):
        nodes, other = tb.binaries_of("\n".join([
            message("manytalk", "test", "tessera_nodes", "tests/tessera_nodes.rs", "/w/target/debug/deps/tessera_nodes-1"),
            message("mt-a", "test", "alpha", "tests/alpha.rs", "/w/target/debug/deps/alpha-2")]))
        if nodes.name != "tessera_nodes":
            nodes, other = other, nodes
        for hardware, given, at_once in ((128, "", "8"), (16, "", "8"), (16, "32", "8"), (16, "2", "2"),
                                         (12, "", "6"), (4, "", "2"), (4, "16", "2"), (3, "", "1"), (1, "", "1")):
            facts = tb.replace(tb.machine.facts(), parallelism=hardware)
            with self.subTest(hardware=hardware, given=given), \
                    mock.patch.object(tb.machine, "facts", return_value=facts):
                environ = {"RUST_TEST_THREADS": given} if given else {}
                self.assertEqual(tb.child_env(nodes, environ)["RUST_TEST_THREADS"], at_once)
                self.assertNotIn("RUST_TEST_THREADS", tb.child_env(other, {}))
                self.assertEqual((nodes.solo, other.solo), (hardware < 16, False))
                self.assertEqual([b.name for b in tb.selected([nodes, other], "solo")],
                                 ["tessera_nodes"] if hardware < 16 else [])
        self.assertLessEqual(set(tb.AT_ONCE), set(tb.SOLO_BELOW))
        self.assertFalse(tb.SOLO & set(tb.SOLO_BELOW))


class SplitTests(unittest.TestCase):
    """Slice WS-K85: a binary of SHARED_TESTS runs as two parts, its named tests beside the others
    and the rest alone, each test in exactly one part."""

    def test_a_split_binary_runs_its_named_tests_beside_the_others_and_the_rest_alone(self):
        names = tb.SHARED_TESTS["mt-interp/test/executor"]
        found = tb.binaries_of("\n".join([
            message("mt-interp", "test", "executor", "tests/executor.rs", "/w/target/debug/deps/executor-1"),
            message("mt-a", "test", "alpha", "tests/alpha.rs", "/w/target/debug/deps/alpha-2")]))
        parts = tb.split(found, [])
        self.assertEqual([(b.name, b.part) for b in parts], [("alpha", ""), ("executor", "shared"), ("executor", "solo")])
        shared, solo = parts[1], parts[2]
        self.assertEqual((shared.key, solo.key), ("mt-interp/test/executor#shared", "mt-interp/test/executor"))
        self.assertEqual((shared.solo, solo.solo, parts[0].solo), (False, True, False))
        self.assertEqual(shared.part_args(), ["--exact", *names])
        self.assertEqual(solo.part_args(), ["--exact", *[arg for name in names for arg in ("--skip", name)]])
        self.assertEqual([b.key for b in tb.selected(parts, "shared")], ["mt-a/test/alpha", shared.key])
        self.assertEqual([b.key for b in tb.selected(parts, "solo")], [solo.key])
        self.assertEqual(shared.rerun(), f"cargo test -p mt-interp --test executor -- --exact {' '.join(names)}")
        self.assertTrue(solo.rerun().startswith(f"cargo test -p mt-interp --test executor -- --exact --skip {names[0]}"))
        self.assertIn("(6 tests beside the others)", shared.label())
        self.assertEqual(tb.split(found, ["--nocapture"]), found, "with arguments every binary runs whole")
        # Every name is a test of the executor's file, and none of them times itself against a bound
        # (their helpers' deadlines are hang guards of 120 s and more).
        source = (REPO / "crates" / "mt-interp" / "tests" / "executor.rs").read_text(encoding="utf-8")
        for name in names:
            with self.subTest(test=name):
                self.assertIn(f"#[test]\nfn {name}() {{", source)
                self.assertIn("collector_stress", name)

    def test_a_named_test_that_no_longer_runs_fails_the_shared_part(self):
        tmp = Path(tempfile.mkdtemp(prefix="test-binaries-"))
        self.addCleanup(lambda: __import__("shutil").rmtree(tmp, ignore_errors=True))
        exe = tmp / "target" / "debug" / "deps" / "executor-0123456789abcdef"
        exe.parent.mkdir(parents=True)
        # libtest under --exact: the named tests that exist run; here one of two.
        exe.write_text("#!/usr/bin/env python3\nimport sys\nprint('args', sys.argv[1:])\n"
                       "print('test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; "
                       "finished in 0.01s')\n", encoding="utf-8", newline="\n")
        exe.chmod(0o755)
        (tmp / "crates" / "mt-interp").mkdir(parents=True)
        whole = tb.binaries_of(message("mt-interp", "test", "executor", "tests/executor.rs", str(exe), root=str(tmp)))[0]
        for names, status in ((("first", "renamed"), 1), (("first",), 0)):
            with self.subTest(names=names):
                out = io.StringIO()
                part = tb.replace(whole, part="shared", names=names)
                got = tb.run([part], [], budget=96 * GIB, jobs=4, unknown=GIB, record_path=tmp / "record.json",
                             logs=tmp / "logs", out=out)
                self.assertEqual(got, status, out.getvalue())
                self.assertIn(f"args ['--exact', {', '.join(repr(n) for n in names)}]", out.getvalue())
                if status:
                    self.assertIn("ran 1 of its 2 named tests", out.getvalue())

    def test_what_a_test_left_out_is_named_and_kept(self):
        # Decision D269: a passing test's own line on standard error, whether libtest had begun a
        # line of its own or not; each once, in the summary and in the file for check.sh's end.
        tmp = Path(tempfile.mkdtemp(prefix="test-binaries-"))
        self.addCleanup(lambda: __import__("shutil").rmtree(tmp, ignore_errors=True))
        exe = tmp / "target" / "debug" / "deps" / "small-0123456789abcdef"
        exe.parent.mkdir(parents=True)
        exe.write_text("#!/usr/bin/env python3\nimport sys\n"
                       "print('test a ... ', end='', flush=True)\n"
                       "print('not run on this system: the seats: 15 on 4', file=sys.stderr, flush=True)\n"
                       "print('ok', flush=True)\n"
                       "print('not run on this system: the seats: 15 on 4', file=sys.stderr, flush=True)\n"
                       "print('not run on this system: the other: why', file=sys.stderr, flush=True)\n"
                       "print('test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; "
                       "finished in 0.01s')\n", encoding="utf-8", newline="\n")
        exe.chmod(0o755)
        (tmp / "crates" / "mt-a").mkdir(parents=True)
        found = tb.binaries_of(message("mt-a", "test", "small", "tests/small.rs", str(exe), root=str(tmp)))
        not_run = tmp / "not-run.txt"
        not_run.write_text("something before\n", encoding="utf-8")
        out = io.StringIO()
        self.assertEqual(tb.run(found, [], budget=96 * GIB, jobs=4, unknown=GIB, record_path=tmp / "record.json",
                                logs=tmp / "logs", out=out, not_run=not_run), 0, out.getvalue())
        self.assertEqual(not_run.read_text(encoding="utf-8").splitlines(),
                         ["something before", "the seats: 15 on 4", "the other: why"])
        self.assertEqual(out.getvalue().count("test_binaries: not run on this system: "), 2)



class CheckScriptTests(unittest.TestCase):
    def test_check_sh_runs_every_test_binary_through_the_runner_and_the_export_test_in_release(self):
        text = (REPO / "scripts" / "check.sh").read_text(encoding="utf-8")
        # The shared binaries in lane T, the ones run alone in the tail, after the lanes; since slice
        # WS-K85 both with the check's image to copy.
        lane_t = text[text.index("lane_t() {"):]
        lane_t = lane_t[:lane_t.index("\n}\n")]
        self.assertIn("MT_TEST_KERNEL_IMAGE=$kernel_image python3 -B tools/test_binaries.py run", lane_t)
        self.assertIn("--select shared", lane_t)
        lanes = text.index('side_by_side lane "$check_dir/lane-" lane_ T L P I F')
        self.assertGreater(text.index("--select solo"), lanes)
        self.assertLess(text.index("--select solo"), text.index("./target/release/manytalk test --image"))
        for part in ("cargo test --workspace --no-run --message-format=json-render-diagnostics",
                     "cargo test --release -p manytalk --test export --no-run --message-format=json-render-diagnostics",
                     "python3 -B tools/test_binaries.py run --messages", "--select shared", "--select solo",
                     "cargo test --workspace --doc"):
            self.assertTrue(part in text, part)
        export = (REPO / "crates" / "manytalk" / "tests" / "export.rs").read_text(encoding="utf-8")
        # Only ToolSession's export is the release run's alone; every other runs in both.
        self.assertEqual(export.count("cfg_attr(\n    debug_assertions,\n    ignore"), 1)
        ignored = export[export.index("cfg_attr(\n    debug_assertions"):]
        self.assertIn('"Web-Tools", "ToolSession")', ignored[:600])


if __name__ == "__main__":
    unittest.main()
