"""The machines of a run of TESSERA between several machines (``machines_run.py``): how each is
reached, what is asked of it in its system's own words, and the processes started there.

- **An inventory** (``inventory_from``) says which machines there are. It names hosts and addresses,
  so it is never committed; ``machines_example.json`` shows its form.
- **A system** (``Posix`` for macOS and Linux, ``Windows``) turns each thing asked into one line of
  its shell. What differs between systems stands there and nowhere else.
- **A reach** carries such a line to the machine: ``Here`` gives it to this machine's shell, and
  ``Ssh`` to ``ssh`` with two options, ``BatchMode=yes`` and a connect timeout. No key, password or
  other option is handled: whatever ``ssh`` needs beyond the alias is its user's own set-up.
- **A process** (``Process``) is started by a supervisor on its machine that outlives the
  connection. It writes the process's id, ends it at its deadline, and writes how it ended. It is
  ended by that id alone, never by a name.

Whatever a file with a secret holds passes through this program's memory from one machine to another
and is written nowhere here; no message of ``Failed`` has the data or the line that was sent.
Standard library only.
"""

from __future__ import annotations

import base64
import ipaddress
import json
import re
import secrets
import shlex
import socket
import subprocess
import sys
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path

CONNECT_SECONDS = 10
CALL_SECONDS = 60.0  # one line on a machine; what takes longer is a Process
LOOPBACK = "127.0.0.1"
# What listens on a machine: its node for the peers and for the callers, the identity authority, one
# side of a single channel, and on loopback alone the signal that ends a caller's case.
PORTS = ("peer", "client", "authority", "gate", "signal")


class Failed(Exception):
    """A step that did not go as written."""


# Systems.


class Posix:
    """macOS and Linux: lines for ``/bin/sh``."""

    SUPERVISOR = (
        "limit=$1; shift\n"
        '"$@" >out 2>err </dev/null & process=$!\n'
        "echo $process >pid.new; mv pid.new pid\n"
        "( n=0; while [ $n -lt $limit ]; do sleep 1; n=$((n+1)); done; kill -9 $process )"
        " >/dev/null 2>&1 & guard=$!\n"
        "wait $process; code=$?\n"
        "kill $guard\n"
        "echo $code >end.new; mv end.new end\n"
    )

    def __init__(self, name: str):
        self.name = name

    def line(self, script: str) -> str:
        """The script as one command, whichever shell the user of the machine has."""
        return "/bin/sh -c " + shlex.quote(script)

    def given(self, script: str, _shell: str) -> str:
        """The same for a script that reads what is sent."""
        return self.line(script)

    def sent(self, data: bytes) -> bytes:
        return data

    def got(self, data: bytes) -> bytes:
        return data

    def join(self, *parts) -> str:
        return "/".join(map(str, parts))

    def program(self, path: str) -> str:
        return path

    def about(self) -> str:
        return "uname -srm"

    def clock(self) -> str:
        """The wall clock, in seconds."""
        return "date +%s"

    def claim(self, directory: str, token: str) -> str:
        """Make the run's directory, which must not be there, and mark it as this run's."""
        there, mark = shlex.quote(directory), shlex.quote(directory + "/.run")
        return f"umask 077; mkdir {there} && printf %s {token} >{mark}"

    def disclaim(self, directory: str, token: str) -> str:
        """Remove the run's directory if this run made it; say `gone` where nothing of it is left."""
        there, mark = shlex.quote(directory), shlex.quote(directory + "/.run")
        return (
            f'if [ "$(cat {mark} 2>/dev/null)" = {token} ]; then rm -rf {there}; '
            f"[ -e {there} ] || echo gone; else echo not-ours; fi"
        )

    def make(self, *directories: str) -> str:
        return "umask 077; mkdir -p " + " ".join(map(shlex.quote, directories))

    make_private = make

    def read(self, path: str) -> str:
        return f"cat {shlex.quote(path)}"

    def write(self, path: str) -> str:
        return f"umask 077; cat >{shlex.quote(path)}"

    def copy(self, source: str, target: str) -> str:
        return f"cp {shlex.quote(source)} {shlex.quote(target)}"

    def names(self, directory: str) -> str:
        return f"ls -A {shlex.quote(directory)}"

    def digest(self, path: str) -> str:
        """The file's SHA-256 in hexadecimal, as the first word."""
        program = "shasum -a 256" if self.name == "macOS" else "sha256sum"
        return f"{program} {shlex.quote(path)}"

    def start(self, argv: list[str], place: str, seconds: int, before_path=()) -> list:
        """The steps, each a script and what it reads, that start `argv` under a supervisor in the
        directory `place`, which they make: `out`, `err`, `pid`, and `end` once it ended."""
        path = "".join(f"{each}:" for each in before_path)
        prefix = f"PATH={shlex.quote(path)}$PATH; export PATH; " if path else ""
        supervised = shlex.join(["/bin/sh", "-c", self.SUPERVISOR, "supervise", str(seconds), *argv])
        there = shlex.quote(place)
        script = (
            f"umask 077; {prefix}mkdir {there} && cd {there} || exit 1\n"
            f"nohup {supervised} >/dev/null 2>&1 </dev/null &"
        )
        return [(script, b"")]

    def status(self, place: str, offset: int) -> str:
        """How the process ended, or `-`, on a line; then its output from `offset` on. The end is
        read first, so that the output is whole where there is one."""
        return (
            f"cd {shlex.quote(place)} && if [ -e end ]; then cat end; else echo -; fi; "
            f"tail -c +{offset + 1} out 2>/dev/null; :"
        )

    def errors(self, place: str) -> str:
        return f"tail -c 6000 {shlex.quote(place + '/err')}"

    def kill(self, place: str, gently: bool = False) -> str:
        """End the process by the id that its supervisor wrote, unless it ended already, and wait
        until the supervisor has said so. `ended`, or `nothing` where none was started."""
        how = "TERM" if gently else "KILL"
        wait = "n=0; while [ ! -e {0} ] && [ $n -lt {1} ]; do sleep 0.1; n=$((n+1)); done; "
        return (
            f"cd {shlex.quote(place)} 2>/dev/null || {{ echo nothing; exit 0; }}; "
            + wait.format("pid", 30)
            + f'[ -e end ] || kill -{how} "$(cat pid)"; '
            + wait.format("end", 150)
            + "[ -e end ] && echo ended"
        )

    def measures(self, place: str) -> str:
        """The process's memory in KiB and how many files it has open."""
        files = "lsof -p $p | wc -l" if self.name == "macOS" else "ls /proc/$p/fd | wc -l"
        return f'p="$(cat {shlex.quote(place + "/pid")})"; ps -o rss= -p $p; {files}'


