#!/usr/bin/env python3
"""Writes the fixtures of `tests/tessera_oracle.rs` (slice tessera-checker): small histories in the
format of `tessera/docs/history-format.md`, one per case of TESSERA §7.2's oracle paragraph
(L2133-L2149) and per broken variant of L2450-L2477 that one home in Phase 0a can show.

A fixture's file name says what the oracle must do with it: `a-*` accept, `r-*` reject. Receipts are
edition 16's `RCPT` (R7) in `TCE-1` (R1), which is why the fixtures are generated and not written by
hand. Run from anywhere: `python3 -B crates/mt-conformance/tests/fixtures/tessera/generate.py`. It
rewrites every fixture and prints, for each rejected one, the `seq` of the event the oracle must name
(the table of `tessera_oracle.rs`). Standard library only.
"""

from __future__ import annotations

import hashlib
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = 2
TIMELINE = 1

# ----- TCE-1 (R1) and R2's values ---------------------------------------------------------------


def head(major: int, n: int) -> bytes:
    if n < 24:
        return bytes([(major << 5) | n])
    for info, size in ((24, 1), (25, 2), (26, 4), (27, 8)):
        if n < (1 << (8 * size)):
            return bytes([(major << 5) | info]) + n.to_bytes(size, "big")
    raise ValueError("too large")


def tce(v) -> bytes:
    if v is None:
        return b"\xf6"
    if v is True:
        return b"\xf5"
    if v is False:
        return b"\xf4"
    if isinstance(v, int):
        return head(0, v) if v >= 0 else head(1, -1 - v)
    if isinstance(v, bytes):
        return head(2, len(v)) + v
    if isinstance(v, list):
        return head(4, len(v)) + b"".join(tce(i) for i in v)
    raise TypeError(v)


def h384(b: bytes) -> bytes:
    return hashlib.sha384(b).digest()


def r2(v):
    """A format value as R2 encodes it."""
    if v is None or isinstance(v, bool) or isinstance(v, int):
        return v
    if isinstance(v, str):
        return [2, v.encode()]
    if isinstance(v, list):
        return [5, [r2(i) for i in v]]
    if isinstance(v, dict) and set(v) == {"sym"}:
        return [3, v["sym"].encode()]
    if isinstance(v, dict) and set(v) == {"hex"}:
        return [4, bytes.fromhex(v["hex"])]
    if isinstance(v, dict) and set(v) == {"ref", "timeline"}:
        return [7, v["timeline"], bytes.fromhex(v["ref"])]
    raise TypeError(v)


def detail_tce(reason: int, detail):
    if reason in (5, 10, 11):
        return [r2(i) for i in detail]
    return r2(detail)


MANIFEST = h384(tce([3, []]))


def oid(serial: int) -> str:
    return f"{HOME:016x}{serial:016x}"


ROOT = oid(1)


def ref(o: str) -> dict:
    return {"ref": o, "timeline": TIMELINE}


def key(caller: str, session: int, token: str) -> dict:
    return {"caller": caller, "session": session, "token": token}


def binding(selector: str, args: list, receiver: str = ROOT) -> dict:
    return {"receiver": receiver, "selector": selector, "args": args}


def bind_tce(b: dict) -> bytes:
    return tce([11, [7, TIMELINE, bytes.fromhex(b["receiver"])], [1, b["selector"].encode()],
                [r2(a) for a in b["args"]], [], []])


def rcpt(k: dict, b: dict, revision: int, outcome: tuple, effects: list, manifest: bytes = MANIFEST) -> str:
    key_tce = [10, TIMELINE, HOME, k["caller"].encode(), k["session"], k["token"].encode()]
    if outcome[0] == "committed":
        out = [20, 1, 1, r2(outcome[1])]
    else:
        out = [21, outcome[1], detail_tce(outcome[1], outcome[2])]
    effs = [[e["ordinal"], bytes.fromhex(e["effectId"])] for e in effects]
    return tce([22, key_tce, h384(bind_tce(b)), revision, manifest, out, effs]).hex()


SOLD_OUT = [{"sym": "signal"}, {"sym": "TesseraSoldOut"}, "sold out"]
CHANGED = [{"sym": "signal"}, {"sym": "Error"}, "the buyer changed their mind"]
COUNT = {"receiver": ROOT, "selector": "count", "args": []}


def ship(order: str) -> list:
    return [{"sym": "shipOrder"}, order]


def kid(k: dict) -> tuple:
    return (k["caller"], k["session"], k["token"])


