"""Tests of tessera/tools/machines_run.py and machines.py that need no binary and no other machine:
the inventory and what is refused, the lines that would be sent, processes ended by their id and at
their deadline, an enrollment secret that goes to its machine and nowhere else, and a report that
names nobody. No test calls `ssh` or `scp`: what they would be given is compared as text."""

import base64
import contextlib
import io
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOOLS))

import machines  # noqa: E402
import machines_run as runs  # noqa: E402
from machines import Failed, Here, Posix, Ssh, Windows  # noqa: E402

EXAMPLE = json.loads((TOOLS / "machines_example.json").read_text())

# A program that stands for `manytalk` in the operator's steps: it answers as they do, and `expect:`
# writes each machine's secret, which the test then looks for everywhere.
STAND_IN = r'''#!{python}
import hashlib, re, sys
from pathlib import Path
given = dict(zip(sys.argv[2:], sys.argv[3:]))
data, secrets = Path(given["--data-dir"]), Path(given["--secrets-dir"])
step = given["--eval"]
root = hashlib.sha384(b"root").hexdigest()
for name in re.findall(r"expect: '([^']+)'", step):
    (data / f"{{name}}.prov").write_text("public")
    (secrets / f"{{name}}.p1").write_text("SECRET-OF-" + name)
files = {{"makeRoot": "root.pub", "makeIssuerFor:": "issuer.req", "certifyIssuer:": "issuer.cert"}}
for kind, name in files.items():
    if kind in step:
        (data / name).write_text("public")
for name in re.findall(r"forget: '([^']+)'", step):
    (secrets / name).unlink()
if "takeIn:" in step:
    (secrets / (re.search(r"takeIn: '([^']+)\.prov'", step).group(1) + ".p1")).read_text()
print("'trust root " + root + "; issuer request " + root + "; the secret is here'")
'''


def inventory(**changes) -> str:
    return json.dumps({**json.loads(json.dumps(EXAMPLE)), **changes})


def with_machine(number: int, **changes) -> str:
    given = json.loads(json.dumps(EXAMPLE))
    given["machines"][number - 1].update(changes)
    return json.dumps(given)


class Scratch(unittest.TestCase):
    def setUp(self):
        self.scratch = Path(os.path.realpath(tempfile.mkdtemp(prefix="test-machines-")))
        self.addCleanup(shutil.rmtree, self.scratch, ignore_errors=True)

    def here(self, count: int = 3) -> list[machines.Machine]:
        """So many machines that are directories of this one."""
        given = [
            {"number": n, "reach": "here", "system": machines.THIS_SYSTEM,
             "directory": f"{self.scratch}/m{n}", "manytalk": f"{self.scratch}/manytalk",
             "image": f"{self.scratch}/image"}
            for n in range(1, count + 1)
        ]  # fmt: skip
        self.inventory = json.dumps({"authority": 1, "caller": 2, "machines": given})
        return machines.inventory_from(self.inventory)[0]

    def machine(self) -> machines.Machine:
        machine = self.here()[0]
        machine.claim()
        return machine


@unittest.skipIf(machines.THIS_SYSTEM != "macOS", "the example's first machine is this one, a Mac")
class Example(unittest.TestCase):
    def test_the_example_reads(self):
        read, roles = machines.inventory_from(inventory())
        self.assertEqual([m.number for m in read], [1, 2, 3])
        self.assertEqual(roles, {"authority": 1, "caller": 2})
        self.assertEqual(str(read[1].place("peer")), "192.0.2.2:7401")
        self.assertEqual(read[1].place("peer").literal, "'192.0.2.2:7401'")
        self.assertEqual(read[1].place("signal").literal, "7431")

    def test_what_an_inventory_may_not_say(self):
        for wrong, text in {
            "ssh options in an alias": with_machine(2, reach={"ssh": "-oProxyCommand=x"}),
            "an account in an alias": with_machine(2, reach={"ssh": "somebody@second"}),
            "a password": with_machine(2, password="x"),
            "a system's directory": with_machine(2, directory="/tmp"),
            "a path the shell would read": with_machine(2, directory="/tmp/a b;c"),
            "every address": with_machine(2, address="0.0.0.0"),
            "a name for an address": with_machine(2, address="second.example"),
            "a missing port": with_machine(2, ports={"peer": 7401}),
            "two machines": inventory(machines=EXAMPLE["machines"][:2]),
            "an authority that is no machine": inventory(authority=4),
            "another system here": with_machine(1, system="Windows"),
        }.items():
            with self.subTest(wrong), self.assertRaises(Failed):
                machines.inventory_from(text)

    def test_nothing_beyond_loopback_is_touched_without_the_word(self):
        with tempfile.TemporaryDirectory() as scratch:
            path = Path(scratch) / "inventory.json"
            path.write_text(inventory())
            said, told = io.StringIO(), io.StringIO()
            with (
                mock.patch.object(subprocess, "run", side_effect=AssertionError("a call")),
                contextlib.redirect_stderr(said), contextlib.redirect_stdout(told),
            ):  # fmt: skip
                self.assertEqual(runs.main([str(path)]), 2)
            self.assertIn("--network", said.getvalue())

    def test_the_addresses_are_named_first(self):
        read, roles = machines.inventory_from(inventory())
        named = runs.named_openings(read, roles)
        self.assertEqual(len(named), 3)
        self.assertIn("listens on 192.0.2.1: 7401 (peer), 7411 (client), 7421 (gate), 7400", named[0])
        self.assertIn("over ssh as second", named[1])
        self.assertNotIn("7431", " ".join(named))  # the signal stays on loopback


