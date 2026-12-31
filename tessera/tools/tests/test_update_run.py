"""Tests of tessera/tools/update_run.py that need no binary: a case is played on a group that only
pretends, once as it should be and once for each thing that an update could lose; and what the tool
reads and writes itself."""

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOOLS))

import update_run as tool  # noqa: E402

OLD = tool.Version("old", Path("old/manytalk"), Path("old.mtimage"))
NEW = tool.Version("new", Path("new/manytalk"), Path("new.mtimage"))


class Pretended:
    """A group that answers as a real one does, but for the faults that it is given."""

    def __init__(self, *faults):
        self.faults, self.homes, self.shortens = faults, 1, False
        self.stock, self.receipts, self.running, self.asked = {}, {}, {}, 0
        self.updated, self.events = 0, []

    def deploy(self, version, homes):
        self.homes = homes

    def begin_issuer(self, version, homes):
        self.homes = homes
        self.events.append(("homes", homes, sorted(self.running)))

    def start(self, version, machine):
        self.events.append((version.name, machine))
        if version is NEW:
            self.updated += 1
        if version is OLD and self.updated:
            return False
        self.running[machine] = version
        return not (version is NEW and ("not ready", machine) in self.faults)

    def stop(self, machine):
        self.running.pop(machine, None)

    def stop_all(self):
        self.running.clear()

    def told(self, machine):
        return "why it ended"

    def left(self, most):
        return most

    def shortened(self):
        return ["never shortened" not in self.faults] * 3

    def request(self, version, token, count, session=None, home=1):
        lost = self.updated and session and "a receipt" in self.faults and token == "the first request"
        lost = lost or (self.updated and session and "the second home's receipt" in self.faults and home == 2)
        if (home, token) not in self.receipts or (self.updated and "runs twice" in self.faults and session):
            self.stock[home] = self.stock.get(home, 0) + count
            if self.updated and "the state" in self.faults:
                self.stock[home] = count
            self.asked += 1
            self.receipts[home, token] = tool.Answer(f"committed {self.stock[home]}", f"r{self.asked}", "s")
        if self.updated and "old callers" in self.faults and version is OLD:
            return tool.Answer("no answer", "", "")
        had = self.receipts[home, token]
        return tool.Answer(had.outcome, "another", "s") if lost else had


def played(case, *faults):
    group, said = Pretended(*faults), []
    course = tool.Course(case, group, OLD, NEW, said.append)
    course.go()
    return course, group, said


class Cases(unittest.TestCase):
    def test_every_combination_is_one(self):
        names = [case.name for case in tool.CASES]
        self.assertEqual(len(names), 12)
        self.assertEqual(len(set(names)), 12)
        self.assertIn("added-authority-shortened", names)

    def test_an_update_that_loses_nothing_has_no_problem(self):
        for case in tool.CASES:
            with self.subTest(case.name):
                course, group, _ = played(case)
                self.assertEqual(course.problems, [])
                self.assertEqual(group.homes, 1 if case.homes == "one" else 2)
                self.assertEqual(group.shortens, case.shortened)

    def test_the_order_is_the_case_s(self):
        for first, last in (("nodes", "authority"), ("authority", "node-1")):
            _, group, _ = played(tool.Case("one", first, False))
            updated = [event[1] for event in group.events if event[0] == "new"][:4]
            self.assertEqual(sorted(updated), ["authority", "node-1", "node-2", "node-3"])
            self.assertEqual(updated[-1], last)

    def test_a_home_is_added_while_nothing_runs(self):
        _, group, _ = played(tool.Case("added", "nodes", False))
        self.assertIn(("homes", 2, []), group.events)

    def test_each_loss_is_noticed(self):
        one = tool.Case("one", "nodes", False)
        for case, fault in (
            (one, "a receipt"),
            (one, "runs twice"),
            (one, "the state"),
            (one, "old callers"),
            (tool.Case("two", "authority", False), "the second home's receipt"),
            (tool.Case("added", "nodes", False), "the second home's receipt"),
        ):
            with self.subTest(case=case.name, fault=fault):
                course, _, said = played(case, fault)
                self.assertTrue(course.problems)
                self.assertTrue(any("NOT AS IT SHOULD BE" in line for line in said))

    def test_logs_that_the_old_version_does_not_shorten_are_noted(self):
        clock = iter(range(0, 10**6, 100))  # its patience is over at once
        with mock.patch.object(tool.time, "monotonic", lambda: next(clock)):
            course, _, said = played(tool.Case("two", "nodes", True), "never shortened")
        self.assertEqual(course.problems, [])
        self.assertEqual(course.notes, ["not every log was shortened before the update"])
        self.assertIn("the old version shortened the logs of 0 of 3 nodes before the update", said)
        self.assertEqual(played(tool.Case("two", "nodes", True))[0].notes, [])

    def test_a_case_whose_port_was_taken_begins_again(self):
        results = [{"problems": ["x: cannot listen on '127.0.0.1' port 7"]}] * 2 + [{"problems": []}] * 9
        for taken, attempts in ((2, 3), (0, 1)):
            asked = []

            def once(case, old, new, directory, ports, limit):
                asked.append(directory.name)
                return results[2 - taken + len(asked) - 1]

            with mock.patch.object(tool, "play_once", once):
                result = tool.play(tool.CASES[0], OLD, NEW, Path("x"), tool.Ports(), 1)
            self.assertEqual(asked, [f"one-nodes.{n}" for n in range(1, attempts + 1)])
            self.assertEqual(result["problems"], [])

    def test_a_process_that_does_not_start_ends_the_case_at_once(self):
        for machine in ("node-2", "authority"):
            group = Pretended(("not ready", machine))
            course = tool.Course(tool.Case("one", "nodes", False), group, OLD, NEW, lambda line: None)
            with self.assertRaises(tool.Failed) as why:
                course.go()
            self.assertEqual(str(why.exception), f"{machine} with the new version is not ready: why it ended")
            self.assertEqual(group.events[-1], ("new", machine))

    def test_a_node_that_goes_back_is_told_and_not_judged(self):
        course, _, said = played(tool.Case("one", "nodes", False))
        told = [line for line in said if line.startswith("for your information")]
        self.assertEqual(told, ["for your information: node-3 with the old version again does not start: why it ended"])
        self.assertEqual(course.problems, [])

    def test_a_case_that_breaks_off_is_a_problem_and_ends_what_it_started(self):
        ended = []

        class Broken(Pretended):
            def __init__(self, *_):
                super().__init__()

            def request(self, *_, **__):
                raise tool.Failed("no more")

            def close(self):
                ended.append(True)

        kept, tool.Group = tool.Group, Broken
        try:
            result = tool.play(tool.CASES[0], OLD, NEW, Path("nowhere"), tool.Ports(), 10)
        finally:
            tool.Group = kept
        self.assertEqual(result["problems"], ["the case did not come to its end: no more"])
        self.assertTrue(ended)