class Hist:
    """A history being written: its header, its events, and the home's revision, index and term."""

    def __init__(self, initial: int = 0, voters: int = 3, max_batch: int = 1):
        self.header = {
            "format": "tessera-history", "version": 1, "operations": "stock-1", "timeline": TIMELINE,
            "home": HOME, "initial": {"count": initial}, "voters": voters, "maxBatch": max_batch,
            "profile": {"blockSerials": 16384, "blockEffects": 256, "reserveSerials": 1 << 20,
                        "reserveEffects": 1 << 16},
        }
        self.events: list[dict] = []
        self.revision = 0
        self.index = 0
        self.term = 1
        self.next_effect = {}
        self.done = {}
        self.marks = {}

    def ev(self, d: dict) -> int:
        seq = len(self.events) + 1
        timed = {} if d["kind"] == "entry" else {"time": 1000 * seq}
        self.events.append({"seq": seq, **timed, **d})
        return seq

    def mark(self, name: str, seq: int) -> int:
        self.marks[name] = seq
        return seq

    def invoke(self, caller: str, conn: int, attempt: str, op: str, k=None, b=None, query=None) -> int:
        d = {"kind": "invoke", "caller": caller, "connection": conn, "attempt": attempt, "op": op, "node": 1}
        if op == "query":
            d["query"] = query
        else:
            d["key"] = k
            d["binding"] = b
        return self.ev(d)

    def reply(self, conn: int, attempt: str, response: dict) -> int:
        return self.ev({"kind": "reply", "connection": conn, "attempt": attempt, "response": response})

    def dropped(self, conn: int, attempt: str) -> int:
        return self.ev({"kind": "dropped", "connection": conn, "attempt": attempt, "what": "reply"})

    def fault(self, what: str, node: int = 1) -> int:
        return self.ev({"kind": "fault", "what": what, "node": node, "detail": "injected"})

    def entry(self, type_: str, record: dict, same_index: bool = False) -> tuple[int, int]:
        self.revision += 1
        if not same_index:
            self.index += 1
        seq = self.ev({"kind": "entry", "index": self.index, "term": self.term, "home": HOME, "type": type_,
                       "revision": self.revision, "record": record})
        return seq, self.revision

    def preamble(self):
        self.entry("installation", {"root": ROOT, "published": []})
        self.block()

    def block(self):
        n = self.term
        serials = [(n - 1) * 16384 + 1, n * 16384]
        effects = [(n - 1) * 256 + 1, n * 256]
        self.next_effect[n] = effects[0]
        return self.entry("allocationBlock", {"term": n, "serials": serials, "effects": effects})

    def new_term(self, with_block: bool = True):
        self.term += 1
        if with_block:
            self.block()

    def effect_id(self) -> str:
        e = self.next_effect[self.term]
        self.next_effect[self.term] += 1
        return oid(e)

    def complete(self, k: dict, b: dict, outcome: tuple, same_index: bool = False, effects=None,
                 published=None, changed=None) -> tuple[int, int]:
        """A completion: `outcome` is ("committed", result, [instructions]) or ("rejected", reason,
        detail). Returns its entry's seq and revision."""
        if outcome[0] == "committed":
            if effects is None:
                effects = [{"ordinal": i + 1, "effectId": self.effect_id(), "instruction": ins}
                           for i, ins in enumerate(outcome[2])]
            rec_outcome = {"kind": "committed", "result": outcome[1], "effects": outcome[2]}
            changed = [ROOT] if changed is None else changed
        else:
            effects = [] if effects is None else effects
            rec_outcome = {"kind": "rejected", "reason": outcome[1], "detail": outcome[2]}
            changed = [] if changed is None else changed
        seq, rev = self.entry("mutationCompletion", {
            "key": k, "binding": b, "outcome": rec_outcome, "published": published or [], "changed": changed,
            "effects": effects}, same_index)
        self.done[kid(k)] = (rev, outcome, effects, rcpt(k, b, rev, outcome, effects), b)
        return seq, rev

    def resp(self, k: dict) -> dict:
        rev, outcome, effects, receipt, _ = self.done[kid(k)]
        if outcome[0] == "committed":
            return {"kind": "committed", "result": outcome[1], "revision": rev, "receipt": {"hex": receipt}}
        return {"kind": "rejected", "reason": outcome[1], "detail": outcome[2], "revision": rev,
                "receipt": {"hex": receipt}}

    def status(self, k: dict, answer) -> tuple[int, int]:
        return self.entry("strictObservation", {"observation": "status", "key": k, "answer": answer})

    def read(self, result: int, query=None) -> tuple[int, int]:
        return self.entry("strictObservation", {"observation": "read", "query": query or COUNT, "result": result})

    def write(self, name: str):
        with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
            f.write(json.dumps(self.header, separators=(", ", ": ")) + "\n")
            for e in self.events:
                f.write(json.dumps(e, separators=(", ", ": ")) + "\n")


FIXTURES = {}


def fixture(fn):
    FIXTURES[fn.__name__.replace("_", "-") + ".jsonl"] = fn
    return fn


def replenish(h: Hist, n: int, count_after: int, caller="alice", session=5, token="restock-1", conn=1,
              reply=True) -> dict:
    k, b = key(caller, session, token), binding("replenish:", [n])
    h.invoke(caller, conn, token, "request", k, b)
    h.complete(k, b, ("committed", count_after, []))
    if reply:
        h.reply(conn, token, h.resp(k))
    return k


def sale(caller: str, session: int, order: str, receiver: str = ROOT) -> tuple[dict, dict]:
    return key(caller, session, order), binding("sellOneFor:", [order], receiver)


# ----- histories the oracle must accept ---------------------------------------------------------