class Borrowed(unittest.TestCase):
    def test_what_the_two_peer_run_lends_is_there(self):
        """M3-11 takes names from two_peer_run.py: one that is gone shows here, not in a run."""
        text = (TOOLS / "machines_run.py").read_text(encoding="utf-8")
        names = set(re.findall(r"\btwo_peers\.(\w+)", text))
        self.assertIn("PORT_OPENS", names)
        self.assertEqual([], [name for name in names if not hasattr(runs.two_peers, name)])

    def test_what_is_not_played_there_is_a_variant_with_an_expected_reason(self):
        expected = {**runs.two_peers.PORT_ANSWERS_OPENING, **runs.two_peers.PORT_OPENS}
        self.assertLessEqual(set(runs.ELSEWHERE) - {"recorded"}, set(expected))


class Lines(unittest.TestCase):
    """What would be sent, as text."""

    def test_ssh_gets_two_options_and_no_other(self):
        reach, line = Ssh("second"), Posix("Linux").line("cat 'a file'")
        options = ["-o", "BatchMode=yes", "-o", "ConnectTimeout=10"]
        self.assertEqual(reach.argv(line), ["ssh", *options, "second", line])
        self.assertEqual(shlex.split(line), ["/bin/sh", "-c", "cat 'a file'"])
        self.assertEqual(
            reach.copying("bundle", reach.there("/tmp/run/bundle")),
            ["scp", *options, "bundle", "second:/tmp/run/bundle"],
        )

    def test_here_gets_the_same_line(self):
        line = Posix("macOS").line("echo it")
        self.assertEqual(Here().argv(line), ["/bin/sh", "-c", line])

    def decoded(self, line: str) -> str:
        head, coded = line.rsplit(" ", 1)
        self.assertEqual(head, "powershell -NoProfile -NonInteractive -EncodedCommand")
        return base64.b64decode(coded).decode("utf-16-le")

    def test_windows_reads_and_writes_in_base64(self):
        windows = Windows()
        said = self.decoded(windows.line(windows.write("C:/run/it's")))
        self.assertIn("[IO.File]::WriteAllBytes('C:/run/it''s', [Convert]::FromBase64String(", said)
        self.assertTrue(said.startswith("$ErrorActionPreference = 'Stop'"))
        self.assertEqual(windows.got(windows.sent(b"\x00\xff\r\n")), b"\x00\xff\r\n")

    def test_a_powershell_of_the_server_gets_a_script_that_reads_itself(self):
        windows = Windows()
        script = windows.write("C:/run/a")
        self.assertEqual(windows.given(script, "7\r\n"), windows.FIRST + script)
        for another in ("$PSVersionTable.PSVersion.Major\r\n", ""):  # cmd.exe repeats what it is told
            self.assertEqual(windows.given(script, another), windows.line(script))
        with self.assertRaises(Failed):
            windows.given('echo "it"', "7")
        self.assertEqual(Posix("Linux").given("cat", ""), Posix("Linux").line("cat"))

    @unittest.skipIf(machines.THIS_SYSTEM not in machines.SYSTEMS, "needs /bin/sh")
    def test_the_shell_is_asked_once_and_only_where_something_is_sent(self):
        asked = []

        class Told(Ssh):
            def argv(self, line: str) -> list[str]:
                asked.append(line)
                return ["/bin/echo", "7"]

        example = with_machine(1, system=machines.THIS_SYSTEM)
        machine = machines.inventory_from(example)[0][0]
        machine.system, machine.reach = Windows(), Told("second")
        machine.do("list", "Get-ChildItem")
        self.assertEqual(asked, [Windows().line("Get-ChildItem")])
        machine.write("C:/run/a", b"a")
        machine.write("C:/run/b", b"b")
        writes = [Windows.FIRST + Windows().write(f"C:/run/{name}") for name in "ab"]
        self.assertEqual(asked[1:], [Windows.SHELL, *writes])

    def test_windows_starts_beside_the_connection_and_ends_by_id(self):
        windows = Windows()
        argv = ["C:/run/manytalk.exe", "run", "--eval", "TesseraNodeMain x: 'a b' y: #(1 2)"]
        make, (write, supervisor), (create, _) = [
            step if len(step) == 2 and step[1] else step
            for step in windows.start(argv, "C:/run/process-1", 90)
        ]
        self.assertIn("New-Item -ItemType Directory -Path 'C:/run/process-1'", make[0])
        self.assertIn("C:/run/process-1/supervise.txt", write)
        text = supervisor.decode()
        self.assertIn("Start-Process -FilePath 'C:/run/manytalk.exe'", text)
        self.assertIn("""'run --eval "TesseraNodeMain x: ''a b'' y: #(1 2)"'""", text)
        self.assertIn("WaitForExit(90000)", text)
        self.assertLess(text.index("[string]$p.Id"), text.index("WaitForExit(90000)"))
        self.assertIn("-ClassName Win32_Process -MethodName Create", create)
        self.assertLess(len(windows.line(create)), Windows.LONGEST)
        end = windows.kill("C:/run/process-1")
        self.assertIn("Stop-Process -Force -Id ([int](Get-Content 'C:/run/process-1/pid'))", end)
        self.assertNotIn("-Name", end)
        with self.assertRaises(Failed):
            windows.start(["a", 'b"c'], "C:/run/process-2", 1)

    def test_windows_gives_the_directories_of_keys_to_their_user_alone(self):
        said = Windows().make_private("C:/run/keys")
        self.assertIn("icacls 'C:/run/keys' /inheritance:r /grant:r", said)

    def test_no_process_is_ended_by_a_name(self):
        for system in machines.SYSTEMS.values():
            said = system.kill("/run/process-1") + system.kill("/run/process-1", True)
            self.assertIsNone(re.search(r"pkill|killall|taskkill|-Name|-ProcessName", said))