class Windows:
    """Windows: scripts for the PowerShell that every Windows has, encoded, so that neither shell
    that its SSH server may start reads anything into them."""

    name = "Windows"
    LONGEST = 8000  # characters of a line; cmd.exe takes 8,191
    SHELL = "echo $PSVersionTable.PSVersion.Major"  # a number, where the shell is a PowerShell
    FIRST = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; "
    # Its access: the user, SYSTEM and the administrators, as `manytalk` gives the ones it makes.
    PRIVATE = (
        'icacls THERE /inheritance:r /grant:r "$($env:USERNAME):(OI)(CI)F" '
        "'*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null; "
        "if ($LASTEXITCODE) { exit 1 }"
    )

    def line(self, script: str) -> str:
        coded = base64.b64encode((self.FIRST + script).encode("utf-16-le")).decode()
        return self._fits(f"powershell -NoProfile -NonInteractive -EncodedCommand {coded}")

    def given(self, script: str, shell: str) -> str:
        """The same for a script that reads what is sent. A PowerShell that the SSH server starts reads
        its input too, whatever it is asked to run, and what is sent goes to the one that reads first:
        such a shell gets the script itself. `shell` is what the machine answered to ``SHELL``."""
        if not shell.strip().isdigit():
            return self.line(script)
        if '"' in script:
            raise Failed("a double quote in a script for the shell of Windows")
        return self._fits(self.FIRST + script)

    def _fits(self, line: str) -> str:
        if len(line) > self.LONGEST:
            raise Failed(f"a line of {len(line)} characters is too long for Windows")
        return line

    @staticmethod
    def quoted(text: str) -> str:
        return "'" + str(text).replace("'", "''") + "'"

    def sent(self, data: bytes) -> bytes:
        return base64.b64encode(data)

    def got(self, data: bytes) -> bytes:
        return base64.b64decode(data)

    def join(self, *parts) -> str:
        return "/".join(map(str, parts))

    def program(self, path: str) -> str:
        return path if path.endswith(".exe") else path + ".exe"

    def about(self) -> str:
        return "[Environment]::OSVersion.VersionString + ' ' + $env:PROCESSOR_ARCHITECTURE"

    def clock(self) -> str:
        return "[DateTimeOffset]::UtcNow.ToUnixTimeSeconds()"

    def claim(self, directory: str, token: str) -> str:
        there, mark = self.quoted(directory), self.quoted(directory + "/.run")
        return (
            f"New-Item -ItemType Directory -Path {there} | Out-Null; "
            f"[IO.File]::WriteAllText({mark}, '{token}')"
        )

    def disclaim(self, directory: str, token: str) -> str:
        there, mark = self.quoted(directory), self.quoted(directory + "/.run")
        return (
            f"if ((Test-Path {mark}) -and ([IO.File]::ReadAllText({mark}) -eq '{token}')) {{ "
            f"Remove-Item -Recurse -Force {there}; if (-not (Test-Path {there})) {{ 'gone' }} }} "
            "else { 'not-ours' }"
        )

    def make(self, *directories: str) -> str:
        return "; ".join(
            f"New-Item -ItemType Directory -Force -Path {self.quoted(each)} | Out-Null"
            for each in directories
        )

    def make_private(self, *directories: str) -> str:
        return "; ".join(
            f"{self.make(each)}; {self.PRIVATE.replace('THERE', self.quoted(each))}"
            for each in directories
        )

    def read(self, path: str) -> str:
        return f"[Convert]::ToBase64String([IO.File]::ReadAllBytes({self.quoted(path)}))"

    def write(self, path: str) -> str:
        given = "[Convert]::FromBase64String([Console]::In.ReadToEnd())"
        return f"[IO.File]::WriteAllBytes({self.quoted(path)}, {given})"

    def copy(self, source: str, target: str) -> str:
        return f"Copy-Item {self.quoted(source)} {self.quoted(target)}"

    def names(self, directory: str) -> str:
        return f"Get-ChildItem -Force -Name {self.quoted(directory)}"

    def digest(self, path: str) -> str:
        return f"(Get-FileHash -Algorithm SHA256 {self.quoted(path)}).Hash.ToLower()"

    def start(self, argv: list[str], place: str, seconds: int, before_path=()) -> list:
        """As ``Posix.start``. The supervisor is started by the system's own service (WMI) and not by
        this connection, whose processes the SSH server ends with it."""
        if any('"' in each for each in argv):
            raise Failed("a double quote in an argument for Windows")
        at = {name: self.quoted(f"{place}/{name}") for name in ("out", "err", "pid", "end", "new")}
        path = "".join(f"{each};" for each in before_path)
        supervisor = (
            "$ErrorActionPreference = 'Stop'\n"
            f"$env:PATH = {self.quoted(path)} + $env:PATH\n"
            f"$p = Start-Process -FilePath {self.quoted(argv[0])}"
            f" -ArgumentList {self.quoted(subprocess.list2cmdline(argv[1:]) or ' ')}"
            f" -WorkingDirectory {self.quoted(place)} -WindowStyle Hidden -PassThru"
            f" -RedirectStandardOutput {at['out']} -RedirectStandardError {at['err']}\n"
            "$handle = $p.Handle\n"
            f"[IO.File]::WriteAllText({at['new']}, [string]$p.Id); "
            f"Move-Item {at['new']} {at['pid']}\n"
            f"if (-not $p.WaitForExit({seconds * 1000})) {{ $p.Kill(); $p.WaitForExit() }}\n"
            f"[IO.File]::WriteAllText({at['new']}, [string]$p.ExitCode); "
            f"Move-Item {at['new']} {at['end']}\n"
        )
        script = f"{place}/supervise.txt"
        run = f"& ([ScriptBlock]::Create([IO.File]::ReadAllText({self.quoted(script)})))"
        create = (
            "$made = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments "
            f"@{{ CommandLine = {self.quoted(self.line(run))} }}; "
            "if ($made.ReturnValue) { exit 1 }"
        )
        return [
            (f"New-Item -ItemType Directory -Path {self.quoted(place)} | Out-Null", b""),
            (self.write(script), supervisor.encode()),
            (create, b""),
        ]

    def status(self, place: str, offset: int) -> str:
        end, out = self.quoted(f"{place}/end"), self.quoted(f"{place}/out")
        return (
            f"$t = '-'; if (Test-Path {end}) {{ $t = [IO.File]::ReadAllText({end}) }}; "
            "$m = New-Object IO.MemoryStream; "
            '$b = [Text.Encoding]::ASCII.GetBytes("$t`n"); $m.Write($b, 0, $b.Length); '
            f"if (Test-Path {out}) {{ $f = [IO.File]::Open({out}, 'Open', 'Read', 'ReadWrite'); "
            f"$null = $f.Seek({offset}, 'Begin'); $f.CopyTo($m); $f.Close() }}; "
            "[Convert]::ToBase64String($m.ToArray())"
        )

    def errors(self, place: str) -> str:
        return f"Get-Content -Tail 60 {self.quoted(place + '/err')}"

    def kill(self, place: str, gently: bool = False) -> str:
        """As ``Posix.kill``; Windows asks no process gently that has no window."""
        pid, end = self.quoted(f"{place}/pid"), self.quoted(f"{place}/end")
        wait = (
            "$n = 0; while (-not (Test-Path {0}) -and $n -lt {1}) "
            "{{ Start-Sleep -Milliseconds 100; $n++ }}; "
        )
        return (
            f"if (-not (Test-Path {self.quoted(place)})) {{ 'nothing'; exit 0 }}; "
            + wait.format(pid, 30)
            + f"if (-not (Test-Path {end})) "
            + f"{{ Stop-Process -Force -Id ([int](Get-Content {pid})) }}; "
            + wait.format(end, 150)
            + f"if (Test-Path {end}) {{ 'ended' }} else {{ exit 1 }}"
        )

    def measures(self, place: str) -> str:
        return (
            f"$p = Get-Process -Id ([int](Get-Content {self.quoted(place + '/pid')})); "
            "[int]($p.WorkingSet64 / 1024); $p.HandleCount"
        )


