#!/usr/bin/env python3
"""``scripts/check.sh``'s test phase: cargo's test binaries side by side, as many at once as the
machine's memory allows (slice WS-K22; the review of the checks, proposal C1). Standard library
only; macOS, Windows and Linux.

``cargo test --workspace`` runs its test binaries one after another, each on cargo's default test
threads; most of them keep one or two cores busy, so the check waited on the sum of their times.
This tool runs **the same executables with the same arguments**, several at once:

- **What runs.** Every test executable of ``cargo test --workspace --no-run
  --message-format=json-render-diagnostics``'s messages (an artifact whose profile is a test's and
  which has an executable: the libraries' and binaries' unit tests, the integration tests; check.sh
  adds ``cargo test --release -p manytalk --test export``'s, keyed ``…@release``), each
  started as cargo starts it: from its package's directory, with the run-time variables cargo
  sets (``CARGO_MANIFEST_DIR``, ``CARGO_MANIFEST_PATH``, ``CARGO_PKG_NAME``, ``CARGO_PKG_VERSION``,
  ``CARGO_CRATE_NAME``), on cargo's default test threads (``RUST_TEST_THREADS`` or the
  parallelism), with the arguments after ``--`` and nothing else. Every binary runs, even after a
  failure (cargo stops at the first failing binary unless ``--no-fail-fast``). The doc tests stay
  ``cargo test --workspace --doc``.
- **Memory** (the binding limit on the release machine: a binary on 16 test threads reaches 60 to
  70 GiB). The budget is ``tools/machine.py``'s three quarters of the memory (``MEMORY_SHARE``),
  as the stage gates' test threads are (D52). A binary is estimated at its peak in this machine's
  record (below); else at the release machine's, ``tools/test_binaries.json`` (committed: one
  measured pass, ``--save-table``), times this machine's default test threads over the release
  machine's 16 where they are more — on the owner's Windows machine four times, so that what took
  60 GiB there runs alone —; a binary in neither at the D52 rule, 4 GiB a test thread
  (``PER_TEST_THREAD_GIB``) times cargo's default threads, 64 GiB on the release machine. A binary
  starts when it fits beside the running ones' estimates, or when nothing runs (one larger than the
  budget runs alone).
- **Order**: the longest first, by the record's wall times, else the table's (a binary in neither
  first of all); at most ``--jobs`` at once (``MT_TEST_JOBS``, default 4: the review's three to
  four).
- **Alone** (``SOLO``): the binaries whose tests time themselves by the wall clock against an upper
  bound — the executor's windows (200 to 390 ms, under 2 s, under 3 s), the pool's and the
  synchronous network's under 2 s, the heap's best of runs under 2 s and its collections under 10 s,
  the scheduler's limits, the count-up's 100 ms budget that ``run.rs`` reads the reason of (it read
  ``#budget`` for ``#memory`` beside the others in this slice's second check), the server's waits,
  the Windows timer's under 5 s, the supervisor's, which sizes its work by the machine's speed (it changed twice
  beside TESSERA's groups) — run one at a time with nothing else beside them, as ``cargo test``
  ran every binary: ``--select solo`` (check.sh's quiet tail, after its lanes), ``--select shared``
  every other (lane T), ``all`` (the default) the shared first, then the solo ones alone.
- **Alone on a small machine** (``SOLO_BELOW``): TESSERA's groups of real processes and its gate run beside the
  others on a machine of 16 hardware threads or more, and alone on a smaller one: one of the gate's tests passed alone
  and failed beside three other binaries on four hardware threads. Three whole checks beside the lanes passed on 32
  (124 to 135 s and 90 to 115 s, alone 104 and 90). They had failed there in one test each before, for a fault of
  TESSERA's that load brought out: a leader that stood against itself.
- **At once** (``AT_ONCE``): a binary whose tests each start processes of their own runs at most so many of them
  at a time, and at most half as many as the machine has hardware threads, below cargo's default threads:
  TESSERA's node tests, twenty with about five processes each, take 104 s alone at 8, 12 and 32 at once, and on
  four hardware threads (decision D269) 507 to 520 s one at a time, 259 to 272 s at two, 247 and 261 s at four.
- **Split** (``SHARED_TESTS``, slice WS-K85): the tests of a binary in ``SOLO`` that time nothing —
  the executor's collector-stress tests, 153 s of its 227 s on a debug build, under hang guards of
  120 and 300 s alone — run among the shared binaries as a part of their own (``--exact`` and their
  names, keyed ``…#shared``), the binary's other tests alone (``--exact`` and a ``--skip`` for each
  of them, keyed as the binary): each test in exactly one part. A named test that no longer runs (a
  rename) fails the shared part, so that the list stays the tests' names. With ``-- ARGS`` the
  binary runs whole, alone.
- **Output**: each binary's standard output and error into a log of its own (``--logs``), printed
  whole when the binary ends, under cargo's own ``Running`` line, so that the check's log names
  every binary and every test and no two binaries' lines interleave; then a summary in cargo's
  order with each binary's status, wall time and peak, every failing binary named again with the
  cargo line that reruns it alone, and the test counts summed from libtest's ``test result:`` lines.
- **What a test left out** (``--not-run FILE``; decision D269): a test that passes on a machine that cannot
  show all it asks for says so in a line ``not run on this system: WHAT: WHY`` on standard error itself, since
  libtest keeps what a passing test prints. The summary names each such line once more, and FILE gets it
  without its beginning, for the list at check.sh's end.
- **The record** (``--record``, by default ``target/test-binaries.json``: this checkout's, never
  committed): each binary's wall time and peak memory — the largest process's peak resident size
  (``wait4``) on POSIX, the tree's peak committed memory (its Job Object's) on Windows —, written
  after every run, read by the next for its order and its estimates. It orders and budgets; it
  never chooses what runs.

Exit status 0 when every binary passed, 1 when any failed, 2 for a bad argument or no binary.

Usage::

    tools/test_binaries.py run --messages FILE [--jobs N] [--budget-gib G] [--record FILE]
                               [--logs DIR] [-- ARGS...]
    tools/test_binaries.py list --messages FILE     the binaries, their estimates and order
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
from dataclasses import dataclass, field, replace
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import machine  # noqa: E402
import proctree  # noqa: E402

GIB = 2 ** 30
DEFAULT_JOBS = 4
# The binaries run alone (module documentation, "Alone"), by key.
SOLO = frozenset({
    "manytalk/test/run", "manytalk/test/serve", "mt-interp/test/executor", "mt-net/test/pool",
    "mt-net/test/sync_net", "mt-heap/test/properties", "mt-heap/lib/mt_heap", "mt-sched/lib/mt_sched",
    "mt-platform/lib/mt_platform", "manytalk/test/supervisor",
})
# The binaries run alone on a machine with fewer hardware threads than this (module documentation, "Alone on a
# small machine"), by key.
SOLO_BELOW = {"manytalk/test/tessera_nodes": 16, "manytalk/test/tessera_gate": 16}
# The most tests of a binary that run at once, on however large a machine (module documentation, "At
# once"), by key.
AT_ONCE = {"manytalk/test/tessera_nodes": 8}
# The tests of a binary in SOLO that time nothing, run among the shared binaries (module
# documentation, "Split"), by the binary's key: libtest's exact names.
SHARED_TESTS = {
    "mt-interp/test/executor": (
        "a_lease_granted_to_a_spawned_process_survives_collector_stress",
        "a_lent_range_survives_collector_stress",
        "a_shared_storage_lent_exclusively_survives_collector_stress",
        "borrows_hand_storage_over_between_workers_under_collector_stress",
        "invocations_run_on_their_drivers_worker_under_collector_stress",
        "the_symbol_table_grows_under_concurrent_interning_and_collector_stress",
    ),
}
# The order cargo runs its binaries in: the libraries' unit tests, the binaries', the integration
# tests, then any other test target (cargo sorts its units by package, then target kind and name).
KIND_ORDER = {"lib": 0, "proc-macro": 0, "bin": 1, "test": 2, "bench": 3, "example": 4}
# A line of a test that left something out, wherever libtest's own output lets it begin.
NOT_RUN = re.compile(r"not run on this system: (\S.*?)\s*$", re.MULTILINE)
RESULT = re.compile(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; "
                    r"(\d+) filtered out")


@dataclass(frozen=True)
class Binary:
    """One test executable of cargo's messages."""
    package: str
    version: str
    kind: str
    name: str
    src_path: str
    manifest_path: str
    executable: str
    profile: str = "debug"
    # A part of a split binary (``SHARED_TESTS``): "shared", its named tests among the shared
    # binaries, or "solo", the rest alone; "" the whole binary.
    part: str = ""
    names: tuple[str, ...] = ()

    @property
    def whole_key(self) -> str:
        """The binary's name across builds (its executable's hash changes): ``package/kind/name``,
        ``@release`` after it for a test built without debug assertions (``cargo test --release``)."""
        return f"{self.package}/{self.kind}/{self.name}" + ("" if self.profile == "debug" else f"@{self.profile}")

    @property
    def key(self) -> str:
        """The whole key, ``#shared`` after it for a split binary's shared part."""
        return self.whole_key + ("#shared" if self.part == "shared" else "")

    @property
    def solo(self) -> bool:
        """Whether it runs alone: a binary in ``SOLO``, unless its shared part, and one in ``SOLO_BELOW`` on a
        machine with fewer hardware threads."""
        if self.whole_key in SOLO_BELOW:
            return machine.facts().parallelism < SOLO_BELOW[self.whole_key]
        return self.whole_key in SOLO and self.part != "shared"

    def part_args(self) -> list[str]:
        """The arguments that select the part's tests (none for a whole binary)."""
        if self.part == "shared":
            return ["--exact", *self.names]
        if self.part == "solo":
            return ["--exact", *(arg for name in self.names for arg in ("--skip", name))]
        return []

    @property
    def package_dir(self) -> Path:
        return Path(self.manifest_path).parent

    def label(self) -> str:
        """What cargo's ``Running`` line names: ``unittests src/lib.rs`` or ``tests/export.rs``."""
        try:
            source = Path(self.src_path).relative_to(self.package_dir).as_posix()
        except ValueError:
            source = Path(self.src_path).as_posix()
        label = f"unittests {source}" if self.kind in ("lib", "proc-macro", "bin") else source
        if self.part == "shared":
            return f"{label} ({len(self.names)} tests beside the others)"
        if self.part == "solo":
            return f"{label} (the rest, alone)"
        return label

    def rerun(self) -> str:
        """The cargo line that runs this binary, or this part of it, alone."""
        selector = {"lib": "--lib", "proc-macro": "--lib"}.get(self.kind, f"--{self.kind} {self.name}")
        release = "" if self.profile == "debug" else " --release"
        part = f" -- {' '.join(self.part_args())}" if self.part else ""
        return f"cargo test{release} -p {self.package} {selector}{part}"

    def order(self) -> tuple:
        return (self.package, KIND_ORDER.get(self.kind, 9), self.name, self.profile, self.part != "shared")