@unittest.skipIf(machines.THIS_SYSTEM not in machines.SYSTEMS, "needs /bin/sh")
class Ports(Scratch):
    def naming(self, *ports: int):
        """A system that names these ports as free ones, in this order."""
        named = iter(ports)

        def server(*_, **__):
            port = next(named)
            return types.SimpleNamespace(getsockname=lambda: ("127.0.0.1", port), close=lambda: None)

        return mock.patch.object(machines.socket, "create_server", server)

    def test_a_port_is_drawn_for_one_machine_alone(self):
        """What was drawn is given back at once, so that the system may name it again."""
        with self.naming(*range(5001, 5006), *range(5001, 5011), 5010, 5003, *range(5011, 5016)):
            read = self.here()
        drawn = [port for machine in read for port in machine.ports.values()]
        self.assertEqual(drawn, list(range(5001, 5016)))

    def test_a_port_that_the_inventory_gives_is_not_drawn(self):
        self.here()
        given = json.loads(self.inventory)
        given["machines"][2]["ports"] = dict(zip(machines.PORTS, range(5001, 5006)))
        with self.naming(*range(5004, 5016)):
            read, _ = machines.inventory_from(json.dumps(given))
        self.assertEqual(list(read[0].ports.values()), list(range(5006, 5011)))
        self.assertEqual(list(read[1].ports.values()), list(range(5011, 5016)))