@fixture
def a_race_and_retry(h: Hist):
    """§7.2 L2129, L2153-L2154: two buyers race for the last item, a concurrent same-key retry, a
    later strict read, a recorded rejection, a replenishment, and the rejection unchanged after it."""
    h.preamble()
    replenish(h, 1, 1)
    kb, bb = sale("bob", 6, "order-b")
    kc, bc = sale("carol", 7, "order-c")
    h.invoke("bob", 2, "b-1", "request", kb, bb)
    h.invoke("carol", 3, "c-1", "request", kc, bc)
    h.invoke("bob", 4, "b-2", "request", kb, bb)
    h.complete(kb, bb, ("committed", 0, [ship("order-b")]))
    h.complete(kc, bc, ("rejected", 1, SOLD_OUT))
    h.reply(2, "b-1", h.resp(kb))
    h.reply(4, "b-2", h.resp(kb))
    h.reply(3, "c-1", h.resp(kc))
    h.invoke("dave", 5, "d-1", "query", query=COUNT)
    _, r = h.read(0)
    h.reply(5, "d-1", {"kind": "read", "result": 0, "revision": r})
    replenish(h, 2, 2, token="restock-2")
    h.invoke("carol", 3, "c-2", "request", kc, bc)
    h.status(kc, "rejected")
    h.reply(3, "c-2", h.resp(kc))


@fixture
def a_uncertainty_0_2(h: Hist):
    """§0.2: reserve(R) returns OutcomeUnknown; a strict read returns 1; a delayed attempt of
    reserve(R) commits; a later strict read returns 0."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-r")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.fault("partition")
    h.reply(2, "b-1", {"kind": "outcomeUnknown"})
    h.invoke("dave", 5, "d-1", "query", query=COUNT)
    _, r = h.read(1)
    h.reply(5, "d-1", {"kind": "read", "result": 1, "revision": r})
    h.fault("heal")
    h.complete(k, b, ("committed", 0, [ship("order-r")]))
    h.invoke("dave", 5, "d-2", "query", query=COUNT)
    _, r = h.read(0)
    h.reply(5, "d-2", {"kind": "read", "result": 0, "revision": r})


@fixture
def a_l2135_unknown_full_committed(h: Hist):
    """L2135: Committed(r); the leader is isolated and a retry returns OutcomeUnknown; the queue is
    full and a retry returns NotAdmitted(QueueFull); the partition heals and a retry returns
    Committed(r)."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(k))
    h.fault("partition")
    h.invoke("bob", 2, "b-2", "request", k, b)
    h.reply(2, "b-2", {"kind": "outcomeUnknown"})
    h.invoke("bob", 2, "b-3", "request", k, b)
    h.reply(2, "b-3", {"kind": "notAdmitted", "reason": "QueueFull"})
    h.fault("heal")
    h.invoke("bob", 2, "b-4", "request", k, b)
    h.status(k, 1)
    h.reply(2, "b-4", h.resp(k))


def excluded_then(h: Hist, committed: bool):
    h.preamble()
    if committed:
        replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.fault("crash")
    h.reply(2, "b-1", {"kind": "outcomeUnknown"})
    h.invoke("bob", 2, "b-2", "lookup", k, b)
    _, r = h.status(k, "unrecorded")
    h.reply(2, "b-2", {"kind": "unrecorded", "revision": r})
    h.invoke("bob", 2, "b-3", "request", k, b)
    h.complete(k, b, ("committed", 0, [ship("order-b")]) if committed else ("rejected", 1, SOLD_OUT))
    h.reply(2, "b-3", h.resp(k))


@fixture
def a_l2137_excluded_then_committed(h: Hist):
    """L2137: OutcomeUnknown for an attempt whose entry was excluded, Unrecorded from a later
    lookup, then Committed from a later attempt."""
    excluded_then(h, True)


@fixture
def a_l2137_excluded_then_rejected(h: Hist):
    """L2137, with the later attempt recorded as Rejected."""
    excluded_then(h, False)


@fixture
def a_l2137_had_admissions_of_another_key(h: Hist):
    """L2137: a later SessionRetired with HadAdmissions, where another key of the session ran, does
    not show that the lost key's entry committed."""
    h.preamble()
    k1, b1 = sale("bob", 7, "order-lost")
    h.invoke("bob", 2, "b-1", "request", k1, b1)
    h.reply(2, "b-1", {"kind": "outcomeUnknown"})
    k2 = replenish(h, 1, 1, caller="bob", session=7, token="restock-b", conn=2)
    h.entry("retirement", {"key": k2})
    h.entry("sessionClose", {"session": 7})
    h.entry("sessionCompact", {"session": 7, "disposition": "hadAdmissions"})
    h.invoke("bob", 2, "b-2", "lookup", k1, b1)
    h.status(k1, {"kind": "sessionRetired", "disposition": "hadAdmissions"})
    h.reply(2, "b-2", {"kind": "sessionRetired", "disposition": "hadAdmissions"})