def split(binaries: list[Binary], args: list[str]) -> list[Binary]:
    """Each binary of ``SHARED_TESTS`` as its two parts, the shared one first (module
    documentation, "Split"); with ``args``, every binary whole."""
    if args:
        return list(binaries)
    out = []
    for b in binaries:
        names = SHARED_TESTS.get(b.whole_key)
        if names and b.whole_key in SOLO:
            out.append(replace(b, part="shared", names=names))
            out.append(replace(b, part="solo", names=names))
        else:
            out.append(b)
    return out


def binaries_of(messages: str) -> list[Binary]:
    """The test executables of cargo's JSON messages, in cargo's order; other lines are ignored."""
    found: dict[str, Binary] = {}
    for line in messages.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            continue
        if message.get("reason") != "compiler-artifact" or not message.get("executable"):
            continue
        if not (message.get("profile") or {}).get("test"):
            continue
        target = message.get("target") or {}
        kinds = target.get("kind") or ["?"]
        package, version = package_of(message.get("package_id", ""), message.get("manifest_path", ""))
        profile = "debug" if (message.get("profile") or {}).get("debug_assertions", True) else "release"
        binary = Binary(package=package, version=version, kind=kinds[0], name=target.get("name", "?"),
                        src_path=target.get("src_path", ""), manifest_path=message.get("manifest_path", ""),
                        executable=message["executable"], profile=profile)
        found[binary.executable] = binary
    return sorted(found.values(), key=Binary.order)