THIS_SYSTEM = {"darwin": "macOS", "linux": "Linux"}.get(sys.platform, "one that has no /bin/sh")
SYSTEMS = {"macOS": Posix("macOS"), "Linux": Posix("Linux"), "Windows": Windows()}


# Reaches.


class Here:
    """This machine: the line that ``ssh`` would carry is given to the shell here."""

    kind = "here"
    pause = 0.05  # seconds between two looks at a process

    def argv(self, line: str) -> list[str]:
        return ["/bin/sh", "-c", line]

    def copying(self, source: str, target: str) -> list[str]:
        return ["cp", source, target]

    def there(self, path: str) -> str:
        return path


class Ssh:
    """A machine that ``ssh`` knows under an alias."""

    kind = "ssh"
    pause = 1.0
    OPTIONS = ("-o", "BatchMode=yes", "-o", f"ConnectTimeout={CONNECT_SECONDS}")

    def __init__(self, alias: str):
        self.alias = alias

    def argv(self, line: str) -> list[str]:
        return ["ssh", *self.OPTIONS, self.alias, line]

    def copying(self, source: str, target: str) -> list[str]:
        return ["scp", *self.OPTIONS, source, target]

    def there(self, path: str) -> str:
        return f"{self.alias}:{path}"


# Machines.