@fixture
def a_l2136_unknown_after_statuses(h: Hist):
    """L2136: OutcomeUnknown after ClosedSession, after RetiredRequest, and after SessionRetired."""
    h.preamble()
    k1, b1 = sale("alice", 5, "order-x")
    h.entry("sessionClose", {"session": 5})
    h.invoke("alice", 1, "a-1", "lookup", k1, b1)
    h.status(k1, "closedSession")
    h.reply(1, "a-1", {"kind": "closedSession"})
    h.invoke("alice", 1, "a-2", "request", k1, b1)
    h.reply(1, "a-2", {"kind": "outcomeUnknown"})
    k2 = replenish(h, 1, 1, caller="bob", session=7, token="restock-b", conn=2)
    b2 = binding("replenish:", [1])
    h.entry("retirement", {"key": k2})
    h.invoke("bob", 2, "b-1", "lookup", k2, b2)
    h.status(k2, "retiredRequest")
    h.reply(2, "b-1", {"kind": "retiredRequest", "disposition": "wasCommitted"})
    h.invoke("bob", 2, "b-2", "request", k2, b2)
    h.reply(2, "b-2", {"kind": "outcomeUnknown"})
    h.entry("sessionClose", {"session": 7})
    h.entry("sessionCompact", {"session": 7, "disposition": "hadAdmissions"})
    h.invoke("bob", 2, "b-3", "lookup", k2, b2)
    h.status(k2, 7)
    h.reply(2, "b-3", {"kind": "sessionRetired", "disposition": "hadAdmissions"})
    h.invoke("bob", 2, "b-4", "request", k2, b2)
    h.reply(2, "b-4", {"kind": "outcomeUnknown"})


@fixture
def a_l2141_closed_then_session_retired(h: Hist):
    """L2141, the first history: a lookup observes ClosedSession before the session is compacted,
    and a later lookup observes SessionRetired."""
    h.preamble()
    k, b = sale("alice", 9, "order-x")
    h.entry("sessionClose", {"session": 9})
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    h.status(k, 3)
    h.reply(1, "a-1", {"kind": "closedSession"})
    h.entry("sessionCompact", {"session": 9, "disposition": "noAdmissions"})
    h.invoke("alice", 1, "a-2", "lookup", k, b)
    h.status(k, 6)
    h.reply(1, "a-2", {"kind": "sessionRetired", "disposition": "noAdmissions"})


@fixture
def a_l2141_only_session_retired(h: Hist):
    """L2141, the second history: every attempt and lookup of the key is answered NotAdmitted or
    OutcomeUnknown, or loses its reply, until the session is compacted, and the first authoritative
    response is SessionRetired; with no disposition alike for a key that never ran and for one that
    completed and was retired."""
    h.preamble()
    k, b = sale("alice", 9, "order-x")
    h.invoke("alice", 1, "a-1", "request", k, b)
    h.reply(1, "a-1", {"kind": "notAdmitted", "reason": "QueueFull"})
    h.invoke("alice", 1, "a-2", "lookup", k, b)
    h.reply(1, "a-2", {"kind": "outcomeUnknown"})
    h.invoke("alice", 1, "a-3", "request", k, b)
    h.dropped(1, "a-3")
    h.entry("sessionClose", {"session": 9})
    h.entry("sessionCompact", {"session": 9, "disposition": "noAdmissions"})
    h.invoke("alice", 1, "a-4", "request", k, b)
    h.status(k, "sessionRetired")
    h.reply(1, "a-4", {"kind": "sessionRetired", "disposition": None})
    k2 = replenish(h, 1, 1, caller="bob", session=11, token="restock-b", conn=2, reply=False)
    h.dropped(2, "restock-b")
    h.entry("retirement", {"key": k2})
    h.entry("sessionClose", {"session": 11})
    h.entry("sessionCompact", {"session": 11, "disposition": "hadAdmissions"})
    h.invoke("bob", 2, "b-2", "lookup", k2, binding("replenish:", [1]))
    h.status(k2, 5)
    h.reply(2, "b-2", {"kind": "sessionRetired", "disposition": None})


@fixture
def a_l2143_overlapping_lookups(h: Hist):
    """L2143: two lookups overlap; the first observes Committed(r) and its reply is delayed; the key
    is retired; the second observes RetiredRequest and its reply arrives; the first reply then
    arrives."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(k))
    h.invoke("bob", 3, "b-2", "lookup", k, b)
    h.status(k, "committed")
    h.entry("retirement", {"key": k})
    h.invoke("bob", 4, "b-3", "lookup", k, b)
    h.status(k, "retiredRequest")
    h.reply(4, "b-3", {"kind": "retiredRequest", "disposition": "wasCommitted"})
    h.reply(3, "b-2", h.resp(k))


@fixture
def a_l2145_unrecorded_then_committed(h: Hist):
    """L2145: a lookup returns Unrecorded at r (twice, the second at a revision no lower); the key's
    first submission, delayed until then, commits; a later lookup returns Committed."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.invoke("bob", 3, "b-2", "lookup", k, b)
    _, r = h.status(k, 0)
    h.reply(3, "b-2", {"kind": "unrecorded", "revision": r})
    h.invoke("bob", 3, "b-3", "lookup", k, b)
    _, r = h.status(k, 0)
    h.reply(3, "b-3", {"kind": "unrecorded", "revision": r})
    h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(k))
    h.invoke("bob", 3, "b-4", "lookup", k, b)
    h.status(k, 1)
    h.reply(3, "b-4", h.resp(k))


@fixture
def a_l2148_refused_and_committed(h: Hist):
    """L2148: NotAdmitted for one delivery of a key and Committed for another with another attempt
    ID."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.reply(2, "b-1", {"kind": "notAdmitted", "reason": "QueueFull"})
    h.invoke("bob", 2, "b-2", "request", k, b)
    h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.reply(2, "b-2", h.resp(k))


@fixture
def a_l2148_reused_attempt(h: Hist):
    """L2148, L2194: one envelope with one attempt ID on two connections; the first delivery is shed
    with QueueFull, the leader is replaced, the second is admitted. The key runs once; the oracle
    reports the sender's reuse and nothing against the home."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.reply(2, "b-1", {"kind": "notAdmitted", "reason": "QueueFull"})
    h.fault("crash")
    h.invoke("bob", 3, "b-1", "request", k, b)
    h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.reply(3, "b-1", h.resp(k))