def package_of(package_id: str, manifest_path: str) -> tuple[str, str]:
    """A package's name and version from cargo's package id — ``path+file:///…/mt-heap#0.4.0`` or
    ``path+file:///…#mt-heap@0.4.0`` —, else the manifest's directory's name."""
    fragment = package_id.rpartition("#")[2] if "#" in package_id else ""
    if "@" in fragment:
        name, _, version = fragment.partition("@")
        return name, version
    path = package_id.split("#")[0]
    name = path.rstrip("/").rpartition("/")[2] or Path(manifest_path).parent.name
    return name, fragment


def default_threads(facts: machine.Facts, environ=None) -> int:
    """cargo's default test threads: ``RUST_TEST_THREADS``, else the parallelism."""
    environ = os.environ if environ is None else environ
    given = environ.get("RUST_TEST_THREADS", "")
    return int(given) if given.isdigit() and int(given) > 0 else facts.parallelism


def load_record(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return data.get("binaries", {}) if isinstance(data, dict) else {}


TABLE = TOOLS / "test_binaries.json"


def load_table(path: Path = TABLE) -> tuple[dict, int]:
    """The release machine's measured pass (``--save-table``): its binaries and its test threads."""
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}, 1
    threads = data.get("threads") if isinstance(data, dict) else None
    return (data.get("binaries", {}) if isinstance(data, dict) else {},
            threads if isinstance(threads, int) and threads > 0 else 1)