@dataclass(frozen=True)
class Place:
    """An address with a port, as an option of ``manytalk run`` and as a Smalltalk literal: a port
    alone is one of 127.0.0.1."""

    address: str
    port: int

    def __str__(self) -> str:
        if self.address == LOOPBACK:
            return str(self.port)
        address = f"[{self.address}]" if ":" in self.address else self.address
        return f"{address}:{self.port}"

    @property
    def literal(self) -> str:
        return str(self) if self.address == LOOPBACK else f"'{self}'"


@dataclass
class Machine:
    number: int
    reach: Here | Ssh
    system: Posix | Windows
    directory: str
    address: str
    ports: dict[str, int]
    manytalk: str | None = None
    image: str | None = None
    tools: str | None = None  # the directory that has second_peer
    python: str = "python3"
    programs: tuple[str, ...] = ()  # directories before PATH, for a build
    token: str = field(default_factory=lambda: secrets.token_hex(16))
    claimed: str = ""  # "asked" while the run's directory is being made, and "made" once it is
    shell: str | None = None  # what its SSH server starts, once it was asked
    processes: list = field(default_factory=list)
    starting: threading.Lock = field(default_factory=threading.Lock)

    @property
    def is_beyond_loopback(self) -> bool:
        return self.reach.kind != "here" or not ipaddress.ip_address(self.address).is_loopback

    def path(self, *parts) -> str:
        return self.system.join(self.directory, *parts)

    def place(self, port: str) -> Place:
        return Place(LOOPBACK if port == "signal" else self.address, self.ports[port])

    def do(self, what: str, script: str, data: bytes = b"", limit: float = CALL_SECONDS) -> bytes:
        """Run one script there and answer what it wrote. A failure tells `what` was asked and what
        the machine said, never the data."""
        line = self.system.given(script, self._shell()) if data else self.system.line(script)
        return self._ran(what, self.reach.argv(line), data, limit)

    def _shell(self) -> str:
        """What the shell that gets the lines says of itself, where the system has more than one."""
        if self.shell is None:
            asked = getattr(self.system, "SHELL", "")
            said = self._ran("say its shell", self.reach.argv(asked), b"", CALL_SECONDS) if asked else b""
            self.shell = said.decode(errors="replace")
        return self.shell

    def _ran(self, what: str, argv: list[str], data: bytes, limit: float) -> bytes:
        try:
            ran = subprocess.run(argv, input=data, capture_output=True, timeout=limit, check=False)
        except subprocess.TimeoutExpired:
            raise Failed(f"machine {self.number} did not answer in {limit:g} s: {what}") from None
        except OSError as failure:
            raise Failed(f"machine {self.number}: {what}: {failure.strerror}") from None
        if ran.returncode:
            why = ran.stderr.decode(errors="replace").strip()[-600:]
            raise Failed(f"machine {self.number}: {what}: exit {ran.returncode}: {why}")
        return ran.stdout

    def about(self) -> str:
        return self.do("say its system", self.system.about()).decode().strip()

    def clock(self) -> int:
        return int(self.do("say its wall clock", self.system.clock()))

    def claim(self) -> None:
        self.claimed = "asked"  # first: a run that is interrupted now looks for its mark at the end
        try:
            self.do("make the run's directory", self.system.claim(self.directory, self.token))
        except Failed:
            self.claimed = ""  # it is there already, and somebody else's
            raise
        self.claimed = "made"

    def make(self, *directories: str) -> None:
        self.do("make directories", self.system.make(*directories))

    def make_private(self, *directories: str) -> None:
        self.do("make private directories", self.system.make_private(*directories))

    def read(self, path: str) -> bytes:
        return self.system.got(self.do("read a file", self.system.read(path)))

    def write(self, path: str, data: bytes) -> None:
        self.do("write a file", self.system.write(path), self.system.sent(data))

    def names(self, directory: str) -> list[str]:
        listed = self.do("list a directory", self.system.names(directory)).decode()
        return sorted(name for name in listed.split() if not name.startswith("."))

    def digest(self, path: str) -> str:
        return self.do("digest a file", self.system.digest(path), limit=300).decode().split()[0]

    def send(self, local: Path, path: str) -> None:
        """Copy a file of this machine, which holds nothing private, to one there."""
        argv = self.reach.copying(str(local), self.reach.there(path))
        self._ran("take a file", argv, b"", 900)

    def fetch(self, path: str, local: Path) -> None:
        argv = self.reach.copying(self.reach.there(path), str(local))
        self._ran("give a file", argv, b"", 900)

    def start(self, argv: list[str], what: str, seconds: int) -> Process:
        """Start `argv` there under a supervisor that ends it after `seconds`."""
        with self.starting:
            place = self.path(f"process-{len(self.processes) + 1}")
            process = Process(self, what, place, seconds)
            self.processes.append(process)
        steps = self.system.start(argv, process.directory, seconds, self.programs)
        for script, data in steps:
            self.do(f"start {what}", script, self.system.sent(data))
        return process

    def run(self, argv: list[str], what: str, seconds: int = 60) -> str:
        """Run `argv` there to its end, and answer its output."""
        process = self.start(argv, what, seconds)
        process.wait(seconds + 5)
        if process.code != 0:
            raise Failed(f"machine {self.number}: {what}: exit {process.code}: {process.why()}")
        return process.text

    def leave(self) -> str:
        """End what was started here and remove what was made; what is left, or an empty string."""
        left = []
        for process in self.processes:
            try:
                process.kill()
            except Failed:
                left.append(f"{process.what} may run for {process.seconds_left()} s more")
        if self.claimed:
            try:
                said = self.do(
                    "remove the run's directory",
                    self.system.disclaim(self.directory, self.token),
                    limit=300,
                ).decode()
                if "gone" not in said:
                    made = self.claimed == "made"
                    left.append("the run's directory" if made else "perhaps a directory")
            except Failed:
                left.append("the run's directory")
        return "; ".join(left)