def two_runs(h: Hist, burned: bool):
    h.preamble()
    x, y = oid(100), oid(200)
    if burned:
        kz, bz = key("carol", 7, "burner"), binding("replenish:", [1])
        h.invoke("carol", 3, "c-0", "request", kz, bz)
        h.reply(3, "c-0", {"kind": "notAdmitted", "reason": "LimitExceeded(transitionBytes)"})
    k1, b1 = sale("bob", 6, "order-x", receiver=x)
    h.invoke("bob", 2, "b-1", "request", k1, b1)
    h.complete(k1, b1, ("rejected", 10, [ref(x), HOME, h.revision + 1]))
    h.reply(2, "b-1", h.resp(k1))
    h.invoke("bob", 2, "b-1r", "request", k1, b1)
    h.status(k1, 2)
    h.reply(2, "b-1r", h.resp(k1))
    h.fault("crash")
    h.new_term()
    k2, b2 = sale("bob", 6, "order-x2", receiver=x)
    h.invoke("bob", 2, "b-2", "request", k2, b2)
    h.complete(k2, b2, ("rejected", 11, [ref(x), HOME, h.revision + 1]))
    h.reply(2, "b-2", h.resp(k2))
    k3, b3 = sale("carol", 7, "order-y", receiver=y)
    h.invoke("carol", 3, "c-1", "request", k3, b3)
    h.complete(k3, b3, ("rejected", 11, [ref(y), HOME, h.revision + 1]))
    h.reply(3, "c-1", h.resp(k3))


@fixture
def a_l2149_two_runs_burned(h: Hist):
    """L2149, L2266 at the home's own OIDs: an evaluation took and burned X (its attempt ends
    NotAdmitted); a send to X is NotYetPublished before the change of leader, and ObjectGone after,
    as is a send to an OID of the old term's block never given out."""
    two_runs(h, True)


@fixture
def a_l2149_two_runs_not_burned(h: Hist):
    """L2149: the same committed prefix with no evaluation taking X: the same answers."""
    two_runs(h, False)


@fixture
def a_batch_of_two(h: Hist):
    """§1.2 home batches, maxBatch = 2: one entry carries two sales, each with its own revision."""
    h.header["maxBatch"] = 2
    h.preamble()
    replenish(h, 2, 2)
    kb, bb = sale("bob", 6, "order-b")
    kc, bc = sale("carol", 7, "order-c")
    h.invoke("bob", 2, "b-1", "request", kb, bb)
    h.invoke("carol", 3, "c-1", "request", kc, bc)
    h.complete(kb, bb, ("committed", 1, [ship("order-b")]))
    h.complete(kc, bc, ("committed", 0, [ship("order-c")]), same_index=True)
    h.reply(3, "c-1", h.resp(kc))
    h.reply(2, "b-1", h.resp(kb))


# ----- histories the oracle must reject -----------------------------------------------------------


@fixture
def r_l2138_closed_after_committed(h: Hist):
    """L2138: ClosedSession after Committed."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.entry("sessionClose", {"session": 5})
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "closedSession")
    h.mark("reject", h.reply(1, "a-2", {"kind": "closedSession"}))


@fixture
def r_l2138_committed_after_closed(h: Hist):
    """L2138: Committed after ClosedSession: a key admitted under its closed session."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.entry("sessionClose", {"session": 5})
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    h.status(k, "closedSession")
    h.reply(1, "a-1", {"kind": "closedSession"})
    h.invoke("alice", 1, "a-2", "request", k, b)
    seq, _ = h.complete(k, b, ("committed", 1, []))
    h.mark("reject", seq)
    h.reply(1, "a-2", h.resp(k))


@fixture
def r_l2139_committed_after_retired(h: Hist):
    """L2139: Committed after RetiredRequest."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.entry("retirement", {"key": k})
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "committed")
    h.mark("reject", h.reply(1, "a-2", h.resp(k)))


@fixture
def r_l2139_changed_receipt(h: Hist):
    """L2139: a changed receipt."""
    h.preamble()
    k = replenish(h, 1, 1)
    b = binding("replenish:", [1])
    h.invoke("alice", 1, "a-2", "request", k, b)
    h.status(k, "committed")
    resp = h.resp(k)
    rev, outcome, effects, _, _ = h.done[kid(k)]
    resp["receipt"] = {"hex": rcpt(k, b, rev, outcome, effects, manifest=h384(b"another manifest"))}
    h.mark("reject", h.reply(1, "a-2", resp))


@fixture
def r_l2139_changed_reason(h: Hist):
    """L2139, L2154: a changed reason: the losing rejection changes after replenishment."""
    h.preamble()
    k, b = sale("carol", 7, "order-c")
    h.invoke("carol", 3, "c-1", "request", k, b)
    h.complete(k, b, ("rejected", 1, SOLD_OUT))
    h.reply(3, "c-1", h.resp(k))
    replenish(h, 1, 1)
    h.invoke("carol", 3, "c-2", "request", k, b)
    _, r = h.status(k, "rejected")
    rev = h.done[kid(k)][0]
    h.mark("reject", h.reply(3, "c-2", {"kind": "rejected", "reason": 1, "detail": CHANGED, "revision": rev,
                                         "receipt": {"hex": rcpt(k, b, rev, ("rejected", 1, CHANGED), [])}}))


@fixture
def r_l2139_wrong_disposition(h: Hist):
    """L2139: a disposition that does not match the completion."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.entry("retirement", {"key": k})
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "retiredRequest")
    h.mark("reject", h.reply(1, "a-2", {"kind": "retiredRequest", "disposition": "wasRejected"}))