def merged(record: dict, table: dict, *, threads: int, table_threads: int) -> dict:
    """Each binary's estimate: this machine's record, else the table's peak scaled up by this
    machine's test threads over the table's (never down), its wall time as the table's."""
    scale = max(1.0, threads / table_threads)
    out = {}
    for key, entry in table.items():
        if isinstance(entry, dict):
            scaled = dict(entry)
            if isinstance(entry.get("peak_bytes"), (int, float)):
                scaled["peak_bytes"] = entry["peak_bytes"] * scale
            out[key] = scaled
    for key, entry in record.items():
        if isinstance(entry, dict):
            out[key] = entry
    return out


@dataclass
class Plan:
    """The binaries in the order they are offered, with their estimates."""
    binaries: list[Binary]
    estimate: dict[str, float]  # key -> bytes
    seconds: dict[str, float | None]  # key -> recorded wall time
    budget: float
    jobs: int
    unknown: float


def plan(binaries: list[Binary], record: dict, *, budget: float, jobs: int, unknown: float) -> Plan:
    """The longest first (a binary without a record first of all, in cargo's order), each with its
    recorded peak or the unknown binary's estimate."""
    estimate, seconds = {}, {}
    for b in binaries:
        entry = record.get(b.key) or {}
        peak = entry.get("peak_bytes")
        estimate[b.key] = float(peak) if isinstance(peak, (int, float)) and peak > 0 else unknown
        wall = entry.get("seconds")
        seconds[b.key] = float(wall) if isinstance(wall, (int, float)) else None
    ordered = sorted(binaries, key=lambda b: (seconds[b.key] is not None, -(seconds[b.key] or 0.0)))
    return Plan(ordered, estimate, seconds, budget, jobs, unknown)


def fits(plan_: Plan, running: list[Binary], candidate: Binary) -> bool:
    """Whether ``candidate`` may start beside ``running``: a free job and room in the budget, or
    nothing running."""
    if not running:
        return True
    if len(running) >= plan_.jobs:
        return False
    used = sum(plan_.estimate[b.key] for b in running)
    return used + plan_.estimate[candidate.key] <= plan_.budget


@dataclass
class Outcome:
    binary: Binary
    status: int
    seconds: float
    peak: int | None
    log: Path
    counts: tuple[int, int, int, int, int] | None = None
    text: str = field(default="", repr=False)


def child_env(b: Binary, environ=None) -> dict:
    env = dict(os.environ if environ is None else environ)
    env.update({
        "CARGO_MANIFEST_DIR": str(b.package_dir),
        "CARGO_MANIFEST_PATH": b.manifest_path,
        "CARGO_PKG_NAME": b.package,
        "CARGO_PKG_VERSION": b.version,
        "CARGO_CRATE_NAME": b.name.replace("-", "_"),
    })
    cargo = shutil.which("cargo")
    if cargo:
        env.setdefault("CARGO", cargo)
    if b.whole_key in AT_ONCE:
        facts = machine.facts()
        env["RUST_TEST_THREADS"] = str(max(1, min(AT_ONCE[b.whole_key], facts.parallelism // 2,
                                                  default_threads(facts, env))))
    return env