class Process:
    """A process on a machine, known by the directory in which its supervisor writes."""

    def __init__(self, machine: Machine, what: str, directory: str, seconds: int):
        self.machine, self.what, self.directory = machine, what, directory
        self.until = time.monotonic() + seconds
        self.lines: list[str] = []
        self.code: int | None = None
        self._read, self._partial = 0, b""

    @property
    def text(self) -> str:
        return "\n".join(self.lines)

    def seconds_left(self) -> int:
        return max(0, round(self.until - time.monotonic()))

    def look(self) -> bool:
        """Take in what it wrote since the last look; whether it has ended."""
        if self.code is not None:
            return True
        system = self.machine.system
        script = system.status(self.directory, self._read)
        got = system.got(self.machine.do(f"look at {self.what}", script))
        ended, _, more = got.partition(b"\n")
        self._read += len(more)
        *whole, self._partial = (self._partial + more).split(b"\n")
        if ended.strip() != b"-":
            self.code = int(ended)
            whole += [self._partial] if self._partial else []
        self.lines += [line.decode(errors="replace").rstrip("\r") for line in whole]
        return self.code is not None

    def wait(self, seconds: float) -> int:
        until = time.monotonic() + seconds
        while not self.look():
            if time.monotonic() > until:
                raise Failed(f"machine {self.machine.number}: {self.what} did not end")
            time.sleep(self.machine.reach.pause)
        return self.code

    def wait_for(self, pattern: str, seconds: float, after: int = 0) -> tuple[int, re.Match]:
        """The first line from `after` on that has the pattern, and its number plus one."""
        until = time.monotonic() + seconds
        while True:
            ended = self.look()
            for number in range(after, len(self.lines)):
                if found := re.search(pattern, self.lines[number]):
                    return number + 1, found
            after = len(self.lines)
            if ended or time.monotonic() > until:
                how = f"ended with {self.code}" if ended else f"did not say in {seconds:g} s"
                last = " | ".join(self.lines[-3:])[-400:]
                raise Failed(
                    f"machine {self.machine.number}: {self.what} {how}: {pattern!r}; "
                    f"last: {last}; {self.why()}"
                )
            time.sleep(self.machine.reach.pause)

    def why(self) -> str:
        """The error that ended it, which `manytalk` names on a line of its own, or else the end of
        what it wrote on its standard error."""
        try:
            said = self.machine.do("read its errors", self.machine.system.errors(self.directory))
        except Failed as failure:
            return str(failure)
        text = said.decode(errors="replace").strip()
        found = re.findall(r"^Unhandled .*", text, re.MULTILINE)
        return found[-1][:400] if found else text[-600:]

    def kill(self, gently: bool = False) -> None:
        """End it by its id, at once or, where the system can, by asking it to; and see it ended."""
        if self.code is None:
            script = self.machine.system.kill(self.directory, gently)
            if b"ended" in self.machine.do(f"end {self.what}", script):
                self.look()

    def measures(self) -> tuple[int, int]:
        said = self.machine.do("measure a process", self.machine.system.measures(self.directory))
        memory, files = map(int, said.split()[:2])
        return memory, files


