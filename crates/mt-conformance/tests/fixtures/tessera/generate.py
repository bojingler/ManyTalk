#!/usr/bin/env python3
"""Writes the fixtures of `tests/tessera_oracle.rs` (slice tessera-checker): small histories in the
format of `tessera/docs/history-format.md`, one per case of TESSERA §7.2's oracle paragraph
(L2133-L2149) and per broken variant of L2450-L2477 that one home in Phase 0a can show, for
version 2 of the format (slice tessera-history-v2) one per check of §1.5 and §1.1.1 that it adds,
and (slice tessera-history-v2b) for the operation specification `shop-1`, the invocation `close`
and stale reads (§2.3).

A history is written in version 1 unless it holds an entry or an invocation that only version 2
knows (`V2_TYPES`, `close`), or asks for version 2: then its header is version 2's, with the
home's first reservations and the scaled intervals (`V2_PROFILE`). Retirements and compactions are written as §1.5 allows them: after
a checkpoint's cut and its verified inclusion on two voters or more, and a tick that credits
`T_retire` (60 s, scaled as Appendix A allows) and the rate bound 1.01 since the inclusion's tick.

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

# Version 2 (slice tessera-history-v2).
V2_TYPES = {"retirement", "sessionControl", "tick", "checkpointControl", "rangeReservation"}
RETIRE_MICROS = 60_000_000
V2_PROFILE = {"oids": [1, 1 << 20], "effectIds": [1, 1 << 16], "retireMicros": RETIRE_MICROS,
              "inclusionLagMicros": 12_800_000}
# A tick's span that credits T_retire after the rate bound 1.01 (§1.5 'Credited time').
RETIRE_SPAN = RETIRE_MICROS * 101 // 100 + 400_000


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


def key_digest(k: dict) -> str:
    """H(TCE(KEY)) (R0, R6), the caller identity and a String token as their UTF-8."""
    return h384(tce([10, TIMELINE, HOME, k["caller"].encode(), k["session"], k["token"].encode()])).hex()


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
        self.version = 1
        self.profile_v2 = dict(V2_PROFILE)
        self.reading = 1_000_000
        self.next_oid = 3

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

    def block(self, serials=None, effects=None):
        n = self.term
        serials = serials or [(n - 1) * 16384 + 1, n * 16384]
        effects = effects or [(n - 1) * 256 + 1, n * 256]
        self.next_effect[n] = effects[0]
        return self.entry("allocationBlock", {"term": n, "serials": serials, "effects": effects})

    # ----- version 2 ---------------------------------------------------------------------------

    def tick(self, advance: int, committed=None) -> tuple[int, int]:
        """A tick (§1.5): the committed position (by default the last entry's index), then the
        timer's reading, `advance` microseconds after the last."""
        self.reading += advance
        return self.entry("tick", {"committed": self.index if committed is None else committed,
                                   "reading": self.reading})

    def include(self, holders=(1, 2, 3)) -> tuple[int, int]:
        """A checkpoint's cut entry, then its verified inclusion (cut the index before the cut entry),
        which carries a tick."""
        seq, _ = self.entry("checkpointControl", {"control": "cut"})
        cut_index = self.index
        self.reading += 100_000
        return self.entry("checkpointControl", {"control": "inclusion", "cut": cut_index - 1,
                                                "holders": list(holders), "committed": cut_index,
                                                "reading": self.reading})

    def retirement(self, *keys, digest_only=(), disposition=None) -> tuple[int, int]:
        """A retirement naming `keys` with their completions' dispositions."""
        recs = []
        for k in keys:
            outcome = self.done[kid(k)][1]
            d = disposition or ("wasCommitted" if outcome[0] == "committed" else "wasRejected")
            rec = {"keyDigest": key_digest(k), "key": k, "disposition": d}
            if kid(k) in [kid(x) for x in digest_only]:
                del rec["key"]
            recs.append(rec)
        return self.entry("retirement", {"keys": recs})

    def retire(self, *keys, **kw) -> tuple[int, int]:
        """A retirement as §1.5 allows it: a checkpoint holding the completions, its verified
        inclusion, and T_retire credited since."""
        self.include()
        self.tick(RETIRE_SPAN)
        return self.retirement(*keys, **kw)

    def close(self, session: int) -> tuple[int, int]:
        return self.entry("sessionControl", {"control": "close", "session": session})

    def compact(self, session: int, disposition: str, wait: bool = True) -> tuple[int, int]:
        """A compaction as §1.5 allows it: after the verified inclusion of the session's close and
        T_retire credited since."""
        if wait:
            self.include()
            self.tick(RETIRE_SPAN)
        return self.entry("sessionControl", {"control": "compact", "session": session,
                                             "disposition": disposition})

    def reserve(self, kind: str, number: int, rng: list) -> tuple[int, int]:
        return self.entry("rangeReservation", {"kind": kind, "number": number, "range": rng})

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

    def entries_last(self):
        """Moves every entry after every other event, as a harness that fetches the committed log at
        the end of its run writes them, keeping each group's order; renumbers `seq` and the marks."""
        order = [e for e in self.events if e["kind"] != "entry"] + [e for e in self.events if e["kind"] == "entry"]
        renumber = {e["seq"]: i + 1 for i, e in enumerate(order)}
        for e in order:
            e["seq"] = renumber[e["seq"]]
            if "time" not in e and e["kind"] != "entry":
                e["time"] = 1000 * e["seq"]
        self.events = order
        self.marks = {name: renumber.get(seq, seq) for name, seq in self.marks.items()}

    def stale(self, conn: int, attempt: str, query: dict, minimum=None, node: int = 2) -> int:
        """A stale read (§2.3): `minimum` is (revision,) of lineage 1 in the home's timeline, or a
        full position dict, or None."""
        if isinstance(minimum, int):
            minimum = {"lineage": 1, "timeline": TIMELINE, "revision": minimum}
        return self.ev({"kind": "invoke", "caller": "reader", "connection": conn, "attempt": attempt,
                        "op": "readStale", "node": node, "query": query, "minimum": minimum})

    def close_request(self, caller: str, conn: int, attempt: str, session: int, certified: bool) -> int:
        """An invocation `close` (version 2): `caller` the requester."""
        return self.ev({"kind": "invoke", "caller": caller, "connection": conn, "attempt": attempt, "op": "close",
                        "node": 1, "session": session, "certified": certified})

    def new_oid(self) -> str:
        o = oid(self.next_oid)
        self.next_oid += 1
        return o

    def write(self, name: str):
        header = dict(self.header)
        if self.version == 2 or any(
                (e["kind"] == "entry" and e["type"] in V2_TYPES) or (e["kind"] == "invoke" and e["op"] == "close")
                for e in self.events):
            header["version"] = 2
            header["profile"] = {**header["profile"], **self.profile_v2}
        with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
            f.write(json.dumps(header, separators=(", ", ": ")) + "\n")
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
    h.retire(k2)
    h.close(7)
    h.compact(7, "hadAdmissions")
    h.invoke("bob", 2, "b-2", "lookup", k1, b1)
    h.status(k1, {"kind": "sessionRetired", "disposition": "hadAdmissions"})
    h.reply(2, "b-2", {"kind": "sessionRetired", "disposition": "hadAdmissions"})


@fixture
def a_l2136_unknown_after_statuses(h: Hist):
    """L2136: OutcomeUnknown after ClosedSession, after RetiredRequest, and after SessionRetired."""
    h.preamble()
    k1, b1 = sale("alice", 5, "order-x")
    h.close(5)
    h.invoke("alice", 1, "a-1", "lookup", k1, b1)
    h.status(k1, "closedSession")
    h.reply(1, "a-1", {"kind": "closedSession"})
    h.invoke("alice", 1, "a-2", "request", k1, b1)
    h.reply(1, "a-2", {"kind": "outcomeUnknown"})
    k2 = replenish(h, 1, 1, caller="bob", session=7, token="restock-b", conn=2)
    b2 = binding("replenish:", [1])
    h.retire(k2)
    h.invoke("bob", 2, "b-1", "lookup", k2, b2)
    h.status(k2, "retiredRequest")
    h.reply(2, "b-1", {"kind": "retiredRequest", "disposition": "wasCommitted"})
    h.invoke("bob", 2, "b-2", "request", k2, b2)
    h.reply(2, "b-2", {"kind": "outcomeUnknown"})
    h.close(7)
    h.compact(7, "hadAdmissions")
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
    h.close(9)
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    h.status(k, 3)
    h.reply(1, "a-1", {"kind": "closedSession"})
    h.compact(9, "noAdmissions")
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
    h.close(9)
    h.compact(9, "noAdmissions")
    h.invoke("alice", 1, "a-4", "request", k, b)
    h.status(k, "sessionRetired")
    h.reply(1, "a-4", {"kind": "sessionRetired", "disposition": None})
    k2 = replenish(h, 1, 1, caller="bob", session=11, token="restock-b", conn=2, reply=False)
    h.dropped(2, "restock-b")
    h.retire(k2)
    h.close(11)
    h.compact(11, "hadAdmissions")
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
    h.retire(k)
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
    h.close(5)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "closedSession")
    h.mark("reject", h.reply(1, "a-2", {"kind": "closedSession"}))