class Runner:
    """Starts binaries, reaps them on threads of their own, and stops them all when interrupted."""

    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.done = threading.Condition(self.lock)
        self.finished: list[Outcome] = []
        self.procs: dict[str, object] = {}

    def start(self, b: Binary, args: list[str], log_path: Path) -> None:
        threading.Thread(target=self._run, args=(b, args, log_path), daemon=True).start()

    def _run(self, b: Binary, args: list[str], log_path: Path) -> None:
        started = time.monotonic()
        peak = None
        args = [*args, *b.part_args()]
        with open(log_path, "wb") as log:
            try:
                if proctree.WINDOWS:
                    tree = proctree.Tree.start([b.executable, *args], cwd=str(b.package_dir), env=child_env(b),
                                               stdout=log, stderr=subprocess.STDOUT)
                    with self.lock:
                        self.procs[b.key] = tree
                    try:
                        status = tree.wait()
                        peak = tree.peak_bytes()
                    finally:
                        tree.close()
                else:
                    proc = subprocess.Popen([b.executable, *args], cwd=str(b.package_dir), env=child_env(b),
                                            stdout=log, stderr=subprocess.STDOUT, process_group=0)
                    with self.lock:
                        self.procs[b.key] = proc
                    _, wait_status, usage = os.wait4(proc.pid, 0)
                    status = os.waitstatus_to_exitcode(wait_status)
                    proc.returncode = status
                    peak = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
            except OSError as error:
                log.write(f"test_binaries: cannot start {b.executable}: {error}\n".encode())
                status = 127
        seconds = time.monotonic() - started
        text = log_path.read_text(encoding="utf-8", errors="replace")
        counts = counts_of(text)
        if b.part == "shared" and status == 0 and (counts is None or sum(counts[:3]) != len(b.names)):
            ran = 0 if counts is None else sum(counts[:3])
            text += (f"test_binaries: {b.key} ran {ran} of its {len(b.names)} named tests: a test of SHARED_TESTS "
                     f"was renamed or removed (it runs alone with the rest); name the binary's tests again\n")
            status = 1
        outcome = Outcome(b, status, seconds, peak, log_path, counts, text)
        with self.lock:
            self.procs.pop(b.key, None)
            self.finished.append(outcome)
            self.done.notify_all()

    def stop_all(self) -> None:
        with self.lock:
            procs = list(self.procs.values())
        for proc in procs:
            if isinstance(proc, proctree.Tree):
                proc.stop()
                continue
            for sig in (signal.SIGTERM, signal.SIGKILL):
                try:
                    os.killpg(proc.pid, sig)
                except (ProcessLookupError, PermissionError):
                    break


def counts_of(text: str) -> tuple[int, int, int, int, int] | None:
    """libtest's ``test result:`` line summed: passed, failed, ignored, measured, filtered out."""
    total = None
    for line in text.splitlines():
        match = RESULT.match(line.strip())
        if match:
            numbers = tuple(int(n) for n in match.groups())
            total = numbers if total is None else tuple(a + b for a, b in zip(total, numbers))
    return total


def gib(value: float | None) -> str:
    """A size for the log: GiB from one GiB up, MiB below."""
    if value is None:
        return "?"
    return f"{value / GIB:.1f} GiB" if value >= GIB else f"{value / 2 ** 20:.0f} MiB"


def show(path: str, root: Path) -> str:
    try:
        return Path(path).resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return Path(path).as_posix()


def selected(binaries: list[Binary], select: str) -> list[Binary]:
    """``all``, ``shared`` (every binary not in ``SOLO``, and a split binary's shared part) or
    ``solo`` (the others)."""
    if select == "shared":
        return [b for b in binaries if not b.solo]
    if select == "solo":
        return [b for b in binaries if b.solo]
    return list(binaries)