# The inventory.

_KEYS = {
    "number", "reach", "system", "directory", "address", "ports", "manytalk", "image", "tools",
    "python", "programs",
}  # fmt: skip


def inventory_from(text: str) -> tuple[list[Machine], dict[str, int]]:
    """The machines, ordered by number, and which of them has the authority and which the caller."""
    try:
        given = json.loads(text)
        taken = {int(p) for each in given["machines"] for p in (each.get("ports") or {}).values()}
        machines = [_machine_from(each, taken) for each in given["machines"]]
        roles = {role: int(given[role]) for role in ("authority", "caller")}
    except (KeyError, TypeError, ValueError, AttributeError) as failure:
        raise Failed(f"the inventory does not read: {type(failure).__name__}: {failure}") from None
    machines.sort(key=lambda machine: machine.number)
    numbers = [machine.number for machine in machines]
    if len(numbers) < 3 or numbers != list(range(1, len(numbers) + 1)):
        raise Failed("the inventory needs machines 1 to 3 at least, numbered without a gap")
    if not set(roles.values()) <= set(numbers):
        raise Failed("the authority's or the caller's machine is not in the inventory")
    places = [
        (type(m.reach) is Here or m.reach.alias, m.place(port).address, m.ports[port])
        for m in machines for port in PORTS
    ]  # fmt: skip
    if len(set(places)) < len(places):
        raise Failed("two of the inventory's ports are the same place")
    directories = [
        (type(m.reach) is Here or m.reach.alias, m.directory.rstrip("/")) for m in machines
    ]
    if len(set(directories)) < len(directories):
        raise Failed("two machines of the inventory have the same directory")
    return machines, roles