@fixture
def r_l2140_closed_after_session_retired(h: Hist):
    """L2140: an authoritative response other than SessionRetired after SessionRetired."""
    h.preamble()
    k, b = sale("alice", 9, "order-x")
    h.entry("sessionClose", {"session": 9})
    h.entry("sessionCompact", {"session": 9, "disposition": "noAdmissions"})
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    h.status(k, 6)
    h.reply(1, "a-1", {"kind": "sessionRetired", "disposition": "noAdmissions"})
    h.invoke("alice", 1, "a-2", "lookup", k, b)
    h.status(k, "closedSession")
    h.mark("reject", h.reply(1, "a-2", {"kind": "closedSession"}))


@fixture
def r_l2140_no_admissions_answered(h: Hist):
    """L2140: NoAdmissions for a key of a session under which a key was admitted."""
    h.preamble()
    k1, b1 = sale("bob", 7, "order-lost")
    k2 = replenish(h, 1, 1, caller="bob", session=7, token="restock-b", conn=2)
    h.entry("retirement", {"key": k2})
    h.entry("sessionClose", {"session": 7})
    h.entry("sessionCompact", {"session": 7, "disposition": "hadAdmissions"})
    h.invoke("bob", 2, "b-2", "lookup", k1, b1)
    h.status(k1, 7)
    h.mark("reject", h.reply(2, "b-2", {"kind": "sessionRetired", "disposition": "noAdmissions"}))


@fixture
def r_l2140_no_admissions_recorded(h: Hist):
    """L2140: a compaction that records NoAdmissions for a session under which a key was admitted."""
    h.preamble()
    k2 = replenish(h, 1, 1, caller="bob", session=7, token="restock-b", conn=2)
    h.entry("retirement", {"key": k2})
    h.entry("sessionClose", {"session": 7})
    seq, _ = h.entry("sessionCompact", {"session": 7, "disposition": "noAdmissions"})
    h.mark("reject", seq)


@fixture
def r_l2140_disposition_after_none(h: Hist):
    """L2140, §1.5: a disposition once dropped is not given again (none, then a disposition)."""
    h.preamble()
    k, b = sale("alice", 9, "order-x")
    h.entry("sessionClose", {"session": 9})
    h.entry("sessionCompact", {"session": 9, "disposition": "noAdmissions"})
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    h.status(k, 5)
    h.reply(1, "a-1", {"kind": "sessionRetired", "disposition": None})
    h.invoke("alice", 1, "a-2", "lookup", k, b)
    h.status(k, 6)
    h.mark("reject", h.reply(1, "a-2", {"kind": "sessionRetired", "disposition": "noAdmissions"}))


@fixture
def r_l2142_refused_attempt_executes(h: Hist):
    """L2142: a NotAdmitted attempt that later executes."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.reply(2, "b-1", {"kind": "notAdmitted", "reason": "QueueFull"})
    seq, _ = h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.mark("reject", seq)


@fixture
def r_l2144_committed_after_retired_received(h: Hist):
    """L2144: a lookup invoked after a RetiredRequest response for the key has been received returns
    Committed(r)."""
    h.preamble()
    k = replenish(h, 1, 1)
    b = binding("replenish:", [1])
    h.invoke("alice", 1, "a-2", "lookup", k, b)
    h.status(k, "committed")
    h.entry("retirement", {"key": k})
    h.invoke("alice", 2, "a-3", "lookup", k, b)
    h.status(k, "retiredRequest")
    h.reply(2, "a-3", {"kind": "retiredRequest", "disposition": "wasCommitted"})
    h.invoke("alice", 3, "a-4", "lookup", k, b)
    h.mark("reject", h.reply(3, "a-4", h.resp(k)))
    h.reply(1, "a-2", h.resp(k))


@fixture
def r_l2146_unrecorded_after_committed(h: Hist):
    """L2146: Unrecorded from a lookup invoked after a Committed response for the key was
    received."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    _, r = h.status(k, "unrecorded")
    h.mark("reject", h.reply(1, "a-2", {"kind": "unrecorded", "revision": r}))


@fixture
def r_l2146_lookup_executes(h: Hist):
    """L2146: a status lookup that executes its request."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    seq, _ = h.complete(k, b, ("committed", 1, []))
    h.mark("reject", seq)
    h.reply(1, "a-1", h.resp(k))


@fixture
def r_l2146_mutating_unrecorded(h: Hist):
    """L2146: a mutating attempt answered Unrecorded."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.invoke("alice", 1, "a-1", "request", k, b)
    _, r = h.status(k, "unrecorded")
    h.mark("reject", h.reply(1, "a-1", {"kind": "unrecorded", "revision": r}))