@unittest.skipIf(machines.THIS_SYSTEM not in machines.SYSTEMS, "needs /bin/sh")
class Processes(Scratch):
    def running(self, pid: int) -> bool:
        return subprocess.run(["ps", "-p", str(pid)], capture_output=True).returncode == 0

    def pid(self, process) -> int:
        until = time.monotonic() + 10
        path = Path(process.directory) / "pid"
        while not path.exists() and time.monotonic() < until:
            time.sleep(0.05)
        return int(path.read_text())

    def test_output_and_end(self):
        machine = self.machine()
        process = machine.start(["/bin/sh", "-c", "echo one; echo 'two  three'; exit 3"], "it", 30)
        self.assertEqual(process.wait(20), 3)
        self.assertEqual(process.lines, ["one", "two  three"])
        with self.assertRaisesRegex(Failed, "exit 3"):
            machine.run(["/bin/sh", "-c", "exit 3"], "it")

    def test_it_ends_by_its_id(self):
        machine = self.machine()
        one, other = (machine.start(["sleep", "60"], "a sleep", 90) for _ in range(2))
        first, second = self.pid(one), self.pid(other)
        one.kill()
        self.assertEqual(one.code, 137)
        self.assertFalse(self.running(first))
        self.assertTrue(self.running(second))
        self.assertEqual(machine.leave(), "")
        self.assertFalse(self.running(second))
        self.assertFalse(Path(machine.directory).exists())

    def test_it_ends_at_its_deadline_by_itself(self):
        machine = self.machine()
        process = machine.start(["sleep", "60"], "a sleep", 1)
        self.assertEqual(process.wait(20), 137)
        machine.leave()

    def test_a_line_is_waited_for(self):
        machine = self.machine()
        process = machine.start(["/bin/sh", "-c", "echo a; sleep 0.3; echo b 7"], "it", 30)
        number, found = process.wait_for(r"^b (\d)", 20)
        self.assertEqual((number, found.group(1)), (2, "7"))
        with self.assertRaisesRegex(Failed, "ended with 0"):
            process.wait_for("^c", 20, number)
        machine.leave()

    def test_a_directory_that_was_there_stays(self):
        machine = self.here()[0]
        Path(machine.directory).mkdir()
        (Path(machine.directory) / "somebody's").write_text("x")
        with self.assertRaises(Failed):
            machine.claim()
        self.assertEqual(machine.leave(), "")
        self.assertTrue((Path(machine.directory) / "somebody's").exists())

    def test_what_is_left_is_said(self):
        machine = self.machine()
        shutil.rmtree(machine.directory)
        Path(machine.directory).mkdir()  # it lost its mark: not known to be this run's any more
        self.assertIn("the run's directory", machine.leave())


@unittest.skipIf(machines.THIS_SYSTEM not in machines.SYSTEMS, "needs /bin/sh")
class Secrets(Scratch):
    """The operator's steps with a stand-in for `manytalk`."""

    MEMBERS = {"node-1": "x", "node-2": "x", "node-3": "x", "caller": "x"}

    def found(self) -> tuple[runs.Fleet, runs.Deployment, list, str]:
        program = self.scratch / "manytalk"
        program.write_text(STAND_IN.format(python=sys.executable))
        program.chmod(0o755)
        read = self.here()
        for machine in read:
            machine.claim()
        calls = []
        real = subprocess.run

        def recorded(argv, **more):
            ran = real(argv, **more)
            calls.append((argv, more.get("input") or b"", ran.stdout or b"", ran.stderr or b""))
            return ran

        (self.scratch / "work").mkdir()
        fleet = runs.Fleet(
            read, {"authority": 1, "caller": 2}, self.scratch / "work", self.scratch / "work",
            print, print,
        )  # fmt: skip
        said = io.StringIO()
        with (
            mock.patch.object(subprocess, "run", recorded),
            contextlib.redirect_stdout(said), contextlib.redirect_stderr(said),
        ):  # fmt: skip
            parties = runs.Deployment(fleet, "one")
            parties.found(self.MEMBERS)
        return fleet, parties, calls, said.getvalue()

    def test_a_secret_goes_to_its_machine_and_nowhere_else(self):
        fleet, parties, calls, said = self.found()
        for who in self.MEMBERS:
            secret = f"SECRET-OF-{who}".encode()
            there = f"{parties.directory(who, 'secrets')}/{who}.p1"
            written = [argv for argv, given, *_ in calls if secret in given]
            self.assertEqual(len(written), 1, who)
            self.assertIn(f"cat >{there}", written[0][-1])
            for argv, *_ in calls:
                self.assertNotIn(secret, " ".join(argv).encode())
            self.assertNotIn(secret.decode(), said)
            holds = [
                str(path) for path in self.scratch.rglob("*")
                if path.is_file() and path.name != "manytalk" and secret in path.read_bytes()
            ]  # fmt: skip
            self.assertEqual(holds, [there])
            self.assertEqual(os.stat(there).st_mode & 0o777, 0o600)
            self.assertEqual(os.stat(Path(there).parent).st_mode & 0o777, 0o700)
        self.assertEqual(list((self.scratch / "work").iterdir()), [])
        self.assertEqual([m.leave() for m in fleet.machines], ["", "", ""])

    def test_no_failure_tells_a_secret(self):
        fleet, parties, _, _ = self.found()
        secret = b"SECRET-OF-node-2"
        machine = fleet.machine(2)
        for limit, script in ((0.2, "cat; sleep 5"), (20, "cat; echo no >&2; exit 1")):
            with self.assertRaises(Failed) as failed:
                machine.do("write a file", script, secret, limit)
            seen = failed.exception
            self.assertNotIn("SECRET", f"{seen} {seen.__cause__} {seen.args}")
            self.assertTrue(seen.__context__ is None or seen.__suppress_context__)
        for machine in fleet.machines:
            machine.leave()

    def test_another_trust_root_is_refused(self):
        real = runs.Deployment.step

        def told(parties, who, steps):
            said = real(parties, who, steps)
            return re.sub("[0-9a-f]{96}", "0" * 96, said) if who == "node-2" else said

        with mock.patch.object(runs.Deployment, "step", told):
            with self.assertRaisesRegex(Failed, "node-2 was given another trust root"):
                self.found()


