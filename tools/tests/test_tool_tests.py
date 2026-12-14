"""Tests for tools/tool_tests.py, check.sh's lane P (slice WS-K85): the modules it runs are the ones
``unittest discover -s tools/tests`` loads, each with the command that loads it alone; every module
runs, after a failure too, its output printed whole under a line naming it; the failing ones are
named again with their command; a package in the directory is refused; and check.sh's lane P runs
it in place of the one discover."""

from __future__ import annotations

import io
import os
import tempfile
import textwrap
import unittest
from pathlib import Path

from helpers import REPO

import tool_tests


class ModulesTests(unittest.TestCase):
    def test_the_modules_are_the_ones_discover_loads(self):
        loaded = unittest.defaultTestLoader.discover(str(REPO / "tools" / "tests"), top_level_dir=None)

        def modules(suite) -> set[str]:
            found = set()
            for item in suite:
                if isinstance(item, unittest.TestSuite):
                    found |= modules(item)
                else:
                    found.add(type(item).__module__)
            return found

        self.assertEqual(set(tool_tests.modules_of(tool_tests.TESTS)), modules(loaded))
        self.assertIn("test_tool_tests", tool_tests.modules_of(tool_tests.TESTS))
        self.assertEqual(tool_tests.command("test_machine")[1:],
                         ["-B", "-m", "unittest", "discover", "-s", "tools/tests", "-p", "test_machine.py"])

    def test_a_directory_outside_the_checkout_is_named_by_its_absolute_path(self):
        # Slice WS-K88: on the administrator's Windows machine the temporary directory lies on
        # another drive than the checkout, where no relative path leads (os.path.relpath raised).
        with tempfile.TemporaryDirectory() as tmp:
            outside = Path(tmp) / "tests"
            if REPO in outside.resolve().parents:
                self.skipTest("the temporary directory lies inside the checkout")
            start = tool_tests.start_of(outside)
            self.assertEqual(start, Path(os.path.abspath(outside)).as_posix())
            self.assertTrue(Path(start).is_absolute(), start)
        self.assertEqual(tool_tests.start_of(REPO / "tools" / "tests"), "tools/tests")

    def test_a_package_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "test_a.py").write_text("", encoding="utf-8")
            (Path(tmp) / "sub").mkdir()
            (Path(tmp) / "sub" / "__init__.py").write_text("", encoding="utf-8")
            with self.assertRaises(ValueError):
                tool_tests.modules_of(Path(tmp))
            (Path(tmp) / "sub" / "__init__.py").unlink()
            self.assertEqual(tool_tests.modules_of(Path(tmp)), ["test_a"])


MODULE = textwrap.dedent('''\
    import unittest

    class T(unittest.TestCase):
        def test_one(self):
            print("output of {name}")
            self.assertTrue({passes})

        def test_two(self):
            pass
''')


class RunTests(unittest.TestCase):
    def test_every_module_runs_and_a_failure_is_named_with_its_command(self):
        with tempfile.TemporaryDirectory() as tmp:
            tests = Path(tmp) / "tests"
            tests.mkdir()
            for name, passes in (("test_alpha", True), ("test_broken", False), ("test_gamma", True)):
                (tests / f"{name}.py").write_text(MODULE.format(name=name, passes=passes), encoding="utf-8")
            out = io.StringIO()
            status = tool_tests.run(tool_tests.modules_of(tests), jobs=2, record_path=Path(tmp) / "record.json",
                                    tests=tests, out=out)
            text = out.getvalue()
            self.assertEqual(status, 1, text)
            start = tool_tests.start_of(tests)
            for name in ("test_alpha", "test_broken", "test_gamma"):
                with self.subTest(module=name):
                    self.assertIn(f"output of {name}", text)
                    verdict = "FAILED (exit 1)" if name == "test_broken" else "passed"
                    self.assertIn(f"---- {start}/{name}.py: {verdict}, 2 tests in ", text)
            self.assertIn("tool_tests: 3 modules, 6 tests in ", text)
            self.assertIn("tool_tests: FAILED: 1 module; each alone:", text)
            self.assertIn(f"python3 -B -m unittest discover -s {start} -p test_broken.py", text)
            self.assertTrue((Path(tmp) / "record.json").is_file())
            (tests / "test_broken.py").unlink()
            out = io.StringIO()
            self.assertEqual(tool_tests.run(tool_tests.modules_of(tests), jobs=8, record_path=Path(tmp) / "record.json",
                                            tests=tests, out=out), 0, out.getvalue())
            self.assertIn("tool_tests: passed", out.getvalue())


class CheckScriptTests(unittest.TestCase):
    def test_lane_p_runs_the_modules_side_by_side(self):
        text = (REPO / "scripts" / "check.sh").read_text(encoding="utf-8")
        lane_p = text[text.index("lane_p() {"):]
        lane_p = lane_p[:lane_p.index("\n}\n")]
        self.assertIn("python3 -B tools/tool_tests.py --jobs 8", lane_p)
        self.assertNotIn("python3 -B -m unittest discover", lane_p)


if __name__ == "__main__":
    unittest.main()