def run(binaries: list[Binary], args: list[str], *, budget: float, jobs: int, unknown: float, record_path: Path,
        logs: Path, out=sys.stdout, known: dict | None = None, not_run: Path | None = None) -> int:
    """Runs ``binaries``: those not in ``SOLO`` side by side, then those in it one at a time, alone.
    ``not_run``: the file that gets what their tests left out, a line each."""
    record = load_record(record_path)
    shared = [b for b in binaries if not b.solo]
    solo = [b for b in binaries if b.solo]
    order = plan(shared, record if known is None else known, budget=budget, jobs=jobs, unknown=unknown)
    alone = plan(solo, record if known is None else known, budget=budget, jobs=1, unknown=unknown)
    order.binaries.extend(alone.binaries)
    order.estimate.update(alone.estimate)
    order.seconds.update(alone.seconds)
    logs.mkdir(parents=True, exist_ok=True)
    root = Path.cwd()
    print(f"test_binaries: {len(binaries)} test binaries, at most {jobs} at once within {gib(budget)} "
          f"(three quarters of the memory, tools/machine.py), {len(solo)} of them alone after the others; a binary "
          f"without a record here is estimated at {gib(unknown)}", file=out, flush=True)
    runner = Runner()
    waiting = list(order.binaries)
    running: list[Binary] = []
    outcomes: dict[str, Outcome] = {}
    started = time.monotonic()

    def on_signal(signum, frame):
        runner.stop_all()
        raise SystemExit(128 + signum)

    previous = {sig: signal.signal(sig, on_signal) for sig in (signal.SIGTERM, signal.SIGINT)}
    try:
        while waiting or running:
            with runner.lock:
                while runner.finished:
                    outcome = runner.finished.pop(0)
                    running.remove(outcome.binary)
                    outcomes[outcome.binary.key] = outcome
                    report(outcome, root, out)
            for b in list(waiting):
                if b.solo and (running or any(not w.solo for w in waiting)):
                    break
                if running and any(r.solo for r in running):
                    break
                if fits(order, running, b):
                    waiting.remove(b)
                    running.append(b)
                    log = logs / (re.sub(r"[^A-Za-z0-9_.-]+", "-", b.key) + ".log")
                    runner.start(b, args, log)
            if running:
                with runner.lock:
                    if not runner.finished:
                        runner.done.wait(timeout=1.0)
    finally:
        for sig, handler in previous.items():
            signal.signal(sig, handler)
    elapsed = time.monotonic() - started
    save_record(record_path, record, outcomes.values())
    if not_run is not None:
        with not_run.open("a", encoding="utf-8", newline="\n") as f:
            f.writelines(f"{line}\n" for line in left_out(outcomes.values()))
    return summary(binaries, outcomes, elapsed, root, out)


def report(outcome: Outcome, root: Path, out) -> None:
    """One binary's log whole, under cargo's ``Running`` line, and its closing line."""
    b = outcome.binary
    print(f"     Running {b.label()} ({show(b.executable, root)})", file=out)
    text = outcome.text if outcome.text.endswith("\n") or not outcome.text else outcome.text + "\n"
    out.write(text)
    verdict = "passed" if outcome.status == 0 else f"FAILED (exit {outcome.status})"
    print(f"<== {b.package} {b.label()}: {verdict} in {outcome.seconds:.1f} s, peak {gib(outcome.peak)}",
          file=out, flush=True)


def save_record(path: Path, record: dict, outcomes) -> None:
    for o in outcomes:
        # At least 0.01 s: a binary of no test or of ignored ones runs in milliseconds, and a time
        # rounded to 0.0 would read as unmeasured in the table its measured pass saves.
        entry = {"seconds": max(round(o.seconds, 2), 0.01)}
        if o.peak is not None:
            entry["peak_bytes"] = o.peak
        record[o.binary.key] = entry
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"binaries": dict(sorted(record.items()))}, indent=1) + "\n", encoding="utf-8")
    except OSError as error:
        print(f"test_binaries: the record {path} cannot be written: {error}", file=sys.stderr)


def left_out(outcomes) -> list[str]:
    """What the binaries' tests said they left out here, each line once, in the order met."""
    return list(dict.fromkeys(line for o in outcomes for line in NOT_RUN.findall(o.text)))