def _machine_from(given: dict, taken: set[int]) -> Machine:
    if unknown := set(given) - _KEYS:
        raise ValueError(f"unknown: {', '.join(sorted(unknown))}")
    reach = Here() if given["reach"] == "here" else Ssh(_alias(given["reach"]["ssh"]))
    if given["system"] not in SYSTEMS:
        raise ValueError(f"the system is one of {', '.join(SYSTEMS)}")
    if reach.kind == "here" and given["system"] != THIS_SYSTEM:
        raise ValueError(f"this machine's system is {THIS_SYSTEM}")
    for name in ("directory", "manytalk", "image", "tools"):
        if name in given and not re.fullmatch(r"(/|[A-Za-z]:/)[A-Za-z0-9._/+-]+", given[name]):
            raise ValueError(f"{name}: an absolute path of letters, digits and ._+-/ alone")
    if len(Path(given["directory"]).parts) < 3:
        raise ValueError("the directory is one of the run's own, not one of the system's")
    address = str(ipaddress.ip_address(given.get("address", LOOPBACK)))
    if ipaddress.ip_address(address).is_unspecified:
        raise ValueError("an address of the machine, not all of them")
    if reach.kind == "here":
        ports = given.get("ports") or _free_ports(address, taken)
        given = {"tools": str(Path(__file__).resolve().parent), **given}
    else:
        ports = given["ports"]
    if set(ports) != set(PORTS):
        raise ValueError(f"the ports are {', '.join(PORTS)}")
    if not all(1024 <= int(port) <= 65535 for port in ports.values()):
        raise ValueError("a port is one of 1024 to 65535")
    return Machine(
        int(given["number"]), reach, SYSTEMS[given["system"]], given["directory"], address,
        {name: int(port) for name, port in ports.items()},
        given.get("manytalk"), given.get("image"), given.get("tools"),
        given.get("python", "python3"), tuple(given.get("programs", ())),
    )  # fmt: skip


def _alias(text: str) -> str:
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", text):
        raise ValueError("an alias that ssh knows: letters, digits, dots, hyphens, underscores")
    return text


def _free_ports(address: str, taken: set[int]) -> dict[str, int]:
    """A free port for each purpose, none of the inventory's others: what was drawn for one machine
    is given back at once, and the system may well name it again for the next."""
    if not ipaddress.ip_address(address).is_loopback:
        raise ValueError("ports, for an address beyond loopback")
    family = socket.AF_INET6 if ":" in address else socket.AF_INET
    held, found = [], []
    try:
        while len(found) < len(PORTS):
            held.append(socket.create_server((address, 0), family=family))
            if (port := held[-1].getsockname()[1]) not in taken:
                found.append(port)
    finally:
        for each in held:
            each.close()
    taken.update(found)
    return dict(zip(PORTS, found))