@fixture
def r_l2148_every_delivery_refused(h: Hist):
    """L2148: every delivery of a key answered NotAdmitted, and the key later found recorded."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.reply(2, "b-1", {"kind": "notAdmitted", "reason": "QueueFull"})
    h.invoke("bob", 2, "b-2", "request", k, b)
    h.reply(2, "b-2", {"kind": "notAdmitted", "reason": "OutboxBacklogExceeded"})
    seq, _ = h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.mark("reject", seq)
    h.invoke("bob", 2, "b-3", "lookup", k, b)
    h.status(k, "committed")
    h.reply(2, "b-3", h.resp(k))


@fixture
def r_l2149_gone_not_spent(h: Hist):
    """L2149: ObjectGone for an OID that the prefix does not show spent at the revision named (X in
    the current term's block, never published)."""
    h.preamble()
    x = oid(100)
    k, b = sale("bob", 6, "order-x", receiver=x)
    h.invoke("bob", 2, "b-1", "request", k, b)
    seq, _ = h.complete(k, b, ("rejected", 11, [ref(x), HOME, h.revision + 1]))
    h.mark("reject", seq)
    h.reply(2, "b-1", h.resp(k))


@fixture
def r_l2149_not_yet_published_spent(h: Hist):
    """L2149: NotYetPublished for an OID that the prefix shows spent (X of an earlier term's
    block)."""
    h.preamble()
    x = oid(100)
    h.new_term()
    k, b = sale("bob", 6, "order-x", receiver=x)
    h.invoke("bob", 2, "b-1", "request", k, b)
    seq, _ = h.complete(k, b, ("rejected", 10, [ref(x), HOME, h.revision + 1]))
    h.mark("reject", seq)
    h.reply(2, "b-1", h.resp(k))


@fixture
def r_l2149_not_yet_published_published(h: Hist):
    """L2149: NotYetPublished for an OID that the prefix shows published (the stock itself)."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    seq, _ = h.complete(k, b, ("rejected", 10, [ref(ROOT), HOME, h.revision + 1]))
    h.mark("reject", seq)
    h.reply(2, "b-1", h.resp(k))


@fixture
def r_v_read_too_early(h: Hist):
    """L2450: a logged read evaluated too early: a read invoked after a sale's known completion sees
    the stock before it."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(k))
    h.invoke("dave", 5, "d-1", "query", query=COUNT)
    _, r = h.read(1)
    h.mark("reject", h.reply(5, "d-1", {"kind": "read", "result": 1, "revision": r}))


@fixture
def r_v_inherited_prefix(h: Hist):
    """L2451, L2160: validating before the inherited prefix is applied: a new leader admits a second
    sale of the last item against the stock before the inherited sale (both buyers win)."""
    h.preamble()
    replenish(h, 1, 1)
    kb, bb = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", kb, bb)
    h.complete(kb, bb, ("committed", 0, [ship("order-b")]))
    h.fault("crash")
    h.reply(2, "b-1", {"kind": "outcomeUnknown"})
    h.new_term()
    kc, bc = sale("carol", 7, "order-c")
    h.invoke("carol", 3, "c-1", "request", kc, bc)
    seq, _ = h.complete(kc, bc, ("committed", 0, [ship("order-c")]))
    h.mark("reject", seq)
    h.reply(3, "c-1", h.resp(kc))


@fixture
def r_v_transient_recorded(h: Hist):
    """L2453: a transient refusal recorded as Rejected."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    seq, _ = h.complete(k, b, ("rejected", 1, [{"sym": "QueueFull"}]))
    h.mark("reject", seq)
    h.reply(2, "b-1", h.resp(k))


@fixture
def r_v_read_without_observation(h: Hist):
    """L2454 in Phase 0a, where reads are logged only: a strict read answered from no logged
    observation."""
    h.preamble()
    replenish(h, 1, 1)
    h.invoke("dave", 5, "d-1", "query", query=COUNT)
    h.mark("reject", h.reply(5, "d-1", {"kind": "read", "result": 1, "revision": h.revision}))


@fixture
def r_v_closed_while_open(h: Hist):
    """L2466: a status lookup of an unrecorded key answered ClosedSession while the session is
    open."""
    h.preamble()
    k, b = sale("alice", 5, "order-x")
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    h.status(k, "closedSession")
    h.mark("reject", h.reply(1, "a-1", {"kind": "closedSession"}))


@fixture
def r_v_allocation_refuses_nothing(h: Hist):
    """L2468: refusing a request that allocates nothing because the home's reservation is spent."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.invoke("alice", 1, "a-1", "request", k, b)
    h.mark("reject", h.reply(1, "a-1", {"kind": "notAdmitted", "reason": "AllocationExhausted"}))


@fixture
def r_v_reread_completion(h: Hist):
    """L2471: reading the completion again after the observation has committed (a reply that reports
    RetiredRequest from an observation that found Committed)."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "committed")
    h.entry("retirement", {"key": k})
    h.mark("reject", h.reply(1, "a-2", {"kind": "retiredRequest", "disposition": "wasCommitted"}))


@fixture
def r_v_high_water_mark(h: Hist):
    """L2473: allocation resumed after a change of leader from the highest committed ID, inside the
    earlier term's block."""
    h.preamble()
    replenish(h, 2, 2)
    kb, bb = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", kb, bb)
    h.complete(kb, bb, ("committed", 1, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(kb))
    h.fault("crash")
    used = h.next_effect[1]
    h.new_term()
    kc, bc = sale("carol", 7, "order-c")
    h.invoke("carol", 3, "c-1", "request", kc, bc)
    eff = [{"ordinal": 1, "effectId": oid(used), "instruction": ship("order-c")}]
    seq, _ = h.complete(kc, bc, ("committed", 0, [ship("order-c")]), effects=eff)
    h.mark("reject", seq)
    h.reply(3, "c-1", h.resp(kc))


@fixture
def r_v_no_block_of_its_own(h: Hist):
    """§7.8: a new leader that allocates before it has committed a block of its own."""
    h.preamble()
    replenish(h, 1, 1)
    h.fault("crash")
    h.new_term(with_block=False)
    h.entry("noOp", {})
    kc, bc = sale("carol", 7, "order-c")
    h.invoke("carol", 3, "c-1", "request", kc, bc)
    eff = [{"ordinal": 1, "effectId": oid(300), "instruction": ship("order-c")}]
    seq, _ = h.complete(kc, bc, ("committed", 0, [ship("order-c")]), effects=eff)
    h.mark("reject", seq)
    h.reply(3, "c-1", h.resp(kc))


@fixture
def r_v_wrong_connection(h: Hist):
    """L2475: answering one delivery on another's connection."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.invoke("alice", 1, "a-1", "request", k, b)
    h.complete(k, b, ("committed", 1, []))
    h.mark("reject", h.reply(2, "a-1", h.resp(k)))


@fixture
def r_v_answered_from_earlier_observation(h: Hist):
    """L2477: answering an attempt from an observation evaluated before the attempt was received."""
    h.preamble()
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "lookup", k, b)
    _, r = h.status(k, "unrecorded")
    h.reply(2, "b-1", {"kind": "unrecorded", "revision": r})
    h.invoke("bob", 3, "b-2", "lookup", k, b)
    h.mark("reject", h.reply(3, "b-2", {"kind": "unrecorded", "revision": r}))


@fixture
def r_duplicate_application(h: Hist):
    """L2154: a retry reserves twice."""
    h.preamble()
    replenish(h, 2, 2)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.complete(k, b, ("committed", 1, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(k))
    h.invoke("bob", 2, "b-2", "request", k, b)
    first = h.done[kid(k)]
    seq, _ = h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.mark("reject", seq)
    h.done[kid(k)] = first
    h.reply(2, "b-2", h.resp(k))


@fixture
def r_both_buyers_win(h: Hist):
    """L2153: both buyers cannot win."""
    h.preamble()
    replenish(h, 1, 1)
    kb, bb = sale("bob", 6, "order-b")
    kc, bc = sale("carol", 7, "order-c")
    h.invoke("bob", 2, "b-1", "request", kb, bb)
    h.invoke("carol", 3, "c-1", "request", kc, bc)
    h.complete(kb, bb, ("committed", 0, [ship("order-b")]))
    seq, _ = h.complete(kc, bc, ("committed", 0, [ship("order-c")]))
    h.mark("reject", seq)
    h.reply(2, "b-1", h.resp(kb))
    h.reply(3, "c-1", h.resp(kc))


@fixture
def r_read_sees_original_stock(h: Hist):
    """L2153: a read begun after the winner's known completion cannot see the original stock."""
    h.preamble()
    replenish(h, 1, 1)
    h.invoke("dave", 5, "d-0", "query", query=COUNT)
    _, r = h.read(1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(k))
    h.invoke("dave", 6, "d-1", "query", query=COUNT)
    h.mark("reject", h.reply(6, "d-1", {"kind": "read", "result": 1, "revision": r}))
    h.reply(5, "d-0", {"kind": "read", "result": 1, "revision": r})


@fixture
def r_outbox_missing_instruction(h: Hist):
    """§7.2: each committed sale exactly one instruction in the outbox."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    seq, _ = h.complete(k, b, ("committed", 0, []))
    h.mark("reject", seq)
    h.reply(2, "b-1", h.resp(k))


@fixture
def r_rejection_enqueues(h: Hist):
    """L2157: a rejected turn that enqueued an instruction publishes none of it."""
    h.preamble()
    k, b = sale("carol", 7, "order-c")
    h.invoke("carol", 3, "c-1", "request", k, b)
    eff = [{"ordinal": 1, "effectId": h.effect_id(), "instruction": ship("order-c")}]
    seq, _ = h.complete(k, b, ("rejected", 1, SOLD_OUT), effects=eff)
    h.mark("reject", seq)
    h.reply(3, "c-1", h.resp(k))


def main():
    for name in sorted(os.listdir(HERE)):
        if name.endswith(".jsonl"):
            os.remove(os.path.join(HERE, name))
    for name, fn in FIXTURES.items():
        h = Hist()
        fn(h)
        h.write(name)
        if name.startswith("r-"):
            print(f"{name}: reject at seq {h.marks['reject']}")
        else:
            print(f"{name}: accept")


if __name__ == "__main__":
    main()