def summary(binaries: list[Binary], outcomes: dict[str, Outcome], elapsed: float, root: Path, out) -> int:
    print("\ntest_binaries: every binary, in cargo's order:", file=out)
    failed = []
    totals = [0, 0, 0, 0, 0]
    for b in binaries:
        o = outcomes.get(b.key)
        if o is None:
            print(f"  {b.package} {b.label()}: NOT RUN", file=out)
            failed.append(b)
            continue
        verdict = "passed" if o.status == 0 else f"FAILED (exit {o.status})"
        if o.status != 0:
            failed.append(b)
        if o.counts:
            totals = [a + c for a, c in zip(totals, o.counts)]
        print(f"  {b.package} {b.label()}: {verdict}, {o.seconds:.1f} s, peak {gib(o.peak)}", file=out)
    print(f"test_binaries: {len(binaries)} binaries in {elapsed:.1f} s: {totals[0]} passed, {totals[1]} failed, "
          f"{totals[2]} ignored, {totals[3]} measured, {totals[4]} filtered out", file=out)
    for line in left_out(outcomes[b.key] for b in binaries if b.key in outcomes):
        print(f"test_binaries: not run on this system: {line}", file=out)
    if failed:
        print(f"test_binaries: FAILED: {len(failed)} binar{'y' if len(failed) == 1 else 'ies'}; each alone:", file=out)
        for b in failed:
            print(f"  {b.rerun()}    ({b.label()}, its log printed above)", file=out)
        out.flush()
        return 1
    print("test_binaries: passed", file=out, flush=True)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Run cargo's test binaries side by side within the machine's "
                                                 "memory (slice WS-K22; check.sh's test phase).")
    sub = parser.add_subparsers(dest="what", required=True)
    for name in ("run", "list"):
        p = sub.add_parser(name)
        p.add_argument("--messages", required=True, metavar="FILE",
                       help="cargo test --no-run --message-format=json-render-diagnostics's standard output")
        p.add_argument("--jobs", type=int, default=None, metavar="N",
                       help=f"binaries at once (default MT_TEST_JOBS, else {DEFAULT_JOBS})")
        p.add_argument("--budget-gib", type=float, default=None, metavar="G",
                       help="the memory budget (default three quarters of the memory, tools/machine.py)")
        p.add_argument("--record", default="target/test-binaries.json", metavar="FILE",
                       help="this checkout's record of each binary's wall time and peak (default %(default)s)")
        p.add_argument("--logs", default="target/test-binaries", metavar="DIR",
                       help="one log per binary (default %(default)s)")
        p.add_argument("--select", choices=("all", "shared", "solo"), default="all",
                       help="all (the default), the binaries not run alone (shared), or those run alone (solo)")
        p.add_argument("--not-run", default=None, metavar="FILE",
                       help="append what the tests said they left out on this machine")
        p.add_argument("--save-table", action="store_true",
                       help="after the run, write its wall times and peaks into tools/test_binaries.json (the "
                            "release machine's measured pass)")
        p.add_argument("args", nargs=argparse.REMAINDER, help="-- ARGS... for every binary")
    options = parser.parse_args(argv)
    jobs = options.jobs
    if jobs is None:
        given = os.environ.get("MT_TEST_JOBS", "")
        jobs = int(given) if given.isdigit() else DEFAULT_JOBS
    if jobs < 1:
        parser.error("--jobs (MT_TEST_JOBS) takes a positive count")
    facts = machine.facts()
    budget = (options.budget_gib * GIB if options.budget_gib is not None
              else facts.memory * machine.MEMORY_SHARE)
    if budget <= 0:
        parser.error("--budget-gib takes a positive size")
    threads = default_threads(facts)
    unknown = machine.PER_TEST_THREAD_GIB * GIB * threads
    table, table_threads = load_table()
    known = merged(load_record(Path(options.record)), table, threads=threads, table_threads=table_threads)
    try:
        messages = Path(options.messages).read_text(encoding="utf-8")
    except OSError as error:
        print(f"test_binaries: cannot read {options.messages}: {error}", file=sys.stderr)
        return 2
    binaries = binaries_of(messages)
    if not binaries:
        print(f"test_binaries: {options.messages} names no test executable", file=sys.stderr)
        return 2
    args = options.args[1:] if options.args[:1] == ["--"] else options.args
    binaries = selected(split(binaries, args), options.select)
    if options.what == "list":
        order = plan(binaries, known, budget=budget, jobs=jobs, unknown=unknown)
        for b in order.binaries:
            seconds = order.seconds[b.key]
            print(f"{b.key}\t{'?' if seconds is None else f'{seconds:.1f} s'}\t{gib(order.estimate[b.key])}\t"
                  f"{b.rerun()}")
        return 0
    status = run(binaries, args, budget=budget, jobs=jobs, unknown=unknown, record_path=Path(options.record),
                 logs=Path(options.logs), known=known,
                 not_run=Path(options.not_run) if options.not_run else None)
    if options.save_table:
        entries = load_record(Path(options.record))
        table = load_table()[0]
        table.update({b.key: entries[b.key] for b in binaries if b.key in entries})
        TABLE.write_text(json.dumps({
            "about": "tools/test_binaries.py's estimates where a checkout has no record: one measured pass on the "
                     "release machine, each binary's wall time and peak (slice WS-K22)",
            "machine": facts.describe().split(";")[0], "threads": threads,
            "binaries": dict(sorted(table.items()))}, indent=1) + "\n",
            encoding="utf-8")
    return status


if __name__ == "__main__":
    sys.exit(main())