@unittest.skipIf(machines.THIS_SYSTEM not in machines.SYSTEMS, "needs /bin/sh")
class Source(Scratch):
    def test_the_bundle_is_compared_and_laid_out(self):
        origin, bundle = self.scratch / "origin", self.scratch / "bundle"
        git = ["git", "-C", str(origin), "-c", "user.name=x", "-c", "user.email=x@example.org"]
        subprocess.run(["git", "init", "-q", str(origin)], check=True)
        (origin / "a file").write_text("text\n")
        subprocess.run([*git, "add", "-A"], check=True)
        subprocess.run([*git, "commit", "-q", "-m", "one"], check=True)
        subprocess.run([*git, "bundle", "create", "-q", str(bundle), "HEAD"], check=True)
        said = subprocess.run([*git, "rev-parse", "HEAD"], capture_output=True, text=True, check=True)
        commit = said.stdout.strip()
        one, other, _ = self.here()
        one.claim()
        source = runs.take_source(one, bundle, commit)
        self.assertEqual((Path(source) / "a file").read_text(), "text\n")
        other.claim()
        with mock.patch.object(machines.Machine, "digest", return_value="0" * 64):
            with self.assertRaisesRegex(Failed, "another bundle arrived"):
                runs.take_source(other, bundle, commit)
        for machine in (one, other):
            self.assertEqual(machine.leave(), "")