@fixture
def r_l2138_committed_after_closed(h: Hist):
    """L2138: Committed after ClosedSession: a key admitted under its closed session."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.close(5)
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
    h.retire(k)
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
    h.retire(k)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "retiredRequest")
    h.mark("reject", h.reply(1, "a-2", {"kind": "retiredRequest", "disposition": "wasRejected"}))


@fixture
def r_l2140_closed_after_session_retired(h: Hist):
    """L2140: an authoritative response other than SessionRetired after SessionRetired."""
    h.preamble()
    k, b = sale("alice", 9, "order-x")
    h.close(9)
    h.compact(9, "noAdmissions")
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
    h.retire(k2)
    h.close(7)
    h.compact(7, "hadAdmissions")
    h.invoke("bob", 2, "b-2", "lookup", k1, b1)
    h.status(k1, 7)
    h.mark("reject", h.reply(2, "b-2", {"kind": "sessionRetired", "disposition": "noAdmissions"}))


@fixture
def r_l2140_no_admissions_recorded(h: Hist):
    """L2140: a compaction that records NoAdmissions for a session under which a key was admitted."""
    h.preamble()
    k2 = replenish(h, 1, 1, caller="bob", session=7, token="restock-b", conn=2)
    h.retire(k2)
    h.close(7)
    seq, _ = h.compact(7, "noAdmissions")
    h.mark("reject", seq)


@fixture
def r_l2140_disposition_after_none(h: Hist):
    """L2140, §1.5: a disposition once dropped is not given again (none, then a disposition)."""
    h.preamble()
    k, b = sale("alice", 9, "order-x")
    h.close(9)
    h.compact(9, "noAdmissions")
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
    h.retire(k)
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
    h.retire(k)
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


# ----- version 2: retirement, sessions, the ledger, checkpoints, reservations (§1.5, §1.1.1) -------


@fixture
def a_v2_retirement_across_terms(h: Hist):
    """§1.5 'Retirement', 'Elapsed time across a change of leader', §1.4 rule 2: a committed and a
    rejected key are included in a qualifying manifest; term 1 credits half of T_retire after the
    inclusion's tick, term 2's first tick (another leader's timer, read lower) credits nothing, its
    next tick the rest; both keys retire in one retirement, one named by its digest alone. Lookups
    observe RetiredRequest with each disposition (answers 8 and 9 of the port's edition MT-1), and a
    retry under another binding is answered RetiredRequest (rule 2 before rule 3)."""
    h.preamble()
    replenish(h, 1, 1)
    kb, bb = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", kb, bb)
    h.complete(kb, bb, ("committed", 0, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(kb))
    kc, bc = sale("carol", 7, "order-c")
    h.invoke("carol", 3, "c-1", "request", kc, bc)
    h.complete(kc, bc, ("rejected", 1, SOLD_OUT))
    h.reply(3, "c-1", h.resp(kc))
    h.include()
    h.tick(RETIRE_SPAN // 2)
    h.fault("crash")
    h.new_term()
    h.reading = 2_000
    h.tick(0)
    h.tick(RETIRE_SPAN - RETIRE_SPAN // 2)
    h.retirement(kb, kc, digest_only=[kc])
    h.invoke("bob", 2, "b-2", "lookup", kb, bb)
    h.status(kb, 8)
    h.reply(2, "b-2", {"kind": "retiredRequest", "disposition": "wasCommitted"})
    h.invoke("carol", 3, "c-2", "request", kc, bc)
    h.status(kc, 9)
    h.reply(3, "c-2", {"kind": "retiredRequest", "disposition": "wasRejected"})
    other = binding("sellOneFor:", ["order-b2"])
    h.invoke("bob", 2, "b-3", "request", kb, other)
    h.status(kb, 8)
    h.reply(2, "b-3", {"kind": "retiredRequest", "disposition": "wasCommitted"})


@fixture
def a_v2_reservations(h: Hist):
    """§1.1.1: the header's first ranges hold two blocks of each kind; after two terms the home
    commits its second reservations, and a repeat of number 2 with the same range changes nothing;
    the third term's block lies in the second ranges, and a sale allocates its effect ID there."""
    h.profile_v2.update({"oids": [1, 32768], "effectIds": [1, 512]})
    h.preamble()
    replenish(h, 1, 1)
    h.fault("crash")
    h.new_term()
    h.reserve("oids", 2, [1 << 20 | 1, 1 << 21])
    h.reserve("effectIds", 2, [1 << 16 | 1, 1 << 17])
    h.reserve("oids", 2, [1 << 20 | 1, 1 << 21])
    h.fault("crash")
    h.term += 1
    h.block(serials=[1 << 20 | 1, (1 << 20) + 16384], effects=[1 << 16 | 1, (1 << 16) + 256])
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.reply(2, "b-1", h.resp(k))


@fixture
def r_v2_retired_before_retirement(h: Hist):
    """§1.4 rule 2: RetiredRequest from an observation logged before the key's retirement."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, 8)
    h.mark("reject", h.reply(1, "a-2", {"kind": "retiredRequest", "disposition": "wasCommitted"}))
    h.retire(k)


@fixture
def r_v2_retirement_records_wrong_disposition(h: Hist):
    """§1.4, §1.5: a retirement that records a committed key as WasRejected."""
    h.preamble()
    k = replenish(h, 1, 1)
    seq, _ = h.retire(k, disposition="wasRejected")
    h.mark("reject", seq)


@fixture
def r_v2_completes_after_retirement(h: Hist):
    """§1.5: a retired key is never executed as new: it completes again after its retirement."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.retire(k)
    h.invoke("alice", 1, "a-2", "request", k, binding("replenish:", [1]))
    first = h.done[kid(k)]
    seq, _ = h.complete(k, binding("replenish:", [1]), ("committed", 2, []))
    h.done[kid(k)] = first
    h.mark("reject", seq)


@fixture
def r_v2_retired_without_inclusion(h: Hist):
    """§1.5, condition 2: a retirement with no verified inclusion of the completion before it,
    however long the ledger has run."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.tick(0)
    h.tick(RETIRE_SPAN)
    seq, _ = h.retirement(k)
    h.mark("reject", seq)


@fixture
def r_v2_retired_before_t_retire(h: Hist):
    """§1.5, condition 3, 'Elapsed time across a change of leader': term 1 credits less than
    T_retire after the inclusion; term 2's first tick reads far beyond, and credits nothing, as the
    time between terms; its next tick adds too little."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.include()
    h.tick(RETIRE_SPAN // 2)
    h.fault("crash")
    h.new_term()
    h.tick(10 * RETIRE_SPAN)
    h.tick(RETIRE_SPAN // 4)
    seq, _ = h.retirement(k)
    h.mark("reject", seq)


@fixture
def r_v2_retirement_of_an_unknown_digest(h: Hist):
    """§1.5, condition 1: a retirement naming, by its digest alone, a key with no completion."""
    h.preamble()
    replenish(h, 1, 1)
    h.include()
    h.tick(RETIRE_SPAN)
    ghost = key("alice", 5, "never-ran")
    seq, _ = h.entry("retirement", {"keys": [{"keyDigest": key_digest(ghost), "disposition": "wasCommitted"}]})
    h.mark("reject", seq)


@fixture
def r_v2_compacted_before_t_retire(h: Hist):
    """§1.5, condition 4 of a compaction: T_retire has not elapsed since the verified inclusion of
    the session's close."""
    h.preamble()
    h.close(9)
    h.include()
    h.tick(RETIRE_SPAN // 3)
    seq, _ = h.compact(9, "noAdmissions", wait=False)
    h.mark("reject", seq)


@fixture
def r_v2_tick_committed_not_below(h: Hist):
    """§1.5 'Ticks': a tick whose committed position is its own index."""
    h.preamble()
    seq, _ = h.tick(1_000, committed=h.index + 1)
    h.mark("reject", seq)


@fixture
def r_v2_tick_reading_runs_back(h: Hist):
    """§1.5 'Ticks', Appendix A: one leader's ticks whose readings decrease in log order."""
    h.preamble()
    h.tick(5_000_000)
    seq, _ = h.tick(-1_000_000)
    h.mark("reject", seq)


@fixture
def r_v2_inclusion_without_cut(h: Hist):
    """§1.5: an inclusion naming a checkpoint cut with no cut entry after it."""
    h.preamble()
    replenish(h, 1, 1)
    h.reading += 100_000
    seq, _ = h.entry("checkpointControl", {"control": "inclusion", "cut": h.index, "holders": [1, 2, 3],
                                            "committed": h.index, "reading": h.reading})
    h.mark("reject", seq)


@fixture
def r_v2_inclusion_on_one_voter(h: Hist):
    """§1.5, Appendix A: an inclusion recorded on one voter's verified copy, which does not qualify."""
    h.preamble()
    replenish(h, 1, 1)
    seq, _ = h.include(holders=(2,))
    h.mark("reject", seq)


@fixture
def r_v2_block_outside_reservations(h: Hist):
    """§1.1.1: a new leader's block beyond the header's first range, with no further reservation."""
    h.profile_v2.update({"oids": [1, 16384]})
    h.version = 2
    h.preamble()
    replenish(h, 1, 1)
    h.fault("crash")
    h.term += 1
    seq, _ = h.block()
    h.mark("reject", seq)


@fixture
def r_v2_range_number_out_of_order(h: Hist):
    """§1.1.1 and the format's numbering: reservation 3 of OIDs where only the first is held."""
    h.preamble()
    seq, _ = h.reserve("oids", 3, [1 << 21 | 1, 1 << 22])
    h.mark("reject", seq)


@fixture
def r_v2_range_given_again(h: Hist):
    """§1.1.1: a held reservation named again with another range."""
    h.preamble()
    h.reserve("effectIds", 2, [1 << 16 | 1, 1 << 17])
    seq, _ = h.reserve("effectIds", 2, [1 << 17 | 1, 1 << 18])
    h.mark("reject", seq)


@fixture
def r_v2_header_t_retire_too_short(h: Hist):
    """Appendix A: T_retire scaled below 60 seconds (a finding of the header, at no event)."""
    h.profile_v2.update({"retireMicros": 1_000_000})
    h.version = 2
    h.preamble()
    h.mark("reject", 0)


# ----- slice tessera-history-v2b: shop-1, the invocation close, stale reads (§1.4, §1.5, §2.3) ----

ITEMS = oid(2)
NOT_FOUND = [{"sym": "signal"}, {"sym": "KeyNotFound"}, "key not found"]


def shop_preamble(h: Hist):
    """A home whose root is `shop-1`'s shop with no items: its installation publishes the root and
    its map of items; then the leader's block."""
    h.header["operations"] = "shop-1"
    h.header["initial"] = {"items": {}}
    h.version = 2
    h.entry("installation", {"root": ROOT, "published": [ROOT, ITEMS]})
    h.block()


def shop_request(h: Hist, caller: str, conn: int, token: str, selector: str, args: list, outcome: tuple,
                 published=None, session: int = 5) -> tuple[dict, dict, int]:
    """A request of the shop that commits or is rejected, with its reply; returns its key, binding and
    the completion's seq."""
    k, b = key(caller, session, token), binding(selector, args)
    h.invoke(caller, conn, token, "request", k, b)
    changed = [] if outcome[0] == "rejected" or selector.startswith("publish") or selector == "bytesOfSize:" \
        else [ITEMS]
    seq, _ = h.complete(k, b, outcome, published=published, changed=changed)
    h.reply(conn, token, h.resp(k))
    return k, b, seq


@fixture
def a_shop_1(h: Hist):
    """shop-1: stock of a new label (publishing an object of the map's representation, which shop-1
    leaves open) and of a held one; a shipment with its instruction and ordinal; a shipment of more
    than is held and one of an absent label (its detail not fixed), both rejected; a new object
    published under a fresh OID of the leader's block and answered as a live reference; a price list
    of two objects; zero bytes; AllocationExhausted for work that allocates; a read of a count, a
    query of an absent label that fails (its NoOp), and a retry answered from a status observation."""
    shop_preamble(h)
    shop_request(h, "alice", 1, "w-1", "stock:count:", ["widget", 3], ("committed", 3, []), published=[h.new_oid()])
    shop_request(h, "alice", 1, "w-2", "stock:count:", ["widget", 2], ("committed", 5, []))
    k, b, _ = shop_request(h, "alice", 1, "s-1", "ship:of:", [2, "widget"],
                           ("committed", 1, [[{"sym": "ship"}, "widget", 2]]))
    shop_request(h, "alice", 1, "s-2", "ship:of:", [9, "widget"],
                 ("rejected", 1, [{"sym": "signal"}, {"sym": "Error"}, "not enough widget"]))
    shop_request(h, "alice", 1, "s-3", "ship:of:", [1, "gadget"], ("rejected", 1, NOT_FOUND))
    item = h.new_oid()
    shop_request(h, "bob", 2, "p-1", "publishNew:count:", ["item-1", 1], ("committed", ref(item), []),
                 published=[item])
    shop_request(h, "bob", 2, "p-2", "publishPriceList:of:", [2, 100], ("committed", 2, []),
                 published=[h.new_oid(), h.new_oid()])
    shop_request(h, "bob", 2, "z-1", "bytesOfSize:", [4], ("committed", {"hex": "00000000"}, []))
    kx, bx = key("bob", 5, "p-3"), binding("publishNew:count:", ["item-2", 1])
    h.invoke("bob", 2, "p-3", "request", kx, bx)
    h.reply(2, "p-3", {"kind": "notAdmitted", "reason": "AllocationExhausted"})
    count_of = {"receiver": ROOT, "selector": "countOf:", "args": ["widget"]}
    h.invoke("carol", 3, "q-1", "query", query=count_of)
    _, r = h.read(3, query=count_of)
    h.reply(3, "q-1", {"kind": "read", "result": 3, "revision": r})
    h.invoke("carol", 3, "q-2", "query", query={"receiver": ROOT, "selector": "countOf:", "args": ["gadget"]})
    h.entry("noOp", {})
    h.reply(3, "q-2", {"kind": "queryFailed", "reason": 1, "detail": NOT_FOUND})
    h.invoke("alice", 4, "s-1b", "request", k, b)
    h.status(k, 1)
    h.reply(4, "s-1b", h.resp(k))


@fixture
def r_shop_1_stock_result_off(h: Hist):
    """shop-1: stock of a held label answering a count other than the label's count afterwards."""
    shop_preamble(h)
    shop_request(h, "alice", 1, "w-1", "stock:count:", ["widget", 3], ("committed", 3, []), published=[h.new_oid()])
    _, _, seq = shop_request(h, "alice", 1, "w-2", "stock:count:", ["widget", 2], ("committed", 4, []))
    h.mark("reject", seq)


@fixture
def r_shop_1_ships_more_than_held(h: Hist):
    """shop-1: a shipment of more than the label holds committed, where it is rejected (not enough)."""
    shop_preamble(h)
    shop_request(h, "alice", 1, "w-1", "stock:count:", ["widget", 3], ("committed", 3, []), published=[h.new_oid()])
    _, _, seq = shop_request(h, "alice", 1, "s-1", "ship:of:", [5, "widget"],
                             ("committed", 1, [[{"sym": "ship"}, "widget", 5]]))
    h.mark("reject", seq)


@fixture
def r_shop_1_reference_outside_reservations(h: Hist):
    """shop-1, §1.1.1: a new object answered as a reference to an OID outside the home's reservations
    held when its transition commits."""
    shop_preamble(h)
    stray = oid((1 << 20) + 7)
    _, _, seq = shop_request(h, "bob", 2, "p-1", "publishNew:count:", ["item-1", 1], ("committed", ref(stray), []),
                             published=[stray])
    h.mark("reject", seq)


def closing_preamble(h: Hist) -> tuple[dict, dict]:
    """bob's session 6 recorded at the home by a replenishment (its session record names bob)."""
    h.preamble()
    k = replenish(h, 1, 1, caller="bob", session=6, token="restock-b", conn=2)
    return k, binding("replenish:", [1])


@fixture
def a_v2_close(h: Hist):
    """§1.4 'A caller's close', §1.5 'Closing a session': bob closes his recorded session; a gap
    token of it answers ClosedSession and the completed key its receipt; bob's second close finds it
    closed and commits nothing; the authority's certified close of a session the home never saw; and
    a close the home cannot verify, refused with SessionUnverified."""
    kb, bb = closing_preamble(h)
    h.close_request("bob", 3, "c-1", 6, False)
    h.close(6)
    h.reply(3, "c-1", {"kind": "closed"})
    gap, gb = sale("bob", 6, "order-gap")
    h.invoke("bob", 2, "b-2", "lookup", gap, gb)
    h.status(gap, 3)
    h.reply(2, "b-2", {"kind": "closedSession"})
    h.invoke("bob", 2, "b-3", "lookup", kb, bb)
    h.status(kb, 1)
    h.reply(2, "b-3", h.resp(kb))
    h.close_request("bob", 3, "c-2", 6, False)
    h.reply(3, "c-2", {"kind": "closed"})
    h.close_request("authority", 4, "c-3", 9, True)
    h.close(9)
    h.reply(4, "c-3", {"kind": "closed"})
    h.close_request("yves", 5, "c-4", 11, False)
    h.reply(5, "c-4", {"kind": "notAdmitted", "reason": "SessionUnverified"})


@fixture
def r_v2_completes_after_closed_received(h: Hist):
    """§1.5 'Closing a session', §0.1: a request of bob's session invoked after its close was
    answered closed runs, at a revision before the close (the log written at the run's end)."""
    closing_preamble(h)
    h.close_request("bob", 3, "c-1", 6, False)
    h.reply(3, "c-1", {"kind": "closed"})
    k, b = sale("bob", 6, "order-late")
    h.invoke("bob", 2, "b-2", "request", k, b)
    seq, _ = h.complete(k, b, ("committed", 0, [ship("order-late")]))
    h.mark("reject", seq)
    h.reply(2, "b-2", h.resp(k))
    h.close(6)
    h.entries_last()


@fixture
def r_v2_close_by_another_caller(h: Hist):
    """§1.4 'A caller's close', §1.5 'Evidence for closing a session at a home': carol's close of
    bob's recorded session, without the authority's certification, answered closed."""
    closing_preamble(h)
    h.close_request("carol", 3, "c-1", 6, False)
    h.close(6)
    h.mark("reject", h.reply(3, "c-1", {"kind": "closed"}))


@fixture
def r_v2_closed_without_close(h: Hist):
    """§1.5: closed for a session that no close in the committed log closes."""
    closing_preamble(h)
    h.close_request("authority", 3, "c-1", 6, True)
    h.mark("reject", h.reply(3, "c-1", {"kind": "closed"}))


def stale_preamble(h: Hist) -> tuple[int, int]:
    """Two replenishments: count 1 at the first's revision, 3 at the second's."""
    h.preamble()
    replenish(h, 1, 1)
    r1 = h.revision
    replenish(h, 2, 3, token="restock-2")
    return r1, h.revision


def stale_reply(h: Hist, conn: int, attempt: str, result, revision: int, lineage: int = 1) -> int:
    return h.reply(conn, attempt, {"kind": "stale", "result": result, "revision": revision, "timeline": TIMELINE,
                                   "lineage": lineage})


@fixture
def a_stale_reads(h: Hist):
    """§2.3 'Stale reads': without a minimum, a lagging replica answers an older state than the
    caller's own write; with the write's revision as minimum, NoCachedValue, then the state that
    holds it; a read whose query would store, MutationRequiresRequest; one refused under load."""
    r1, r2 = stale_preamble(h)
    h.stale(5, "r-1", COUNT)
    stale_reply(h, 5, "r-1", 1, r1)
    h.stale(5, "r-2", COUNT, minimum=r2)
    h.reply(5, "r-2", {"kind": "noCachedValue"})
    h.stale(5, "r-3", COUNT, minimum=r2, node=1)
    stale_reply(h, 5, "r-3", 3, r2)
    h.stale(5, "r-4", {"receiver": ROOT, "selector": "replenish:", "args": [1]})
    h.reply(5, "r-4", {"kind": "mutationRequiresRequest"})
    h.stale(5, "r-5", COUNT, minimum={"lineage": 2, "timeline": TIMELINE, "revision": r1})
    h.reply(5, "r-5", {"kind": "noCachedValue"})
    h.stale(5, "r-6", COUNT)
    h.reply(5, "r-6", {"kind": "unavailable"})


@fixture
def r_stale_read_wrong_state(h: Hist):
    """§2.3: a stale read answering a count its revision does not have (the later state at the
    earlier revision)."""
    r1, _ = stale_preamble(h)
    h.stale(5, "r-1", COUNT)
    h.mark("reject", stale_reply(h, 5, "r-1", 3, r1))


@fixture
def r_stale_read_below_minimum(h: Hist):
    """§2.3 'A minimum position': a stale read answered at a revision below its minimum."""
    r1, r2 = stale_preamble(h)
    h.stale(5, "r-1", COUNT, minimum=r2)
    h.mark("reject", stale_reply(h, 5, "r-1", 1, r1))


@fixture
def r_stale_read_that_stores(h: Hist):
    """§2.3: a stale read of a query that would store, answered with the state after storing."""
    _, r2 = stale_preamble(h)
    h.stale(5, "r-1", {"receiver": ROOT, "selector": "replenish:", "args": [1]})
    h.mark("reject", stale_reply(h, 5, "r-1", 4, r2))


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