class Parts(unittest.TestCase):
    def group(self, directory):
        return tool.Group(Path(directory), [1, 2, 3, 4, 5, 6, 7], 10)

    def test_a_node_may_connect_to_the_others_and_to_the_authority(self):
        group = self.group("x")
        code, connect, ready = group.code_of("node-2")
        self.assertEqual(connect, [1, 3, 7])
        self.assertEqual(ready, "tessera node 2 ready")
        self.assertIn("node: 2 peerPorts: #(1 2 3) clientPorts: #(4 5 6) authorityPort: 7) root:", code)
        self.assertNotIn("scaled:", code)
        group.homes, group.shortens = 2, True
        code = group.code_of("node-2")[0]
        self.assertEqual(code.count("#(#TesseraStock #(#TesseraStock))"), 2)
        self.assertIn("; scaled: ", code)
        self.assertEqual(group.code_of("authority")[1], [])

    def test_the_answer_is_the_last_string(self):
        self.assertEqual(tool.printed_string("a line\n'first'\n'committed 5; ab; cd'\nnoise\n"), "committed 5; ab; cd")
        self.assertIsNone(tool.printed_string("nothing\n'\n"))

    def test_no_port_is_given_twice(self):
        ports = tool.Ports()
        found = ports.take(50) + ports.take(50)
        self.assertEqual(len(set(found)), 100)
        self.assertTrue(all(20000 <= port < 32000 for port in found))

    def test_a_port_that_somebody_holds_is_not_given(self):
        with tool.socket.socket() as held:
            held.bind(("127.0.0.1", 0))
            self.assertFalse(tool.Ports.is_free(held.getsockname()[1]))

    def test_a_closed_group_starts_nothing(self):
        with tempfile.TemporaryDirectory() as directory:
            group = self.group(directory)
            group.close()
            with self.assertRaises(tool.Failed) as why:
                group.start(OLD, "node-1")
            self.assertEqual(str(why.exception), "the tool is ending")

    def test_a_case_s_time_ends(self):
        group = self.group("x")
        self.assertLessEqual(group.left(180), 10)
        group.end = tool.time.monotonic() - 1
        with self.assertRaises(tool.Failed):
            group.left(180)

    def test_why_a_process_ended_is_its_unhandled_error(self):
        group = self.group("x")
        group.lines["node-1"] = ["ready", "Unhandled TesseraLogFault: it stops", "  a frame"]
        self.assertEqual(group.told("node-1"), "Unhandled TesseraLogFault: it stops")

    def test_a_shortened_log_is_seen_by_its_base(self):
        with tempfile.TemporaryDirectory() as directory:
            group = self.group(directory)
            (Path(directory) / "node-2-data" / "raft").mkdir(parents=True)
            (Path(directory) / "node-2-data" / "raft" / "base").write_bytes(b"x")
            self.assertEqual(group.shortened(), [False, True, False])


class Arguments(unittest.TestCase):
    def refused(self, *argv):
        with contextlib.redirect_stderr(io.StringIO()) as said, self.assertRaises(SystemExit) as ended:
            tool.arguments(list(argv))
        self.assertEqual(ended.exception.code, 2)
        return said.getvalue()

    def test_a_folder_that_is_no_version_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            said = self.refused("--old", directory)
        self.assertIn("--old lacks", said)
        self.assertIn("project.st", said)

    def test_what_is_wrong_is_said(self):
        with tempfile.TemporaryDirectory() as directory:
            version = Path(directory) / "version"
            (version / "corpus").mkdir(parents=True)
            (version / "tessera").mkdir()
            (version / "tessera" / "project.st").write_text("")
            tool.program_of(version).write_text("")
            both = ("--old", str(version), "--new", str(version))
            self.assertIn("no case has", self.refused(*both, "--only", "three"))
            self.assertIn("at least one", self.refused(*both, "--jobs", "0"))
            self.assertIn("exists", self.refused(*both, "--keep", directory))
            chosen = tool.arguments([*both, "--only", "added"])
            self.assertEqual(len(chosen.cases), 4)
            self.assertEqual(chosen.new_program, tool.program_of(version.resolve()))


if __name__ == "__main__":
    unittest.main()