@unittest.skipIf(machines.THIS_SYSTEM not in machines.SYSTEMS, "needs /bin/sh")
class Program(Scratch):
    def main(self, *arguments) -> tuple[int, str, dict]:
        path, report = self.scratch / "inventory.json", self.scratch / "report.json"
        path.write_text(self.inventory)
        said = io.StringIO()
        kept = [signal.getsignal(n) for n in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)]
        try:
            with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
                code = runs.main([str(path), "--report", str(report), "--unchecked", *arguments])
        finally:
            for number, each in zip((signal.SIGINT, signal.SIGTERM, signal.SIGHUP), kept):
                signal.signal(number, each)
        return code, said.getvalue(), json.loads(report.read_text())

    def play(self, action) -> tuple[int, str, dict]:
        self.here()
        with mock.patch.object(runs, "RUNS", [runs.Run("M3-99", "a run", action)]):
            return self.main()

    def test_the_report_names_nobody(self):
        import getpass
        import socket

        def told(fleet):
            machine = fleet.machine(2)
            raise Failed(
                f"at 192.0.2.9:7401, [2001:db8::1:2], {machine.directory}/one/node-2, "
                f"/home/somebody/x, {socket.gethostname()}, {getpass.getuser()}: refused"
            )

        code, said, report = self.play(told)
        self.assertEqual(code, 1)
        text = json.dumps(report["runs"]) + said
        for private in ("192.0.2.9", "2001:db8", str(self.scratch), "somebody", socket.gethostname()):
            self.assertNotIn(private, text)
        self.assertNotRegex(json.dumps(report), rf"(?<!\w){re.escape(getpass.getuser())}(?!\w)")
        self.assertIn("refused", text)
        self.assertEqual(report["machines"][1]["system"], machines.THIS_SYSTEM)

    def test_an_interrupt_and_a_failure_leave_nothing(self):
        seen = []

        def breaks_off(fleet):
            seen.append(fleet.machine(3).start(["sleep", "60"], "a sleep", 90))
            wait = f"while [ ! -e {seen[-1].directory}/pid ]; do sleep 0.1; done"
            seen[-1].machine.do("wait for its id", wait)
            raise KeyboardInterrupt

        code, _, report = self.play(breaks_off)
        self.assertEqual((code, report["stopped"], report["left"]), (1, "interrupted", {}))
        self.assertEqual(seen[0].code, 137)
        self.assertEqual({p.name for p in self.scratch.iterdir()}, {"inventory.json", "report.json"})

    def test_what_was_not_run_is_said(self):
        self.here()
        with mock.patch.object(runs, "carry_out", side_effect=lambda fleet, chosen, given: {
            "runs": [{"run": r.name, "passed": True, "result": "", "seconds": 0} for r in chosen],
            "stopped": "", "left": {}, "histories": {}, "machines": [],
        }):  # fmt: skip
            _, _, report = self.main("--only", "M3-03")
            self.assertEqual([run["run"] for run in report["runs"]], ["M3-03"])
            self.assertIn("needs somebody", report["not_run"]["M3-04"])
            self.assertEqual(len(report["not_run"]), len(runs.RUNS) - 1)
            _, _, report = self.main("--attended")
            names = [run["run"] for run in report["runs"]]
            self.assertEqual(names, ["M3-04", "M3-05", "M3-06", "M3-13"])


class Texts(unittest.TestCase):
    def test_a_history_is_what_stands_between_its_marks(self):
        lines = ["a", ">>> tessera-history x", "{}", "{}", "<<< tessera-history", "'done'"]
        self.assertEqual(runs.history_in(lines), ["{}", "{}"])
        self.assertIsNone(runs.history_in(lines[:3]))

    def test_an_answer_is_the_last_line(self):
        self.assertEqual(runs.answer_of("x\n'it''s'\n"), "it's")
        with self.assertRaises(Failed):
            runs.answer_of("no string")


class Enrolling(unittest.TestCase):
    """A machine that asks for its credential, in the place of `manytalk`."""

    LATE = "refused TesseraTrustRefused: an opening not done at the opening deadline"

    def asks(self, *answers: str) -> tuple[int, list]:
        given, asked = list(answers), []

        def said(who, expression, connect):
            asked.append(who)
            return [given.pop(0)]

        fleet = types.SimpleNamespace(asked_again=0)
        place = types.SimpleNamespace(literal="7400")
        parties = types.SimpleNamespace(fleet=fleet, authority_place=place, said=said)
        runs.enroll(parties, "node-1")
        return fleet.asked_again, given

    def test_an_opening_that_was_late_is_asked_again_and_counted(self):
        self.assertEqual(self.asks("enrolled 00 1", "unasked"), (0, ["unasked"]))
        self.assertEqual(self.asks(self.LATE, self.LATE, "enrolled 00 1"), (2, []))

    def test_no_other_refusal_is_asked_again(self):
        for answers in (("refused nobody listens", "enrolled 00 1"), (self.LATE,) * 3):
            with self.assertRaises(Failed):
                self.asks(*answers)


class TheImagesCompared(unittest.TestCase):
    def test_an_image_is_compared_by_what_it_says_and_not_by_its_path(self):
        says = "\nformat version:   2\ncorpus hash:      ab12\n  'Transcript' accepting, 1 region\n"
        one = runs.described_in("/home/one/tessera.mtimage:" + says)
        self.assertEqual(one, {"format version": "2", "corpus hash": "ab12"})
        self.assertEqual(one, runs.described_in("C:/runs/two/tessera.mtimage:" + says))
        self.assertNotEqual(one, runs.described_in("/x:" + says.replace("ab12", "cd34")))


if __name__ == "__main__":
    unittest.main()
