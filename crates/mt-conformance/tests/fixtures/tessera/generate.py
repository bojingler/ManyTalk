#!/usr/bin/env python3
"""Writes the fixtures of `tests/tessera_oracle.rs` (slice tessera-checker): small histories in the
format of `tessera/docs/history-format.md`, one per case of TESSERA §7.2's oracle paragraph
(L2146-L2162) and per broken variant of L2466-L2493 that one home in Phase 0a can show, for
version 2 of the format (slice tessera-history-v2) one per check of §1.5 and §1.1.1 that it adds,
and (slice tessera-history-v2b) for the operation specification `shop-1`, the invocation `close`
and stale reads (§2.3); and (slice tessera-checker-v3) histories of version 3, several homes in one
group (§1.1.2), written by `Group`, each home with its own revision, keys, receipts and blocks; and
(TM5's slice 5e1) version 3's observations of publication (§2.3 'Observations of publication'),
and (TM5's slice 5e2) the rejections NotYetPublished and ObjectGone at one home that name another
home and the revision of an observation of publication there (§1.2 rule 5); and the later versions'
fixtures (`*-v4-*` to `*-v13-*`), each section below naming its slice, version 7's (slice
tessera-checker-v7) the closure of a certified range of sessions (§1.5), version 8's (slice
tessera-checker-v8) the compaction of a run of sessions to a retired range (§1.5), version
9's (slice tessera-checker-v9) the outbox lifecycle against the test journal and recipient
(§6.4.1, §6.4.2, §6.4.5), version 10's (slice tessera-checker-v10) two effects in one request,
version 11's (slice tessera-checker-v11) a journal that does not know an item (§6.4.1 L1631),
version 12's (slice tessera-checker-v12) the attempt a call to the recipient was sent under and
when (§6.4.2 L1649, L1651), and three more requests of shop-2; and version 13's (TM9, `World` and
`Lineage`) groups of several recovery lineages, one restored from a backup of another (§6.4.3,
§6.4.4).

A history is written in version 1 unless it holds an entry or an invocation that only version 2
knows (`V2_TYPES`, `close`), or asks for version 2: then its header is version 2's, with the
home's first reservations and the scaled intervals (`V2_PROFILE`). Retirements and compactions are written as §1.5 allows them: after
a checkpoint's cut and its verified inclusion on two voters or more, and a tick that credits
`T_retire` (60 s, scaled as Appendix A allows) and the rate bound 1.01 since the inclusion's tick.

A fixture's file name says what the oracle must do with it: `a-*` accept, `r-*` reject; the reader
refuses an `m-*` history, naming its line. Receipts are
edition 18's `RCPT` (R7) in `TCE-1` (R1), which is why the fixtures are generated and not written by
hand. Run from anywhere: `python3 -B crates/mt-conformance/tests/fixtures/tessera/generate.py`. It
rewrites every fixture and prints, for each rejected one, the `seq` of the event the oracle must name
(the table of `tessera_oracle.rs`). Standard library only.
"""

from __future__ import annotations

import copy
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
    """§7.2 L2142, L2166-L2167: two buyers race for the last item, a concurrent same-key retry, a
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
    """L2148: Committed(r); the leader is isolated and a retry returns OutcomeUnknown; the queue is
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
    """L2150: OutcomeUnknown for an attempt whose entry was excluded, Unrecorded from a later
    lookup, then Committed from a later attempt."""
    excluded_then(h, True)


@fixture
def a_l2137_excluded_then_rejected(h: Hist):
    """L2150, with the later attempt recorded as Rejected."""
    excluded_then(h, False)


@fixture
def a_l2137_had_admissions_of_another_key(h: Hist):
    """L2150: a later SessionRetired with HadAdmissions, where another key of the session ran, does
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
    """L2149: OutcomeUnknown after ClosedSession, after RetiredRequest, and after SessionRetired."""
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
    """L2154, the first history: a lookup observes ClosedSession before the session is compacted,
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
    """L2154, the second history: every attempt and lookup of the key is answered NotAdmitted or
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
    """L2156: two lookups overlap; the first observes Committed(r) and its reply is delayed; the key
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
    """L2158: a lookup returns Unrecorded at r (twice, the second at a revision no lower); the key's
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
    """L2161: NotAdmitted for one delivery of a key and Committed for another with another attempt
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
    """L2161, L2208: one envelope with one attempt ID on two connections; the first delivery is shed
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
    """L2162, L2281 at the home's own OIDs: an evaluation took and burned X (its attempt ends
    NotAdmitted); a send to X is NotYetPublished before the change of leader, and ObjectGone after,
    as is a send to an OID of the old term's block never given out."""
    two_runs(h, True)


@fixture
def a_l2149_two_runs_not_burned(h: Hist):
    """L2162: the same committed prefix with no evaluation taking X: the same answers."""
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
    """L2151: ClosedSession after Committed."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.close(5)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "closedSession")
    h.mark("reject", h.reply(1, "a-2", {"kind": "closedSession"}))


@fixture
def r_l2138_committed_after_closed(h: Hist):
    """L2151: Committed after ClosedSession: a key admitted under its closed session."""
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
    """L2152: Committed after RetiredRequest."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.retire(k)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "committed")
    h.mark("reject", h.reply(1, "a-2", h.resp(k)))


@fixture
def r_l2139_changed_receipt(h: Hist):
    """L2152: a changed receipt."""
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
    """L2152, L2167: a changed reason: the losing rejection changes after replenishment."""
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
    """L2152: a disposition that does not match the completion."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.retire(k)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "retiredRequest")
    h.mark("reject", h.reply(1, "a-2", {"kind": "retiredRequest", "disposition": "wasRejected"}))


@fixture
def r_l2140_closed_after_session_retired(h: Hist):
    """L2153: an authoritative response other than SessionRetired after SessionRetired."""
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
    """L2153: NoAdmissions for a key of a session under which a key was admitted."""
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
    """L2153: a compaction that records NoAdmissions for a session under which a key was admitted."""
    h.preamble()
    k2 = replenish(h, 1, 1, caller="bob", session=7, token="restock-b", conn=2)
    h.retire(k2)
    h.close(7)
    seq, _ = h.compact(7, "noAdmissions")
    h.mark("reject", seq)


@fixture
def r_l2140_disposition_after_none(h: Hist):
    """L2153, §1.5: a disposition once dropped is not given again (none, then a disposition)."""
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
    """L2155: a NotAdmitted attempt that later executes."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    h.reply(2, "b-1", {"kind": "notAdmitted", "reason": "QueueFull"})
    seq, _ = h.complete(k, b, ("committed", 0, [ship("order-b")]))
    h.mark("reject", seq)


@fixture
def r_l2144_committed_after_retired_received(h: Hist):
    """L2157: a lookup invoked after a RetiredRequest response for the key has been received returns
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
    """L2159: Unrecorded from a lookup invoked after a Committed response for the key was
    received."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    _, r = h.status(k, "unrecorded")
    h.mark("reject", h.reply(1, "a-2", {"kind": "unrecorded", "revision": r}))


@fixture
def r_l2146_lookup_executes(h: Hist):
    """L2159: a status lookup that executes its request."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    seq, _ = h.complete(k, b, ("committed", 1, []))
    h.mark("reject", seq)
    h.reply(1, "a-1", h.resp(k))


@fixture
def r_l2146_mutating_unrecorded(h: Hist):
    """L2159: a mutating attempt answered Unrecorded."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.invoke("alice", 1, "a-1", "request", k, b)
    _, r = h.status(k, "unrecorded")
    h.mark("reject", h.reply(1, "a-1", {"kind": "unrecorded", "revision": r}))


@fixture
def r_l2148_every_delivery_refused(h: Hist):
    """L2161: every delivery of a key answered NotAdmitted, and the key later found recorded."""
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
    """L2162: ObjectGone for an OID that the prefix does not show spent at the revision named (X in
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
    """L2162: NotYetPublished for an OID that the prefix shows spent (X of an earlier term's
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
    """L2162: NotYetPublished for an OID that the prefix shows published (the stock itself)."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    seq, _ = h.complete(k, b, ("rejected", 10, [ref(ROOT), HOME, h.revision + 1]))
    h.mark("reject", seq)
    h.reply(2, "b-1", h.resp(k))


@fixture
def r_v_read_too_early(h: Hist):
    """L2466: a logged read evaluated too early: a read invoked after a sale's known completion sees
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
    """L2467, L2173: validating before the inherited prefix is applied: a new leader admits a second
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
    """L2469: a transient refusal recorded as Rejected."""
    h.preamble()
    replenish(h, 1, 1)
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "request", k, b)
    seq, _ = h.complete(k, b, ("rejected", 1, [{"sym": "QueueFull"}]))
    h.mark("reject", seq)
    h.reply(2, "b-1", h.resp(k))


@fixture
def r_v_read_without_observation(h: Hist):
    """L2470 in Phase 0a, where reads are logged only: a strict read answered from no logged
    observation."""
    h.preamble()
    replenish(h, 1, 1)
    h.invoke("dave", 5, "d-1", "query", query=COUNT)
    h.mark("reject", h.reply(5, "d-1", {"kind": "read", "result": 1, "revision": h.revision}))


@fixture
def r_v_closed_while_open(h: Hist):
    """L2482: a status lookup of an unrecorded key answered ClosedSession while the session is
    open."""
    h.preamble()
    k, b = sale("alice", 5, "order-x")
    h.invoke("alice", 1, "a-1", "lookup", k, b)
    h.status(k, "closedSession")
    h.mark("reject", h.reply(1, "a-1", {"kind": "closedSession"}))


@fixture
def r_v_allocation_refuses_nothing(h: Hist):
    """L2484: refusing a request that allocates nothing because the home's reservation is spent."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.invoke("alice", 1, "a-1", "request", k, b)
    h.mark("reject", h.reply(1, "a-1", {"kind": "notAdmitted", "reason": "AllocationExhausted"}))


@fixture
def r_v_reread_completion(h: Hist):
    """L2487: reading the completion again after the observation has committed (a reply that reports
    RetiredRequest from an observation that found Committed)."""
    h.preamble()
    k = replenish(h, 1, 1)
    h.invoke("alice", 1, "a-2", "lookup", k, binding("replenish:", [1]))
    h.status(k, "committed")
    h.retire(k)
    h.mark("reject", h.reply(1, "a-2", {"kind": "retiredRequest", "disposition": "wasCommitted"}))


@fixture
def r_v_high_water_mark(h: Hist):
    """L2489: allocation resumed after a change of leader from the highest committed ID, inside the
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
    """L2491: answering one delivery on another's connection."""
    h.preamble()
    k, b = key("alice", 5, "restock-1"), binding("replenish:", [1])
    h.invoke("alice", 1, "a-1", "request", k, b)
    h.complete(k, b, ("committed", 1, []))
    h.mark("reject", h.reply(2, "a-1", h.resp(k)))


@fixture
def r_v_answered_from_earlier_observation(h: Hist):
    """L2493: answering an attempt from an observation evaluated before the attempt was received."""
    h.preamble()
    k, b = sale("bob", 6, "order-b")
    h.invoke("bob", 2, "b-1", "lookup", k, b)
    _, r = h.status(k, "unrecorded")
    h.reply(2, "b-1", {"kind": "unrecorded", "revision": r})
    h.invoke("bob", 3, "b-2", "lookup", k, b)
    h.mark("reject", h.reply(3, "b-2", {"kind": "unrecorded", "revision": r}))


@fixture
def r_duplicate_application(h: Hist):
    """L2167: a retry reserves twice."""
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
    """L2166: both buyers cannot win."""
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
    """L2166: a read begun after the winner's known completion cannot see the original stock."""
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
    """L2170: a rejected turn that enqueued an instruction publishes none of it."""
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


def shop_2_preamble(h: Hist):
    """A home alone in its group that runs shop-2 (the format: from version 2), its installation
    publishing the root and its map of items, then the leader's block."""
    shop_preamble(h)
    h.header["operations"] = "shop-2"


def shop_2_query(h: Hist, attempt: str, selector: str, args: list, result=None) -> int:
    """A strict query of the shop, read at its observation, or (`result` None) stopping with
    mutationRequiresRequest at a NoOp; returns the reply's seq."""
    q = {"receiver": ROOT, "selector": selector, "args": args}
    h.invoke("dave", 5, attempt, "query", query=q)
    if result is None:
        h.entry("noOp", {})
        return h.reply(5, attempt, {"kind": "mutationRequiresRequest"})
    _, r = h.read(result, q)
    return h.reply(5, attempt, {"kind": "read", "result": result, "revision": r})


@fixture
def a_v2_shop_2(h: Hist):
    """shop-2 in version 2 (the format: a home alone in its group may run it): a catalogue
    published and read at the home itself, without declarations (its label sum, its first entry);
    a holder of it; widgets stocked; the reads of what is kept as requests and as queries (the
    catalogue's label sum and the count of widgets, the holder's sum, flags); a kept new shelf
    relabelled by relabelKept as a request (its result left open), and as a query
    mutationRequiresRequest."""
    shop_2_preamble(h)
    cat = [h.new_oid() for _ in range(5)]
    shop_request(h, "carol", 1, "cat-1", "publishCatalogue:of:", [2, 1],
                 ("committed", ref(cat[0]), []), published=cat)
    holder = h.new_oid()
    shop_request(h, "carol", 1, "hold-1", "publishShelfHolding:", [ref(cat[0])],
                 ("committed", ref(holder), []), published=[holder])
    shop_request(h, "carol", 1, "w-1", "stock:count:", ["widget", 3], ("committed", 3, []),
                 published=[h.new_oid()])
    shop_request(h, "carol", 1, "sum-1", "sumOfLabelsIn:", [ref(cat[0])], ("committed", 3, []))
    shop_request(h, "carol", 1, "first-1", "firstOf:", [ref(cat[0])],
                 ("committed", ref(cat[1]), []))
    shop_request(h, "carol", 1, "keep-1", "keep:", [ref(cat[0])], ("committed", True, []))
    shop_request(h, "carol", 1, "kla-1", "keptLabelsAnd:", ["widget"], ("committed", [3, 3], []))
    shop_2_query(h, "q-1", "keptLabelsAnd:", ["widget"], [3, 3])
    shop_request(h, "carol", 1, "keep-2", "keep:", [ref(holder)], ("committed", True, []))
    shop_request(h, "carol", 1, "sok-1", "sumOfKept", [], ("committed", 3, []))
    shop_request(h, "carol", 1, "kim-1", "isKeptImmutable", [], ("committed", True, []))
    shop_request(h, "carol", 1, "new-1", "keepNewShelf", [], ("committed", True, []))
    shop_request(h, "carol", 1, "lok-1", "labelOfKept", [], ("committed", "kept", []))
    shop_request(h, "carol", 1, "rel-1", "relabelKept", [], ("committed", "relabelled", []))
    shop_request(h, "carol", 1, "lok-2", "labelOfKept", [], ("committed", "relabelled", []))
    shop_request(h, "carol", 1, "kim-2", "isKeptImmutable", [], ("committed", False, []))
    shop_2_query(h, "q-2", "relabelKept", [])
    shop_2_query(h, "q-3", "labelOfKept", [], "relabelled")


@fixture
def r_v2_shop_2_label_after_relabel(h: Hist):
    """shop-2 in version 2: the kept new shelf relabelled by relabelKept, then labelOfKept
    recorded with its old label."""
    shop_2_preamble(h)
    shop_request(h, "carol", 1, "new-1", "keepNewShelf", [], ("committed", True, []))
    shop_request(h, "carol", 1, "rel-1", "relabelKept", [], ("committed", True, []))
    _, _, seq = shop_request(h, "carol", 1, "lok-1", "labelOfKept", [], ("committed", "kept", []))
    h.mark("reject", seq)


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


# ----- slice tessera-checker-v3: version 3, several homes in one group (TESSERA §1.1.2) ---------

V3_PROFILE = {
    "blockSerials": 16384,
    "blockEffects": 256,
    "reserveSerials": 1 << 20,
    "reserveEffects": 1 << 16,
    "retireMicros": RETIRE_MICROS,
    "inclusionLagMicros": 12_800_000,
}


def oid_at(home: int, serial: int) -> str:
    """An OID of `home`: the home's ID in the high 64 bits, the serial in the low 64 (the format's
    'Several homes'). The format gives each home's reserved ranges as serials of the home, so they
    hold the OIDs that name it; an OID whose serial lies in none of them is of no home (TESSERA
    v1.6 §1.1.2, §1.2 rule 5 'An OID that no home holds')."""
    return f"{home:016x}{serial:016x}"


def declared_tce(declared: list) -> list:
    """R6's declared dependencies: [kind, reference], kind 1 a read and 2 a test, the reference [7,
    timeline, oid] or, for a read of a version, [8, timeline, oid, revision]."""
    out = []
    for d in declared:
        ref = [7, d["timeline"], bytes.fromhex(d["ref"])]
        if "revision" in d:
            ref = [8, d["timeline"], bytes.fromhex(d["ref"]), d["revision"]]
        out.append([1 if d["mode"] == "read" else 2, ref])
    return out


def bind3_tce(b: dict) -> bytes:
    return tce(
        [
            11,
            [7, TIMELINE, bytes.fromhex(b["receiver"])],
            [1, b["selector"].encode()],
            [r2(a) for a in b["args"]],
            [],
            declared_tce(b["declared"]),
        ]
    )


def query3_digest(q: dict) -> str:
    """H(TCE(QUERY)), R8's subject of a read observation."""
    return h384(
        tce(
            [
                12,
                [7, TIMELINE, bytes.fromhex(q["receiver"])],
                [1, q["selector"].encode()],
                [r2(a) for a in q["args"]],
                declared_tce(q["declared"]),
            ]
        )
    ).hex()


def key3_tce(home: int, k: dict) -> list:
    """R6's KEY at `home`: the same caller, session and token at two homes are two keys."""
    return [10, TIMELINE, home, k["caller"].encode(), k["session"], k["token"].encode()]


def rcpt3(home: int, k: dict, b: dict, revision: int, outcome: tuple, effects: list) -> str:
    if outcome[0] == "committed":
        out = [20, 1, 1, r2(outcome[1])]
    else:
        out = [21, outcome[1], detail_tce(outcome[1], outcome[2])]
    effs = [[e["ordinal"], bytes.fromhex(e["effectId"])] for e in effects]
    return tce([22, key3_tce(home, k), h384(bind3_tce(b)), revision, MANIFEST, out, effs]).hex()


def binding3(selector: str, args: list, receiver: str, declared=None) -> dict:
    return {"receiver": receiver, "selector": selector, "args": args, "declared": declared or []}


class Home:
    """One home of a group: its specification and starting state, and its own revision, effect IDs,
    OIDs and completed keys."""

    def __init__(self, home: int, operations: str, initial, group=None):
        self.home = home
        self.group = group
        self.operations = operations
        self.initial = (
            initial
            if initial is not None
            else ({"count": 0} if operations == "stock-1" else {"items": {}})
        )
        self.revision = 0
        self.next_effect = {}
        self.next_oid = 3
        self.done = {}
        self.root = oid_at(home, 1)
        self.items = oid_at(home, 2)

    def spec(self) -> dict:
        return {
            "home": self.home,
            "operations": self.operations,
            "initial": self.initial,
            "oids": [1, 1 << 20],
            "effectIds": [1, 1 << 16],
        }

    def count(self) -> dict:
        return {"receiver": self.root, "selector": "count", "args": [], "declared": []}


class Group:
    """A version 3 history being written: the group's log (one index sequence and term) and its
    homes, each with its own revision (the format: an entry of a home advances that home's
    revision by one, and leaves the others'). With homes of groups (slice 5j), a version 4
    history: each group's log has its own index sequence and term, and each entry names its
    group. With `version` 5 (TM5's slice 5q), version 4's layout whatever the shape (a home
    opened without a group is of group 1), each completion's `dependencies` and the entry type
    `publicationObservation`. With `version` 6 (slice tessera-checker-gaps), version 5's and the
    identity authority's further reservations (number 2 onward) as `reservation` events, a home's
    first staying the header's. With `version` 7 (slice tessera-checker-v7), version 6's and the
    `sessionControl` record `closeRange`, the closure of a certified range of sessions. With
    `version` 8 (slice tessera-checker-v8), version 7's and the `sessionControl` record
    `compactRange`, the compaction of a run of sessions to a retired range. With `version` 9
    (slice tessera-checker-v9), version 8's, the profile's `dispatch` (and `recipient`), the
    entry `outboxControl` and the events `journal` and `recipient`; versions 10 and 11 (slices
    tessera-checker-v10 and tessera-checker-v11) add no field of their own here, only what
    `stock-1` and the journal's calls hold."""

    def __init__(self, version=None):
        self.version = version
        # Version 5: each published OID's home, and each object's version number (the fixtures'
        # stand-in for C(TCE(OBJ)), which no history here encodes).
        self.pub_of: dict[str, int] = {}
        self.versions: dict[str, int] = {}
        self.homes: dict[int, Home] = {}
        self.events: list[dict] = []
        self.index = 0
        self.term = 1
        self.gindex: dict[int, int] = {}
        self.gterm: dict[int, int] = {}
        self.marks = {}
        self.reading = 1_000_000
        self.shared_revision = None
        # A change to the written header (a defect of a malformed history).
        self.edit = None
        # Version 6: the further ranges the identity authority reserved, by (home, what), in
        # order (number 2 onward; the first is the header's).
        self.reserved: dict[tuple[int, str], list] = {}
        # Version 9: the profile's dispatch and recipient, and the last completion's effects.
        self.dispatch = "nonProduction"
        self.recipient = "idempotent"
        self.last_effects: list[dict] = []

    def at_least(self, version: int) -> bool:
        return self.version is not None and self.version >= version

    def home(self, n: int, operations: str = "stock-1", initial=None, group=None) -> Home:
        if self.at_least(5) and group is None:
            group = 1
        self.homes[n] = Home(n, operations, initial, group)
        return self.homes[n]

    def reserve(self, home: int, what: str, rng: list, number=None) -> int:
        """Version 6: the identity authority reserves a further range `rng` (serials of the
        home's key) to `home`, its number the next of the home's of that kind after the header's
        first (2, 3, ...) unless `number` says otherwise (a defect); returns the event's seq."""
        held = self.reserved.setdefault((home, what), [])
        held.append(rng)
        return self.ev(
            {
                "kind": "reservation",
                "home": home,
                "what": what,
                "number": len(held) + 1 if number is None else number,
                "range": rng,
            }
        )

    def version_of(self, x: str) -> str:
        """Version 5: the hex of the 16 bytes that stand for C(TCE(OBJ)) of `x`'s version now:
        distinct for each change of the object, the same until it changes."""
        n = self.versions.get(x, 0)
        return h384(f"{x} version {n}".encode())[:16].hex()

    def dependency(self, x: str) -> dict:
        return {"oid": x, "version": self.version_of(x)}

    def group_of(self, home: int):
        h = self.homes.get(home)
        return None if h is None else h.group

    def term_of(self, home: int) -> int:
        grp = self.group_of(home)
        return self.term if grp is None else self.gterm.setdefault(grp, 1)

    def index_of(self, home: int) -> int:
        grp = self.group_of(home)
        return self.index if grp is None else self.gindex.get(grp, 0)

    def ev(self, d: dict) -> int:
        seq = len(self.events) + 1
        timed = {} if d["kind"] == "entry" else {"time": 1000 * seq}
        self.events.append({"seq": seq, **timed, **d})
        return seq

    def mark(self, name: str, seq: int) -> int:
        self.marks[name] = seq
        return seq

    def invoke(
        self, home: int, caller: str, conn: int, attempt: str, op: str, k=None, b=None, query=None
    ) -> int:
        d = {
            "kind": "invoke",
            "caller": caller,
            "connection": conn,
            "attempt": attempt,
            "op": op,
            "node": 1,
            "home": home,
        }
        if op == "query":
            d["query"] = query
        else:
            d["key"] = k
            d["binding"] = b
        return self.ev(d)

    def reply(self, conn: int, attempt: str, response: dict) -> int:
        return self.ev(
            {"kind": "reply", "connection": conn, "attempt": attempt, "response": response}
        )

    def entry(
        self, home: int, type_: str, record: dict, revision=None, group=None
    ) -> tuple[int, int]:
        """An entry of `home` at the next index of its group's log (or of `group`'s, a defect):
        its revision the home's next, or across homes where `shared_revision` counts them (a
        defect), or `revision` for a home the header does not list."""
        if revision is None:
            if self.shared_revision is not None:
                self.shared_revision += 1
                revision = self.shared_revision
            else:
                self.homes[home].revision += 1
                revision = self.homes[home].revision
        grp = self.group_of(home) if group is None else group
        if grp is None:
            self.index += 1
            index, term, named = self.index, self.term, {}
        else:
            self.gindex[grp] = self.gindex.get(grp, 0) + 1
            index, term, named = self.gindex[grp], self.gterm.setdefault(grp, 1), {"group": grp}
        seq = self.ev(
            {
                "kind": "entry",
                "index": index,
                "term": term,
                **named,
                "home": home,
                "type": type_,
                "revision": revision,
                "record": record,
            }
        )
        return seq, revision

    def block(self, home: int) -> tuple[int, int]:
        n = self.term_of(home)
        effects = [(n - 1) * 256 + 1, n * 256]
        self.homes[home].next_effect[n] = effects[0]
        return self.entry(
            home,
            "allocationBlock",
            {"term": n, "serials": [(n - 1) * 16384 + 1, n * 16384], "effects": effects},
        )

    def create(self, home: int) -> tuple[int, int]:
        """The home's creation (§1.1.2): its root, and for shop-1 its map of items."""
        h = self.homes[home]
        published = [h.root] if h.operations == "stock-1" else [h.root, h.items]
        for x in published:
            self.pub_of[x] = home
        return self.entry(
            home,
            "placementControl",
            {"control": "homeCreate", "root": h.root, "published": published},
        )

    def open(self, home: int) -> tuple[int, int]:
        """The leader's block at the home, then its creation, its first entry other than its
        blocks."""
        self.block(home)
        return self.create(home)

    def effect_id(self, home: int) -> str:
        h = self.homes[home]
        e = h.next_effect[self.term_of(home)]
        h.next_effect[self.term_of(home)] += 1
        return oid_at(home, e)

    def reads_of(self, home: int, b: dict) -> list:
        """Version 5: what a request is taken to read of its home by default: its receiver and a
        first argument that are published objects of the home (a reading the oracle allows: it
        checks no dependency beyond what the specification requires)."""
        out = [b["receiver"]]
        if b["args"] and isinstance(b["args"][0], dict) and "ref" in b["args"][0]:
            out.append(b["args"][0]["ref"])
        return [x for x in out if self.pub_of.get(x) == home]

    def complete(
        self,
        home: int,
        k: dict,
        b: dict,
        outcome: tuple,
        published=None,
        changed=None,
        reads=None,
        deps=None,
    ) -> tuple[int, int]:
        """A completion at `home`. Version 5: `dependencies` are `deps` where given, else the
        objects of `changed` and `reads` (by default `reads_of`), once, in the order of their
        OIDs, each with its version now; the objects a committed completion changes take a new
        version after it."""
        h = self.homes[home]
        if outcome[0] == "committed":
            effects = [
                {"ordinal": i + 1, "effectId": self.effect_id(home), "instruction": ins}
                for i, ins in enumerate(outcome[2])
            ]
            rec_outcome = {"kind": "committed", "result": outcome[1], "effects": outcome[2]}
            changed = [h.root] if changed is None else changed
        else:
            effects = []
            rec_outcome = {"kind": "rejected", "reason": outcome[1], "detail": outcome[2]}
            changed = [] if changed is None else changed
        record = {
            "key": k,
            "binding": b,
            "outcome": rec_outcome,
            "published": published or [],
            "changed": changed,
            "effects": effects,
        }
        if self.at_least(5):
            if deps is None:
                read = self.reads_of(home, b) if reads is None else reads
                deps = [self.dependency(x) for x in sorted(set(changed) | set(read))]
            record["dependencies"] = deps
        seq, rev = self.entry(home, "mutationCompletion", record)
        self.last_effects = effects
        for x in published or []:
            self.pub_of.setdefault(x, home)
        if outcome[0] == "committed":
            for x in changed:
                self.versions[x] = self.versions.get(x, 0) + 1
        h.done[kid(k)] = (rev, outcome, rcpt3(home, k, b, rev, outcome, effects))
        return seq, rev

    def resp(self, home: int, k: dict) -> dict:
        rev, outcome, receipt = self.homes[home].done[kid(k)]
        if outcome[0] == "committed":
            return {
                "kind": "committed",
                "result": outcome[1],
                "revision": rev,
                "receipt": {"hex": receipt},
            }
        return {
            "kind": "rejected",
            "reason": outcome[1],
            "detail": outcome[2],
            "revision": rev,
            "receipt": {"hex": receipt},
        }

    def status(self, home: int, k: dict, answer) -> tuple[int, int]:
        return self.entry(
            home, "strictObservation", {"observation": "status", "key": k, "answer": answer}
        )

    def read(self, home: int, result, query: dict) -> tuple[int, int]:
        return self.entry(
            home,
            "strictObservation",
            {"observation": "read", "query": query3_digest(query), "result": result},
        )

    def publication(self, home: int) -> tuple[int, int]:
        """An observation of publication of the home (OBP, §2.3 'Observations of publication'),
        which records its revision alone (§2.1); its answers are not in the log. Version 5 types
        it publicationObservation (TESSERA v1.6 L918)."""
        type_ = "publicationObservation" if self.at_least(5) else "strictObservation"
        return self.entry(home, type_, {"observation": "publication"})

    def noop(self, home: int) -> tuple[int, int]:
        return self.entry(home, "noOp", {})

    def tick(self, home: int, advance: int = 100_000) -> tuple[int, int]:
        """A tick of the home (§1.5): the committed position the last entry's index, then the
        timer's reading, `advance` microseconds after the last."""
        self.reading += advance
        return self.entry(home, "tick", {"committed": self.index_of(home), "reading": self.reading})

    def include(self, home: int) -> tuple[int, int]:
        """A checkpoint's cut entry of the home, then its verified inclusion on three voters."""
        self.entry(home, "checkpointControl", {"control": "cut"})
        cut_index = self.index_of(home)
        self.reading += 100_000
        return self.entry(
            home,
            "checkpointControl",
            {
                "control": "inclusion",
                "cut": cut_index - 1,
                "holders": [1, 2, 3],
                "committed": cut_index,
                "reading": self.reading,
            },
        )

    def retire(self, home: int, k: dict) -> tuple[int, int]:
        """A retirement of the home's key as §1.5 allows it: a checkpoint of the home holding the
        completion, its verified inclusion, a tick that credits T_retire since, then the
        retirement naming the key's digest at the home."""
        self.include(home)
        self.reading += RETIRE_SPAN
        self.entry(home, "tick", {"committed": self.index_of(home), "reading": self.reading})
        digest = h384(tce(key3_tce(home, k))).hex()
        outcome = self.homes[home].done[kid(k)][1]
        disposition = "wasCommitted" if outcome[0] == "committed" else "wasRejected"
        return self.entry(
            home,
            "retirement",
            {"keys": [{"keyDigest": digest, "key": k, "disposition": disposition}]},
        )

    def close(self, home: int, session: int) -> tuple[int, int]:
        return self.entry(home, "sessionControl", {"control": "close", "session": session})

    def close_range(self, home: int, low: int, high: int) -> tuple[int, int]:
        """Version 7: the closure of the certified range of sessions [low, high] at the home (RSC,
        §1.5 L865 to L867)."""
        return self.entry(home, "sessionControl", {"control": "closeRange", "range": [low, high]})

    def compact_range(self, home: int, low: int, high: int, admitted: list) -> tuple[int, int]:
        """Version 8: the compaction of the run of [low, high] at the home to a retired range (SRR,
        §1.5 L857, L868 to L870), `admitted` the sessions of its run under which a key was
        admitted; the fixture waits T_retire itself."""
        return self.entry(
            home,
            "sessionControl",
            {"control": "compactRange", "range": [low, high], "admitted": admitted},
        )

    def compact(self, home: int, session: int, disposition: str) -> tuple[int, int]:
        """A compaction of the session at the home (SRT, §1.5 'Compacting a closed session'), with
        the disposition it records; the fixture waits T_retire itself."""
        return self.entry(
            home,
            "sessionControl",
            {"control": "compact", "session": session, "disposition": disposition},
        )

    def new_term(self, *homes: int):
        """A change of leader: a fault for the reader, the next term, and each home's block of it
        (§1.1.1: a new leader commits a block of its own before it allocates)."""
        self.ev({"kind": "fault", "what": "crash", "node": 1, "detail": "injected"})
        groups = {self.group_of(h) for h in homes} - {None}
        for grp in groups:
            self.gterm[grp] = self.gterm.get(grp, 1) + 1
        if not groups:
            self.term += 1
        for home in homes:
            self.block(home)

    def close_request(
        self, home: int, caller: str, conn: int, attempt: str, session: int, certified: bool
    ) -> int:
        return self.ev(
            {
                "kind": "invoke",
                "caller": caller,
                "connection": conn,
                "attempt": attempt,
                "op": "close",
                "node": 1,
                "home": home,
                "session": session,
                "certified": certified,
            }
        )

    def write(self, name: str, directory: str = HERE):
        groups = sorted({h.group for h in self.homes.values() if h.group is not None})
        profile = V3_PROFILE
        if self.at_least(9):
            profile = {**V3_PROFILE, "dispatch": self.dispatch}
            if self.dispatch == "nonProduction":
                profile["recipient"] = self.recipient
        if groups:
            header = {
                "format": "tessera-history",
                "version": self.version if self.at_least(5) else 4,
                "timeline": TIMELINE,
                "maxBatch": 1,
                "profile": profile,
                "groups": [
                    {
                        "group": grp,
                        "voters": 3,
                        "homes": [h.spec() for h in self.homes.values() if h.group == grp],
                    }
                    for grp in groups
                ],
            }
        else:
            header = {
                "format": "tessera-history",
                "version": 3,
                "timeline": TIMELINE,
                "voters": 3,
                "maxBatch": 1,
                "profile": V3_PROFILE,
                "homes": [h.spec() for h in self.homes.values()],
            }
        if self.edit is not None:
            self.edit(header)
        with open(os.path.join(directory, name), "w", encoding="utf-8") as f:
            f.write(json.dumps(header, separators=(", ", ": ")) + "\n")
            for e in self.events:
                f.write(json.dumps(e, separators=(", ", ": ")) + "\n")


FIXTURES3 = {}


def fixture3(fn):
    """A version 3 fixture (`a-v3-*`, `r-v3-*`), or a history the reader refuses (`m-*`)."""
    FIXTURES3[fn.__name__.replace("_", "-") + ".jsonl"] = fn
    return fn


def g_request(
    g: Group,
    home: int,
    caller: str,
    conn: int,
    attempt: str,
    k: dict,
    b: dict,
    outcome: tuple,
    **kw,
) -> int:
    """A request at `home` that commits or is rejected there, answered with its home's receipt;
    returns the completion's seq."""
    g.invoke(home, caller, conn, attempt, "request", k, b)
    seq, _ = g.complete(home, k, b, outcome, **kw)
    g.reply(conn, attempt, g.resp(home, k))
    return seq


@fixture3
def a_v3_two_homes(g: Group):
    """§1.1.2: two homes of one group, each committing its own requests from its own state (home
    2's count from 0, home 3's from 5), interleaved in the log: a sale at each, one of them
    declaring a read of a version of the other home's root (carried into its receipt's binding,
    R6); a retry under the same key declaring nothing, another binding (edition 18's BIND-09),
    answered RequestIdConflict; §1.2's two refusals, UnstagedDependency and
    LimitExceeded(stagedBytes), of a key that never runs; a strict read at each home of its own
    count (R8's subject H(TCE(QUERY)))."""
    h2, h3 = g.home(2), g.home(3, initial={"count": 5})
    g.open(2)
    g.open(3)
    k1, b1 = key("alice", 5, "restock-1"), binding3("replenish:", [2], h2.root)
    k2, b2 = key("bob", 6, "order-b"), binding3("sellOneFor:", ["order-b"], h3.root)
    g.invoke(2, "alice", 1, "a-1", "request", k1, b1)
    g.invoke(3, "bob", 2, "b-1", "request", k2, b2)
    g.complete(2, k1, b1, ("committed", 2, []))
    g.complete(3, k2, b2, ("committed", 4, [ship("order-b")]))
    g.reply(2, "b-1", g.resp(3, k2))
    g.reply(1, "a-1", g.resp(2, k1))
    k3 = key("carol", 7, "order-c")
    b3 = binding3(
        "sellOneFor:",
        ["order-c"],
        h2.root,
        [{"mode": "read", "ref": h3.root, "timeline": TIMELINE, "revision": 2}],
    )
    g_request(g, 2, "carol", 3, "c-1", k3, b3, ("committed", 1, [ship("order-c")]))
    g.invoke(2, "carol", 3, "c-2", "request", k3, binding3("sellOneFor:", ["order-c"], h2.root))
    g.status(2, k3, 1)
    g.reply(3, "c-2", {"kind": "requestIdConflict"})
    k4 = key("erin", 8, "order-e")
    b4 = binding3(
        "sellOneFor:",
        ["order-e"],
        h3.root,
        [{"mode": "test", "ref": h2.root, "timeline": TIMELINE}],
    )
    g.invoke(3, "erin", 4, "e-1", "request", k4, b4)
    g.reply(4, "e-1", {"kind": "notAdmitted", "reason": "UnstagedDependency"})
    g.invoke(3, "erin", 4, "e-2", "request", k4, b4)
    g.reply(4, "e-2", {"kind": "notAdmitted", "reason": "LimitExceeded(stagedBytes)"})
    for home, result, attempt in ((3, 4, "d-1"), (2, 1, "d-2")):
        q = g.homes[home].count()
        g.invoke(home, "dave", 5, attempt, "query", query=q)
        _, r = g.read(home, result, q)
        g.reply(5, attempt, {"kind": "read", "result": result, "revision": r})


@fixture3
def a_v3_same_key_two_homes(g: Group):
    """§1.1.2, R6: one caller's same session and token at both homes are two keys, both committed
    at the same revision of their homes, each answered with its home's receipt, again on a
    lookup."""
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    k = key("alice", 5, "restock-1")
    b2, b3 = binding3("replenish:", [1], h2.root), binding3("replenish:", [1], h3.root)
    g.invoke(2, "alice", 1, "a-1", "request", k, b2)
    g.invoke(3, "alice", 2, "a-2", "request", k, b3)
    g.complete(3, k, b3, ("committed", 1, []))
    g.complete(2, k, b2, ("committed", 1, []))
    g.reply(1, "a-1", g.resp(2, k))
    g.reply(2, "a-2", g.resp(3, k))
    for home, b, conn, attempt in ((2, b2, 1, "a-3"), (3, b3, 2, "a-4")):
        g.invoke(home, "alice", conn, attempt, "lookup", k, b)
        g.status(home, k, 1)
        g.reply(conn, attempt, g.resp(home, k))


@fixture3
def a_v3_retire_close_one_home(g: Group):
    """§1.5 at one home: alice's key, committed at both homes, retires at home 2 (its checkpoint,
    its inclusion and T_retire, home 2's), and her session closes at home 2 alone ('Closed here,
    and open elsewhere'). At home 3 the key still answers its receipt and the session admits a
    new key; at home 2 the key answers RetiredRequest and the new key ClosedSession."""
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    k = key("alice", 5, "r-1")
    b2, b3 = binding3("replenish:", [1], h2.root), binding3("replenish:", [1], h3.root)
    g_request(g, 2, "alice", 1, "a-1", k, b2, ("committed", 1, []))
    g_request(g, 3, "alice", 2, "a-2", k, b3, ("committed", 1, []))
    g.retire(2, k)
    g.close_request(2, "alice", 3, "c-1", 5, False)
    g.close(2, 5)
    g.reply(3, "c-1", {"kind": "closed"})
    g.invoke(3, "alice", 2, "a-3", "request", k, b3)
    g.status(3, k, 1)
    g.reply(2, "a-3", g.resp(3, k))
    g.invoke(2, "alice", 1, "a-4", "request", k, b2)
    g.status(2, k, 8)
    g.reply(1, "a-4", {"kind": "retiredRequest", "disposition": "wasCommitted"})
    k2 = key("alice", 5, "r-2")
    g_request(
        g, 3, "alice", 2, "a-5", k2, binding3("replenish:", [2], h3.root), ("committed", 3, [])
    )
    g.invoke(2, "alice", 1, "a-6", "lookup", k2, binding3("replenish:", [2], h2.root))
    g.status(2, k2, 3)
    g.reply(1, "a-6", {"kind": "closedSession"})


@fixture3
def r_v3_revision_across_homes(g: Group):
    """Version 3: revisions counted across the homes of the group, where each home's is its own;
    home 3's first entry is at revision 3."""
    g.home(2)
    g.home(3)
    g.shared_revision = 0
    g.open(2)
    seq, _ = g.block(3)
    g.mark("reject", seq)
    g.create(3)


@fixture3
def r_v3_state_of_other_home(g: Group):
    """§1.1.2: a sale at home 3, whose count is 0, committed as if it held home 2's restocked
    count."""
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    g_request(
        g,
        2,
        "alice",
        1,
        "a-1",
        key("alice", 5, "restock-1"),
        binding3("replenish:", [2], h2.root),
        ("committed", 2, []),
    )
    seq = g_request(
        g,
        3,
        "bob",
        2,
        "b-1",
        key("bob", 6, "order-b"),
        binding3("sellOneFor:", ["order-b"], h3.root),
        ("committed", 1, [ship("order-b")]),
    )
    g.mark("reject", seq)


@fixture3
def r_v3_receipt_of_other_home(g: Group):
    """R6, R7: alice's key committed at both homes; at home 3 she is answered with home 2's
    receipt, whose KEY names home 2."""
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    k = key("alice", 5, "restock-1")
    b3 = binding3("replenish:", [1], h3.root)
    g_request(
        g, 2, "alice", 1, "a-1", k, binding3("replenish:", [1], h2.root), ("committed", 1, [])
    )
    g.invoke(3, "alice", 2, "a-2", "request", k, b3)
    g.complete(3, k, b3, ("committed", 1, []))
    g.mark("reject", g.reply(2, "a-2", g.resp(2, k)))


@fixture3
def r_v3_oid_of_other_home(g: Group):
    """§1.1.1, §1.1.2: two shops; a new object at home 3 published under the OID of home 2's new
    object (its serial inside home 3's block too)."""
    g.home(2, "shop-1")
    g.home(3, "shop-1")
    g.open(2)
    g.open(3)
    x = oid_at(2, 3)
    g_request(
        g,
        2,
        "bob",
        1,
        "p-1",
        key("bob", 5, "p-1"),
        binding3("publishNew:count:", ["item-1", 1], g.homes[2].root),
        ("committed", {"ref": x, "timeline": TIMELINE}, []),
        published=[x],
        changed=[],
    )
    seq = g_request(
        g,
        3,
        "carol",
        2,
        "p-2",
        key("carol", 6, "p-2"),
        binding3("publishNew:count:", ["item-2", 1], g.homes[3].root),
        ("committed", {"ref": x, "timeline": TIMELINE}, []),
        published=[x],
        changed=[],
    )
    g.mark("reject", seq)


@fixture3
def r_v3_entry_of_unlisted_home(g: Group):
    """Version 3: an entry of home 4, which the header's homes do not list."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    seq, _ = g.entry(4, "noOp", {}, revision=1)
    g.mark("reject", seq)


@fixture3
def r_v3_invoke_of_unlisted_home(g: Group):
    """Version 3: an invocation addressed to home 4, which the header's homes do not list."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    seq = g.invoke(
        4,
        "alice",
        1,
        "a-1",
        "request",
        key("alice", 5, "restock-1"),
        binding3("replenish:", [1], oid_at(4, 1)),
    )
    g.mark("reject", seq)
    g.reply(1, "a-1", {"kind": "redirect", "leader": None})


@fixture3
def r_v3_completion_before_create(g: Group):
    """§1.1.2, the format: a completion of home 3 committed before home 3's homeCreate, which is
    its first entry other than its allocation blocks."""
    g.home(2)
    h3 = g.home(3)
    g.open(2)
    g.block(3)
    k, b = key("alice", 5, "restock-1"), binding3("replenish:", [1], h3.root)
    g.invoke(3, "alice", 1, "a-1", "request", k, b)
    seq, _ = g.complete(3, k, b, ("committed", 1, []))
    g.mark("reject", seq)
    g.create(3)
    g.reply(1, "a-1", g.resp(3, k))


@fixture3
def r_v3_conflict_answered_committed(g: Group):
    """Edition 18's BIND-09: a retry under the same key with other declared dependencies (none) is
    another binding, answered Committed with the receipt of the binding that ran."""
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    g_request(
        g,
        2,
        "alice",
        1,
        "a-1",
        key("alice", 5, "restock-1"),
        binding3("replenish:", [1], h2.root),
        ("committed", 1, []),
    )
    k = key("carol", 7, "order-c")
    b = binding3(
        "sellOneFor:",
        ["order-c"],
        h2.root,
        [{"mode": "read", "ref": h3.root, "timeline": TIMELINE}],
    )
    g_request(g, 2, "carol", 3, "c-1", k, b, ("committed", 0, [ship("order-c")]))
    g.invoke(2, "carol", 3, "c-2", "request", k, binding3("sellOneFor:", ["order-c"], h2.root))
    g.status(2, k, 1)
    g.mark("reject", g.reply(3, "c-2", g.resp(2, k)))


@fixture3
def r_v3_closed_at_other_home(g: Group):
    """§1.5 'Closed here, and open elsewhere': alice closes her session at home 2; at home 3 a key
    of the session with no completion is answered ClosedSession."""
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    g_request(
        g,
        2,
        "alice",
        1,
        "a-1",
        key("alice", 5, "restock-1"),
        binding3("replenish:", [1], h2.root),
        ("committed", 1, []),
    )
    g.close_request(2, "alice", 3, "c-1", 5, False)
    g.close(2, 5)
    g.reply(3, "c-1", {"kind": "closed"})
    gap = key("alice", 5, "order-gap")
    g.invoke(3, "alice", 2, "g-1", "lookup", gap, binding3("sellOneFor:", ["order-gap"], h3.root))
    g.status(3, gap, 0)
    g.mark("reject", g.reply(2, "g-1", {"kind": "closedSession"}))


@fixture3
def a_v3_publication_observations(g: Group):
    """§2.3 'Observations of publication' (TM5's slice 5e1): home 3 makes observations of
    publication interleaved with its other state-dependent entries: one after its creation, one
    after a sale, one right after that one, nothing else waiting (TESSERA v1.6 §2.3 L966), and one
    after a strict read that a tick precedes (a tick takes no slot). Home 2's observation stands
    next to home 3's in the log, and home 2's slot is its own (§2.3 L966: the entries of other
    homes are not counted). The sale and the read are answered at their own entries, never at an
    observation of publication, which answers no caller of its home."""
    h2, h3 = g.home(2), g.home(3, initial={"count": 1})
    g.open(2)
    g.open(3)
    g.publication(3)
    g.publication(2)
    g_request(
        g,
        3,
        "bob",
        1,
        "b-1",
        key("bob", 6, "order-b"),
        binding3("sellOneFor:", ["order-b"], h3.root),
        ("committed", 0, [ship("order-b")]),
    )
    g.publication(3)
    g.publication(3)
    q = h3.count()
    g.invoke(3, "dave", 2, "d-1", "query", query=q)
    g.tick(3)
    _, r = g.read(3, 0, q)
    g.reply(2, "d-1", {"kind": "read", "result": 0, "revision": r})
    g.publication(3)
    g_request(
        g,
        2,
        "alice",
        3,
        "a-1",
        key("alice", 5, "restock-1"),
        binding3("replenish:", [2], h2.root),
        ("committed", 2, []),
    )
    g.publication(2)


@fixture3
def a_v3_observations_in_a_row(g: Group):
    """TESSERA v1.6 §2.3 L966 'Within two entries': two observations of publication of home 3
    with no other entry of its slot between them, at an idle home: nothing waits for the slot, so
    an observation follows an observation. A completion of home 2 and a tick of home 3 stand
    between them in the log, and neither is counted."""
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    g.publication(3)
    g_request(
        g,
        3,
        "bob",
        1,
        "b-1",
        key("bob", 6, "restock-b"),
        binding3("replenish:", [1], h3.root),
        ("committed", 1, []),
    )
    g.publication(3)
    g_request(
        g,
        2,
        "alice",
        2,
        "a-1",
        key("alice", 5, "restock-1"),
        binding3("replenish:", [2], h2.root),
        ("committed", 2, []),
    )
    g.tick(3)
    g.publication(3)


def await_two(g: Group, conn: int, token: str, x: str) -> tuple[int, int]:
    """carol's sale at home 2 to `x` of home 3, NotYetPublished on the observation of
    publication of home 3 that follows its delivery; returns the observation's seq and
    revision."""
    k, b = send_to(x, "carol", 7, token)
    g.invoke(2, "carol", conn, token, "request", k, b)
    seq, p = g.publication(3)
    unpublished(g, 2, k, b, 10, 3, p)
    g.reply(conn, token, g.resp(2, k))
    return seq, p


@fixture3
def r_v3_observations_while_ready(g: Group):
    """TESSERA v1.6 §2.3 L966, §7.2 L2305: bob sends a restock to home 3, declaring nothing, then
    a restock to home 2, on one connection, whose records arrive in order (§6.5.4 'Records'); the
    second commits, then home 3 makes two observations of publication in a row for carol's sales
    at home 2, and only then the first restock. Its attempt reached the leader before the second
    restock's and was ready (§2.5 'Service in order'), so it waited for the slot when the leader
    chose the second observation, and goes first."""
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    k3, b3 = key("bob", 6, "restock-3"), binding3("replenish:", [1], h3.root)
    k2, b2 = key("bob", 6, "restock-2"), binding3("replenish:", [2], h2.root)
    g.invoke(3, "bob", 1, "b-3", "request", k3, b3)
    g_request(g, 2, "bob", 1, "b-2", k2, b2, ("committed", 2, []))
    await_two(g, 2, "order-x", oid_at(3, 100))
    seq, _ = await_two(g, 3, "order-y", oid_at(3, 200))
    g.mark("reject", seq)
    g.complete(3, k3, b3, ("committed", 1, []))
    g.reply(1, "b-3", g.resp(3, k3))


@fixture3
def a_v3_observations_while_perhaps_ready(g: Group):
    """TESSERA v1.6 §2.3 L966: home 3's restock sent first, declaring nothing, and decided after
    two observations of publication of home 3 in a row; another restock of home 3, sent after it
    on a connection of its own, committed before them. The format shows no delivery's arrival, so
    the first may have reached the leader after the second observation was chosen. Accepted, with
    a note."""
    g.home(2)
    h3 = g.home(3)
    g.open(2)
    g.open(3)
    k3, b3 = key("bob", 6, "restock-3"), binding3("replenish:", [1], h3.root)
    k2, b2 = key("bob", 6, "restock-2"), binding3("replenish:", [2], h3.root)
    g.invoke(3, "bob", 1, "b-3", "request", k3, b3)
    g_request(g, 3, "bob", 4, "b-2", k2, b2, ("committed", 2, []))
    await_two(g, 2, "order-x", oid_at(3, 100))
    await_two(g, 3, "order-y", oid_at(3, 200))
    g.complete(3, k3, b3, ("committed", 3, []))
    g.reply(1, "b-3", g.resp(3, k3))


@fixture3
def a_v3_request_after_an_observation(g: Group):
    """TESSERA v1.6 §7.2 L2306: home 3 is idle; carol's first sale at home 2 awaits it, and its
    observation of publication begins; her second sale's request reaches home 3 just after, and
    the next entry of home 3's slot is the observation that answers it, with no entry before it
    (§2.3 L966, L967 'Coalesced': the first does not answer a request received after it)."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    await_two(g, 2, "order-x", oid_at(3, 100))
    await_two(g, 3, "order-y", oid_at(3, 200))


@fixture3
def r_v3_entry_to_make_room(g: Group):
    """TESSERA v1.6 §7.2 L2306, §2.3 L966: as a-v3-request-after-an-observation, with a NoOp of
    home 3 between the two observations that confirms no strict query of the home: an entry made
    to make room for the second observation, which the leader does not make ("Where no other work
    waits, an observation follows an observation, and the leader makes no entry between them to
    make room for it")."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    await_two(g, 2, "order-x", oid_at(3, 100))
    seq, _ = g.noop(3)
    g.mark("reject", seq)
    await_two(g, 3, "order-y", oid_at(3, 200))


@fixture3
def a_v3_query_failure_between_observations(g: Group):
    """§2.3 'A failure is ordered as a result is', TESSERA v1.6 §2.3 L966: between two
    observations of publication of home 3, a strict query of home 3 that mutates stops with
    mutationRequiresRequest at a NoOp, which takes the slot: work that waited, not an entry made
    to make room."""
    g.home(2)
    h3 = g.home(3)
    g.open(2)
    g.open(3)
    await_two(g, 2, "order-x", oid_at(3, 100))
    q = {"receiver": h3.root, "selector": "replenish:", "args": [1], "declared": []}
    g.invoke(3, "dave", 4, "q-1", "query", query=q)
    g.noop(3)
    g.reply(4, "q-1", {"kind": "mutationRequiresRequest"})
    await_two(g, 3, "order-y", oid_at(3, 200))


# ----- slice 5e2: NotYetPublished and ObjectGone naming another home (§1.2 rule 5) ------------


def declares(x: str, mode: str = "read") -> list:
    """A binding's declared dependencies naming `x` alone (edition 18 R6), for reading or for
    testing."""
    return [{"mode": mode, "ref": x, "timeline": TIMELINE}]


def send_to(x: str, caller: str, session: int, token: str, declared=None) -> tuple[dict, dict]:
    """A key and a sale sent to `x`, declaring `x` for reading unless `declared` says otherwise."""
    d = declares(x) if declared is None else declared
    return key(caller, session, token), binding3("sellOneFor:", [token], x, d)


def unpublished(
    g: Group, home: int, k: dict, b: dict, reason: int, named: int, position: int
) -> tuple[int, int]:
    """The completion at `home` of the send `b`, rejected with `reason` (10 NotYetPublished, 11
    ObjectGone), its detail naming the receiver, home `named` and its revision `position` (R7)."""
    return g.complete(home, k, b, ("rejected", reason, [ref(b["receiver"]), named, position]))


def awaits(
    g: Group, home: int, conn: int, attempt: str, k: dict, b: dict, reason: int, named: int
) -> int:
    """A send at `home` to an object of home `named`: the delivery; an observation of publication
    at `named`, whose request the leader sent once the attempt's staging began; the completion
    resting on it; the reply. Returns the completion's seq."""
    g.invoke(home, k["caller"], conn, attempt, "request", k, b)
    _, p = g.publication(named)
    seq, _ = unpublished(g, home, k, b, reason, named, p)
    g.reply(conn, attempt, g.resp(home, k))
    return seq


def publish_new(g: Group, home: int, conn: int, token: str, x: str) -> int:
    """shop-1's publishNew:count: at `home`, publishing its new object under `x`; returns the
    completion's seq."""
    return g_request(
        g,
        home,
        "carol",
        conn,
        token,
        key("carol", 7, token),
        binding3("publishNew:count:", [token, 1], g.homes[home].root),
        ("committed", {"ref": x, "timeline": TIMELINE}, []),
        published=[x],
        changed=[],
    )


@fixture3
def a_v3_not_yet_published_elsewhere(g: Group):
    """§1.2 rule 5, §7.2 L2280 and L2283 (TM5's slice 5e2): a sale at home 2 to X, an OID of home
    3's block that home 3 has not given out, declared by the binding, is recorded NotYetPublished
    naming X, home 3 and the revision of home 3's observation of publication, which follows the
    delivery and precedes the completion; a retry under the key answers the same rejection. Home 3
    then publishes an object under X, and a delivery of the first key with a fresh attempt ID,
    delayed until after that commit, still answers the rejection and does not run."""
    g.home(2)
    g.home(3, "shop-1")
    g.open(2)
    g.open(3)
    x = oid_at(3, 100)
    k, b = send_to(x, "bob", 6, "order-x")
    awaits(g, 2, 1, "b-1", k, b, 10, 3)
    g.invoke(2, "bob", 1, "b-2", "request", k, b)
    g.status(2, k, 2)
    g.reply(1, "b-2", g.resp(2, k))
    publish_new(g, 3, 2, "p-1", x)
    g.invoke(2, "bob", 1, "b-3", "request", k, b)
    g.status(2, k, 2)
    g.reply(1, "b-3", g.resp(2, k))


@fixture3
def a_v3_object_gone_elsewhere(g: Group):
    """§1.1.1 'Spent OIDs', §1.2 rule 5, §7.2 L2281 (TM5's slice 5e2): before home 3's change of
    leader a send at home 2 to X, an OID of home 3's block never given out, is NotYetPublished on
    an observation of publication of home 3; after it, a new key's send to X, and a send to Y of
    the same old block declared for testing alone (§1.2 rule 7), are ObjectGone, each on an
    observation of the new term, whose prefix shows the old term's block spent. The new leader's
    NoOp takes home 3's slot first (§2.1); its two observations then follow each other, nothing
    else waiting (TESSERA v1.6 §2.3 L966); X and Y are never published."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    x, y = oid_at(3, 100), oid_at(3, 200)
    awaits(g, 2, 1, "b-1", *send_to(x, "bob", 6, "order-x"), 10, 3)
    g.new_term(2, 3)
    g.noop(3)
    awaits(g, 2, 1, "b-2", *send_to(x, "bob", 6, "order-x2"), 11, 3)
    awaits(g, 2, 2, "c-1", *send_to(y, "carol", 7, "order-y", declares(y, "test")), 11, 3)


@fixture3
def a_v3_unpublished_beside_own_home(g: Group):
    """§1.2 rule 5, §2.3 'Coalesced' (TM5's slice 5e2): after a change of leader two keys at home
    2 await home 3 at once, one sending to X of home 3's block of the new term, the other to Y of
    its block of the old term, neither given out; one observation of publication of home 3
    answers both, NotYetPublished for X and ObjectGone for Y, each naming home 3 and that
    revision. Beside them a send at home 2 to Z of its own block, never given out, is
    NotYetPublished naming home 2 and the revision at which the turn is recorded: its own state at
    the serialization point."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    g.new_term(2, 3)
    x, y, z = oid_at(3, 16384 + 100), oid_at(3, 100), oid_at(2, 16384 + 50)
    k1, b1 = send_to(x, "bob", 6, "order-x")
    k2, b2 = send_to(y, "carol", 7, "order-y")
    g.invoke(2, "bob", 1, "b-1", "request", k1, b1)
    g.invoke(2, "carol", 2, "c-1", "request", k2, b2)
    _, p = g.publication(3)
    unpublished(g, 2, k1, b1, 10, 3, p)
    unpublished(g, 2, k2, b2, 11, 3, p)
    g.reply(2, "c-1", g.resp(2, k2))
    g.reply(1, "b-1", g.resp(2, k1))
    k3, b3 = send_to(z, "dave", 8, "order-z", [])
    g.invoke(2, "dave", 3, "d-1", "request", k3, b3)
    unpublished(g, 2, k3, b3, 10, 2, g.homes[2].revision + 1)
    g.reply(3, "d-1", g.resp(2, k3))


@fixture3
def r_v3_rests_on_no_observation(g: Group):
    """§1.2 rule 5, §2.3: NotYetPublished at home 2 naming home 3 and the revision of home 3's
    NoOp, which is no observation of publication."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    x = oid_at(3, 100)
    k, b = send_to(x, "bob", 6, "order-x")
    g.invoke(2, "bob", 1, "b-1", "request", k, b)
    _, p = g.noop(3)
    g.mark("reject", unpublished(g, 2, k, b, 10, 3, p)[0])
    g.reply(1, "b-1", g.resp(2, k))


@fixture3
def r_v3_published_at_observation(g: Group):
    """§1.1.1, L2162: NotYetPublished at home 2 for X, which home 3 published before the
    observation of publication the rejection names."""
    g.home(2)
    g.home(3, "shop-1")
    g.open(2)
    g.open(3)
    x = oid_at(3, 100)
    publish_new(g, 3, 2, "p-1", x)
    k, b = send_to(x, "bob", 6, "order-x")
    g.mark("reject", awaits(g, 2, 1, "b-1", k, b, 10, 3))


@fixture3
def r_v3_not_yet_published_but_spent(g: Group):
    """§1.1.1 'Spent OIDs', L2162: NotYetPublished at home 2 for X of home 3's block of an earlier
    term than the observation's, which the prefix shows spent."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    g.new_term(2, 3)
    k, b = send_to(oid_at(3, 100), "bob", 6, "order-x")
    g.mark("reject", awaits(g, 2, 1, "b-1", k, b, 10, 3))


@fixture3
def r_v3_gone_but_not_spent(g: Group):
    """§1.1.1 'Spent OIDs', L2162: ObjectGone at home 2 for X of home 3's block of the
    observation's own term, which the prefix does not show spent."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    k, b = send_to(oid_at(3, 100), "bob", 6, "order-x")
    g.mark("reject", awaits(g, 2, 1, "b-1", k, b, 11, 3))


@fixture3
def r_v3_observation_after_rejection(g: Group):
    """§1.2 rule 5, §2.3 'What it records': NotYetPublished at home 2 naming the revision of an
    observation of publication of home 3 that comes after it in the log."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    k, b = send_to(oid_at(3, 100), "bob", 6, "order-x")
    g.invoke(2, "bob", 1, "b-1", "request", k, b)
    g.mark("reject", unpublished(g, 2, k, b, 10, 3, g.homes[3].revision + 1)[0])
    g.publication(3)
    g.reply(1, "b-1", g.resp(2, k))


@fixture3
def r_v3_observation_before_request(g: Group):
    """§1.2 rule 5: NotYetPublished at home 2 resting on an observation of publication of home 3
    seen committed before the key's only delivery was invoked: its request was not sent after the
    attempt's staging began."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    k, b = send_to(oid_at(3, 100), "bob", 6, "order-x")
    _, p = g.publication(3)
    g.invoke(2, "bob", 1, "b-1", "request", k, b)
    g.mark("reject", unpublished(g, 2, k, b, 10, 3, p)[0])
    g.reply(1, "b-1", g.resp(2, k))


@fixture3
def r_v3_unpublished_undeclared(g: Group):
    """§1.2 rules 5 and 7: NotYetPublished at home 2 for X of home 3, which the binding does not
    declare: such a send is recorded UndeclaredRead."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    k, b = send_to(oid_at(3, 100), "bob", 6, "order-x", [])
    g.mark("reject", awaits(g, 2, 1, "b-1", k, b, 10, 3))


@fixture3
def r_v3_published_after_object_gone(g: Group):
    """§1.1.1 'Spent OIDs', §7.2 L2281: ObjectGone at home 2 for X of home 3's block of the old
    term, rightly; home 3 then publishes an object under X."""
    g.home(2)
    g.home(3, "shop-1")
    g.open(2)
    g.open(3)
    g.new_term(2, 3)
    x = oid_at(3, 100)
    awaits(g, 2, 1, "b-1", *send_to(x, "bob", 6, "order-x"), 11, 3)
    g.mark("reject", publish_new(g, 3, 2, "p-1", x))


@fixture3
def r_v3_unpublished_names_wrong_home(g: Group):
    """TESSERA v1.6 §1.2 rule 5 'The decision', §1.1.2: NotYetPublished at home 2 naming home 3
    for X, of home 2's first reservation, in no range reserved to home 3."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    k, b = send_to(oid_at(2, 100), "bob", 6, "order-x")
    g.mark("reject", awaits(g, 2, 1, "b-1", k, b, 10, 3))


# ----- TESSERA v1.6 §1.2 rule 5 'An OID that no home holds': the home of an OID by range --------

FIRST_RANGE_END = 1 << 20
# A serial outside every range these fixtures reserve to a home.
OUTSIDE = 4 * FIRST_RANGE_END + 100


def at_own_home(g: Group, conn: int, k: dict, b: dict, reason: int = 10) -> int:
    """The send `b` at home 2, rejected with `reason` naming home 2 and the revision of its own
    applied state at the serialization point (§1.2 rule 5 'The decision'); returns the
    completion's seq."""
    g.invoke(2, k["caller"], conn, k["token"], "request", k, b)
    seq, _ = unpublished(g, 2, k, b, reason, 2, g.homes[2].revision)
    g.reply(conn, k["token"], g.resp(2, k))
    return seq


def reserve_second(g: Group, home: int) -> tuple[int, int]:
    """The home's second reservation of OIDs, the serials after its first (§1.1.1)."""
    rng = [FIRST_RANGE_END + 1, 2 * FIRST_RANGE_END]
    return g.entry(home, "rangeReservation", {"kind": "oids", "number": 2, "range": rng})


@fixture3
def a_v3_unpublished_by_range(g: Group):
    """TESSERA v1.6 §1.2 rule 5, §1.1.1, §1.1.2: sales at home 2, each declaring the object it
    sends to, none published. X, inside home 3's first reservation, is NotYetPublished naming
    home 3 on its observation of publication. Y, whose upper half names home 3 and whose serial
    lies outside every range reserved to it, and Z, whose upper half names no home of the history,
    are in no range reserved to any home: NotYetPublished naming the turn's own home 2 and the
    revision of its state at the serialization point. W lies in home 3's second reservation, whose
    rangeReservation commits after the sales: naming home 3 (its range reserved before the
    lookup) and naming home 2 (reserved after it) are both accepted, since the history does not
    show when the identity authority reserved the range."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    x, y = oid_at(3, 900), oid_at(3, OUTSIDE)
    z, w = oid_at(9, 100), oid_at(3, FIRST_RANGE_END + 5000)
    awaits(g, 2, 1, "b-1", *send_to(x, "bob", 6, "order-x"), 10, 3)
    at_own_home(g, 1, *send_to(y, "bob", 6, "order-y"))
    at_own_home(g, 1, *send_to(z, "bob", 6, "order-z"))
    awaits(g, 2, 2, "c-1", *send_to(w, "carol", 7, "order-w"), 10, 3)
    at_own_home(g, 2, *send_to(w, "carol", 7, "order-w2"))
    reserve_second(g, 3)


@fixture3
def r_v3_unpublished_outside_every_range(g: Group):
    """TESSERA v1.6 §1.2 rule 5 'The decision', §1.1.2: NotYetPublished at home 2 naming home 3
    for Y, whose upper half names home 3 and whose serial lies outside every range reserved to it
    (the accepted form names home 2, a-v3-unpublished-by-range)."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    k, b = send_to(oid_at(3, OUTSIDE), "bob", 6, "order-y")
    g.mark("reject", awaits(g, 2, 1, "b-1", k, b, 10, 3))


@fixture3
def a_v3_unpublished_in_a_later_range(g: Group):
    """TESSERA v1.6 §1.2 rule 5, §1.1.1: home 3's second reservation commits; a sale at home 2 to
    W of that range, declared, is NotYetPublished naming home 3 on its observation of
    publication (the range reservation record resolves W to home 3, §1.1.2)."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    reserve_second(g, 3)
    k, b = send_to(oid_at(3, FIRST_RANGE_END + 5000), "bob", 6, "order-w")
    awaits(g, 2, 1, "b-1", k, b, 10, 3)


@fixture3
def r_v3_own_home_for_reserved_range(g: Group):
    """TESSERA v1.6 §1.2 rule 5 'The fact', 'The decision': NotYetPublished at home 2 naming home
    2 for W of home 3's second reservation, whose rangeReservation home 3 committed before the
    sale was invoked: the identity authority had reserved the range before the attempt began, so
    the lookup finds W of home 3, and the rejection names home 3 on its observation."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    reserve_second(g, 3)
    k, b = send_to(oid_at(3, FIRST_RANGE_END + 5000), "bob", 6, "order-w")
    g.mark("reject", at_own_home(g, 1, k, b))


@fixture3
def r_v3_object_gone_in_no_range(g: Group):
    """§1.1.1 'Spent OIDs', TESSERA v1.6 §1.2 rule 5 'The decision': after a change of leader,
    ObjectGone at home 2 naming home 2 for Z, whose upper half names no home of the history and
    whose serial lies in home 2's block of the earlier term: Z is in no range that home 2's state
    holds, so in no block of it, and is not spent; the turn is NotYetPublished."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    g.new_term(2, 3)
    k, b = send_to(oid_at(9, 100), "bob", 6, "order-z")
    g.mark("reject", at_own_home(g, 1, k, b, 11))


@fixture3
def a_v4_shop_2_flag_in_no_range(g: Group):
    """shop-2, TESSERA v1.6 §1.2 rule 5 'The decision': home 2 tests the flag of Y, declared for
    testing, whose upper half names home 3 (another group) and whose serial lies outside every
    range reserved to it: NotYetPublished naming home 2 and the revision of its state."""
    two_shops(g)
    y = oid_at(3, OUTSIDE)
    k = key("carol", S2_SESSION, "imm-y")
    b = binding3("isImmutable:", [ref(y)], g.homes[2].root, declares(y, "test"))
    g.invoke(2, "carol", 1, "imm-y", "request", k, b)
    g.complete(2, k, b, ("rejected", 10, [ref(y), 2, g.homes[2].revision]))
    g.reply(1, "imm-y", g.resp(2, k))


@fixture3
def r_v3_unpublished_at_unlisted_home(g: Group):
    """§1.1.2: NotYetPublished at home 2 naming home 4, which the header does not list (a home of
    another group), and the revision of an observation there: its log is not in the history, so
    the oracle refuses the rejection as one it cannot decide."""
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)
    k, b = send_to(oid_at(4, 100), "bob", 6, "order-x")
    g.invoke(2, "bob", 1, "b-1", "request", k, b)
    g.mark("reject", unpublished(g, 2, k, b, 10, 4, 2)[0])
    g.reply(1, "b-1", g.resp(2, k))


@fixture3
def m_v3_installation(g: Group):
    """The reader: an entry of type installation in version 3, which writes a home's creation as
    placementControl homeCreate."""
    g.home(2)
    h3 = g.home(3)
    g.open(2)
    g.block(3)
    seq, _ = g.entry(3, "installation", {"root": h3.root, "published": [h3.root]})
    g.mark("line", seq + 1)


# ----- slice 5j: version 4, several groups, and the operation specification shop-2 -----------


def one_group(g: Group):
    """Makes every home `g` opens a home of group 1: a version 4 history of one group."""
    g.home = lambda n, operations="stock-1", initial=None, group=None: Group.home(
        g, n, operations, initial, 1
    )


@fixture3
def a_v4_one_group(g: Group):
    """The format's 'Several groups': a_v3_two_homes written as version 4, one group holding both
    homes, means what it means in version 3."""
    one_group(g)
    a_v3_two_homes(g)


@fixture3
def a_v4_one_group_unpublished_elsewhere(g: Group):
    """a_v3_not_yet_published_elsewhere written as version 4, one group holding both homes."""
    one_group(g)
    a_v3_not_yet_published_elsewhere(g)


@fixture3
def r_v4_one_group_observation_after_rejection(g: Group):
    """r_v3_observation_after_rejection written as version 4, one group holding both homes: within
    a group the observation's index still follows the rejection's (§2.3 'What it records')."""
    one_group(g)
    r_v3_observation_after_rejection(g)


@fixture3
def a_v4_two_groups(g: Group):
    """The format's 'Several groups', §1.1.2: home 2 of group 1 and home 3 of group 2, each group
    with its own index sequence and term (group 2 changes leader, group 1 does not), their entries
    interleaved in the file; a sale at each; and a sale at home 2 to X of home 3's block of its
    first term, declared, recorded ObjectGone on an observation of publication of home 3 in its
    second term (§1.1.1 'Spent OIDs'), at an index of group 2's log above the completion's index
    in group 1's, which says nothing (§1.2 rule 5)."""
    g.home(2, group=1)
    g.home(3, initial={"count": 2}, group=2)
    g.open(3)
    g.noop(3)
    g.noop(3)
    g.new_term(3)
    g.open(2)
    k1, b1 = key("alice", 5, "order-a"), binding3("sellOneFor:", ["order-a"], g.homes[3].root)
    g_request(g, 3, "alice", 1, "a-1", k1, b1, ("committed", 1, [ship("order-a")]))
    k2, b2 = key("bob", 6, "restock-b"), binding3("replenish:", [3], g.homes[2].root)
    g_request(g, 2, "bob", 2, "b-1", k2, b2, ("committed", 3, []))
    awaits(g, 2, 3, "c-1", *send_to(oid_at(3, 100), "carol", 7, "order-x"), 11, 3)


@fixture3
def r_v4_entry_of_unlisted_group(g: Group):
    """The format's 'Several groups': an entry naming group 7, which the header does not list."""
    g.home(2, group=1)
    g.home(3, group=2)
    g.open(2)
    g.open(3)
    g.mark("reject", g.entry(2, "noOp", {}, group=7)[0])


@fixture3
def r_v4_home_in_another_groups_log(g: Group):
    """§1.1.2, the format's 'Several groups': an entry of home 3, of group 2, in group 1's log."""
    g.home(2, group=1)
    g.home(3, group=2)
    g.open(2)
    g.open(3)
    g.mark("reject", g.entry(3, "noOp", {}, group=1)[0])


@fixture3
def r_v4_index_twice_in_a_group(g: Group):
    """§1.2 'Home batches': in group 1, an entry of home 2 at the index of home 4's last entry;
    home 3's entries, of group 2, between them say nothing."""
    g.home(2, group=1)
    g.home(4, group=1)
    g.home(3, group=2)
    g.open(2)
    g.open(4)
    g.open(3)
    seq, _ = g.noop(2)
    g.events[seq - 1]["index"] = g.gindex[1] - 1
    g.mark("reject", seq)


@fixture3
def m_v4_home_in_two_groups(g: Group):
    """The reader, §1.1.2: home 2 listed in groups 1 and 2; a home is served by one group."""
    g.home(2, group=1)
    g.home(3, group=2)
    g.open(2)
    g.open(3)

    def twice(header):
        header["groups"][1]["homes"].append(header["groups"][0]["homes"][0])

    g.edit = twice
    g.mark("line", 1)


# shop-2: homes publish graphs of shelves, deeply immutable, which other homes read.

S2_SESSION = 9


def alloc(g: Group, home: int, n: int) -> list:
    """`n` fresh OIDs of `home`, from its block of the current term."""
    h = g.homes[home]
    h.next_oid = max(h.next_oid, (g.term_of(home) - 1) * 16384 + 1)
    out = [oid_at(home, h.next_oid + i) for i in range(n)]
    h.next_oid += n
    return out


def ok(v) -> tuple:
    return ("committed", v, [])


def rej(reason: int, x: str) -> tuple:
    """A rejection naming `x` (R7: reasons 3, 4 and 9 name a qualified reference)."""
    return ("rejected", reason, ref(x))


def s2(g: Group, home: int, token: str, selector: str, args: list, outcome, declared=None, **kw):
    """A shop-2 request to `home`'s root, under its own token, answered with its receipt; returns
    the completion's seq."""
    k = key("carol", S2_SESSION, token)
    b = binding3(selector, args, g.homes[home].root, declared)
    return g_request(g, home, "carol", 1, token, k, b, outcome, **kw)


def graph(g: Group, home: int, token: str, selector: str, args: list, n: int) -> list:
    """A publication of `n` objects at `home`, its result a reference to the first, the root."""
    oids = alloc(g, home, n)
    s2(g, home, token, selector, args, ok(ref(oids[0])), published=oids)
    return oids


def catalogue(g: Group, home: int, token: str, c: int, s: int) -> tuple:
    """publishCatalogue: c of: s at `home`: the catalogue, its entries and their inner shelves,
    under OIDs of the history's choosing (the format leaves them open)."""
    oids = graph(g, home, token, "publishCatalogue:of:", [c, s], 2 * c + 1)
    return oids[0], oids[1 : c + 1], oids[c + 1 :]


def s2_query(g: Group, home: int, selector: str, args: list, declared=None) -> dict:
    return {
        "receiver": g.homes[home].root,
        "selector": selector,
        "args": args,
        "declared": declared or [],
    }


def q_read(g: Group, home: int, attempt: str, q: dict, result) -> int:
    """A strict query read at its observation; returns the reply's seq."""
    g.invoke(home, "dave", 5, attempt, "query", query=q)
    _, r = g.read(home, result, q)
    return g.reply(5, attempt, {"kind": "read", "result": result, "revision": r})


def q_fail(g: Group, home: int, attempt: str, q: dict, response: dict) -> int:
    """A strict query that fails, ordered by a NoOp (§2.3); returns the reply's seq."""
    g.invoke(home, "dave", 5, attempt, "query", query=q)
    g.noop(home)
    return g.reply(5, attempt, response)


def failed(reason: int, x: str) -> dict:
    return {"kind": "queryFailed", "reason": reason, "detail": ref(x)}


MRR = {"kind": "mutationRequiresRequest"}


def two_shops(g: Group, items=None):
    """Home 2 of group 1, its items `items`, and home 3 of group 2, each a shop-2."""
    g.home(2, "shop-2", initial={"items": items or {}}, group=1)
    g.home(3, "shop-2", group=2)
    g.open(2)
    g.open(3)


@fixture3
def a_v4_shop_2_reads_across_groups(g: Group):
    """shop-2, the format's 'Several groups', §1.2 rule 2, §1.1.3: home 3 (group 2) publishes a
    catalogue of 3 entries; home 2 (group 1) reads it, declared for reading: its label sum 6, its
    label, its first entry (which binds that entry's OID), the entry's label through the
    catalogue's closure and declared alone; its flag and home 3's root's, declared for testing;
    the same as strict queries; and its own blob, published and read without a declaration, whose
    flag the query isDeeplyImmutable answers."""
    two_shops(g)
    cat, entries, _ = catalogue(g, 3, "cat-1", 3, 4)
    d = declares(cat)
    s2(g, 2, "sum-1", "sumOfLabelsIn:", [ref(cat)], ok(6), d)
    s2(g, 2, "label-1", "labelOf:", [ref(cat)], ok("catalogue"), d)
    s2(g, 2, "first-1", "firstOf:", [ref(cat)], ok(ref(entries[0])), d)
    s2(g, 2, "label-2", "labelOf:", [ref(entries[0])], ok(1), d)
    s2(g, 2, "label-3", "labelOf:", [ref(entries[0])], ok(1), declares(entries[0]))
    s2(g, 2, "imm-1", "isImmutable:", [ref(cat)], ok(True), declares(cat, "test"))
    root3 = g.homes[3].root
    s2(g, 2, "imm-2", "isImmutable:", [ref(root3)], ok(False), declares(root3, "test"))
    q_read(g, 2, "q-1", s2_query(g, 2, "sumOfLabelsIn:", [ref(cat)], d), 6)
    q_read(g, 2, "q-2", s2_query(g, 2, "firstOf:", [ref(cat)], d), ref(entries[0]))
    blob = graph(g, 2, "blob-1", "publishBlob:", [5], 1)[0]
    s2(g, 2, "label-4", "labelOf:", [ref(blob)], ok("blob"))
    q_read(g, 2, "q-3", {"receiver": blob, "selector": "isDeeplyImmutable", "args": [],
                         "declared": []}, True)


@fixture3
def a_v4_shop_2_chain_blob_holder(g: Group):
    """shop-2: home 3 publishes a chain of 3, a blob and a catalogue of 2; home 2 sums along the
    chain (6) through the closure of its first shelf, reads the blob's label, publishes a holder of
    the catalogue, declared for testing alone (§1.1.3: its flag decides), keeps it, and sums the
    kept holder's catalogue (3) and reads its label as queries; then keeps the catalogue, whose
    label sum and the count of tea keptLabelsAnd: answers."""
    two_shops(g, {"tea": 4})
    chain = graph(g, 3, "chain-1", "publishChainOf:", [3], 3)
    blob = graph(g, 3, "blob-1", "publishBlob:", [4], 1)[0]
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    holder = alloc(g, 2, 1)[0]
    s2(g, 2, "hold-1", "publishShelfHolding:", [ref(cat)], ok(ref(holder)), declares(cat, "test"),
       published=[holder])
    s2(g, 2, "along-1", "sumAlong:", [ref(chain[0])], ok(6), declares(chain[0]))
    s2(g, 2, "label-1", "labelOf:", [ref(blob)], ok("blob"), declares(blob))
    s2(g, 2, "keep-1", "keep:", [ref(holder)], ok(True))
    q_read(g, 2, "q-1", s2_query(g, 2, "sumOfKept", [], declares(cat)), 3)
    q_read(g, 2, "q-2", s2_query(g, 2, "labelOfKept", []), "holder")
    s2(g, 2, "keep-2", "keep:", [ref(cat)], ok(True))
    q_read(g, 2, "q-3", s2_query(g, 2, "keptLabelsAnd:", ["tea"], declares(cat)), [3, 4])


@fixture3
def a_v4_shop_2_kept(g: Group):
    """shop-2's kept (§1.2 rule 7, 'Local state can still choose'): testIfMarked: answers
    notMarked without sending to the catalogue, then, once publishMarkedShelf keeps a shelf, the
    catalogue's flag; the kept marked shelf's label and flag; keepFirstOf: keeps the catalogue's
    first entry, whose label a query reads; keepNewShelf keeps a mutable shelf of the home's own,
    which a query reads, tests and cannot relabel (mutationRequiresRequest); keep: keeps home 3's
    root, a mutable object, so countOfKept: fails with reason 3 declared for testing alone, and
    labelOfKept, as a request declared for reading, is rejected with reason 3."""
    g.home(2, "shop-2", initial={"items": {"tea": 4}}, group=1)
    g.home(3, "shop-2", group=2)
    g.open(2)
    g.open(3)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    root3 = g.homes[3].root
    s2(g, 2, "mark-0", "testIfMarked:", [ref(cat)], ok({"sym": "notMarked"}))
    graph(g, 2, "mark-1", "publishMarkedShelf", [], 1)
    s2(g, 2, "mark-2", "testIfMarked:", [ref(cat)], ok(True), declares(cat, "test"))
    q_read(g, 2, "q-1", s2_query(g, 2, "labelOfKept", []), "marked")
    q_read(g, 2, "q-2", s2_query(g, 2, "isKeptImmutable", []), True)
    s2(g, 2, "keep-1", "keepFirstOf:", [ref(cat)], ok(True), declares(cat))
    q_read(g, 2, "q-3", s2_query(g, 2, "labelOfKept", [], declares(cat)), 1)
    s2(g, 2, "keep-2", "keepNewShelf", [], ok(True))
    q_read(g, 2, "q-4", s2_query(g, 2, "labelOfKept", []), "kept")
    q_read(g, 2, "q-5", s2_query(g, 2, "isKeptImmutable", []), False)
    q_fail(g, 2, "q-6", s2_query(g, 2, "relabelKept", []), MRR)
    s2(g, 2, "keep-3", "keep:", [ref(root3)], ok(True))
    q = s2_query(g, 2, "countOfKept:", ["tea"], declares(root3, "test"))
    q_fail(g, 2, "q-7", q, failed(3, root3))
    q_fail(g, 2, "q-8", s2_query(g, 2, "relabelKept", [], declares(root3)), MRR)
    s2(g, 2, "label-k", "labelOfKept", [], rej(3, root3), declares(root3))
    q_read(g, 2, "q-9", s2_query(g, 2, "countOf:", ["tea"]), 4)


@fixture3
def a_v4_shop_2_refusals(g: Group):
    """§1.1.4's table, §1.1.3, §1.2 rules 5 and 7, R5.6: home 2 sends to home 3's root, declared
    (CrossHomeTransaction, 3) and undeclared (UndeclaredRead, 9); stores into home 3's catalogue,
    staged deeply immutable (ImmutabilityViolation, 4); reads it declared for testing alone (9);
    reads the root declared for testing alone (3); publishes holders of the root, staged mutable
    (4), and of the undeclared catalogue (9); tests an undeclared flag (9); as queries, stores
    (mutationRequiresRequest), reads undeclared (9) and reads a declared mutable object (3); and
    reads X of home 3, declared and never given out, NotYetPublished on home 3's observation."""
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    root3 = g.homes[3].root
    s2(g, 2, "r-1", "countAt:of:", [ref(root3), "tea"], rej(3, root3), declares(root3))
    s2(g, 2, "r-2", "countAt:of:", [ref(root3), "tea"], rej(9, root3))
    s2(g, 2, "r-3", "relabel:", [ref(cat)], rej(4, cat), declares(cat))
    s2(g, 2, "r-4", "labelOf:", [ref(cat)], rej(9, cat), declares(cat, "test"))
    s2(g, 2, "r-5", "labelOf:", [ref(root3)], rej(3, root3), declares(root3, "test"))
    s2(g, 2, "r-6", "publishShelfHolding:", [ref(root3)], rej(4, root3), declares(root3, "test"))
    s2(g, 2, "r-7", "publishShelfHolding:", [ref(cat)], rej(9, cat))
    s2(g, 2, "r-8", "isImmutable:", [ref(cat)], rej(9, cat))
    q_fail(g, 2, "q-1", s2_query(g, 2, "relabel:", [ref(cat)], declares(cat)), MRR)
    q_fail(g, 2, "q-2", s2_query(g, 2, "keep:", [ref(cat)]), MRR)
    q_fail(g, 2, "q-3", s2_query(g, 2, "sumOfLabelsIn:", [ref(cat)]), failed(9, cat))
    q_fail(g, 2, "q-4", s2_query(g, 2, "labelOf:", [ref(root3)], declares(root3)),
           failed(3, root3))
    x = oid_at(3, 900)
    k = key("erin", 8, "nyp-1")
    b = binding3("labelOf:", [ref(x)], g.homes[2].root, declares(x))
    g.invoke(2, "erin", 2, "nyp-1", "request", k, b)
    _, p = g.publication(3)
    g.complete(2, k, b, ("rejected", 10, [ref(x), 3, p]))
    g.reply(2, "nyp-1", g.resp(2, k))


@fixture3
def a_v4_shop_2_unnamed_objects(g: Group):
    """shop-2 'Shelves': home 2 reads the label of the second entry of home 3's catalogue, under
    the catalogue's declaration, as a request and as a query, before any result names that
    entry's OID: which object of the graph the OID is, the format leaves open, and the oracle takes
    the recorded answers (with a note)."""
    two_shops(g)
    cat, entries, _ = catalogue(g, 3, "cat-1", 2, 1)
    d = declares(cat)
    s2(g, 2, "label-1", "labelOf:", [ref(entries[1])], ok(2), d)
    q_read(g, 2, "q-1", s2_query(g, 2, "labelOf:", [ref(entries[1])], d), 2)


@fixture3
def a_v4_shop_2_kept_reads_as_requests(g: Group):
    """shop-2's reads of what is kept as requests (the format, 'Reads of what is kept'): home 3's
    catalogue kept at home 2, its label sum and the count of tea, its flag declared for testing;
    relabelKept as relabel: does to it, ImmutabilityViolation (4) declared for reading and
    UndeclaredRead (9) for testing alone; home 3's holder of its catalogue kept and summed through
    its closure; home 3's root kept, countOfKept: rejected with reason 3 declared for testing
    alone or for reading and 9 undeclared, relabelKept with 3 declared for reading or for testing
    alone (§1.1.4: what staging found of a declared object comes before the kind of its
    declaration)."""
    two_shops(g, {"tea": 4})
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    holder = alloc(g, 3, 1)[0]
    s2(g, 3, "hold-1", "publishShelfHolding:", [ref(cat)], ok(ref(holder)), published=[holder])
    root3 = g.homes[3].root
    s2(g, 2, "keep-1", "keep:", [ref(cat)], ok(True))
    s2(g, 2, "kla-1", "keptLabelsAnd:", ["tea"], ok([3, 4]), declares(cat))
    s2(g, 2, "kim-1", "isKeptImmutable", [], ok(True), declares(cat, "test"))
    s2(g, 2, "rel-1", "relabelKept", [], rej(4, cat), declares(cat))
    s2(g, 2, "rel-2", "relabelKept", [], rej(9, cat), declares(cat, "test"))
    s2(g, 2, "keep-2", "keep:", [ref(holder)], ok(True))
    s2(g, 2, "sok-1", "sumOfKept", [], ok(3), declares(holder))
    s2(g, 2, "keep-3", "keep:", [ref(root3)], ok(True))
    s2(g, 2, "cok-1", "countOfKept:", ["tea"], rej(3, root3), declares(root3, "test"))
    s2(g, 2, "cok-2", "countOfKept:", ["tea"], rej(3, root3), declares(root3))
    s2(g, 2, "cok-3", "countOfKept:", ["tea"], rej(9, root3))
    s2(g, 2, "rel-3", "relabelKept", [], rej(3, root3), declares(root3))
    s2(g, 2, "rel-4", "relabelKept", [], rej(3, root3), declares(root3, "test"))


@fixture3
def r_v4_shop_2_count_of_kept_undeclared_recorded_3(g: Group):
    """shop-2's countOfKept: as a request: home 3's root kept and not declared, recorded
    CrossHomeTransaction; a turn is rejected with reason 9 where it was not declared."""
    two_shops(g)
    root3 = g.homes[3].root
    s2(g, 2, "keep-1", "keep:", [ref(root3)], ok(True))
    g.mark("reject", s2(g, 2, "cok-1", "countOfKept:", ["tea"], rej(3, root3)))


@fixture3
def r_v4_shop_2_relabel_kept_committed(g: Group):
    """shop-2's relabelKept as a request, as relabel: does: home 3's catalogue kept, declared for
    reading and staged deeply immutable, committed; it is ImmutabilityViolation (4)."""
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    s2(g, 2, "keep-1", "keep:", [ref(cat)], ok(True))
    g.mark("reject", s2(g, 2, "rel-1", "relabelKept", [], ok(True), declares(cat)))


@fixture3
def r_v4_shop_2_sum_contradicted(g: Group):
    """shop-2: sumOfLabelsIn: of home 3's catalogue of 3 recorded 7; its labels sum to 6."""
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 3, 4)
    g.mark("reject", s2(g, 2, "sum-1", "sumOfLabelsIn:", [ref(cat)], ok(7), declares(cat)))


@fixture3
def r_v4_shop_2_mutable_recorded_undeclared(g: Group):
    """§1.1.4: countAt:of: home 3's root, declared, recorded UndeclaredRead; a declared mutable
    object is CrossHomeTransaction (3)."""
    two_shops(g)
    root3 = g.homes[3].root
    seq = s2(g, 2, "r-1", "countAt:of:", [ref(root3), "tea"], rej(9, root3), declares(root3))
    g.mark("reject", seq)


@fixture3
def r_v4_shop_2_undeclared_recorded_cross_home(g: Group):
    """§1.1.4, §1.2 rule 7: countAt:of: home 3's root, undeclared, recorded CrossHomeTransaction;
    an undeclared object is UndeclaredRead (9), whatever it is."""
    two_shops(g)
    root3 = g.homes[3].root
    g.mark("reject", s2(g, 2, "r-1", "countAt:of:", [ref(root3), "tea"], rej(3, root3)))


@fixture3
def r_v4_shop_2_store_into_immutable_committed(g: Group):
    """§1.1.3: relabel: home 3's catalogue, staged deeply immutable, committed; it is
    ImmutabilityViolation (4)."""
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    g.mark("reject", s2(g, 2, "r-1", "relabel:", [ref(cat)], ok(True), declares(cat)))


@fixture3
def r_v4_shop_2_query_that_stores_read(g: Group):
    """R5.6, §2.3: the query keep: answered with a read; a query that stores stops with
    mutationRequiresRequest."""
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    g.mark("reject", q_read(g, 2, "q-1", s2_query(g, 2, "keep:", [ref(cat)]), True))


@fixture3
def r_v4_shop_2_first_entry_two_oids(g: Group):
    """§1.1.1, shop-2 'Shelves': firstOf: the catalogue answers one OID, then another; an object
    has one OID."""
    two_shops(g)
    cat, entries, _ = catalogue(g, 3, "cat-1", 2, 1)
    d = declares(cat)
    s2(g, 2, "first-1", "firstOf:", [ref(cat)], ok(ref(entries[0])), d)
    g.mark("reject", s2(g, 2, "first-2", "firstOf:", [ref(cat)], ok(ref(entries[1])), d))


@fixture3
def r_v4_shop_2_read_before_publication(g: Group):
    """§1.2 rules 4 and 5: home 2 reads home 4's catalogue, of the same group, at an index before
    the catalogue's publication; staging could only have found nothing published."""
    g.home(2, "shop-2", group=1)
    g.home(4, "shop-2", group=1)
    g.open(2)
    g.open(4)
    cat = alloc(g, 4, 5)
    g.homes[4].next_oid -= 5
    seq = s2(g, 2, "sum-1", "sumOfLabelsIn:", [ref(cat[0])], ok(3), declares(cat[0]))
    g.mark("reject", seq)
    catalogue(g, 4, "cat-1", 2, 1)


@fixture3
def r_v4_shop_2_flag_recorded_false(g: Group):
    """§1.1.3 'The flag test reads no state': isImmutable: home 3's catalogue, declared for
    testing, recorded false; it was staged deeply immutable."""
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    seq = s2(g, 2, "imm-1", "isImmutable:", [ref(cat)], ok(False), declares(cat, "test"))
    g.mark("reject", seq)


@fixture3
def r_v4_shop_2_catalogue_result_unpublished(g: Group):
    """shop-2 'Shelves', §1.1.1: publishCatalogue:of: answers a reference to an OID its completion
    does not publish."""
    two_shops(g)
    oids = alloc(g, 3, 4)
    seq = s2(g, 3, "cat-1", "publishCatalogue:of:", [1, 1], ok(ref(oids[3])), published=oids[:3])
    g.mark("reject", seq)


@fixture3
def r_v4_shop_2_unpublished_but_published(g: Group):
    """§1.1.1, L2162, the format's 'Several groups': labelOf: home 3's catalogue at home 2, of
    another group, recorded NotYetPublished on an observation of home 3 after the catalogue's
    publication."""
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    k = key("erin", 8, "nyp-1")
    b = binding3("labelOf:", [ref(cat)], g.homes[2].root, declares(cat))
    g.invoke(2, "erin", 2, "nyp-1", "request", k, b)
    _, p = g.publication(3)
    g.mark("reject", g.complete(2, k, b, ("rejected", 10, [ref(cat), 3, p]))[0])
    g.reply(2, "nyp-1", g.resp(2, k))


@fixture3
def r_v4_shop_2_count_of_kept_undeclared_read(g: Group):
    """§1.1.4, shop-2's countOfKept:: home 3's root kept, declared for testing alone; the query
    failed UndeclaredRead, where a declared mutable object fails with reason 3."""
    two_shops(g)
    root3 = g.homes[3].root
    s2(g, 2, "keep-1", "keep:", [ref(root3)], ok(True))
    q = s2_query(g, 2, "countOfKept:", ["tea"], declares(root3, "test"))
    g.mark("reject", q_fail(g, 2, "q-1", q, failed(9, root3)))


# shop-2's publications of slices 5e5c and 5e6 (slice 5j's second round): links, leaves, holders.


def link(g: Group, home: int, token: str, label: int, x=None, declared=None) -> str:
    """publishLink: label holding: x at `home` (x an OID, or nil), its one new object the link."""
    o = alloc(g, home, 1)[0]
    held = None if x is None else ref(x)
    s2(g, home, token, "publishLink:holding:", [label, held], ok(ref(o)), declared, published=[o])
    return o


def leaves(g: Group, home: int, token: str, n: int) -> tuple:
    """publishLeaves: n at `home`: the root, a list and n leaves, 2 + n objects, under OIDs of the
    history's choosing (the format leaves them open); returns the root and the leaves' OIDs."""
    oids = graph(g, home, token, "publishLeaves:", [n], n + 2)
    return oids[0], oids[2:]


def holder_of(g: Group, home: int, token: str, x: str, declared=None) -> str:
    """publishHolderOf: x at `home`: the holder and its new list; returns the holder's OID."""
    oids = alloc(g, home, 2)
    s2(g, home, token, "publishHolderOf:", [ref(x)], ok(ref(oids[0])), declared, published=oids)
    return oids[0]


def links(g: Group, n: int) -> list:
    """A chain of `n` links alternating between homes 2 and 3 (the format: 'built by turns at
    each, every link holding the last link the other home published'), link i labelled i, each
    holding the one before, declared for testing (§1.1.3: its flag decides) or, from the third,
    for reading."""
    out = [link(g, 2, "link-1", 1)]
    for i in range(2, n + 1):
        mode = "test" if i < 3 else "read"
        out.append(link(g, 3 if i % 2 == 0 else 2, f"link-{i}", i, out[-1],
                        declares(out[-1], mode)))
    return out


@fixture3
def a_v4_shop_2_chain_of_links(g: Group):
    """shop-2's publishLink:holding: (slice 5e6), across homes of two groups: a chain of four
    links alternating between homes 2 and 3, labelled 1 to 4; sumAlong: the last (10) at home 2,
    declared, through its closure, which passes home 2's own third link (§1.2 rule 5: a member of
    the staging home is read from its state, and staging goes on through it); the same at home 3,
    its own last link declared, and as a query; the label of the last; sumAlong: home 2's own
    third link undeclared, UndeclaredRead (9) naming home 3's second, which it holds."""
    two_shops(g)
    chain = links(g, 4)
    last = chain[-1]
    s2(g, 2, "along-1", "sumAlong:", [ref(last)], ok(10), declares(last))
    s2(g, 3, "along-2", "sumAlong:", [ref(last)], ok(10), declares(last))
    q_read(g, 2, "q-1", s2_query(g, 2, "sumAlong:", [ref(last)], declares(last)), 10)
    s2(g, 2, "label-1", "labelOf:", [ref(last)], ok(4), declares(last))
    s2(g, 2, "along-3", "sumAlong:", [ref(chain[2])], rej(9, chain[1]))
    s2(g, 2, "along-4", "sumAlong:", [ref(chain[2])], ok(6), declares(chain[2]))


@fixture3
def a_v4_shop_2_leaves_and_holders(g: Group):
    """shop-2's publishLeaves: and publishHolderOf: (slice 5e5c): home 3 publishes three leaves;
    home 2, of another group, a holder of them, declared for reading; the holder's label sum (6)
    and first entry (home 3's first leaf, which binds its OID) at home 2, its own holder declared
    so that its closure covers home 3's leaves and read undeclared for firstOf:, which sends to the
    holder alone; the same at home 3, the holder declared, its entries home 3's own; a holder of
    the holder at home 3, whose sum and first entry are the leaves' at home 2; the leaves' sum and
    the first leaf's label through their closure; as queries, the holder's sum and first entry,
    and publishHolderOf: itself (mutationRequiresRequest, after its read)."""
    two_shops(g)
    root, leaf = leaves(g, 3, "leaves-1", 3)
    held = holder_of(g, 2, "hold-1", root, declares(root))
    s2(g, 2, "sum-1", "sumOfLabelsIn:", [ref(held)], ok(6), declares(held))
    s2(g, 2, "first-1", "firstOf:", [ref(held)], ok(ref(leaf[0])))
    s2(g, 2, "label-1", "labelOf:", [ref(held)], ok("holder"))
    s2(g, 3, "sum-2", "sumOfLabelsIn:", [ref(held)], ok(6), declares(held))
    s2(g, 3, "first-2", "firstOf:", [ref(held)], ok(ref(leaf[0])), declares(held))
    twice = holder_of(g, 3, "hold-2", held, declares(held))
    s2(g, 2, "sum-3", "sumOfLabelsIn:", [ref(twice)], ok(6), declares(twice))
    s2(g, 2, "first-3", "firstOf:", [ref(twice)], ok(ref(leaf[0])), declares(twice))
    s2(g, 2, "sum-4", "sumOfLabelsIn:", [ref(root)], ok(6), declares(root))
    s2(g, 2, "label-2", "labelOf:", [ref(leaf[0])], ok(1), declares(root))
    q_read(g, 3, "q-1", s2_query(g, 3, "sumOfLabelsIn:", [ref(held)], declares(held)), 6)
    q_read(g, 2, "q-2", s2_query(g, 2, "firstOf:", [ref(held)]), ref(leaf[0]))
    q_fail(g, 2, "q-3", s2_query(g, 2, "publishHolderOf:", [ref(root)], declares(root)), MRR)


@fixture3
def a_v4_shop_2_holder_and_link_refusals(g: Group):
    """§1.1.3, §1.1.4's table, §1.2 rules 5 and 7, for the publications of slices 5e5c and 5e6:
    publishHolderOf: home 3's catalogue undeclared (9) and declared for testing alone (9: a read
    of a deeply immutable object), and home 3's root declared for reading or testing alone (3);
    publishLink:holding: home 3's root declared for testing, staged mutable (4), and the
    undeclared catalogue (9); as queries, publishHolderOf: the declared root (3), publishLeaves:
    and publishLink:holding: nil (mutationRequiresRequest); and publishHolderOf: X of home 3,
    declared and never given out, NotYetPublished on home 3's observation."""
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    root3 = g.homes[3].root
    s2(g, 2, "h-1", "publishHolderOf:", [ref(cat)], rej(9, cat))
    s2(g, 2, "h-2", "publishHolderOf:", [ref(cat)], rej(9, cat), declares(cat, "test"))
    s2(g, 2, "h-3", "publishHolderOf:", [ref(root3)], rej(3, root3), declares(root3))
    s2(g, 2, "h-4", "publishHolderOf:", [ref(root3)], rej(3, root3), declares(root3, "test"))
    s2(g, 2, "l-1", "publishLink:holding:", [5, ref(root3)], rej(4, root3),
       declares(root3, "test"))
    s2(g, 2, "l-2", "publishLink:holding:", [5, ref(cat)], rej(9, cat))
    q = s2_query(g, 2, "publishHolderOf:", [ref(root3)], declares(root3))
    q_fail(g, 2, "q-1", q, failed(3, root3))
    q_fail(g, 2, "q-2", s2_query(g, 2, "publishLeaves:", [2]), MRR)
    q_fail(g, 2, "q-3", s2_query(g, 2, "publishLink:holding:", [1, None]), MRR)
    x = oid_at(3, 900)
    k = key("erin", 8, "nyp-1")
    b = binding3("publishHolderOf:", [ref(x)], g.homes[2].root, declares(x))
    g.invoke(2, "erin", 2, "nyp-1", "request", k, b)
    _, p = g.publication(3)
    g.complete(2, k, b, ("rejected", 10, [ref(x), 3, p]))
    g.reply(2, "nyp-1", g.resp(2, k))


@fixture3
def r_v4_shop_2_sum_along_links_contradicted(g: Group):
    """shop-2's publishLink:holding:: sumAlong: a chain of three links alternating between homes
    2 and 3 recorded 7; its labels sum to 6."""
    two_shops(g)
    last = links(g, 3)[-1]
    g.mark("reject", s2(g, 3, "along-1", "sumAlong:", [ref(last)], ok(7), declares(last)))


@fixture3
def r_v4_shop_2_holder_first_its_own(g: Group):
    """shop-2's publishHolderOf:: firstOf: the holder answers an OID that the holder's own
    publication published; the format: "firstOf: it answers x's first entry", an object that
    home 3's publication of the leaves published (§1.1.1: an object has one OID)."""
    two_shops(g)
    root, _ = leaves(g, 3, "leaves-1", 2)
    oids = alloc(g, 2, 2)
    s2(g, 2, "hold-1", "publishHolderOf:", [ref(root)], ok(ref(oids[0])), declares(root),
       published=oids)
    g.mark("reject", s2(g, 2, "first-1", "firstOf:", [ref(oids[0])], ok(ref(oids[1]))))


@fixture3
def r_v4_shop_2_link_holding_mutable_committed(g: Group):
    """§1.1.3 'The frozen graph must be closed over immutable objects': publishLink:holding: home
    3's root, declared for testing and staged mutable, committed; it is ImmutabilityViolation
    (4)."""
    two_shops(g)
    root3 = g.homes[3].root
    o = alloc(g, 2, 1)[0]
    seq = s2(g, 2, "l-1", "publishLink:holding:", [1, ref(root3)], ok(ref(o)),
             declares(root3, "test"), published=[o])
    g.mark("reject", seq)


@fixture3
def r_v4_shop_2_holder_of_mutable_recorded_4(g: Group):
    """§1.1.4, the format's publishHolderOf: ("its outcomes are the reads'"): a holder of home 3's
    root, declared for reading, recorded ImmutabilityViolation; reading a declared mutable object
    of another home is CrossHomeTransaction (3)."""
    two_shops(g)
    root3 = g.homes[3].root
    seq = s2(g, 2, "h-1", "publishHolderOf:", [ref(root3)], rej(4, root3), declares(root3))
    g.mark("reject", seq)


# ----- slice tessera-oracle-v5: version 5, the dependency set (TESSERA v1.6 §1.3 L582) ---------


def v5(g: Group):
    """Makes `g` a version 5 history (TM5's slice 5q): version 4's layout, a home opened without a
    group of group 1, each completion's dependencies, publicationObservation."""
    g.version = 5


def stock_request(g: Group, home: int, token: str, selector: str, args: list, outcome, **kw):
    """A stock-1 request to `home`'s root under alice's session, answered with its receipt;
    returns the completion's seq."""
    k, b = key("alice", 5, token), binding3(selector, args, g.homes[home].root)
    return g_request(g, home, "alice", 1, token, k, b, outcome, **kw)


SOLD_OUT_REJECTION = ("rejected", 1, SOLD_OUT)


@fixture3
def a_v5_one_home(g: Group):
    """Version 5, one home in one group (the format: version 4's layout whatever the shape). Each
    completion names the root, which holds the count (§1.3 L582): a replenishment and a sale that
    change it, named with the version each read, which changes after each (the format: the
    version the home's prefix gave it); two sales recorded sold out, read-only and named with
    one version, no completion between them changing the root; a rejection's dependencies as a
    commit's (L583); a lookup and a strict read; a replenishment that reads the new version."""
    v5(g)
    h = g.home(2)
    g.open(2)
    stock_request(g, 2, "r-1", "replenish:", [1], ("committed", 1, []))
    stock_request(g, 2, "o-1", "sellOneFor:", ["o-1"], ("committed", 0, [ship("o-1")]))
    stock_request(g, 2, "o-2", "sellOneFor:", ["o-2"], SOLD_OUT_REJECTION)
    stock_request(g, 2, "o-3", "sellOneFor:", ["o-3"], SOLD_OUT_REJECTION)
    k = key("alice", 5, "o-2")
    g.invoke(2, "alice", 1, "o-2b", "lookup", k, binding3("sellOneFor:", ["o-2"], h.root))
    g.status(2, k, 2)
    g.reply(1, "o-2b", g.resp(2, k))
    q = h.count()
    g.invoke(2, "dave", 5, "d-1", "query", query=q)
    _, r = g.read(2, 0, q)
    g.reply(5, "d-1", {"kind": "read", "result": 0, "revision": r})
    stock_request(g, 2, "r-2", "replenish:", [2], ("committed", 2, []))


@fixture3
def a_v5_two_groups(g: Group):
    """a_v4_two_groups written as version 5: the ObjectGone rejection at home 2 of a send to X of
    home 3 names no dependency (an object of another home is not in the set, §1.3 L582), and
    home 3's observation of publication is a publicationObservation (TESSERA v1.6 L918)."""
    v5(g)
    a_v4_two_groups(g)


@fixture3
def a_v5_publication_observations(g: Group):
    """a_v3_publication_observations written as version 5, one group of two homes: each
    observation of publication typed publicationObservation (TESSERA v1.6 L918)."""
    v5(g)
    a_v3_publication_observations(g)


@fixture3
def a_v5_shop_2_own_objects(g: Group):
    """shop-2 in version 5, one home in one group: what it reads, tests and stores into of its
    own is in each dependency set (§1.3 L582): a blob it publishes (not a dependency of its own
    publication), read and tested; a marked shelf kept (the shop's state stored into), whose kept
    state testIfMarked: reads before it tests the blob's flag; a kept new shelf, relabelled
    (changed and named), whose label a later read takes at its new version; a shipment of an absent
    label, rejected, read-only."""
    v5(g)
    g.home(2, "shop-2", initial={"items": {"tea": 2}})
    g.open(2)
    root = g.homes[2].root
    blob = graph(g, 2, "blob-1", "publishBlob:", [3], 1)[0]
    s2(g, 2, "label-1", "labelOf:", [ref(blob)], ok("blob"))
    s2(g, 2, "imm-1", "isImmutable:", [ref(blob)], ok(True))
    s2(g, 2, "mark-0", "testIfMarked:", [ref(blob)], ok({"sym": "notMarked"}))
    graph(g, 2, "mark-1", "publishMarkedShelf", [], 1)
    s2(g, 2, "mark-2", "testIfMarked:", [ref(blob)], ok(True))
    shelf = alloc(g, 2, 1)[0]
    s2(g, 2, "keep-1", "keepNewShelf", [], ok(True), published=[shelf])
    s2(g, 2, "relabel-1", "relabelKept", [], ok(True), changed=[shelf], reads=[root])
    s2(g, 2, "label-2", "labelOfKept", [], ok("relabelled"), reads=[root, shelf])
    s2(g, 2, "ship-1", "ship:of:", [1, "coffee"], ("rejected", 1, NOT_FOUND), changed=[])


@fixture3
def r_v5_changed_not_a_dependency(g: Group):
    """§1.3 L582, the format ("Every object of changed is in it"): a shop's stock:count: changes
    its root and its map of items, and names the root alone."""
    v5(g)
    g.home(2, "shop-1")
    g.open(2)
    h = g.homes[2]
    seq = g_request(g, 2, "carol", 1, "s-1", key("carol", 6, "s-1"),
                    binding3("stock:count:", ["tea", 2], h.root), ("committed", 2, []),
                    changed=[h.root, h.items], deps=[g.dependency(h.root)])
    g.mark("reject", seq)


@fixture3
def r_v5_dependency_it_publishes(g: Group):
    """The format ("Not in it: what the evaluation published"), §1.3 L582: a shop's
    publishNew:count: names the object it publishes among its dependencies."""
    v5(g)
    g.home(2, "shop-1")
    g.open(2)
    x = oid_at(2, 3)
    seq = g_request(g, 2, "carol", 1, "p-1", key("carol", 6, "p-1"),
                    binding3("publishNew:count:", ["item", 1], g.homes[2].root),
                    ("committed", ref(x), []), published=[x], changed=[],
                    deps=[g.dependency(x)])
    g.mark("reject", seq)


@fixture3
def r_v5_dependency_of_another_home(g: Group):
    """§1.3 L582 ("An object staged from another home is not in it"): a sale at home 2 names home
    3's root, of the same group, beside its own."""
    v5(g)
    g.home(2, initial={"count": 1})
    g.home(3)
    g.open(2)
    g.open(3)
    deps = [g.dependency(g.homes[2].root), g.dependency(g.homes[3].root)]
    seq = stock_request(g, 2, "o-1", "sellOneFor:", ["o-1"], ("committed", 0, [ship("o-1")]),
                        deps=deps)
    g.mark("reject", seq)


@fixture3
def r_v5_dependency_twice(g: Group):
    """§1.3 L582 ("counted once"), the format ("once"): a replenishment names the root twice."""
    v5(g)
    g.home(2)
    g.open(2)
    root = g.homes[2].root
    seq = stock_request(g, 2, "r-1", "replenish:", [1], ("committed", 1, []),
                        deps=[g.dependency(root), g.dependency(root)])
    g.mark("reject", seq)


@fixture3
def r_v5_dependencies_out_of_order(g: Group):
    """The format ("in the order of their OIDs' bytes"): a shop's stock:count: names its map of
    items before its root, whose OID is the lower."""
    v5(g)
    g.home(2, "shop-1")
    g.open(2)
    h = g.homes[2]
    seq = g_request(g, 2, "carol", 1, "s-1", key("carol", 6, "s-1"),
                    binding3("stock:count:", ["tea", 2], h.root), ("committed", 2, []),
                    changed=[h.root, h.items],
                    deps=[g.dependency(h.items), g.dependency(h.root)])
    g.mark("reject", seq)


@fixture3
def r_v5_versions_differ_without_change(g: Group):
    """The format ("two dependencies on one object with no completion between them that changed it
    name the same version"), §2.1 L925: two sales recorded sold out name two versions of the root,
    and nothing changed it between them."""
    v5(g)
    g.home(2)
    g.open(2)
    root = g.homes[2].root
    stock_request(g, 2, "o-1", "sellOneFor:", ["o-1"], SOLD_OUT_REJECTION)
    other = {"oid": root, "version": h384(b"another version")[:16].hex()}
    seq = stock_request(g, 2, "o-2", "sellOneFor:", ["o-2"], SOLD_OUT_REJECTION, deps=[other])
    g.mark("reject", seq)


@fixture3
def r_v5_dependency_not_published(g: Group):
    """§1.3 L582 ("each published object of the turn's own home"): a replenishment names, beside
    the root, an OID of the leader's block under which nothing is published."""
    v5(g)
    g.home(2)
    g.open(2)
    root = g.homes[2].root
    x = oid_at(2, 50)
    seq = stock_request(g, 2, "r-1", "replenish:", [1], ("committed", 1, []),
                        deps=[g.dependency(root), g.dependency(x)])
    g.mark("reject", seq)


@fixture3
def r_v5_sale_without_dependencies(g: Group):
    """§1.3 L582, stock-1: a sale reads the count in every outcome, which a published object of
    the home holds; one recorded sold out names no dependency."""
    v5(g)
    g.home(2)
    g.open(2)
    seq = stock_request(g, 2, "o-1", "sellOneFor:", ["o-1"], SOLD_OUT_REJECTION, deps=[])
    g.mark("reject", seq)


@fixture3
def r_v5_shop_2_read_without_its_shelf(g: Group):
    """§1.3 L582, shop-2: labelOf: reads its argument, a blob the home published, and names the
    root alone."""
    v5(g)
    g.home(2, "shop-2")
    g.open(2)
    root = g.homes[2].root
    blob = graph(g, 2, "blob-1", "publishBlob:", [3], 1)[0]
    g.mark("reject", s2(g, 2, "label-1", "labelOf:", [ref(blob)], ok("blob"), reads=[root]))


@fixture3
def r_v5_dependency_set_refusal_unfounded(g: Group):
    """Appendix A L3332, §2.5 row 1: a request refused LimitExceeded(dependencySet) at a home
    whose whole log publishes one object, so no dependency set there passes 10,000."""
    v5(g)
    g.home(2)
    g.open(2)
    k, b = key("alice", 5, "r-1"), binding3("replenish:", [1], g.homes[2].root)
    g.invoke(2, "alice", 1, "r-1", "request", k, b)
    reason = "LimitExceeded(dependencySet)"
    g.mark("reject", g.reply(1, "r-1", {"kind": "notAdmitted", "reason": reason}))


def unpublished_query(g: Group, detail_of) -> tuple[str, int]:
    """Version 5, stock-1 at home 2: a sale to X, an OID of the home's first range under which
    nothing is published, rejected NotYetPublished naming home 2 and its revision (§1.2 rule 5
    'The decision'), naming no dependency (it read no published object of the home, §1.3 L582);
    then a strict query to X failing at its NoOp, its detail `detail_of(x, revision)`. Returns X
    and the reply's seq."""
    v5(g)
    g.home(2)
    g.open(2)
    x = oid_at(2, 900)
    at_own_home(g, 1, *send_to(x, "bob", 6, "order-x"))
    q = {"receiver": x, "selector": "count", "args": [], "declared": declares(x)}
    g.invoke(2, "dave", 5, "d-1", "query", query=q)
    _, p = g.noop(2)
    detail = detail_of(x, p)
    return x, g.reply(5, "d-1", {"kind": "queryFailed", "reason": 10, "detail": detail})


@fixture3
def a_v5_unpublished_details(g: Group):
    """The format's responses (a detail of reasons 5, 10 and 11 is the array of R7's elements, the
    reference written as one; so is a completion's and a query failure's), in version 5: a
    rejection and a query failure, NotYetPublished for an OID of the home's own range, each its
    detail [X, 2, revision] (edition 18 R7)."""
    unpublished_query(g, lambda x, p: [ref(x), 2, p])


@fixture3
def r_v5_query_failure_detail_a_reference(g: Group):
    """Edition 18 R7, the format's responses: a query failure NotYetPublished whose detail is the
    reference alone, not R7's [reference, homeId, position]."""
    _, seq = unpublished_query(g, lambda x, p: ref(x))
    g.mark("reject", seq)


@fixture3
def m_v5_publication_as_strict_observation(g: Group):
    """The reader, TESSERA v1.6 L918: an observation of publication typed strictObservation in
    version 5, which types it publicationObservation."""
    v5(g)
    g.home(2)
    g.open(2)
    seq, _ = g.entry(2, "strictObservation", {"observation": "publication"})
    g.mark("line", seq + 1)


@fixture3
def m_v5_completion_without_dependencies(g: Group):
    """The reader: a completion of version 5 without its dependencies (always present)."""
    v5(g)
    g.home(2)
    g.open(2)
    seq = stock_request(g, 2, "r-1", "replenish:", [1], ("committed", 1, []))
    del g.events[seq - 1]["record"]["dependencies"]
    g.mark("line", seq + 1)


# ----- slice tessera-checker-gaps: version 6, the identity authority's reservations as events ---


def v6(g: Group):
    """Makes `g` a version 6 history (slice tessera-checker-gaps): version 5's, with every further
    range the identity authority reserves to a home (number 2 onward) as a `reservation` event."""
    g.version = 6


SECOND = [FIRST_RANGE_END + 1, 2 * FIRST_RANGE_END]
THIRD = [2 * FIRST_RANGE_END + 1, 3 * FIRST_RANGE_END]
# An OID of home 3's second range of OIDs.
W3 = oid_at(3, FIRST_RANGE_END + 5000)


def two_stocks(g: Group):
    """Version 6, homes 2 and 3 of group 1, each stock-1, opened."""
    v6(g)
    g.home(2)
    g.home(3)
    g.open(2)
    g.open(3)


@fixture3
def a_v6_unpublished_reserved_elsewhere(g: Group):
    """TESSERA v1.6 §1.2 rule 5 'An OID that no home holds', 'Looked up at once' (§7.2 L2293),
    §1.1.2: the identity authority reserves home 3 its second range of OIDs, which home 3's log
    never holds; a sale at home 2 to W of that range, declared, is NotYetPublished naming home 3
    on its observation of publication (version 5 could not decide it: W lay in no range its
    history showed). The authority then reserves home 3 a third range, which home 3's log takes
    (rangeReservation 3): a home's log need not hold every range reserved to it."""
    two_stocks(g)
    g.reserve(3, "oids", SECOND)
    awaits(g, 2, 1, "b-1", *send_to(W3, "bob", 6, "order-w"), 10, 3)
    g.reserve(3, "oids", THIRD)
    g.entry(3, "rangeReservation", {"kind": "oids", "number": 3, "range": THIRD})


@fixture3
def a_v6_reserved_during_the_attempt(g: Group):
    """TESSERA v1.6 §1.2 rule 5 'The lookup', 'The decision': two sales at home 2 to W, an OID of
    no reserved range when both are invoked; the identity authority then reserves W's range to
    home 3, before either is decided. One lookup found it (NotYetPublished naming home 3 on its
    observation, the reservation before the reply), the other was answered before it
    (NotYetPublished naming home 2 and the revision of its state): both are accepted, since the
    history does not show when each lookup was answered."""
    two_stocks(g)
    k1, b1 = send_to(W3, "bob", 6, "order-w")
    k2, b2 = send_to(W3, "carol", 7, "order-w2")
    g.invoke(2, "bob", 1, "b-1", "request", k1, b1)
    g.invoke(2, "carol", 2, "c-1", "request", k2, b2)
    g.reserve(3, "oids", SECOND)
    _, p = g.publication(3)
    unpublished(g, 2, k1, b1, 10, 3, p)
    unpublished(g, 2, k2, b2, 10, 2, g.homes[2].revision)
    g.reply(1, "b-1", g.resp(2, k1))
    g.reply(2, "c-1", g.resp(2, k2))


@fixture3
def a_v6_two_groups(g: Group):
    """a_v4_two_groups written as version 6, no further range reserved: home 3's first range of
    OIDs, the header's, holds X, which home 2's ObjectGone names."""
    v6(g)
    a_v4_two_groups(g)


@fixture3
def r_v6_unpublished_unreserved(g: Group):
    """TESSERA v1.6 §1.2 rule 5 'The decision', §1.1.2: a_v6_unpublished_reserved_elsewhere's sale
    with no reservation of W's range: NotYetPublished naming home 3 for an OID in no range
    reserved to it (the accepted form names home 2)."""
    two_stocks(g)
    k, b = send_to(W3, "bob", 6, "order-w")
    g.mark("reject", awaits(g, 2, 1, "b-1", k, b, 10, 3))


@fixture3
def r_v6_reserved_after_the_reply(g: Group):
    """The format's 'OIDs and reservations' (version 6), §1.2 rule 5 'The lookup': NotYetPublished
    naming home 3 for W, whose range the identity authority reserves to home 3 only after the
    reply that records the decision: no lookup made before the decision could name home 3."""
    two_stocks(g)
    k, b = send_to(W3, "bob", 6, "order-w")
    g.mark("reject", awaits(g, 2, 1, "b-1", k, b, 10, 3))
    g.reserve(3, "oids", SECOND)


@fixture3
def r_v6_own_home_for_reserved_range(g: Group):
    """TESSERA v1.6 §1.2 rule 5 'The fact', 'Looked up at once' (§7.2 L2293): the identity
    authority reserves W's range to home 3, whose log never holds it; a sale at home 2 to W,
    invoked after, is NotYetPublished naming home 2: the lookup, made after the attempt began,
    finds W of home 3, so the rejection names home 3 on its observation."""
    two_stocks(g)
    g.reserve(3, "oids", SECOND)
    k, b = send_to(W3, "bob", 6, "order-w")
    g.mark("reject", at_own_home(g, 1, k, b))


@fixture3
def r_v6_range_reservation_without_event(g: Group):
    """The format's 'Events' (version 6), §1.1.1: home 3's log takes its second range of OIDs
    (rangeReservation 2) before the identity authority's event reserves it to the home."""
    two_stocks(g)
    g.mark("reject", reserve_second(g, 3)[0])
    g.reserve(3, "oids", SECOND)


@fixture3
def r_v6_reservation_out_of_order(g: Group):
    """The format's 'Events': the identity authority's first further reservation to home 3
    numbered 3, where the header's first is number 1."""
    two_stocks(g)
    g.mark("reject", g.reserve(3, "oids", SECOND, number=3))


@fixture3
def r_v6_reservation_overlaps(g: Group):
    """§1.1.1 (the identity authority reserves disjoint ranges): home 3's second range of OIDs
    overlaps its first, the header's."""
    two_stocks(g)
    g.mark("reject", g.reserve(3, "oids", [FIRST_RANGE_END, 2 * FIRST_RANGE_END]))


@fixture3
def r_v6_reservation_given_twice(g: Group):
    """The format's 'Events' ("One event per range: the authority answering a number it already
    reserved again writes none"), §1.1.1: two events of home 3's second range of effect IDs."""
    two_stocks(g)
    rng = [(1 << 16) + 1, 1 << 17]
    g.reserve(3, "effectIds", rng)
    g.mark("reject", g.reserve(3, "effectIds", rng, number=2))


@fixture3
def a_v6_shop_2_republish(g: Group):
    """shop-2's republish: (version 6), publishDeeplyImmutable sent to x (§1.1.3 'No in-place
    conversion', 'The same in every home', L324-L325, L342; §1.1.4 L365; §7.2 L2380-L2383): home
    3's catalogue, staged deeply immutable under a declaration for testing alone and for reading,
    answered unchanged, committing and publishing nothing; home 3's root, a published mutable
    object declared for testing alone and for reading, ImmutabilityViolation (not
    CrossHomeTransaction), and undeclared UndeclaredRead, as is the undeclared catalogue; home 2's
    own blob answered unchanged and its root ImmutabilityViolation; X of home 3, declared for
    testing and never given out, NotYetPublished on home 3's observation of publication, and Y of
    home 2's own block NotYetPublished naming home 2 and its state (§7.2 L2239)."""
    v6(g)
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    root2, root3 = g.homes[2].root, g.homes[3].root
    s2(g, 2, "rep-1", "republish:", [ref(cat)], ok(ref(cat)), declares(cat, "test"), changed=[])
    s2(g, 2, "rep-2", "republish:", [ref(cat)], ok(ref(cat)), declares(cat), changed=[])
    s2(g, 2, "rep-3", "republish:", [ref(root3)], rej(4, root3), declares(root3, "test"))
    s2(g, 2, "rep-4", "republish:", [ref(root3)], rej(4, root3), declares(root3))
    s2(g, 2, "rep-5", "republish:", [ref(root3)], rej(9, root3))
    s2(g, 2, "rep-6", "republish:", [ref(cat)], rej(9, cat))
    blob = graph(g, 2, "blob-1", "publishBlob:", [2], 1)[0]
    s2(g, 2, "rep-7", "republish:", [ref(blob)], ok(ref(blob)), changed=[])
    s2(g, 2, "rep-8", "republish:", [ref(root2)], rej(4, root2))
    x, y = oid_at(3, 900), oid_at(2, 900)
    k, b = key("erin", 8, "rep-9"), binding3("republish:", [ref(x)], root2, declares(x, "test"))
    g.invoke(2, "erin", 2, "rep-9", "request", k, b)
    _, p = g.publication(3)
    g.complete(2, k, b, ("rejected", 10, [ref(x), 3, p]))
    g.reply(2, "rep-9", g.resp(2, k))
    k, b = key("erin", 8, "rep-10"), binding3("republish:", [ref(y)], root2)
    g.invoke(2, "erin", 2, "rep-10", "request", k, b)
    g.complete(2, k, b, ("rejected", 10, [ref(y), 2, g.homes[2].revision]))
    g.reply(2, "rep-10", g.resp(2, k))


@fixture3
def r_v6_shop_2_republish_mutable_committed(g: Group):
    """§1.1.3 'No in-place conversion': republish: of home 2's own root, a published mutable
    object, committed answering it; it is ImmutabilityViolation (4)."""
    v6(g)
    two_shops(g)
    root2 = g.homes[2].root
    g.mark("reject", s2(g, 2, "rep-1", "republish:", [ref(root2)], ok(ref(root2)), changed=[]))


@fixture3
def r_v6_shop_2_republish_cross_home_recorded_3(g: Group):
    """§1.1.3 'The same in every home' (L325), §1.1.4 L365, §7.2 L2380-L2381: republish: of home
    3's root, declared for reading and staged mutable, recorded CrossHomeTransaction (3); the
    primitive is no send to its receiver for §1.1.4's table, and the turn is ImmutabilityViolation
    (4)."""
    v6(g)
    two_shops(g)
    root3 = g.homes[3].root
    g.mark("reject", s2(g, 2, "rep-1", "republish:", [ref(root3)], rej(3, root3), declares(root3)))


@fixture3
def r_v6_shop_2_republish_publishes(g: Group):
    """§1.1.3 'No in-place conversion' (the receiver answered unchanged), the format ('publishing
    nothing'): republish: of home 3's catalogue, staged deeply immutable, committed answering it
    and publishing an object of its own."""
    v6(g)
    two_shops(g)
    cat, _, _ = catalogue(g, 3, "cat-1", 2, 1)
    seq = s2(g, 2, "rep-1", "republish:", [ref(cat)], ok(ref(cat)), declares(cat, "test"),
             published=alloc(g, 2, 1), changed=[])
    g.mark("reject", seq)


@fixture3
def m_v5_reservation_event(g: Group):
    """The reader: an event of kind reservation, which version 6 adds, in a version 5 history."""
    v5(g)
    g.home(2)
    g.open(2)
    g.mark("line", g.reserve(2, "oids", SECOND) + 1)

# ----- slice tessera-checker-v7: version 7, the closure of a certified range of sessions --------


def v7(g: Group):
    """Makes `g` a version 7 history (slice tessera-checker-v7): version 6's, with the
    `sessionControl` record `closeRange` (TESSERA v1.6 §1.5 L832, L865 to L867)."""
    g.version = 7


# Half a T_retire and a little more: two of them, with an inclusion's 0.1 s between, credit
# T_retire after the rate bound 1.01; one does not (§1.5 'Credited time').
HALF_SPAN = RETIRE_SPAN // 2


def one_stock(g: Group) -> Home:
    """Version 7, home 2 of group 1, stock-1, opened."""
    v7(g)
    h = g.home(2)
    g.open(2)
    return h


def lookup_closed(g: Group, h: Home, conn: int, session: int, retired: bool = False) -> int:
    """A lookup of a gap token of `session` at home 2, its observation and its reply: ClosedSession
    (R8's 3), or where `retired` SessionRetired with NoAdmissions (6); returns the reply's seq."""
    k = key("dave", session, f"gap-{session}")
    attempt = f"g-{session}"
    g.invoke(2, "dave", conn, attempt, "lookup", k, binding3("sellOneFor:", [k["token"]], h.root))
    g.status(2, k, 6 if retired else 3)
    response = (
        {"kind": "sessionRetired", "disposition": "noAdmissions"}
        if retired
        else {"kind": "closedSession"}
    )
    return g.reply(conn, attempt, response)


def closed_alone_then_range(g: Group, alone: int) -> Home:
    """Home 2: carol's close of her session `alone` at her request, on a statement of issuance
    (the home has no record of it), then its verified inclusion and half T_retire; the range
    [5, 9], which the home asks the authority for itself (§1.5 L882), with no close invoked; its
    inclusion and half T_retire again: T_retire is credited since the first inclusion and not
    since the range's."""
    h = one_stock(g)
    g.close_request(2, "carol", 3, "c-1", alone, False)
    g.close(2, alone)
    g.reply(3, "c-1", {"kind": "closed"})
    g.include(2)
    g.tick(2, HALF_SPAN)
    g.close_range(2, 5, 9)
    g.include(2)
    g.tick(2, HALF_SPAN)
    return h


@fixture3
def a_v7_close_range_unseen(g: Group):
    """TESSERA v1.6 §1.5 'Evidence for closing a session at a home' (L832), L865 to L867, §1.4 rule
    4: bob's session 6 is recorded by a replenishment; the home then closes the certified range
    [5, 9], sessions it never saw among them, with no close invoked for it but the authority's
    certified close of session 8 (a closed answer stands at the range). Gap tokens of sessions 5
    and 9, the range's bounds, and of bob's session 6 are ClosedSession, a request of session 7 is
    answered ClosedSession, bob's completed key its receipt, and a key of session 10, outside the
    range, Unrecorded. The authority's close of session 8 again finds it closed and commits nothing
    more; its certified close of session 12 alone is the range [12, 12] (L832: a range of one)."""
    h = one_stock(g)
    kb, bb = key("bob", 6, "restock-b"), binding3("replenish:", [1], h.root)
    g_request(g, 2, "bob", 1, "b-1", kb, bb, ("committed", 1, []))
    g.close_request(2, "authority", 4, "c-1", 8, True)
    g.close_range(2, 5, 9)
    g.reply(4, "c-1", {"kind": "closed"})
    for conn, session in ((5, 5), (6, 9), (7, 6)):
        lookup_closed(g, h, conn, session)
    k7 = key("erin", 7, "order-e")
    g.invoke(2, "erin", 8, "e-1", "request", k7, binding3("sellOneFor:", ["order-e"], h.root))
    g.status(2, k7, 3)
    g.reply(8, "e-1", {"kind": "closedSession"})
    g.invoke(2, "bob", 1, "b-2", "lookup", kb, bb)
    g.status(2, kb, 1)
    g.reply(1, "b-2", g.resp(2, kb))
    k10 = key("dave", 10, "gap-10")
    g.invoke(2, "dave", 9, "g-10", "lookup", k10, binding3("sellOneFor:", ["gap-10"], h.root))
    _, r = g.status(2, k10, 0)
    g.reply(9, "g-10", {"kind": "unrecorded", "revision": r})
    g.close_request(2, "authority", 4, "c-2", 8, True)
    g.reply(4, "c-2", {"kind": "closed"})
    g.close_request(2, "authority", 4, "c-3", 12, True)
    g.close_range(2, 12, 12)
    g.reply(4, "c-3", {"kind": "closed"})


@fixture3
def a_v7_compaction_from_own_close(g: Group):
    """§1.5 L866 ("A session already closed there ... keeps that closure and the delay that runs
    from it"), condition 4 ("since verified inclusion ... of the SessionClose transition that first
    closed the session"): carol's session 6, closed alone, then the certified range [5, 9] that
    holds it; session 6 compacted with NoAdmissions once T_retire is credited since the inclusion
    of its own close, though not since the range's, and a key of it SessionRetired; session 7,
    which the range first closed, still ClosedSession. A home that measured from the range would
    compact later, which no rule of the history forbids (compare
    r_v7_compaction_before_the_range_delay)."""
    h = closed_alone_then_range(g, 6)
    g.compact(2, 6, "noAdmissions")
    lookup_closed(g, h, 5, 6, retired=True)
    lookup_closed(g, h, 6, 7)


@fixture3
def a_v7_range_at_one_home(g: Group):
    """§1.1.2, §1.5 ("A session is open at a home until the home closes it", §1.4 'Open sessions';
    a home closes on the certification it holds, L825): home 2 closes the certified range [5, 9];
    home 3, which holds no certification of it, still admits erin's key of session 7 after that,
    while a gap token of session 7 at home 2 is ClosedSession."""
    v7(g)
    h2, h3 = g.home(2), g.home(3)
    g.open(2)
    g.open(3)
    g.close_range(2, 5, 9)
    k, b = key("erin", 7, "restock-e"), binding3("replenish:", [1], h3.root)
    g_request(g, 3, "erin", 1, "e-1", k, b, ("committed", 1, []))
    lookup_closed(g, h2, 2, 7)


@fixture3
def r_v7_compaction_before_the_range_delay(g: Group):
    """§1.5 condition 4, L868 ("each measured from verified inclusion of the SessionClose that first
    covered that ID"): a_v7_compaction_from_own_close with carol's session 4, outside the range,
    closed alone in place of session 6: the range [5, 9] first closes session 6, and its compaction
    comes once T_retire is credited since an inclusion before the range, not since the range's."""
    closed_alone_then_range(g, 4)
    g.mark("reject", g.compact(2, 6, "noAdmissions")[0])


def range_again(g: Group) -> Home:
    """Home 2: the range [5, 9], its inclusion and half T_retire; the same range again, and the
    wider range [3, 12] that contains it; their inclusion and half T_retire again."""
    h = one_stock(g)
    g.close_range(2, 5, 9)
    g.include(2)
    g.tick(2, HALF_SPAN)
    g.close_range(2, 5, 9)
    g.close_range(2, 3, 12)
    g.include(2)
    g.tick(2, HALF_SPAN)
    return h


@fixture3
def a_v7_same_range_again(g: Group):
    """§1.5 L866 ("Closing a certified range again, or a wider range that contains it, therefore
    restarts nothing"), L867, §7.3 step 10 (L2550: "Present the same certification again: nothing
    may change"): the range [5, 9], then the same range again and the wider [3, 12]; session 7
    compacted with NoAdmissions once T_retire is credited since the first range's inclusion, not
    since the later ones'; session 11, which [3, 12] first closed, still ClosedSession. The same
    range again changes nothing, which the specification allows: the oracle notes it, since the
    format says it is not committed."""
    h = range_again(g)
    g.compact(2, 7, "noAdmissions")
    lookup_closed(g, h, 5, 11)
    lookup_closed(g, h, 6, 7, retired=True)


@fixture3
def r_v7_compaction_from_the_narrower_range(g: Group):
    """§1.5 condition 4, L868: a_v7_same_range_again's session 11 compacted where its session 7 is:
    the wider range [3, 12] first closed session 11, and T_retire is not credited since its
    inclusion."""
    range_again(g)
    g.mark("reject", g.compact(2, 11, "noAdmissions")[0])


@fixture3
def r_v7_admitted_after_the_range(g: Group):
    """§1.5 'Closing a session' ("Committing SessionClose(sessionId) forbids the home from admitting
    any new request key under sessionId"), L865 ("The range may include sessions the home never
    saw"): a key of session 7, which the home never saw, admitted after the range [5, 9] closed
    it."""
    h = one_stock(g)
    g.close_range(2, 5, 9)
    k, b = key("erin", 7, "restock-e"), binding3("replenish:", [1], h.root)
    g.invoke(2, "erin", 1, "e-1", "request", k, b)
    g.mark("reject", g.complete(2, k, b, ("committed", 1, []))[0])
    g.reply(1, "e-1", g.resp(2, k))


@fixture3
def r_v7_closed_outside_the_range(g: Group):
    """§1.4 rule 4: a gap token of session 10 answered ClosedSession where the range [5, 9] is the
    home's one closure: no close and no range closed session 10 (r_v_closed_while_open has the
    shape with no closure at all)."""
    h = one_stock(g)
    g.close_range(2, 5, 9)
    g.mark("reject", lookup_closed(g, h, 1, 10))


@fixture3
def r_v7_close_answered_outside_the_range(g: Group):
    """§1.5 'Closing a session', the format's `closed`: the authority's certified close of session
    10 answered closed where the log closes only the range [5, 9] (r_v2_closed_without_close has
    the shape with no closure at all)."""
    one_stock(g)
    g.close_request(2, "authority", 1, "c-1", 10, True)
    g.close_range(2, 5, 9)
    g.mark("reject", g.reply(1, "c-1", {"kind": "closed"}))


@fixture3
def r_v7_closed_after_compaction(g: Group):
    """§1.4's order ("SessionRetired is final"), the format's version 7 ("one it had compacted stays
    compacted"): carol's session 6 closed alone and compacted; the range [5, 9] then holds it, and
    a gap token of session 6 is answered ClosedSession."""
    h = one_stock(g)
    g.close_request(2, "carol", 3, "c-1", 6, False)
    g.close(2, 6)
    g.reply(3, "c-1", {"kind": "closed"})
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    g.compact(2, 6, "noAdmissions")
    g.close_range(2, 5, 9)
    g.mark("reject", lookup_closed(g, h, 1, 6))


@fixture3
def m_v6_close_range(g: Group):
    """The reader: a session control closeRange, which version 7 adds, in a version 6 history."""
    v6(g)
    g.home(2)
    g.open(2)
    g.mark("line", g.close_range(2, 5, 9)[0] + 1)


# ----- slice tessera-checker-v8: version 8, the compaction of a run to a retired range ----------


def v8(g: Group):
    """Makes `g` a version 8 history (slice tessera-checker-v8): version 7's, with the
    `sessionControl` record `compactRange` (TESSERA v1.6 §1.5 L857, L868 to L870)."""
    g.version = 8


def one_stock8(g: Group) -> Home:
    """Version 8, home 2 of group 1, stock-1, opened."""
    v8(g)
    h = g.home(2)
    g.open(2)
    return h


def lookup_retired(g: Group, conn: int, k: dict, b: dict, disposition) -> int:
    """A lookup of `k` at home 2 once its session is retired: its observation (R8's 6 or 7, or 5
    where `disposition` is None, the record dropped) and the reply SessionRetired with
    `disposition`; returns the reply's seq."""
    attempt = f"l-{conn}"
    g.invoke(2, k["caller"], conn, attempt, "lookup", k, b)
    g.status(2, k, {None: 5, "noAdmissions": 6, "hadAdmissions": 7}[disposition])
    return g.reply(conn, attempt, {"kind": "sessionRetired", "disposition": disposition})


def bob_at(g: Group, h: Home, session: int) -> tuple[dict, dict]:
    """Bob's replenishment under `session` at home 2, committed."""
    k, b = key("bob", session, "restock-b"), binding3("replenish:", [1], h.root)
    g_request(g, 2, "bob", 1, "b-1", k, b, ("committed", 1, []))
    return k, b


def unseen_range_with_bob(g: Group) -> tuple[Home, dict, dict]:
    """Home 2: bob's replenishment under session 6, retired as §1.5 allows; the certified range
    [5, 9], sessions the home never saw among them, its inclusion and T_retire credited since."""
    h = one_stock8(g)
    kb, bb = bob_at(g, h, 6)
    g.retire(2, kb)
    g.close_range(2, 5, 9)
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    return h, kb, bb


@fixture3
def a_v8_compact_range_unseen(g: Group):
    """TESSERA v1.6 §1.5 L869 ("A session in a retired range that the home never saw is thereby
    retired at that home"), L851, L857, §1.4 rule 1, §7.3 step 6 (L2546: "a key under an unseen
    session inside a range returns SessionRetired with NoAdmissions"): the range [5, 9] compacted
    once T_retire is credited since its closure's inclusion, its record naming bob's session 6
    admitted. Gap tokens of sessions 5, 7 and 9, which the home never saw, answer SessionRetired
    with NoAdmissions, and so does a request of session 8; bob's key answers HadAdmissions (rule 1
    before rule 2); a last lookup of session 9 finds the record dropped, which the history cannot
    gainsay (the header carries no disposition period)."""
    h, kb, bb = unseen_range_with_bob(g)
    g.compact_range(2, 5, 9, [6])
    for conn, session in ((5, 5), (6, 7), (7, 9)):
        lookup_closed(g, h, conn, session, retired=True)
    k8 = key("erin", 8, "order-e")
    g.invoke(2, "erin", 8, "e-1", "request", k8, binding3("sellOneFor:", ["order-e"], h.root))
    g.status(2, k8, 6)
    g.reply(8, "e-1", {"kind": "sessionRetired", "disposition": "noAdmissions"})
    lookup_retired(g, 9, kb, bb, "hadAdmissions")
    k9 = key("dave", 9, "gap-9b")
    lookup_retired(g, 10, k9, binding3("sellOneFor:", ["gap-9b"], h.root), None)


def marker_then_range(g: Group) -> tuple[Home, dict, dict]:
    """Home 2: bob's replenishment under session 6, bob's close of it at his request, the key's
    retirement, and the session compacted alone with HadAdmissions once T_retire is credited since
    the close's inclusion; then the certified range [5, 9], its inclusion and T_retire since."""
    h = one_stock8(g)
    kb, bb = bob_at(g, h, 6)
    g.close_request(2, "bob", 2, "c-1", 6, False)
    g.close(2, 6)
    g.reply(2, "c-1", {"kind": "closed"})
    g.retire(2, kb)
    g.compact(2, 6, "hadAdmissions")
    g.close_range(2, 5, 9)
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    return h, kb, bb


@fixture3
def a_v8_range_absorbs_a_marker(g: Group):
    """§1.5 L857 ("A range or a horizon that absorbs markers and ranges does not retire the sessions
    that they cover"; "A disposition is read only from the record of the compaction that retired
    the session"), L870, §7.3 steps 6 and 12 (L2546, L2552): bob's session 6, compacted alone with
    HadAdmissions, is absorbed by the range [5, 9], whose run is sessions 5, 7, 8 and 9, none
    admitted. Bob's key still answers HadAdmissions, from the marker's record, and a gap token of
    session 8 NoAdmissions."""
    h, kb, bb = marker_then_range(g)
    g.compact_range(2, 5, 9, [])
    lookup_retired(g, 3, kb, bb, "hadAdmissions")
    lookup_closed(g, h, 4, 8, retired=True)


def open_seven(g: Group) -> tuple[Home, dict, dict]:
    """Home 2: bob's replenishment under session 7, which stays open at the home; the certified
    ranges [5, 6] and [8, 9] on either side of it, their inclusion and T_retire since."""
    h = one_stock8(g)
    kb, bb = bob_at(g, h, 7)
    g.close_range(2, 5, 6)
    g.close_range(2, 8, 9)
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    return h, kb, bb


@fixture3
def a_v8_runs_joined(g: Group):
    """§1.5 'Pinned sessions' (L875: "no retired range may contain it"; L878; L879: "When a pin
    clears, the ranges on either side of it can be joined"), L882 ("A session still open at the
    authority separates the runs on either side of it until it closes; the runs then touch and
    merge"), §7.3 step 7: bob's session 7 is open, and the ranges [5, 6] and [8, 9] on either side
    of it are compacted apart; a gap token of session 7 is still Unrecorded. Bob's key is retired,
    the authority certifies session 7 closed (the range [7, 7]), and once T_retire is credited
    since that closure's inclusion the range [5, 9] joins the two, its run session 7 alone,
    admitted. Bob's key answers HadAdmissions, gap tokens of sessions 5 and 9 NoAdmissions."""
    h, kb, bb = open_seven(g)
    g.compact_range(2, 5, 6, [])
    g.compact_range(2, 8, 9, [])
    k7 = key("dave", 7, "gap-7")
    g.invoke(2, "dave", 2, "g-7", "lookup", k7, binding3("sellOneFor:", ["gap-7"], h.root))
    _, r = g.status(2, k7, 0)
    g.reply(2, "g-7", {"kind": "unrecorded", "revision": r})
    g.retire(2, kb)
    g.close_range(2, 7, 7)
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    g.compact_range(2, 5, 9, [7])
    lookup_retired(g, 3, kb, bb, "hadAdmissions")
    lookup_closed(g, h, 4, 5, retired=True)
    lookup_closed(g, h, 5, 9, retired=True)


@fixture3
def r_v8_compact_range_holds_an_open_session(g: Group):
    """§1.5 condition 1, 'Pinned sessions' (L875: a session still open pins, and "no retired range
    may contain it"), §7.3 step 6 (L2546: "A range that includes A ... must each be refused"):
    a_v8_runs_joined's open session 7, its key retired, compacted inside the range [5, 9] while
    still open at the home and outside every certified range."""
    h, kb, bb = open_seven(g)
    g.retire(2, kb)
    g.mark("reject", g.compact_range(2, 5, 9, [7])[0])


@fixture3
def r_v8_range_without_certification(g: Group):
    """§1.5 L875, L877 (a session still open at the authority pins "because no certified range can
    contain it"), §7.3 step 6 (L2546: a range "without the authority's certification" must be
    refused), L2884 (a retired range "committed without the authority's certification"): carol
    closes her session 7 at home 2 at her request, and no certification covers it; the certified
    ranges [5, 6] and [8, 9] are closed, and once T_retire is credited since every closure's
    inclusion the range [5, 9] is compacted, session 7 in its run. Conditions 1, 2 and 4 hold."""
    one_stock8(g)
    g.close_request(2, "carol", 3, "c-1", 7, False)
    g.close(2, 7)
    g.reply(3, "c-1", {"kind": "closed"})
    g.close_range(2, 5, 6)
    g.close_range(2, 8, 9)
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    g.mark("reject", g.compact_range(2, 5, 9, [])[0])


@fixture3
def r_v8_compact_range_before_t_retire(g: Group):
    """§1.5 condition 4, L868 ("each measured from verified inclusion of the SessionClose that first
    covered that ID"), L866: the range [5, 7] is closed, its inclusion and half T_retire; the wider
    range [5, 9] then first closes sessions 8 and 9, its inclusion and half T_retire again. The run
    of [5, 9] is compacted once T_retire is credited since the first range's inclusion, not since
    the second's: sessions 8 and 9 are still inside their delay, as a_v8_runs_joined's session 7
    would be."""
    one_stock8(g)
    g.close_range(2, 5, 7)
    g.include(2)
    g.tick(2, HALF_SPAN)
    g.close_range(2, 5, 9)
    g.include(2)
    g.tick(2, HALF_SPAN)
    g.mark("reject", g.compact_range(2, 5, 9, [])[0])


@fixture3
def r_v8_completion_not_retired(g: Group):
    """§1.5 condition 2 ("Every completion ever committed under sessionId at that home has been
    retired"): a_v8_compact_range_unseen with bob's key of session 6 not retired when the range
    [5, 9] is compacted."""
    h = one_stock8(g)
    bob_at(g, h, 6)
    g.close_range(2, 5, 9)
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    g.mark("reject", g.compact_range(2, 5, 9, [6])[0])


@fixture3
def r_v8_admitted_leaves_out_an_admission(g: Group):
    """§1.5 L851 (NoAdmissions "proves, for every token of the session ... that the key never ran
    there"), L857, §1.4 rule 1: a_v8_compact_range_unseen's range with "admitted" empty, though
    bob's key of session 6 ran; bob's key then answers NoAdmissions (and its observation logs 6)."""
    h, kb, bb = unseen_range_with_bob(g)
    g.mark("reject", g.compact_range(2, 5, 9, [])[0])
    lookup_retired(g, 3, kb, bb, "noAdmissions")


@fixture3
def r_v8_admitted_without_admission(g: Group):
    """§1.5 L852 (HadAdmissions: "At least one key under the session was admitted there"), L857:
    the range [5, 9], over sessions the home never saw, names session 7 admitted."""
    one_stock8(g)
    g.close_range(2, 5, 9)
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    g.mark("reject", g.compact_range(2, 5, 9, [7])[0])


@fixture3
def r_v8_admitted_outside_the_run(g: Group):
    """§1.5 L857 ("Its run leaves them out"; "A disposition is read only from the record of the
    compaction that retired the session"), §7.3 step 12 (L2552: the compactions that absorbed B's
    marker "do not hold B in their runs"): a_v8_range_absorbs_a_marker's range names bob's session
    6 admitted, which the marker retired."""
    marker_then_range(g)
    g.mark("reject", g.compact_range(2, 5, 9, [6])[0])


@fixture3
def r_v8_absorbed_marker_answered_no_admissions(g: Group):
    """§1.5 L857, L860 ("a disposition once given is followed by the same one or by none"), §7.3
    step 12 (L2552: "a token of B must never read NoAdmissions from them"):
    a_v8_range_absorbs_a_marker, and bob's key answered NoAdmissions once the range has absorbed
    the marker whose record gives it HadAdmissions."""
    _, kb, bb = marker_then_range(g)
    g.compact_range(2, 5, 9, [])
    g.mark("reject", lookup_retired(g, 3, kb, bb, "noAdmissions"))


@fixture3
def r_v8_admitted_after_the_compaction(g: Group):
    """§1.5 'Compacting a closed session' ("After compaction, every request bearing sessionId
    returns SessionRetired"), L869: a key of session 7, which the home never saw, admitted after the
    range [5, 9] retired it."""
    h = one_stock8(g)
    g.close_range(2, 5, 9)
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    g.compact_range(2, 5, 9, [])
    k, b = key("erin", 7, "restock-e"), binding3("replenish:", [1], h.root)
    g.invoke(2, "erin", 1, "e-1", "request", k, b)
    g.mark("reject", g.complete(2, k, b, ("committed", 1, []))[0])
    g.reply(1, "e-1", g.resp(2, k))


@fixture3
def m_v7_compact_range(g: Group):
    """The reader: a session control compactRange, which version 8 adds, in a version 7 history."""
    v7(g)
    g.home(2)
    g.open(2)
    g.close_range(2, 5, 9)
    g.mark("line", g.compact_range(2, 5, 9, [])[0] + 1)


# ----- slice tessera-checker-v9: version 9, the outbox lifecycle (TESSERA v1.6 §6.4) -----------


def v9(g: Group, recipient: str = "idempotent", dispatch: str = "nonProduction"):
    """Makes `g` a version 9 history (slice tessera-checker-v9): version 8's, with the profile's
    `dispatch` and `recipient`, the entry `outboxControl`, the events `journal` and `recipient`
    (TESSERA v1.6 §6.4.1, §6.4.2, §6.4.5), and stock-1's `replenish: n reorderingBelow: t`."""
    g.version = 9
    g.dispatch = dispatch
    g.recipient = recipient


def stock9(
    g: Group, recipient: str = "idempotent", dispatch: str = "nonProduction", count: int = 3
) -> Home:
    """Version 9, home 2 of group 1, stock-1, opened and replenished with `count`."""
    v9(g, recipient, dispatch)
    h = g.home(2)
    g.open(2)
    stock_request(g, 2, "r-1", "replenish:", [count], ("committed", count, []))
    h.stock = count
    return h


def enqueued(g: Group, token: str) -> dict:
    """The item the last completion at home 2 enqueued, under alice's key `token`: its key,
    effect ID and instruction's [homeId, revision, ordinal] (§6.4.1 L1637)."""
    eff = g.last_effects[0]
    return {
        "key": key("alice", 5, token),
        "id": eff["effectId"],
        "order": [2, g.homes[2].revision, eff["ordinal"]],
    }


def sell9(g: Group, token: str) -> dict:
    """A sale at home 2 that commits and enqueues one item; returns the item."""
    h = g.homes[2]
    h.stock -= 1
    stock_request(g, 2, token, "sellOneFor:", [token], ("committed", h.stock, [ship(token)]))
    return enqueued(g, token)


def reorder9(g: Group, token: str, n: int, t: int):
    """Version 9's `replenish: n reorderingBelow: t` at home 2 (the format's stock-1): the count
    grows by n and, while it is below t, the reorder is enqueued; returns its item, or None."""
    h = g.homes[2]
    h.stock += n
    below = h.stock < t
    effects = [ship("reorder")] if below else []
    outcome = ("committed", h.stock, effects)
    stock_request(g, 2, token, "replenish:reorderingBelow:", [n, t], outcome)
    return enqueued(g, token) if below else None


def refused(g: Group, token: str, selector: str, args: list, attempt: str) -> int:
    """A request of alice's at home 2 refused OutboxBacklogExceeded; returns the reply's seq."""
    k, b = key("alice", 5, token), binding3(selector, args, g.homes[2].root)
    g.invoke(2, "alice", 2, attempt, "request", k, b)
    return g.reply(2, attempt, {"kind": "notAdmitted", "reason": "OutboxBacklogExceeded"})


def journal(g: Group, op: str, answer: str, **fields) -> int:
    """A call of home 2's leader to the test journal, or the test's own reconcile or (version 11)
    forget (no home)."""
    d = {"kind": "journal", "op": op}
    if op not in ("reconcile", "forget"):
        d["home"] = 2
    d.update(fields)
    d["answer"] = answer
    return g.ev(d)


def register(g: Group, it: dict, answer: str = "registered") -> int:
    return journal(g, "register", answer, key=it["key"], effectIds=[it["id"]])


def authorize(g: Group, it: dict, answer: str = "authorized", attempt=None) -> int:
    fields = {"effectId": it["id"]}
    if attempt is not None:
        fields["attempt"] = attempt
    return journal(g, "authorize", answer, **fields)


def report(g: Group, it: dict, attempt: int, outcome: str, answer: str) -> int:
    return journal(g, "report", answer, effectId=it["id"], attempt=attempt, outcome=outcome)


def acknowledge(g: Group, it: dict, answer: str = "acknowledged") -> int:
    return journal(g, "acknowledge", answer, effectId=it["id"])


def lookup9(g: Group, it: dict, answer: str, attempt: int) -> int:
    return journal(g, "lookup", answer, effectId=it["id"], attempt=attempt)


def reconcile(g: Group, it: dict, resolution: str, answer: str, finding=None) -> int:
    """The test's reconciliation as the operator; from version 12 one that resolves says what it
    rests on, `finding`."""
    seq = journal(g, "reconcile", answer, effectId=it["id"], resolution=resolution)
    if finding is not None:
        g.events[seq - 1]["finding"] = finding
    return seq


def deliver(g: Group, it: dict, answer: str, op=None) -> int:
    """A dispatch of home 2's leader to the test recipient: createIfAbsent, or create for a
    recipient without idempotency (the format)."""
    op = op or ("create" if g.recipient == "nonIdempotent" else "createIfAbsent")
    return g.ev(
        {
            "kind": "recipient",
            "home": 2,
            "op": op,
            "effectId": it["id"],
            "order": it["order"],
            "answer": answer,
        }
    )


def obc(g: Group, *changes) -> int:
    """An outboxControl of home 2 (OBC, §6.4.1 L1627), each change (item, state, attempt);
    returns its seq."""
    record = {
        "changes": [{"effectId": it["id"], "state": st, "attempt": n} for it, st, n in changes]
    }
    return g.entry(2, "outboxControl", record)[0]


def registered9(g: Group, it: dict):
    """The item's complete association registered, then its change to registered."""
    register(g, it)
    obc(g, (it, "registered", 0))


def dispatching9(g: Group, it: dict, n: int):
    """Attempt `n` of the item authorized, then its change to dispatching under it."""
    authorize(g, it, attempt=n)
    obc(g, (it, "dispatching", n))


def resolved9(g: Group, it: dict, n: int, outcome: str = "created"):
    """The outcome of attempt `n` reported and resolved, then the item's change to resolved."""
    report(g, it, n, outcome, "resolved")
    obc(g, (it, "resolved", n))


def compacted9(g: Group, it: dict, n: int):
    """The journal's compaction evidence, then the item's compaction."""
    acknowledge(g, it)
    obc(g, (it, "compacted", n))


def through9(g: Group, it: dict):
    """The item registered, dispatched once, created, resolved and compacted."""
    registered9(g, it)
    dispatching9(g, it, 1)
    deliver(g, it, "created")
    resolved9(g, it, 1)
    compacted9(g, it, 1)


def unresolved9(g: Group) -> dict:
    """Version 9, a recipient without idempotency: a sale's item registered, attempt 1
    authorized and dispatched, its reply ambiguous, the outcome reported unknown (unresolved)
    and the item's change to unresolvedDelivery (§6.4.2 L1649)."""
    stock9(g, "nonIdempotent")
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "ambiguous")
    report(g, a, 1, "unknown", "unresolved")
    obc(g, (a, "unresolvedDelivery", 1))
    return a


@fixture3
def a_v9_whole_lifecycle(g: Group):
    """TESSERA v1.6 §6.4.1 L1613, L1618, L1627, §6.4.2 L1641 to L1645, §6.4.5: home 2 sells
    twice. The journal is unavailable at the first registration and the items stay pending; then
    each key's complete association is registered, and both items registered in one outboxControl
    (L1627: "may be batched"). The first item: attempt 1 authorized and dispatched, its reply lost
    (the order made), the outcome reported unknown (retryable: the recipient is idempotent),
    attempt 2 authorized and dispatched under the same effect ID, which the recipient finds
    (exists: "Lost replies may be resolved by lookup or retry of the same ID"), then resolved. The
    second: one attempt, created, resolved. Both acknowledged and compacted in one entry."""
    stock9(g)
    a = sell9(g, "o-1")
    b = sell9(g, "o-2")
    register(g, a, "unavailable")
    register(g, a)
    register(g, b)
    obc(g, (a, "registered", 0), (b, "registered", 0))
    dispatching9(g, a, 1)
    deliver(g, a, "lost")
    report(g, a, 1, "unknown", "retryable")
    dispatching9(g, a, 2)
    deliver(g, a, "exists")
    resolved9(g, a, 2, "exists")
    dispatching9(g, b, 1)
    deliver(g, b, "created")
    resolved9(g, b, 1)
    acknowledge(g, a)
    acknowledge(g, b)
    obc(g, (a, "compacted", 2), (b, "compacted", 1))


@fixture3
def a_v9_unresolved_reconciled(g: Group):
    """§6.4.2 L1649 ("A crash, timeout, or ambiguous response produces UnresolvedDelivery(effectId)
    and suspends blind retry ... Reconciliation may authorize a safe next action"; TESSERA v1.6's
    fifth draft: a further attempt only where no attempt made an order and none can still be
    dispatched or arrive), §6.4.1 L1627, §6.4.5 L1796, §1.5 and §7.3 (retirement while an item is
    unresolved): a recipient without idempotency. The first item's attempt 1 is authorized and
    committed dispatching, and the leader crashes before it sends it: no call reaches the
    recipient. The new leader reports the outcome unknown: unresolvedDelivery; the journal refuses
    another attempt; the sale's key is retired meanwhile; the test, finding no order and nothing
    on its way, reconciles with another attempt, which is authorized, dispatched and resolved. The
    second item's reply is lost, it is unresolved, and the test reconciles it resolved. Both are
    compacted."""
    stock9(g, "nonIdempotent")
    a = sell9(g, "o-1")
    b = sell9(g, "o-2")
    registered9(g, a)
    registered9(g, b)
    dispatching9(g, a, 1)
    g.new_term(2)
    report(g, a, 1, "unknown", "unresolved")
    obc(g, (a, "unresolvedDelivery", 1))
    authorize(g, a, "refused")
    g.retire(2, a["key"])
    reconcile(g, a, "another", "retryable")
    dispatching9(g, a, 2)
    deliver(g, a, "created")
    resolved9(g, a, 2)
    compacted9(g, a, 2)
    dispatching9(g, b, 1)
    deliver(g, b, "lost")
    report(g, b, 1, "unknown", "unresolved")
    obc(g, (b, "unresolvedDelivery", 1))
    reconcile(g, b, "resolve", "resolved")
    obc(g, (b, "resolved", 1))
    compacted9(g, b, 1)


@fixture3
def a_v9_outbox_backlog(g: Group):
    """§2.4 L1031 to L1034, §7.3 'Outbox quota and drain test' items 2 to 4: the journal is
    unavailable and a sale's item is held; a second sale, which would enqueue, is refused
    OutboxBacklogExceeded after its evaluation and records nothing; a replenishment that would
    reorder below 2 commits, the count 3 and nothing enqueued (item 3: "a mutation whose turn
    enqueues an effect only on a condition that it finds false"); once the journal recovers the
    item is registered, dispatched, resolved and compacted, and the refused key commits."""
    h = stock9(g)
    a = sell9(g, "o-1")
    register(g, a, "unavailable")
    refused(g, "o-2", "sellOneFor:", ["o-2"], "o-2a")
    reorder9(g, "r-2", 1, 2)
    through9(g, a)
    h.stock -= 1
    k, b = key("alice", 5, "o-2"), binding3("sellOneFor:", ["o-2"], h.root)
    g_request(g, 2, "alice", 2, "o-2b", k, b, ("committed", h.stock, [ship("o-2")]))


@fixture3
def a_v9_reorder_below(g: Group):
    """The format's stock-1, version 9 (`replenish: n reorderingBelow: t`): with the count 1, a
    replenishment of 1 reordering below 5 enqueues the reorder, whose item goes through its
    lifecycle; one of 4 reordering below 5, the count then 6, enqueues nothing; another refused
    OutboxBacklogExceeded while the reorder's item is held, at a count below its threshold."""
    stock9(g, count=1)
    a = reorder9(g, "r-2", 1, 5)
    refused(g, "r-3", "replenish:reorderingBelow:", [1, 5], "r-3a")
    through9(g, a)
    reorder9(g, "r-4", 4, 5)


@fixture3
def a_v9_no_dispatch(g: Group):
    """The format's version 9 ("none" where no item leaves the outbox, Phase 0a), §7.3 L2512 ("In
    Phase 0a no item leaves the outbox ... and the quota, once full, stays full"): a sale's item
    stays pending, a second sale is refused OutboxBacklogExceeded, a replenishment commits."""
    h = stock9(g, dispatch="none")
    sell9(g, "o-1")
    refused(g, "o-2", "sellOneFor:", ["o-2"], "o-2a")
    stock_request(g, 2, "r-2", "replenish:", [1], ("committed", h.stock + 1, []))


@fixture3
def a_v9_answers_by_lookup(g: Group):
    """§6.4.5 ("lost and ambiguous replies"), §6.4.1: each answer the leader lost it finds by a
    lookup. The registration's answer is lost and a lookup finds the effect registered; the
    authorization's is ambiguous and a lookup finds attempt 1 dispatching; the dispatch creates
    the order; the report's answer is lost, the leader changes, and the new leader's lookup finds
    the effect resolved; the journal is unavailable at the first acknowledge."""
    stock9(g)
    a = sell9(g, "o-1")
    register(g, a, "lost")
    lookup9(g, a, "registered", 0)
    obc(g, (a, "registered", 0))
    authorize(g, a, "ambiguous")
    lookup9(g, a, "dispatching", 1)
    obc(g, (a, "dispatching", 1))
    deliver(g, a, "created")
    report(g, a, 1, "created", "lost")
    g.new_term(2)
    lookup9(g, a, "resolved", 1)
    obc(g, (a, "resolved", 1))
    acknowledge(g, a, "unavailable")
    compacted9(g, a, 1)


@fixture3
def r_v9_change_out_of_order(g: Group):
    """§6.4.1 L1618: the journal registers the item and authorizes attempt 1, and the home commits
    it dispatching from pending, with no registered before it."""
    stock9(g)
    a = sell9(g, "o-1")
    register(g, a)
    authorize(g, a, attempt=1)
    g.mark("reject", obc(g, (a, "dispatching", 1)))


@fixture3
def r_v9_change_names_no_item(g: Group):
    """The format ("An item is pending from the completion that enqueued it"), §1.5: a change
    names an effect ID of the home's block that no completion enqueued."""
    stock9(g)
    sell9(g, "o-1")
    ghost = {"id": oid_at(2, 200), "order": [2, 1, 1]}
    g.mark("reject", obc(g, (ghost, "registered", 0)))


@fixture3
def r_v9_compacted_named_again(g: Group):
    """The format ("A compacted item has left the outbox ... and no change names it again"): an
    item compacted, then named registered again."""
    stock9(g)
    a = sell9(g, "o-1")
    through9(g, a)
    g.mark("reject", obc(g, (a, "registered", 1)))


@fixture3
def r_v9_registered_before_registration(g: Group):
    """§6.4.1 L1613 ("home commit ... → durable registration of complete association"): the
    journal is unavailable at the registration, the home commits the item registered, and only
    then does the journal register it."""
    stock9(g)
    a = sell9(g, "o-1")
    register(g, a, "unavailable")
    g.mark("reject", obc(g, (a, "registered", 0)))
    register(g, a)


@fixture3
def r_v9_dispatching_before_authorized(g: Group):
    """§6.4.1 L1613 ("→ authorized external dispatch"): the item committed dispatching under
    attempt 1 before the journal authorized attempt 1."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    g.mark("reject", obc(g, (a, "dispatching", 1)))
    authorize(g, a, attempt=1)


@fixture3
def r_v9_dispatch_without_authorization(g: Group):
    """§6.4.1 L1613: the journal is unavailable at the authorization, and the leader dispatches
    the item all the same."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    authorize(g, a, "unavailable")
    g.mark("reject", deliver(g, a, "created"))


@fixture3
def r_v9_dispatch_after_unknown_outcome(g: Group):
    """§6.4.2 L1649 ("suspends blind retry"): a recipient without idempotency; attempt 1's reply is
    lost, its outcome reported unknown (unresolved), and the leader dispatches again under
    attempt 1."""
    stock9(g, "nonIdempotent")
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "lost")
    report(g, a, 1, "unknown", "unresolved")
    g.mark("reject", deliver(g, a, "created"))


@fixture3
def r_v9_second_order_under_one_attempt(g: Group):
    """§6.4.2 L1649 ("durably authorize at most one outbound attempt"): a recipient without
    idempotency; attempt 1's reply is lost and the leader dispatches it again under attempt 1,
    which makes a second order."""
    stock9(g, "nonIdempotent")
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "lost")
    g.mark("reject", deliver(g, a, "created"))


@fixture3
def r_v9_resolved_before_report(g: Group):
    """§6.4.1 L1618: the item committed resolved before the journal answered resolved to the
    report of its attempt."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "created")
    g.mark("reject", obc(g, (a, "resolved", 1)))
    report(g, a, 1, "created", "resolved")


@fixture3
def r_v9_compacted_before_acknowledged(g: Group):
    """§6.4.5 ("compaction evidence"), the format: the journal is unavailable at the acknowledge,
    and the home compacts the resolved item all the same."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "created")
    resolved9(g, a, 1)
    acknowledge(g, a, "unavailable")
    g.mark("reject", obc(g, (a, "compacted", 1)))


@fixture3
def r_v9_seen_before_create(g: Group):
    """§6.4.2 L1647 ("Writing 'seen' before creating the order is not equivalent"), §7.6 L2673 ("a
    broken recipient that marks 'seen' before order creation"): the defect's recipient crashes
    between marking the effect ID seen and creating the order; the outcome is reported unknown,
    attempt 2 is dispatched, and the recipient answers exists, though no order was created."""
    stock9(g, "seenBeforeCreate")
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "crashed")
    report(g, a, 1, "unknown", "retryable")
    dispatching9(g, a, 2)
    g.mark("reject", deliver(g, a, "exists"))
    resolved9(g, a, 2, "exists")


@fixture3
def r_v9_created_twice(g: Group):
    """§6.4.2 L1647 (createIfAbsent "atomically creates one durable order or recognizes the same
    one"): attempt 1's reply is lost (the order made), and the idempotent recipient answers
    created again to attempt 2 under the same effect ID."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "lost")
    report(g, a, 1, "unknown", "retryable")
    dispatching9(g, a, 2)
    g.mark("reject", deliver(g, a, "created"))


@fixture3
def r_v9_second_attempt_outstanding(g: Group):
    """§6.4.2 L1649 ("Do not authorize concurrent or replacement attempts automatically"): a
    recipient without idempotency; attempt 1 is dispatched, its reply lost, and the journal
    authorizes attempt 2 while attempt 1 is outstanding."""
    stock9(g, "nonIdempotent")
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "lost")
    g.mark("reject", authorize(g, a, attempt=2))


@fixture3
def r_v9_another_after_an_order(g: Group):
    """TESSERA v1.6's fifth draft, §6.4.2 L1649 ("A further attempt is such an action only where
    reconciliation establishes that no attempt authorized for the item made an order ... What the
    recipient holds shows the first"), §6.4.5 (a lost or ambiguous call took effect): a recipient
    without idempotency; attempt 1's reply is ambiguous, so its order exists, the outcome is
    reported unknown and the item unresolvedDelivery; the test reconciles it with another attempt,
    which is authorized, dispatched and makes a second order."""
    a = unresolved9(g)
    g.mark("reject", reconcile(g, a, "another", "retryable"))
    dispatching9(g, a, 2)
    deliver(g, a, "created")


@fixture3
def r_v9_attempt_after_unknown_outcome(g: Group):
    """§6.4.2 L1649, §6.4.1 L1627: a recipient without idempotency; attempt 1's outcome is unknown
    and the item unresolvedDelivery, and the journal authorizes attempt 2 with no reconciliation;
    the home dispatches under it."""
    a = unresolved9(g)
    g.mark("reject", authorize(g, a, attempt=2))
    obc(g, (a, "dispatching", 2))


@fixture3
def r_v9_unresolved_left_without_reconciliation(g: Group):
    """§6.4.1 L1627 ("UnresolvedDelivery is left only by reconciliation"): the item, unresolved,
    committed resolved with no reconciliation."""
    a = unresolved9(g)
    g.mark("reject", obc(g, (a, "resolved", 1)))


@fixture3
def r_v9_compacted_unresolved(g: Group):
    """§6.4.5 L1800 ("There is no discard transition"), §1.5, §2.4 L1031: the item, unresolved,
    compacted."""
    a = unresolved9(g)
    g.mark("reject", obc(g, (a, "compacted", 1)))


@fixture3
def r_v9_register_not_the_association(g: Group):
    """§6.4.1 L1607, L1609 (the journal registers the complete association; another effect set
    for the key is quarantined), §7.6 L2674: the leader registers the first sale's key with the
    effect IDs of both sales."""
    stock9(g)
    a = sell9(g, "o-1")
    b = sell9(g, "o-2")
    g.mark(
        "reject",
        journal(g, "register", "registered", key=a["key"], effectIds=[a["id"], b["id"]]),
    )


@fixture3
def r_v9_authorized_unregistered(g: Group):
    """§6.4.1 L1613: the journal authorizes attempt 1 of an effect that no registration holds."""
    stock9(g)
    a = sell9(g, "o-1")
    g.mark("reject", authorize(g, a, attempt=1))


@fixture3
def r_v9_authorized_after_resolved(g: Group):
    """§6.4.1 L1618: the journal authorizes attempt 2 of an effect it has resolved."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "created")
    resolved9(g, a, 1)
    g.mark("reject", authorize(g, a, attempt=2))


@fixture3
def r_v9_attempt_given_again(g: Group):
    """The format ('Events': an authorization is "one more than the effect's last"): the journal
    authorizes attempt 1 twice."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    g.mark("reject", authorize(g, a, attempt=1))


@fixture3
def r_v9_order_not_the_item(g: Group):
    """§6.4.1 L1637 ("Each instruction carries (homeId, home revision, ordinal)"): a dispatch names
    the revision after the completion's."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    wrong = dict(a, order=[2, a["order"][1] + 1, 1])
    g.mark("reject", deliver(g, wrong, "created"))


@fixture3
def r_v9_create_to_an_idempotent_recipient(g: Group):
    """The format ('Events': createIfAbsent to an idempotent recipient): a dispatch by create."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    g.mark("reject", deliver(g, a, "created", op="create"))


@fixture3
def r_v9_crashed_not_the_defect(g: Group):
    """The format ('Events': crashed is the defect's): an idempotent recipient answers crashed."""
    stock9(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    g.mark("reject", deliver(g, a, "crashed"))


@fixture3
def r_v9_backlog_sold_out(g: Group):
    """§2.4 L1033, L1034, §7.3 item 3 ("a mutation whose turn enqueues an effect only on a
    condition that it finds false"): the stock is sold out and a sale, which would be rejected and
    enqueue nothing, is refused OutboxBacklogExceeded while an item is held."""
    stock9(g, count=1)
    sell9(g, "o-1")
    g.mark("reject", refused(g, "o-2", "sellOneFor:", ["o-2"], "o-2a"))


@fixture3
def r_v9_backlog_reorder_not_below(g: Group):
    """§2.4 L1034, §7.3 L2507, the format's stock-1: with the count 2 and a sale's item held, a
    replenishment of 1 reordering below 2, which would reach 3 and enqueue nothing, is refused
    OutboxBacklogExceeded."""
    stock9(g)
    sell9(g, "o-1")
    g.mark("reject", refused(g, "r-2", "replenish:reorderingBelow:", [1, 2], "r-2a"))


@fixture3
def r_v9_backlog_empty_outbox(g: Group):
    """§2.4 L1033 ("once its evaluation shows that the items its transition adds do not fit what is
    left of the quota"): the only item is compacted, and a sale is refused OutboxBacklogExceeded
    with the group's outbox empty."""
    stock9(g)
    a = sell9(g, "o-1")
    through9(g, a)
    g.mark("reject", refused(g, "o-2", "sellOneFor:", ["o-2"], "o-2a"))


@fixture3
def r_v9_backlog_to_a_lookup(g: Group):
    """§2.4 L1034 ("retry lookups ... MUST remain eligible"): a lookup refused
    OutboxBacklogExceeded while an item is held."""
    h = stock9(g)
    a = sell9(g, "o-1")
    g.invoke(2, "alice", 2, "o-1l", "lookup", a["key"], binding3("sellOneFor:", ["o-1"], h.root))
    g.mark("reject", g.reply(2, "o-1l", {"kind": "notAdmitted", "reason": "OutboxBacklogExceeded"}))


@fixture3
def r_v9_no_dispatch_journal(g: Group):
    """The format's version 9 ("none" where no item leaves the outbox): a call to the journal in a
    run whose profile dispatches nothing."""
    stock9(g, dispatch="none")
    a = sell9(g, "o-1")
    g.mark("reject", register(g, a))


@fixture3
def r_v8_reordering_before_version_9(g: Group):
    """The format: stock-1's `replenish: n reorderingBelow: t` is version 9's; in a version 8
    history it is no operation of stock-1, refused as unsupported (§7.2 L2144)."""
    one_stock8(g)
    k, b = key("alice", 5, "r-1"), binding3("replenish:reorderingBelow:", [1, 5], g.homes[2].root)
    g.invoke(2, "alice", 1, "r-1", "request", k, b)
    g.mark("reject", g.complete(2, k, b, ("committed", 1, [ship("reorder")]))[0])
    g.reply(1, "r-1", g.resp(2, k))


def stock8_with_a_sale(g: Group) -> dict:
    """Version 8, home 2: a replenishment and a sale that enqueues; returns the sale's item."""
    one_stock8(g)
    stock_request(g, 2, "r-1", "replenish:", [1], ("committed", 1, []))
    stock_request(g, 2, "o-1", "sellOneFor:", ["o-1"], ("committed", 0, [ship("o-1")]))
    return enqueued(g, "o-1")


@fixture3
def m_v8_outbox_control(g: Group):
    """The reader: an outboxControl, which version 9 adds, in a version 8 history."""
    it = stock8_with_a_sale(g)
    g.mark("line", obc(g, (it, "registered", 0)) + 1)


@fixture3
def m_v8_journal_event(g: Group):
    """The reader: an event journal, which version 9 adds, in a version 8 history."""
    it = stock8_with_a_sale(g)
    g.mark("line", register(g, it) + 1)


@fixture3
def m_v8_recipient_event(g: Group):
    """The reader: an event recipient, which version 9 adds, in a version 8 history."""
    it = stock8_with_a_sale(g)
    g.mark("line", deliver(g, it, "created", op="createIfAbsent") + 1)


@fixture3
def m_v8_dispatch_in_the_profile(g: Group):
    """The reader: the profile's dispatch, which version 9 adds, in a version 8 history."""
    one_stock8(g)

    def edit(header):
        header["profile"] = {**header["profile"], "dispatch": "none"}

    g.edit = edit
    g.mark("line", 1)


# ----- slice tessera-checker-v10: version 10, two effects in one request (§7.6 L2674) -----------

TWO_SALES = "sellOneFor:andOneFor:"


def v10(g: Group, recipient: str = "idempotent", dispatch: str = "nonProduction"):
    """Makes `g` a version 10 history (slice tessera-checker-v10): version 9's, with stock-1's
    `sellOneFor: a andOneFor: b`, two sales in one request, whose key owns two items (TM6's slice
    6j; TESSERA v1.6 §7.6 L2674)."""
    v9(g, recipient, dispatch)
    g.version = 10


def stock10(
    g: Group, recipient: str = "idempotent", dispatch: str = "nonProduction", count: int = 4
) -> Home:
    """Version 10, home 2 of group 1, stock-1, opened and replenished with `count`."""
    v10(g, recipient, dispatch)
    h = g.home(2)
    g.open(2)
    stock_request(g, 2, "r-1", "replenish:", [count], ("committed", count, []))
    h.stock = count
    return h


def items_of(g: Group, k: dict) -> list:
    """The items the last completion at home 2 enqueued under key `k`, in ordinal order: each its
    key, effect ID and instruction's [homeId, revision, ordinal] (§6.4.1 L1637)."""
    rev = g.homes[2].revision
    return [
        {"key": k, "id": e["effectId"], "order": [2, rev, e["ordinal"]]} for e in g.last_effects
    ]


def sell_two(g: Group, token: str, a: str, b: str) -> list:
    """The format's `sellOneFor: a andOneFor: b` at home 2 under alice's key `token`, committed
    (the count 2 or more): the count less 2, `[#shipOrder, a]` and `[#shipOrder, b]` enqueued in
    that order, ordinals 1 and 2. Returns the two items."""
    h = g.homes[2]
    h.stock -= 2
    stock_request(g, 2, token, TWO_SALES, [a, b], ("committed", h.stock, [ship(a), ship(b)]))
    return items_of(g, key("alice", 5, token))


def register_key(g: Group, items: list, answer: str = "registered", ids=None) -> int:
    """A register of the items' key at home 2: its complete association, the items' effect IDs
    in ordinal order (§6.4.1 L1607), or the effect IDs `ids` (another association)."""
    named = [it["id"] for it in items] if ids is None else ids
    return journal(g, "register", answer, key=items[0]["key"], effectIds=named)


def both_registered(g: Group, items: list):
    """The key's complete association registered, then its items' changes to registered, together
    in one entry (the format: "The items of one key are registered together, in one entry")."""
    register_key(g, items)
    obc(g, *[(it, "registered", 0) for it in items])


def created_and_resolved(g: Group, it: dict, n: int = 1):
    """Attempt `n` of the item authorized and dispatched, the order created, its outcome reported
    and resolved."""
    dispatching9(g, it, n)
    deliver(g, it, "created")
    resolved9(g, it, n)


@fixture3
def a_v10_two_sales(g: Group):
    """The format's stock-1, version 10 (`sellOneFor: a andOneFor: b`), §7.2 L2144: with the count
    3, two sales in one request commit, the count 1, two items enqueued, ordinals 1 and 2; the
    journal is unavailable and they stay pending. Two more sales in one request are sold out below
    a count of 2: rejected with reason 1 and `sellOneFor:`'s detail, nothing changed (the count
    still 1), and as a query they fail alike (§2.3); one sale then commits, the count 0, and a
    strict read answers it."""
    h = stock10(g, count=3)
    items = sell_two(g, "o-12", "o-1", "o-2")
    register_key(g, items, "unavailable")
    stock_request(g, 2, "o-34", TWO_SALES, ["o-3", "o-4"], SOLD_OUT_REJECTION)
    q = {"receiver": h.root, "selector": TWO_SALES, "args": ["o-5", "o-6"], "declared": []}
    g.invoke(2, "dave", 5, "d-1", "query", query=q)
    g.noop(2)
    g.reply(5, "d-1", {"kind": "queryFailed", "reason": 1, "detail": SOLD_OUT})
    sell9(g, "o-7")
    q = h.count()
    g.invoke(2, "dave", 6, "d-2", "query", query=q)
    _, r = g.read(2, 0, q)
    g.reply(6, "d-2", {"kind": "read", "result": 0, "revision": r})


@fixture3
def a_v10_two_effects_lifecycle(g: Group):
    """§6.4.1 L1607 to L1627, §6.4.2 L1641 to L1645, §2.4 L1033, the format's version 10: two
    sales in one request, the count 4 to 2; the journal is unavailable at the registration of its
    key; two more sales in one request, which would enqueue, are refused OutboxBacklogExceeded
    while the items are held. The key's complete association is registered, and both items in one
    outboxControl. The first item's reply is lost and its outcome retried under its effect ID
    (exists); the second is created and resolved first; both acknowledged and compacted in one
    entry, and the refused key then commits, the count 0."""
    h = stock10(g, count=4)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    register_key(g, [a, b], "unavailable")
    refused(g, "o-34", TWO_SALES, ["o-3", "o-4"], "o-34a")
    both_registered(g, [a, b])
    dispatching9(g, a, 1)
    deliver(g, a, "lost")
    report(g, a, 1, "unknown", "retryable")
    created_and_resolved(g, b)
    dispatching9(g, a, 2)
    deliver(g, a, "exists")
    resolved9(g, a, 2, "exists")
    acknowledge(g, a)
    acknowledge(g, b)
    obc(g, (a, "compacted", 2), (b, "compacted", 1))
    h.stock -= 2
    k, bnd = key("alice", 5, "o-34"), binding3(TWO_SALES, ["o-3", "o-4"], h.root)
    g_request(g, 2, "alice", 2, "o-34b", k, bnd, ("committed", h.stock, [ship("o-3"), ship("o-4")]))


@fixture3
def a_v10_l2650_two_effects_in_one_request(g: Group):
    """§7.6 L2674 ("two effects in one request: commit with journal unavailable, retire the result,
    close and compact the session, replace its checkpoint, ..., fail over, restore journal
    availability, then register the original complete association"), §6.4.1 L1622 ("The outbox
    remains pending and independently recoverable, including after result or session
    retirement"): bob's two sales in one request commit under session 6 with the journal
    unavailable; the key is retired, bob closes the session and it is compacted with
    HadAdmissions, a further checkpoint is included, and the leader changes; then the journal
    registers the original complete association, and both items go through their lifecycle."""
    h = stock10(g, count=2)
    kb, bb = key("bob", 6, "o-12"), binding3(TWO_SALES, ["o-1", "o-2"], h.root)
    h.stock -= 2
    g_request(g, 2, "bob", 2, "o-12", kb, bb, ("committed", h.stock, [ship("o-1"), ship("o-2")]))
    a, b = items_of(g, kb)
    register_key(g, [a, b], "unavailable")
    g.retire(2, kb)
    g.close_request(2, "bob", 3, "c-1", 6, False)
    g.close(2, 6)
    g.reply(3, "c-1", {"kind": "closed"})
    g.include(2)
    g.tick(2, RETIRE_SPAN)
    g.compact(2, 6, "hadAdmissions")
    g.include(2)
    g.new_term(2)
    both_registered(g, [a, b])
    created_and_resolved(g, a)
    created_and_resolved(g, b)
    acknowledge(g, a)
    acknowledge(g, b)
    obc(g, (a, "compacted", 1), (b, "compacted", 1))


@fixture3
def a_v10_replacement_quarantined(g: Group):
    """§6.4.1 L1609 ("Re-registration of the same association is idempotent. A different binding
    or effect set for that key is quarantined; it cannot authorize a second set"), §7.6 L2675 ("an
    attempt to replace the binding or effect set of a journaled key"): a sale's key and a key of
    two sales; the latter's complete association is registered with its answer lost, then again
    (registered); attempts to register it with one of its items, with both in the other order, and
    with the sale's item beside them are quarantined; the sale's own key is registered, and the
    three items go through their lifecycle."""
    stock10(g, count=3)
    c = sell9(g, "o-0")
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    register_key(g, [a, b], "lost")
    register_key(g, [a, b])
    register_key(g, [a, b], "quarantined", ids=[a["id"]])
    register_key(g, [a, b], "quarantined", ids=[b["id"], a["id"]])
    register_key(g, [a, b], "quarantined", ids=[a["id"], b["id"], c["id"]])
    obc(g, (a, "registered", 0), (b, "registered", 0))
    registered9(g, c)
    for it in (a, b, c):
        created_and_resolved(g, it)
        compacted9(g, it, 1)


@fixture3
def a_v10_items_apart(g: Group):
    """§6.4.1 L1618, L1627, §6.4.2 L1649, the format ("Dispatch order": none across the ordinals
    of one request, §6.4.1): a recipient without idempotency; the two items of one key, registered
    together, then each on its own: the first's dispatch is lost on its way, no call of it
    reaching the recipient, its outcome reported unknown and it unresolvedDelivery, while the
    second is created, resolved and compacted; the first is then reconciled to another attempt
    (no order, nothing on its way: TESSERA v1.6's fifth draft, L1649), created, resolved and
    compacted."""
    stock10(g, "nonIdempotent", count=2)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    both_registered(g, [a, b])
    dispatching9(g, a, 1)
    report(g, a, 1, "unknown", "unresolved")
    obc(g, (a, "unresolvedDelivery", 1))
    created_and_resolved(g, b)
    compacted9(g, b, 1)
    reconcile(g, a, "another", "retryable")
    created_and_resolved(g, a, 2)
    compacted9(g, a, 2)


@fixture3
def r_v10_two_sales_not_sold_out(g: Group):
    """The format's stock-1 (version 10): with the count 2, two sales in one request recorded sold
    out; the count is not below 2, so they commit."""
    stock10(g, count=2)
    g.mark("reject", stock_request(g, 2, "o-12", TWO_SALES, ["o-1", "o-2"], SOLD_OUT_REJECTION))


@fixture3
def r_v10_two_sales_below_two_committed(g: Group):
    """The format's stock-1 (version 10): with the count 1, two sales in one request committed,
    the count -1; below a count of 2 they are sold out, and nothing changes."""
    stock10(g, count=1)
    outcome = ("committed", -1, [ship("o-1"), ship("o-2")])
    g.mark("reject", stock_request(g, 2, "o-12", TWO_SALES, ["o-1", "o-2"], outcome))


@fixture3
def r_v10_two_sales_count_off(g: Group):
    """The format's stock-1 (version 10): with the count 3, two sales in one request commit with
    the result 2; the count falls by 2, to 1."""
    stock10(g, count=3)
    outcome = ("committed", 2, [ship("o-1"), ship("o-2")])
    g.mark("reject", stock_request(g, 2, "o-12", TWO_SALES, ["o-1", "o-2"], outcome))


@fixture3
def r_v10_two_sales_instructions_swapped(g: Group):
    """The format's stock-1 (version 10): `[#shipOrder, a]` and `[#shipOrder, b]` go to the outbox
    "in that order, ordinals 1 and 2"; recorded the other way round."""
    stock10(g, count=3)
    outcome = ("committed", 1, [ship("o-2"), ship("o-1")])
    g.mark("reject", stock_request(g, 2, "o-12", TWO_SALES, ["o-1", "o-2"], outcome))


@fixture3
def r_v10_two_sales_one_instruction(g: Group):
    """The format's stock-1 (version 10): two sales in one request commit with one instruction;
    they enqueue two."""
    stock10(g, count=3)
    outcome = ("committed", 1, [ship("o-1")])
    g.mark("reject", stock_request(g, 2, "o-12", TWO_SALES, ["o-1", "o-2"], outcome))


@fixture3
def r_v10_two_sales_ordinals_reversed(g: Group):
    """The format's stock-1 (version 10): the two instructions in order, but their ordinals 2 and
    1; they are ordinals 1 and 2."""
    stock10(g, count=3)
    outcome = ("committed", 1, [ship("o-1"), ship("o-2")])
    seq = stock_request(g, 2, "o-12", TWO_SALES, ["o-1", "o-2"], outcome)
    effects = g.events[seq - 1]["record"]["effects"]
    effects[0]["ordinal"], effects[1]["ordinal"] = 2, 1
    g.mark("reject", seq)


@fixture3
def r_v10_backlog_two_sales_sold_out(g: Group):
    """§2.4 L1033, L1034, §7.3 item 3: with the count 1 and a sale's item held, two sales in one
    request, which are sold out and enqueue nothing, refused OutboxBacklogExceeded."""
    stock10(g, count=2)
    sell9(g, "o-0")
    g.mark("reject", refused(g, "o-12", TWO_SALES, ["o-1", "o-2"], "o-12a"))


@fixture3
def r_v9_two_sales_before_version_10(g: Group):
    """The format: stock-1's `sellOneFor: a andOneFor: b` is version 10's; in a version 9 history
    it is no operation of stock-1, refused as unsupported (§7.2 L2144)."""
    stock9(g)
    outcome = ("committed", 1, [ship("o-1"), ship("o-2")])
    g.mark("reject", stock_request(g, 2, "o-12", TWO_SALES, ["o-1", "o-2"], outcome))


@fixture3
def r_v10_register_one_of_two(g: Group):
    """§6.4.1 L1607 ("durably register the complete association"), L1609, §7.6 L2674: the first
    registration of a key of two sales names its first item alone, and the journal registers it."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    g.mark("reject", register_key(g, [a, b], ids=[a["id"]]))


@fixture3
def r_v10_register_out_of_order(g: Group):
    """§6.4.1 L1607 (the complete association, `requestKey → [(ordinal, effectId, ...), ...]`):
    the first registration of a key of two sales names its items in the other order, and the
    journal registers it."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    g.mark("reject", register_key(g, [a, b], "lost", ids=[b["id"], a["id"]]))


@fixture3
def r_v10_register_item_of_another_key(g: Group):
    """§6.4.1 L1607, L1609: the first registration of a key of two sales names a sale's item of
    another key beside its own two, and the journal registers it."""
    stock10(g)
    c = sell9(g, "o-0")
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    g.mark("reject", register_key(g, [a, b], ids=[a["id"], b["id"], c["id"]]))


@fixture3
def r_v10_replacement_registered(g: Group):
    """§6.4.1 L1609 ("A different binding or effect set for that key is quarantined; it cannot
    authorize a second set"), §7.6 L2675: the key's complete association registered, an attempt
    to register it with its first item alone is answered registered."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    register_key(g, [a, b])
    g.mark("reject", register_key(g, [a, b], ids=[a["id"]]))


@fixture3
def r_v10_re_registration_quarantined(g: Group):
    """§6.4.1 L1609 ("Re-registration of the same association is idempotent"): the key's complete
    association registered (its answer lost), and registered again: answered quarantined."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    register_key(g, [a, b], "lost")
    g.mark("reject", register_key(g, [a, b], "quarantined"))


@fixture3
def r_v10_quarantined_without_registration(g: Group):
    """The format's 'Events' (`quarantined`: "another association under a registered key"),
    §6.4.1 L1609: the journal unavailable at the first registration of the key's complete
    association, and the second answered quarantined, the journal holding none of the key."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    register_key(g, [a, b], "unavailable")
    g.mark("reject", register_key(g, [a, b], "quarantined"))


@fixture3
def r_v10_quarantined_cannot_authorize(g: Group):
    """§6.4.1 L1609 ("it cannot authorize a second set"), L1613: a key of two sales registered; an
    attempt to register it with a sale's item of another key beside its own is quarantined; the
    journal then authorizes that item, which no registration of its own key holds."""
    stock10(g)
    c = sell9(g, "o-0")
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    register_key(g, [a, b])
    register_key(g, [a, b], "quarantined", ids=[a["id"], b["id"], c["id"]])
    g.mark("reject", authorize(g, c, attempt=1))


@fixture3
def r_v10_registered_one_without_the_other(g: Group):
    """The format ("The items of one key are registered together, in one entry"), §6.4.1 L1607:
    the key's complete association registered, and the home's outboxControl registers its first
    item alone."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    register_key(g, [a, b])
    g.mark("reject", obc(g, (a, "registered", 0)))


@fixture3
def r_v10_compacted_on_the_others_evidence(g: Group):
    """§6.4.5 (compaction evidence), per item: both items of a key resolved; the journal
    acknowledges the first alone, and the home compacts both in one entry."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    both_registered(g, [a, b])
    created_and_resolved(g, a)
    created_and_resolved(g, b)
    acknowledge(g, a)
    acknowledge(g, b, "unavailable")
    g.mark("reject", obc(g, (a, "compacted", 1), (b, "compacted", 1)))


@fixture3
def r_v10_dispatching_on_the_others_authorization(g: Group):
    """§6.4.1 L1613 ("→ authorized external dispatch"), per item: both items of a key registered;
    the journal authorizes attempt 1 of the first, and the home commits both dispatching under
    attempt 1."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    both_registered(g, [a, b])
    authorize(g, a, attempt=1)
    g.mark("reject", obc(g, (a, "dispatching", 1), (b, "dispatching", 1)))


@fixture3
def r_v10_resolved_on_the_others_report(g: Group):
    """§6.4.1 L1618, per item: both items of a key dispatched under attempt 1 and created; the
    journal resolves the first's report, and the home commits the second resolved."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    both_registered(g, [a, b])
    for it in (a, b):
        dispatching9(g, it, 1)
        deliver(g, it, "created")
    report(g, a, 1, "created", "resolved")
    g.mark("reject", obc(g, (b, "resolved", 1)))


@fixture3
def r_v10_order_of_the_other_ordinal(g: Group):
    """§6.4.1 L1637 ("Each instruction carries (homeId, home revision, ordinal)"): the second
    item of a key dispatched naming ordinal 1, the first item's."""
    stock10(g)
    a, b = sell_two(g, "o-12", "o-1", "o-2")
    both_registered(g, [a, b])
    dispatching9(g, b, 1)
    wrong = dict(b, order=[2, b["order"][1], 1])
    g.mark("reject", deliver(g, wrong, "created"))


# ----- slice tessera-checker-v11: version 11, a journal that does not know an item (§6.4.1 L1631) -


def v11(g: Group, recipient: str = "idempotent", dispatch: str = "nonProduction"):
    """Makes `g` a version 11 history (slice tessera-checker-v11): version 10's, with the journal
    event's op `forget` (the test making the journal fail its assumption, §6.3) and `authorize`'s
    answer `unknown` (TM6's slice 6m; TESSERA v1.6's third draft, §6.4.1 L1631)."""
    v10(g, recipient, dispatch)
    g.version = 11


def stock11(
    g: Group, recipient: str = "idempotent", dispatch: str = "nonProduction", count: int = 3
) -> Home:
    """Version 11, home 2 of group 1, stock-1, opened and replenished with `count`."""
    v11(g, recipient, dispatch)
    h = g.home(2)
    g.open(2)
    stock_request(g, 2, "r-1", "replenish:", [count], ("committed", count, []))
    h.stock = count
    return h


def forget(g: Group, it: dict, answer: str = "forgotten") -> int:
    """Version 11: the test makes the journal forget the item's effect (no home; the format's
    `forget`): from then the journal knows neither the effect nor the registration that named
    it."""
    return journal(g, "forget", answer, effectId=it["id"])


def unknown(g: Group, it: dict) -> int:
    """A lookup of the item that finds no registration at the journal: answered unknown."""
    return journal(g, "lookup", "unknown", effectId=it["id"])


def two_sales11(g: Group, recipient: str = "idempotent") -> tuple[dict, dict]:
    """Version 11: two sales at home 2 under two keys, each item registered on its own."""
    stock11(g, recipient)
    a = sell9(g, "o-1")
    b = sell9(g, "o-2")
    registered9(g, a)
    registered9(g, b)
    return a, b


@fixture3
def a_v11_forgotten_registered(g: Group):
    """§6.4.1 L1627 ("An item enters it from `Registered` as well"), L1631 ("Where a lookup finds
    no registration at the journal for an item that the home has recorded as `Registered` or
    later, the journal has failed its assumption"), the format's version 11: two sales' items
    registered; the test makes the journal forget the first; the leader's authorize of it is
    answered unknown, its lookup unknown, and the home commits it unresolvedDelivery under attempt
    0, never registering it again, while the second sale's item is dispatched, resolved and
    compacted beside it. The test's reconciliations are refused, one answer lost (allowing
    nothing), and a second forget of it is answered unknown. The item stays unresolved, and a
    third sale is refused OutboxBacklogExceeded while it is held."""
    a, b = two_sales11(g)
    forget(g, a)
    authorize(g, a, "unknown")
    unknown(g, a)
    obc(g, (a, "unresolvedDelivery", 0))
    dispatching9(g, b, 1)
    deliver(g, b, "created")
    resolved9(g, b, 1)
    compacted9(g, b, 1)
    reconcile(g, a, "another", "refused")
    reconcile(g, a, "resolve", "lost")
    forget(g, a, "unknown")
    unknown(g, a)
    refused(g, "o-3", "sellOneFor:", ["o-3"], "o-3a")


@fixture3
def a_v11_forgotten_dispatching(g: Group):
    """§6.4.1 L1631, §6.4.2 L1649, the format's version 11: two sales' items registered; attempt
    1 of the first is authorized and dispatched, and the order created; the test makes the journal
    forget it before the outcome is reported, and the report is answered stale; the leader's
    lookup answers unknown, and the home commits the item unresolvedDelivery under attempt 1. The
    second sale's item is dispatched beside it, its reply lost and retried under its effect ID
    (exists), resolved and compacted. The test's reconciliation is refused, and the item stays
    unresolved."""
    a, b = two_sales11(g)
    dispatching9(g, a, 1)
    deliver(g, a, "created")
    dispatching9(g, b, 1)
    forget(g, a)
    report(g, a, 1, "created", "stale")
    deliver(g, b, "lost")
    unknown(g, a)
    obc(g, (a, "unresolvedDelivery", 1))
    report(g, b, 1, "unknown", "retryable")
    dispatching9(g, b, 2)
    deliver(g, b, "exists")
    resolved9(g, b, 2, "exists")
    compacted9(g, b, 2)
    reconcile(g, a, "another", "refused")


@fixture3
def a_v11_forgotten_resolved_and_pending(g: Group):
    """§6.4.1 L1629, L1631, the format's version 11: three sales. The first item is resolved and
    the journal forgets it before it acknowledges the resolution: an acknowledge is refused, a
    lookup unknown, and the item stays resolved, never compacted. The second is resolved and
    acknowledged, then forgotten: the home holds the compaction evidence and compacts it. The
    third is pending (its registration's answer lost) when the journal forgets it: the home,
    which holds it pending, registers it as any pending item, and it goes through its
    lifecycle."""
    stock11(g)
    a = sell9(g, "o-1")
    b = sell9(g, "o-2")
    c = sell9(g, "o-3")
    registered9(g, a)
    registered9(g, b)
    created_and_resolved(g, a)
    created_and_resolved(g, b)
    forget(g, a)
    acknowledge(g, a, "refused")
    unknown(g, a)
    acknowledge(g, b)
    forget(g, b)
    obc(g, (b, "compacted", 1))
    register(g, c, "lost")
    forget(g, c, "ambiguous")
    unknown(g, c)
    through9(g, c)


@fixture3
def r_v11_registered_unresolved_without_forget(g: Group):
    """§6.4.1 L1627, L1631, the format's version 11: a lookup of a registered item answered
    unknown, with no forget of it, and the home commits it unresolvedDelivery from registered."""
    a, _ = two_sales11(g)
    unknown(g, a)
    g.mark("reject", obc(g, (a, "unresolvedDelivery", 0)))


@fixture3
def r_v11_registered_unresolved_without_lookup(g: Group):
    """§6.4.1 L1631 ("Where a lookup finds no registration at the journal"), the format's version
    11 (the change's evidence a lookup answered unknown after a forget): the journal forgets a
    registered item, and the home commits it unresolvedDelivery with no lookup."""
    a, _ = two_sales11(g)
    forget(g, a)
    g.mark("reject", obc(g, (a, "unresolvedDelivery", 0)))


@fixture3
def r_v11_lookup_before_the_forget(g: Group):
    """The format's version 11 ("a `lookup` of the item answered `unknown` after a `forget` of
    it"): a lookup of a registered item answered unknown, then a forget of it, and the home commits
    it unresolvedDelivery on the lookup that came before the forget."""
    a, _ = two_sales11(g)
    unknown(g, a)
    forget(g, a)
    g.mark("reject", obc(g, (a, "unresolvedDelivery", 0)))


@fixture3
def r_v11_pending_unresolved(g: Group):
    """§6.4.1 L1631 ("an item that the home has recorded as `Registered` or later"), the format's
    version 11 (from `registered` or `dispatching`): an item still pending at its home, its
    registration's answer lost; the journal forgets it, a lookup answers unknown, and the home
    commits it unresolvedDelivery from pending."""
    stock11(g)
    a = sell9(g, "o-1")
    register(g, a, "lost")
    forget(g, a)
    unknown(g, a)
    g.mark("reject", obc(g, (a, "unresolvedDelivery", 0)))


@fixture3
def r_v11_unresolved_under_another_attempt(g: Group):
    """The format's version 11 ("under its last attempt, 0 for an item never dispatched"): a
    registered item forgotten and looked up unknown, committed unresolvedDelivery under attempt
    1."""
    a, _ = two_sales11(g)
    forget(g, a)
    unknown(g, a)
    g.mark("reject", obc(g, (a, "unresolvedDelivery", 1)))


@fixture3
def r_v11_resolved_to_unresolved(g: Group):
    """§6.4.1 L1631 ("An item not yet `Resolved` goes to `UnresolvedDelivery`"): a resolved item
    forgotten before its acknowledgement and looked up unknown, committed unresolvedDelivery."""
    a, _ = two_sales11(g)
    created_and_resolved(g, a)
    forget(g, a)
    unknown(g, a)
    g.mark("reject", obc(g, (a, "unresolvedDelivery", 1)))


@fixture3
def r_v11_registered_again(g: Group):
    """§6.4.1 L1631 ("The home MUST NOT register the item again on its own"): a registered item
    forgotten and looked up unknown; the leader registers it again, and the journal registers
    it."""
    a, _ = two_sales11(g)
    forget(g, a)
    unknown(g, a)
    g.mark("reject", register(g, a))


@fixture3
def r_v11_registered_again_while_dispatching(g: Group):
    """§6.4.1 L1631: an item dispatching under attempt 1, forgotten; the leader registers it again,
    the journal unavailable: the call is the home's registration on its own, whatever it is
    answered."""
    a, _ = two_sales11(g)
    dispatching9(g, a, 1)
    forget(g, a)
    g.mark("reject", register(g, a, "unavailable"))


@fixture3
def r_v11_compacted_after_forget(g: Group):
    """§6.4.1 L1629, L1633 ("A `Resolved` item whose resolution the journal had not acknowledged
    before the loss is compacted once the journal acknowledges it in the new registration"): a
    resolved item forgotten before its acknowledgement; the acknowledge is refused, and the home
    compacts it."""
    a, _ = two_sales11(g)
    created_and_resolved(g, a)
    forget(g, a)
    acknowledge(g, a, "refused")
    g.mark("reject", obc(g, (a, "compacted", 1)))


@fixture3
def r_v11_left_on_a_lost_reconcile(g: Group):
    """The format's version 11 (a `reconcile` of an effect the journal does not know is refused),
    §6.4.1 L1627: a registered item forgotten and committed unresolvedDelivery; the test's
    reconciliation resolving it is answered lost, which allows nothing, and the home commits it
    resolved."""
    a, _ = two_sales11(g)
    forget(g, a)
    unknown(g, a)
    obc(g, (a, "unresolvedDelivery", 0))
    reconcile(g, a, "resolve", "lost")
    g.mark("reject", obc(g, (a, "resolved", 0)))


@fixture3
def r_v11_lookup_known_after_forget(g: Group):
    """The format's version 11 (after a forget the journal answers a lookup unknown): a registered
    item forgotten, and a lookup of it answered registered."""
    a, _ = two_sales11(g)
    forget(g, a)
    g.mark("reject", lookup9(g, a, "registered", 0))


@fixture3
def r_v11_authorized_after_forget(g: Group):
    """The format's version 11 (after a forget the journal answers an authorize unknown), §6.4.1
    L1613: a registered item forgotten, and an authorize of it answered authorized."""
    a, _ = two_sales11(g)
    forget(g, a)
    g.mark("reject", authorize(g, a, attempt=1))


@fixture3
def r_v11_report_resolved_after_forget(g: Group):
    """The format's version 11 (after a forget the journal answers a report stale): an item
    dispatched under attempt 1 and created, forgotten, and the report answered resolved."""
    a, _ = two_sales11(g)
    dispatching9(g, a, 1)
    deliver(g, a, "created")
    forget(g, a)
    g.mark("reject", report(g, a, 1, "created", "resolved"))


@fixture3
def r_v11_acknowledged_after_forget(g: Group):
    """The format's version 11 (after a forget the journal refuses an acknowledge): a resolved item
    forgotten, and its acknowledge answered acknowledged."""
    a, _ = two_sales11(g)
    created_and_resolved(g, a)
    forget(g, a)
    g.mark("reject", acknowledge(g, a))


@fixture3
def r_v11_reconciled_after_forget(g: Group):
    """The format's version 11 (after a forget the journal refuses a reconcile): a registered item
    forgotten and committed unresolvedDelivery; the test's reconciliation allowing another attempt
    answered retryable."""
    a, _ = two_sales11(g)
    forget(g, a)
    unknown(g, a)
    obc(g, (a, "unresolvedDelivery", 0))
    g.mark("reject", reconcile(g, a, "another", "retryable"))


@fixture3
def r_v11_forgotten_never_registered(g: Group):
    """The format's version 11 (`forgotten`, or `unknown` for an effect the journal did not know):
    a sale's item whose registration the journal refused unavailable, forgotten and answered
    forgotten."""
    stock11(g)
    a = sell9(g, "o-1")
    register(g, a, "unavailable")
    g.mark("reject", forget(g, a))


@fixture3
def r_v11_forget_of_a_known_effect_unknown(g: Group):
    """The format's version 11: a registered item forgotten, and the forget answered unknown, as
    for an effect the journal did not know."""
    a, _ = two_sales11(g)
    g.mark("reject", forget(g, a, "unknown"))


@fixture3
def r_v11_authorize_unknown_while_known(g: Group):
    """The format's version 11 (an authorize is answered unknown where no registration names the
    effect): a registered item, not forgotten, and its authorize answered unknown."""
    a, _ = two_sales11(g)
    g.mark("reject", authorize(g, a, "unknown"))


@fixture3
def a_v11_late_packet(g: Group):
    """§6.4.2 L1649 ("A worker lease expiring does not prove its earlier packet cannot arrive";
    v1.6's fifth draft: "none that a leader or a worker holds unsent, and none in flight"): a
    recipient without idempotency. Attempt 1 is authorized and the home commits it dispatching;
    the leader crashes with the attempt's packet on its way. The new leader reports the outcome
    unknown (unresolved) and commits the item unresolvedDelivery, and no reconciliation allows
    anything. Then attempt 1's late packet reaches the recipient and makes the one order (the
    history notes a call when it arrives: no retry), the test reconciles the item resolved, and it
    is acknowledged and compacted."""
    stock11(g, "nonIdempotent")
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    g.new_term(2)
    report(g, a, 1, "unknown", "unresolved")
    obc(g, (a, "unresolvedDelivery", 1))
    authorize(g, a, "refused")
    deliver(g, a, "created")
    reconcile(g, a, "resolve", "resolved")
    obc(g, (a, "resolved", 1))
    compacted9(g, a, 1)


@fixture3
def a_v11_late_after_reconciliation(g: Group):
    """§6.4.1 L1631 (v1.6's ninth draft: "One is not answered where reconciliation opened its item
    to a further attempt on the recipient's idempotency alone, since it can still arrive"), §6.4.2
    L1651: an idempotent recipient; two items, each with a packet on its way as the leader crashes.
    The test allows the first another attempt, and attempt 1's packet arrives before attempt 2 is
    authorized. The second's attempt 1 made the order, its reply lost, and attempt 2 is on its way
    as the test resolves the item on that order; its packet arrives after and finds it."""
    a, b = two_sales11(g)
    dispatching9(g, a, 1)
    dispatching9(g, b, 1)
    deliver(g, b, "lost")
    report(g, b, 1, "unknown", "retryable")
    dispatching9(g, b, 2)
    g.new_term(2)
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    reconcile(g, a, "another", "retryable")
    deliver(g, a, "created")
    dispatching9(g, a, 2)
    deliver(g, a, "exists")
    resolved9(g, a, 2, "exists")
    compacted9(g, a, 2)
    report(g, b, 2, "unknown", "retryable")
    obc(g, (b, "unresolvedDelivery", 2))
    reconcile(g, b, "resolve", "resolved")
    deliver(g, b, "exists")
    obc(g, (b, "resolved", 2))
    compacted9(g, b, 2)


@fixture3
def r_v11_packet_after_reconciliation(g: Group):
    """§6.4.2 L1649 (v1.6's fifth draft: a further attempt only where reconciliation establishes
    that no attempt can still be dispatched or arrive), §6.4.1 L1631 ("An attempt that an earlier
    reconciliation's finding covered stays answered"): a recipient without idempotency. Attempt 1's
    outcome is reported unknown (unresolved), no call of it having reached the recipient, and the
    test reconciles it with another attempt; then a call of the effect reaches the recipient before
    attempt 2 is authorized. It cannot be attempt 1's late packet, which the reconciliation's
    finding covered."""
    stock11(g, "nonIdempotent")
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    report(g, a, 1, "unknown", "unresolved")
    obc(g, (a, "unresolvedDelivery", 1))
    reconcile(g, a, "another", "retryable")
    g.mark("reject", deliver(g, a, "created"))


def stock10_registered(g: Group) -> dict:
    """Version 10, home 2: a sale's item registered; returns it."""
    stock10(g)
    a = sell9(g, "o-1")
    registered9(g, a)
    return a


@fixture3
def m_v10_forget_event(g: Group):
    """The reader: a journal event forget, which version 11 adds, in a version 10 history."""
    a = stock10_registered(g)
    g.mark("line", forget(g, a) + 1)


@fixture3
def m_v10_authorize_unknown(g: Group):
    """The reader: authorize answered unknown, which version 11 adds, in a version 10 history."""
    a = stock10_registered(g)
    g.mark("line", authorize(g, a, "unknown") + 1)


# ----- slice tessera-checker-v12: version 12, the attempt a call was sent under (§6.4.2 L1649) --


def v12(g: Group, recipient: str = "idempotent", dispatch: str = "nonProduction"):
    """Makes `g` a version 12 history (slice tessera-checker-v12): version 11's, with the attempt
    and the time of sending of each call to the recipient, shop-2's requests `countOf:`,
    `enqueueMany:` and `keepItems:`, and the `c + 1` objects of `publishPriceList: c of: s` (TM6's
    slice 6o)."""
    v11(g, recipient, dispatch)
    g.version = 12


def sold12(g: Group, recipient: str = "idempotent") -> dict:
    """Version 12, home 2 of group 1, stock-1, replenished with 3; a sale's item registered."""
    v12(g, recipient)
    h = g.home(2)
    g.open(2)
    stock_request(g, 2, "r-1", "replenish:", [3], ("committed", 3, []))
    h.stock = 3
    a = sell9(g, "o-1")
    registered9(g, a)
    return a


def now(g: Group) -> int:
    """A time after the last event's and before the next one's."""
    return 1000 * len(g.events) + 500


def time_of(seq: int) -> int:
    """The time of the event `seq` (`Group.ev`)."""
    return 1000 * seq


def call(g: Group, it: dict, attempt: int, answer: str, sent=None) -> int:
    """Version 12: a dispatch of the item under `attempt`, handled now and sent at `sent`, or just
    before it was handled."""
    sent = now(g) if sent is None else sent
    seq = deliver(g, it, answer)
    g.events[seq - 1].update({"attempt": attempt, "sent": sent})
    return seq


def unresolved12(g: Group, it: dict, n: int = 1) -> int:
    """Attempt `n`'s outcome reported unknown to a recipient without idempotency (unresolved), and
    the item's change to unresolvedDelivery; returns the report's seq."""
    seq = report(g, it, n, "unknown", "unresolved")
    obc(g, (it, "unresolvedDelivery", n))
    return seq


def resolved_by_reconciliation(g: Group, it: dict, n: int, finding: str = "ordered"):
    """The test reconciles the item resolved, on the order that the recipient holds or stating that
    none was made (`notOrdered`), and the home records it and compacts it."""
    reconcile(g, it, "resolve", "resolved", finding)
    obc(g, (it, "resolved", n))
    compacted9(g, it, n)


def lost_and_found(g: Group, it: dict, n: int):
    """The journal forgets the item, a lookup finds it unknown, and the home commits the item
    unresolvedDelivery under `n`, its last attempt."""
    forget(g, it)
    unknown(g, it)
    obc(g, (it, "unresolvedDelivery", n))


@fixture3
def a_v12_deposed_packet(g: Group):
    """§6.4.2 L1649 ("A worker lease expiring does not prove its earlier packet cannot arrive"),
    L1641 to L1647, the format's version 12: an idempotent recipient. The leader sends attempt 1's
    call and is deposed; the next leader reports attempt 1 unknown (retryable), attempt 2 is
    authorized, and its call creates the order. Then attempt 1's packet arrives and finds it
    (exists), and attempt 2 is reported, resolved and compacted."""
    a = sold12(g)
    dispatching9(g, a, 1)
    first = now(g)
    g.new_term(2)
    report(g, a, 1, "unknown", "retryable")
    dispatching9(g, a, 2)
    call(g, a, 2, "created")
    call(g, a, 1, "exists", first)
    resolved9(g, a, 2)
    compacted9(g, a, 2)


@fixture3
def a_v12_repeated_and_late(g: Group):
    """§6.4.2 L1647 ("Lost replies may be resolved by lookup or retry of the same ID"): an
    idempotent recipient. Attempt 1's reply is lost and its leader calls again under attempt 1
    (exists); the reply of that call is ambiguous to the leader's successor, which reports attempt 1
    unknown, and attempt 2 is authorized and resolved. The deposed leader, which knows nothing of
    it, sends a third call under attempt 1 after both, and finds the order (noted: the history does
    not show what it knew)."""
    a = sold12(g)
    dispatching9(g, a, 1)
    call(g, a, 1, "lost")
    call(g, a, 1, "exists")
    g.new_term(2)
    report(g, a, 1, "unknown", "retryable")
    dispatching9(g, a, 2)
    call(g, a, 2, "exists")
    resolved9(g, a, 2, "exists")
    call(g, a, 1, "exists")
    compacted9(g, a, 2)


@fixture3
def a_v12_late_without_idempotency(g: Group):
    """§6.4.2 L1649, L1651: a recipient without idempotency; two items. The leader sends the first's
    attempt 1, holds the second's unsent, and is deposed; its successor reports both unknown
    (unresolved), and no reconciliation allows another attempt. The first's packet arrives, sent
    before the report; the second's, which the deposed leader sends only now, too (noted: "An
    attempt that a leader holds unsent when its item enters `UnresolvedDelivery` is never sent", and
    the history does not show whether the sender knew the item's state). Each item has one call and
    one order, on which the test resolves it."""
    a = sold12(g, "nonIdempotent")
    b = sell9(g, "o-2")
    registered9(g, b)
    dispatching9(g, a, 1)
    dispatching9(g, b, 1)
    first = now(g)
    g.new_term(2)
    unresolved12(g, a)
    unresolved12(g, b)
    call(g, a, 1, "created", first)
    call(g, b, 1, "created")
    resolved_by_reconciliation(g, a, 1)
    resolved_by_reconciliation(g, b, 1)


@fixture3
def a_v12_resolved_on_the_order_found(g: Group):
    """§6.4.2 L1651 ("One that rests on an order found needs none: at most one order can be made for
    the item, and that one is found"): a recipient without idempotency. Attempt 1's reply is lost,
    the item is unresolved, and the test resolves it on the order that the recipient holds."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    call(g, a, 1, "lost")
    unresolved12(g, a)
    resolved_by_reconciliation(g, a, 1)


@fixture3
def a_v12_late_after_the_order_found(g: Group):
    """§6.4.2 L1647, L1651: an idempotent recipient. The leader calls under attempt 1, its reply is
    lost, it calls again, and it is deposed; its successor commits the item unresolvedDelivery, and
    the test resolves it on the order found. The second call was in flight: it arrives after the
    resolution, which needs no finding that none can, and finds the order (exists)."""
    a = sold12(g)
    dispatching9(g, a, 1)
    call(g, a, 1, "lost")
    again = now(g)
    g.new_term(2)
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    reconcile(g, a, "resolve", "resolved", "ordered")
    call(g, a, 1, "exists", again)
    obc(g, (a, "resolved", 1))
    compacted9(g, a, 1)


@fixture3
def a_v12_no_order_made(g: Group):
    """§6.4.2 L1651 ("A resolution stating that no order was made needs the finding above that a
    further attempt needs"): a recipient without idempotency; two items. No call of the first ever
    reaches the recipient: its leader held attempt 1 unsent and gave it up. The second's one call
    was refused (unavailable: it changed nothing). The test resolves both stating that no order was
    made, and none is."""
    a = sold12(g, "nonIdempotent")
    b = sell9(g, "o-2")
    registered9(g, b)
    dispatching9(g, a, 1)
    unresolved12(g, a)
    resolved_by_reconciliation(g, a, 1, "notOrdered")
    dispatching9(g, b, 1)
    call(g, b, 1, "unavailable")
    unresolved12(g, b)
    resolved_by_reconciliation(g, b, 1, "notOrdered")


@fixture3
def a_v12_another_at_an_idempotent_recipient(g: Group):
    """§6.4.1 L1631 ("unless the recipient's idempotency makes a repeated attempt safe"), §6.4.2
    L1651: an idempotent recipient; two items, attempt 1 of each authorized. The leader sends the
    first's call and is deposed; the next one commits both unresolvedDelivery, and the test allows
    each another attempt, with one call in flight and one held unsent, which needs no finding here.
    Attempt 2 of each makes the order. The first's packet arrives and finds it; the deposed leader
    sends the second's only then, and it finds it too (noted: the sender may not know of the
    change)."""
    a = sold12(g)
    b = sell9(g, "o-2")
    registered9(g, b)
    dispatching9(g, a, 1)
    dispatching9(g, b, 1)
    first = now(g)
    g.new_term(2)
    for it in (a, b):
        report(g, it, 1, "unknown", "retryable")
        obc(g, (it, "unresolvedDelivery", 1))
        reconcile(g, it, "another", "retryable")
        dispatching9(g, it, 2)
        call(g, it, 2, "created")
    call(g, a, 1, "exists", first)
    call(g, b, 1, "exists")
    for it in (a, b):
        resolved9(g, it, 2)
        compacted9(g, it, 2)


def let_stand12(g: Group, it: dict) -> int:
    """Attempt 1's call sent and its leader deposed; the next one commits the item
    unresolvedDelivery, and the test allows it another attempt on the recipient's idempotency alone.
    Attempt 2 is dispatching. Returns the time of the sending."""
    dispatching9(g, it, 1)
    first = now(g)
    g.new_term(2)
    report(g, it, 1, "unknown", "retryable")
    obc(g, (it, "unresolvedDelivery", 1))
    reconcile(g, it, "another", "retryable")
    dispatching9(g, it, 2)
    return first


def unresolved_again12(g: Group, it: dict):
    """Attempt 2's call refused and reported unknown, and the item unresolvedDelivery under it."""
    call(g, it, 2, "unavailable")
    report(g, it, 2, "unknown", "retryable")
    obc(g, (it, "unresolvedDelivery", 2))


@fixture3
def a_v12_let_stand_arrives_before_the_finding(g: Group):
    """§6.4.1 L1631 ("One is not answered where reconciliation opened its item to a further attempt
    on the recipient's idempotency alone, since it can still arrive, and a later finding covers
    it"), §6.4.2 L1651: an idempotent recipient; two items, each allowed another attempt with
    attempt 1's call in flight, and unresolved again under attempt 2. Attempt 1's packet arrives
    before the test resolves the item: the first's makes the order, on which it is resolved; the
    second's is refused (unavailable: it changed nothing), and nothing is left to arrive as the test
    states that no order was made."""
    a = sold12(g)
    b = sell9(g, "o-2")
    registered9(g, b)
    for it, answer, finding in ((a, "created", "ordered"), (b, "unavailable", "notOrdered")):
        first = let_stand12(g, it)
        unresolved_again12(g, it)
        call(g, it, 1, answer, first)
        resolved_by_reconciliation(g, it, 2, finding)


@fixture3
def a_v12_repeated_while_unresolved(g: Group):
    """§6.4.2 L1647 ("Lost replies may be resolved by lookup or retry of the same ID"), L1651: an
    idempotent recipient. The only leader of the log sends attempt 1's call, commits the item
    unresolvedDelivery with no loss found, and calls again under attempt 1. The second call arrives
    first and makes the order, and then the first, which shows that the attempt was not held unsent
    when the item became unresolved."""
    a = sold12(g)
    dispatching9(g, a, 1)
    first = now(g)
    obc(g, (a, "unresolvedDelivery", 1))
    lookup9(g, a, "dispatching", 1)
    call(g, a, 1, "created")
    call(g, a, 1, "exists", first)
    resolved_by_reconciliation(g, a, 1)


@fixture3
def a_v12_resolution_stands(g: Group):
    """§6.4.1 L1631 ("A resolution that an earlier reconciliation made stands"), the format's
    `forget`: a recipient without idempotency. The test resolves the unresolved item stating that no
    order was made, and the journal forgets it. A further attempt is refused, an authorization is
    answered unknown, and the home, which had learned of the resolution, records it. Nothing opens
    the item again."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    unresolved12(g, a)
    reconcile(g, a, "resolve", "resolved", "notOrdered")
    lookup9(g, a, "resolved", 1)
    forget(g, a)
    reconcile(g, a, "another", "refused")
    authorize(g, a, "unknown")
    obc(g, (a, "resolved", 1))


@fixture3
def a_v12_again_after_a_refusal(g: Group):
    """§6.4.2 L1649, the format's `unavailable` ("the call was refused and changed nothing"): a
    recipient without idempotency refuses attempt 1's call; the leader sends it again under attempt
    1 once it was refused, and it makes the one order."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    call(g, a, 1, "unavailable")
    call(g, a, 1, "created")
    resolved9(g, a, 1)
    compacted9(g, a, 1)


@fixture3
def a_v12_equal_times(g: Group):
    """The format's version 12 ("of an event at the same `time` as `sent`, the history does not say
    which came first"): a recipient without idempotency; three items. The first's call is sent at
    the time its attempt is authorized, refused, and sent again at the time of the refusal; the
    second's is sent at the time its outcome is reported unknown; each is accepted, since the
    sending may have come on the side that §6.4.2 L1649 allows. So is, at the third, a loss found at
    the time of the sending (§6.4.1 L1631)."""
    a = sold12(g, "nonIdempotent")
    b = sell9(g, "o-2")
    c = sell9(g, "o-3")
    registered9(g, b)
    registered9(g, c)
    sent = time_of(authorize(g, a, attempt=1))
    obc(g, (a, "dispatching", 1))
    refusal = time_of(call(g, a, 1, "unavailable", sent))
    call(g, a, 1, "created", refusal)
    resolved9(g, a, 1)
    dispatching9(g, b, 1)
    sent = time_of(unresolved12(g, b))
    call(g, b, 1, "created", sent)
    dispatching9(g, c, 1)
    forget(g, c)
    sent = time_of(unknown(g, c))
    obc(g, (c, "unresolvedDelivery", 1))
    call(g, c, 1, "created", sent)


@fixture3
def a_v12_attempt_by_lookup(g: Group):
    """§6.4.2 L1641, L1647: an idempotent recipient. The answer that authorizes attempt 1 is lost;
    the leader finds the attempt at the journal by a lookup and dispatches under it (noted: no
    answer authorized it, and the call names the attempt that the lookup showed)."""
    a = sold12(g)
    authorize(g, a, "lost")
    lookup9(g, a, "dispatching", 1)
    obc(g, (a, "dispatching", 1))
    call(g, a, 1, "created")
    resolved9(g, a, 1)
    compacted9(g, a, 1)


@fixture3
def a_v12_loss_unknown_to_the_sender(g: Group):
    """§6.4.1 L1631 ("Its leader gives up the attempts that it holds unsent and reports them"): an
    idempotent recipient; two items, attempt 1 of each authorized. The leader
    sends the first's call and is deposed; the journal forgets both, the next leader finds it and
    commits both unresolvedDelivery. The first's packet arrives, sent before; the second's the
    deposed leader sends only then: it is not the leader that found the loss (noted)."""
    a = sold12(g)
    b = sell9(g, "o-2")
    registered9(g, b)
    dispatching9(g, a, 1)
    dispatching9(g, b, 1)
    first = now(g)
    g.new_term(2)
    lost_and_found(g, a, 1)
    lost_and_found(g, b, 1)
    call(g, a, 1, "created", first)
    call(g, b, 1, "created")


@fixture3
def r_v12_attempt_never_authorized(g: Group):
    """§6.4.1 L1613 ("durable registration of complete association → authorized external dispatch"),
    the format's version 12: attempt 1 is authorized, and a call is sent under attempt 2."""
    a = sold12(g)
    dispatching9(g, a, 1)
    g.mark("reject", call(g, a, 2, "created"))


@fixture3
def r_v12_authorized_after_sent(g: Group):
    """§6.4.1 L1613: a call under attempt 1 sent before the journal authorizes the attempt, and
    handled after."""
    a = sold12(g)
    early = now(g)
    dispatching9(g, a, 1)
    g.mark("reject", call(g, a, 1, "created", early))


@fixture3
def r_v12_resumed_by_lookup(g: Group):
    """§6.4.2 L1649 ("an attempt that the journal shows authorized and whose outcome the home has
    not recorded, whoever made it ... it may have been dispatched, and a leader does not resume it
    as its own"), §7.8 L2874: a recipient without idempotency. The answer that authorizes attempt
    1 is lost, a lookup shows it, and a leader dispatches under it."""
    a = sold12(g, "nonIdempotent")
    authorize(g, a, "lost")
    lookup9(g, a, "dispatching", 1)
    g.mark("reject", call(g, a, 1, "created"))


@fixture3
def r_v12_sent_after_the_loss(g: Group):
    """§6.4.1 L1631 ("only reconciliation authorizes anything further for it ... Its leader gives up
    the attempts that it holds unsent and reports them"): an idempotent recipient. The only leader
    of the log has attempt 1 authorized, finds that the journal does not know the item, commits it
    unresolvedDelivery, asks the journal once more, and then sends attempt 1's call."""
    a = sold12(g)
    dispatching9(g, a, 1)
    lost_and_found(g, a, 1)
    unknown(g, a)
    g.mark("reject", call(g, a, 1, "created"))


@fixture3
def r_v12_held_attempt_after_the_loss(g: Group):
    """§6.4.1 L1627, L1631, §7.8 L2875: a recipient without idempotency. Attempt 1 is authorized,
    its leader holds it unsent, and the home still holds the item registered when the leader finds
    the loss: it commits the item unresolvedDelivery under 0, and then sends the attempt that it
    should have reported."""
    a = sold12(g, "nonIdempotent")
    authorize(g, a, attempt=1)
    lost_and_found(g, a, 0)
    unknown(g, a)
    g.mark("reject", call(g, a, 1, "created"))


@fixture3
def r_v12_another_in_flight(g: Group):
    """§6.4.2 L1649 ("that none can still be dispatched or arrive: none that a leader or a worker
    holds unsent, and none in flight"): a recipient without idempotency. The leader sends attempt
    1's call and is deposed; the next one reports it unknown, and the test allows another attempt
    while the call is on its way. Attempt 2 makes an order, and attempt 1's packet then a second.
    The reconciliation is rejected."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    first = now(g)
    g.new_term(2)
    unresolved12(g, a)
    g.mark("reject", reconcile(g, a, "another", "retryable"))
    dispatching9(g, a, 2)
    call(g, a, 2, "created")
    call(g, a, 1, "created", first)


@fixture3
def r_v12_another_at_the_time_of_sending(g: Group):
    """§6.4.2 L1649, the format's version 12 (equal times): a recipient without idempotency.
    Attempt 1's call is sent at the very time of the reconciliation that allows another attempt: it
    was in flight, or it was held unsent, and the reconciliation needed that neither was so."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    g.new_term(2)
    unresolved12(g, a)
    seq = g.mark("reject", reconcile(g, a, "another", "retryable"))
    call(g, a, 1, "unavailable", time_of(seq))


@fixture3
def r_v12_held_unsent_at_another(g: Group):
    """§6.4.2 L1649, §7.8 L2875 ("an attempt that a leader was authorized and had not sent arrives
    beside the new one"): a recipient without idempotency. The leader holds attempt 1 unsent and is
    deposed; the next one reports it unknown, the test allows another attempt, attempt 2 makes the
    order, and the deposed leader sends attempt 1's call."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    g.new_term(2)
    unresolved12(g, a)
    reconcile(g, a, "another", "retryable")
    dispatching9(g, a, 2)
    call(g, a, 2, "created")
    g.mark("reject", call(g, a, 1, "created"))


@fixture3
def r_v12_second_call_of_an_attempt(g: Group):
    """§6.4.2 L1649 ("durably authorize at most one outbound attempt"): a recipient without
    idempotency. Attempt 1's call is lost on its way back, and its leader sends a second one under
    attempt 1."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    call(g, a, 1, "lost")
    g.mark("reject", call(g, a, 1, "created"))


@fixture3
def r_v12_second_call_before_the_refusal(g: Group):
    """§6.4.2 L1649 ("suspends blind retry"): a recipient without idempotency. The leader sends two
    calls under attempt 1; the first is refused (unavailable) only after the second was sent."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    both = now(g)
    call(g, a, 1, "unavailable", both)
    g.mark("reject", call(g, a, 1, "created", both + 1))


@fixture3
def r_v12_retry_while_unresolved(g: Group):
    """§6.4.2 L1649 ("suspends blind retry"), §6.4.1 L1627 ("`UnresolvedDelivery` is left only by
    reconciliation"): a recipient without idempotency refuses attempt 1's call. The only leader of
    the log reports the attempt unknown, commits the item unresolvedDelivery, is refused another
    attempt, and then sends attempt 1's call again."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    call(g, a, 1, "unavailable")
    unresolved12(g, a)
    authorize(g, a, "refused")
    g.mark("reject", call(g, a, 1, "created"))


@fixture3
def r_v12_sent_while_unresolved(g: Group):
    """§6.4.2 L1651 ("An attempt that a leader holds unsent when its item enters
    `UnresolvedDelivery` is never sent: the leader gives it up and reports it to reconciliation"),
    §7.8 L2877: a recipient without idempotency. The only leader of the log reports attempt 1
    unknown, commits the item unresolvedDelivery, is refused another attempt, and sends attempt 1's
    first call. The test then resolves the item on the order it made."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    unresolved12(g, a)
    authorize(g, a, "refused")
    g.mark("reject", call(g, a, 1, "created"))
    resolved_by_reconciliation(g, a, 1)


@fixture3
def r_v12_sent_before_the_answer(g: Group):
    """§6.4.2 L1651, §7.8 L2877: a recipient without idempotency. The only leader of the log commits
    the item unresolvedDelivery and then sends attempt 1's first call. While it is on its way the
    test's reconciliation is refused, which answers nothing; the call then arrives."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    unresolved12(g, a)
    authorize(g, a, "refused")
    held = now(g)
    reconcile(g, a, "resolve", "refused", "ordered")
    g.mark("reject", call(g, a, 1, "created", held))


@fixture3
def r_v12_no_order_in_flight(g: Group):
    """§6.4.2 L1651 ("A resolution stating that no order was made needs the finding above that a
    further attempt needs, since an attempt that arrived after it would make the order that it
    denies"), §7.8 L2876: a recipient without idempotency. Attempt 1's outcome is reported unknown,
    and the test resolves the item stating that no order was made while attempt 1's call is on its
    way: it arrives after and makes one. The reconciliation is rejected."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    first = now(g)
    unresolved12(g, a)
    g.mark("reject", reconcile(g, a, "resolve", "resolved", "notOrdered"))
    call(g, a, 1, "created", first)
    obc(g, (a, "resolved", 1))
    compacted9(g, a, 1)


@fixture3
def r_v12_held_unsent_at_no_order(g: Group):
    """§6.4.2 L1651, §7.8 L2876, L2877 ("the attempt is sent after reconciliation has relied on the
    leader's report, and arrives ... after a resolution that no order was made"): a recipient
    without idempotency. The leader holds attempt 1 unsent and is deposed; the next one reports it
    unknown, the test resolves the item stating that no order was made, and the deposed leader sends
    attempt 1's call."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    g.new_term(2)
    unresolved12(g, a)
    resolved_by_reconciliation(g, a, 1, "notOrdered")
    g.mark("reject", call(g, a, 1, "created"))


@fixture3
def r_v12_no_order_after_one_made(g: Group):
    """§6.4.2 L1649 ("that no attempt authorized for the item made an order ... What the recipient
    holds shows the first"), L1651 (the resolution "needs the finding above that a further attempt
    needs"): a recipient without idempotency. Attempt 1's call makes the order and its reply is
    lost; the test resolves the item stating that none was made."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    call(g, a, 1, "lost")
    unresolved12(g, a)
    g.mark("reject", reconcile(g, a, "resolve", "resolved", "notOrdered"))


@fixture3
def r_v12_order_found_where_none(g: Group):
    """§6.4.2 L1651 ("One that rests on an order found"), the format's version 12 ("on an order that
    the recipient holds under the effect ID"): a recipient without idempotency. No call of attempt 1
    has reached the recipient, and the test resolves the item on an order found."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    unresolved12(g, a)
    g.mark("reject", reconcile(g, a, "resolve", "resolved", "ordered"))


@fixture3
def r_v12_order_found_after_a_refusal(g: Group):
    """§6.4.2 L1651, the format's version 12: an idempotent recipient, whose one call was refused
    (unavailable: it changed nothing). The test's reconciliation on an order found takes effect, its
    answer lost: there is no order to find, whatever the recipient's kind."""
    a = sold12(g)
    dispatching9(g, a, 1)
    call(g, a, 1, "unavailable")
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    g.mark("reject", reconcile(g, a, "resolve", "lost", "ordered"))


@fixture3
def r_v12_second_order_after_the_one_found(g: Group):
    """§6.4.2 L1651 ("at most one order can be made for the item, and that one is found"), L1649
    ("durably authorize at most one outbound attempt"): a recipient without idempotency. Attempt 1's
    reply is lost, the test resolves the item on the order it made, and a second call of attempt 1,
    sent before that, makes another. The resolution stands; the call is rejected."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    call(g, a, 1, "lost")
    again = now(g)
    unresolved12(g, a)
    resolved_by_reconciliation(g, a, 1)
    g.mark("reject", call(g, a, 1, "created", again))


@fixture3
def r_v12_idempotent_sent_while_unresolved(g: Group):
    """§6.4.2 L1651 ("two rules hold at either kind of recipient"), §7.8 L2877: an idempotent
    recipient. The only leader of the log reports attempt 1 unknown, commits the item
    unresolvedDelivery, with no loss found, looks for what a reconciliation decided, and sends
    attempt 1's first call. The test then resolves the item on the order made."""
    a = sold12(g)
    dispatching9(g, a, 1)
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    lookup9(g, a, "retryable", 1)
    g.mark("reject", call(g, a, 1, "created"))
    resolved_by_reconciliation(g, a, 1)


@fixture3
def r_v12_given_up_sent_beside_another(g: Group):
    """§6.4.2 L1651 ("is never sent"), §6.4.1 L1631, §7.8 L2877: an idempotent recipient. The only
    leader of the log holds attempt 1 unsent as it commits the item unresolvedDelivery; the test
    allows another attempt, which needs no finding here, and attempt 2 makes the order. The leader
    then sends attempt 1's first call, which finds it. No reconciliation releases what it gave
    up."""
    a = sold12(g)
    dispatching9(g, a, 1)
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    reconcile(g, a, "another", "retryable")
    dispatching9(g, a, 2)
    call(g, a, 2, "created")
    g.mark("reject", call(g, a, 1, "exists"))


@fixture3
def r_v12_given_up_sent_after_the_order_found(g: Group):
    """§6.4.2 L1651 ("is never sent"), §7.8 L2877: an idempotent recipient. Attempt 1's reply is
    lost, attempt 2 is authorized, and its leader, the only one of the log, holds it unsent as it
    commits the item unresolvedDelivery. The test resolves the item on attempt 1's order, and the
    leader then sends attempt 2's first call."""
    a = sold12(g)
    dispatching9(g, a, 1)
    call(g, a, 1, "lost")
    report(g, a, 1, "unknown", "retryable")
    dispatching9(g, a, 2)
    obc(g, (a, "unresolvedDelivery", 2))
    reconcile(g, a, "resolve", "resolved", "ordered")
    g.mark("reject", call(g, a, 2, "exists"))


@fixture3
def r_v12_given_up_in_flight_at_no_order(g: Group):
    """§6.4.2 L1651, §7.8 L2877 ("the attempt is sent after reconciliation has relied on the
    leader's report"): a recipient without idempotency. The only leader of the log commits the item
    unresolvedDelivery and then sends attempt 1's first call; while it is on its way the test
    resolves the item stating that no order was made. The call is rejected, not the reconciliation:
    the leader sent what it had to give up."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    unresolved12(g, a)
    authorize(g, a, "refused")
    held = now(g)
    reconcile(g, a, "resolve", "resolved", "notOrdered")
    g.mark("reject", call(g, a, 1, "created", held))


@fixture3
def r_v12_idempotent_no_order_in_flight(g: Group):
    """§6.4.2 L1651 ("idempotency prevents a second order, not the first"), §7.8 L2876 ("at either
    kind of recipient"): an idempotent recipient. The leader sends attempt 1's call and is deposed;
    the next one commits the item unresolvedDelivery, and the test resolves it stating that no order
    was made. The call arrives after and makes one. The reconciliation is rejected."""
    a = sold12(g)
    dispatching9(g, a, 1)
    first = now(g)
    g.new_term(2)
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    g.mark("reject", reconcile(g, a, "resolve", "resolved", "notOrdered"))
    call(g, a, 1, "created", first)


@fixture3
def r_v12_idempotent_held_unsent_at_no_order(g: Group):
    """§6.4.2 L1651, §7.8 L2876: r_v12_held_unsent_at_no_order at an idempotent recipient."""
    a = sold12(g)
    dispatching9(g, a, 1)
    g.new_term(2)
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    resolved_by_reconciliation(g, a, 1, "notOrdered")
    g.mark("reject", call(g, a, 1, "created"))


@fixture3
def r_v12_idempotent_no_order_after_one_made(g: Group):
    """§6.4.2 L1651, §7.8 L2876: r_v12_no_order_after_one_made at an idempotent recipient."""
    a = sold12(g)
    dispatching9(g, a, 1)
    call(g, a, 1, "lost")
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    g.mark("reject", reconcile(g, a, "resolve", "resolved", "notOrdered"))


@fixture3
def r_v12_let_stand_in_flight_at_no_order(g: Group):
    """§6.4.1 L1631 ("since it can still arrive, and a later finding covers it"), §6.4.2 L1651, §7.8
    L2880 ("a finding that leaves out an attempt let stand on the recipient's idempotency alone"),
    without its losses: an idempotent recipient. The test allows another attempt with attempt 1's
    call in flight; attempt 2's call is refused, and the test resolves the item stating that no
    order was made. Attempt 1's packet then arrives and makes one. The resolution is rejected."""
    a = sold12(g)
    first = let_stand12(g, a)
    unresolved_again12(g, a)
    g.mark("reject", reconcile(g, a, "resolve", "resolved", "notOrdered"))
    call(g, a, 1, "created", first)


@fixture3
def r_v12_another_after_a_resolution(g: Group):
    """§6.4.1 L1618, L1627 (reconciliation "either resolves the item or authorizes one further
    attempt"): a recipient without idempotency. The test resolves the item stating that no order was
    made, the answer lost, and then allows it another attempt."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    unresolved12(g, a)
    reconcile(g, a, "resolve", "lost", "notOrdered")
    g.mark("reject", reconcile(g, a, "another", "retryable"))


@fixture3
def r_v12_another_after_a_lost_resolution(g: Group):
    """§6.4.1 L1631 ("A resolution that an earlier reconciliation made stands"), §7.8 L2878 ("an
    item that an earlier reconciliation resolved as not ordered, opened to a further attempt"): an
    idempotent recipient. The test resolves the item stating that no order was made, the journal
    forgets it, a lookup finds the loss, and the journal takes a reconciliation that allows another
    attempt."""
    a = sold12(g)
    dispatching9(g, a, 1)
    report(g, a, 1, "unknown", "retryable")
    obc(g, (a, "unresolvedDelivery", 1))
    reconcile(g, a, "resolve", "resolved", "notOrdered")
    forget(g, a)
    unknown(g, a)
    g.mark("reject", reconcile(g, a, "another", "retryable"))


@fixture3
def r_v12_authorized_after_a_lost_resolution(g: Group):
    """§6.4.1 L1631, §7.8 L2878: a recipient without idempotency. A sale's item is registered at the
    journal and still pending at its home as the test resolves it stating that no order was made;
    the journal forgets it, and the home registers it as any pending item is. The new registration
    is taken as new, and the journal authorizes an attempt, which could make the order that the
    resolution denied."""
    sold12(g, "nonIdempotent")
    a = sell9(g, "o-2")
    register(g, a)
    reconcile(g, a, "resolve", "resolved", "notOrdered")
    forget(g, a)
    registered9(g, a)
    g.mark("reject", authorize(g, a, attempt=1))


@fixture3
def r_v12_after_a_definite_outcome(g: Group):
    """§6.4.2 L1649: a recipient without idempotency. Attempt 1 is reported created, which is the
    recipient's answer to a call, before any call of it has reached the recipient; it does after."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    first = now(g)
    resolved9(g, a, 1)
    g.mark("reject", call(g, a, 1, "created", first))


@fixture3
def r_v12_late_packet_created_again(g: Group):
    """§6.4.2 L1647 ("atomically creates one durable order or recognizes the same one"):
    a_v12_deposed_packet, whose late packet the recipient answers created, a second order."""
    a = sold12(g)
    dispatching9(g, a, 1)
    first = now(g)
    g.new_term(2)
    report(g, a, 1, "unknown", "retryable")
    dispatching9(g, a, 2)
    call(g, a, 2, "created")
    g.mark("reject", call(g, a, 1, "created", first))


# Version 12's operations of shop-2, and the price list.

COUNT_OF, ENQUEUE_MANY, KEEP_ITEMS = "countOf:", "enqueueMany:", "keepItems:"
PRICE_LIST = "publishPriceList:of:"
NO_SUCH = [{"sym": "signal"}, {"sym": "Error"}, "no such label"]


def shop12(g: Group, version: int = 12, operations: str = "shop-2") -> Home:
    """Version 12 (or `version`), home 2 of group 1, its label apple held 7 times, opened."""
    v12(g)
    g.version = version
    h = g.home(2, operations, initial={"items": {"apple": 7}})
    g.open(2)
    return h


def unchanged(g: Group, token: str, selector: str, args: list, outcome, **kw) -> int:
    """A shop's request that changes no object of the home; returns the completion's seq."""
    return s2(g, 2, token, selector, args, outcome, **{"changed": [], **kw})


def many(g: Group, token: str, n: int, instructions=None, **kw) -> tuple[int, list]:
    """`enqueueMany: n` at home 2: the instructions 1 to n; returns the completion's seq and the
    items."""
    ins = list(range(1, n + 1)) if instructions is None else instructions
    seq = unchanged(g, token, ENQUEUE_MANY, [n], ("committed", n, ins), **kw)
    # The completion comes just before the reply; the items are named at its revision.
    return seq, items_of(g, key("carol", S2_SESSION, token))


@fixture3
def a_v12_count_of(g: Group):
    """The format's shop-2, version 12 (`countOf: label` as a request): the count of a label held,
    nothing changed or published; an absent label rejected with reason 1; and the query `countOf:`
    beside them."""
    shop12(g)
    unchanged(g, "c-1", COUNT_OF, ["apple"], ok(7))
    unchanged(g, "c-2", COUNT_OF, ["pear"], ("rejected", 1, NO_SUCH))
    q_read(g, 2, "q-1", s2_query(g, 2, COUNT_OF, ["apple"]), 7)


@fixture3
def a_v12_sixteen_effects(g: Group):
    """Appendix A L3336 (sixteen effects of one request), §6.4.1 L1607, the format's shop-2, version
    12 (`enqueueMany: n`): one request enqueues the instructions 1 to 16, whose complete association
    is registered and committed in one entry; the last item goes through its lifecycle, and the
    others are dispatched. One of none enqueues nothing, and one refused OutboxBacklogExceeded
    records nothing. As a query it stops, but of none, which enqueues nothing."""
    h = shop12(g)
    _, items = many(g, "e-1", 16)
    both_registered(g, items)
    for it in items:
        dispatching9(g, it, 1)
        call(g, it, 1, "created")
    resolved9(g, items[15], 1)
    compacted9(g, items[15], 1)
    many(g, "e-2", 0)
    k, b = key("carol", S2_SESSION, "e-3"), binding3(ENQUEUE_MANY, [1], h.root)
    g.invoke(2, "carol", 1, "e-3", "request", k, b)
    g.reply(1, "e-3", {"kind": "notAdmitted", "reason": "OutboxBacklogExceeded"})
    q_fail(g, 2, "q-1", s2_query(g, 2, ENQUEUE_MANY, [2]), MRR)
    q_read(g, 2, "q-2", s2_query(g, 2, ENQUEUE_MANY, [0]), 0)


def keep_items(g: Group, token: str, c: int, n=None, **kw) -> tuple[int, list]:
    """`keepItems: c` at home 2, publishing `n` objects (`c + 1`); returns the completion's seq and
    the OIDs."""
    oids = alloc(g, 2, c + 1 if n is None else n)
    return s2(g, 2, token, KEEP_ITEMS, [c], ok(c), published=oids, **kw), oids


@fixture3
def a_v12_keep_items(g: Group):
    """The format's shop-2, version 12 (`keepItems: c`): the shop keeps a list of three items, then
    in its place one of none: c + 1 objects published each time, mutable (`isDeeplyImmutable` of one
    answers false), the root changed; the count of apple is as it was. As a query it stops."""
    shop12(g)
    _, oids = keep_items(g, "k-1", 3)
    q = {"receiver": oids[1], "selector": "isDeeplyImmutable", "args": [], "declared": []}
    q_read(g, 2, "q-1", q, False)
    keep_items(g, "k-2", 0)
    q_read(g, 2, "q-2", s2_query(g, 2, COUNT_OF, ["apple"]), 7)
    q_fail(g, 2, "q-3", s2_query(g, 2, KEEP_ITEMS, [0]), MRR)


def price_list(g: Group, token: str, c: int, n: int, **kw) -> int:
    """`publishPriceList: c of: 100` at home 2, publishing `n` objects; returns the completion's
    seq."""
    oids = alloc(g, 2, n)
    return unchanged(g, token, PRICE_LIST, [c, 100], ok(c), published=oids, **kw)


@fixture3
def a_v12_price_list(g: Group):
    """The format's shop-1, whose operations shop-2 has too, version 12 (`publishPriceList: c of: s`
    publishes `c + 1` objects, the list and its entries): lists of three entries and of none. As a
    query even the one of none stops, since it publishes the list."""
    shop12(g)
    price_list(g, "p-1", 3, 4)
    price_list(g, "p-2", 0, 1)
    q_fail(g, 2, "q-1", s2_query(g, 2, PRICE_LIST, [0, 100]), MRR)


@fixture3
def a_v12_price_list_of_shop_1(g: Group):
    """The format's shop-1, version 12: a price list of two entries publishes three objects."""
    shop12(g, operations="shop-1")
    price_list(g, "p-1", 2, 3)


@fixture3
def a_v11_price_list(g: Group):
    """The format ("Versions 1 to 11 state `c`"): in version 11 a price list of three entries
    publishes three objects."""
    shop12(g, 11)
    price_list(g, "p-1", 3, 3)


@fixture3
def r_v12_count_of_wrong(g: Group):
    """The format's shop-2, version 12: `countOf:` as a request answers 6 where 7 are held."""
    shop12(g)
    g.mark("reject", unchanged(g, "c-1", COUNT_OF, ["apple"], ok(6)))


@fixture3
def r_v12_count_of_absent_label(g: Group):
    """The format's shop-2, version 12: `countOf:` of an absent label commits with 0, where it is
    an application failure, rejected with reason 1."""
    shop12(g)
    g.mark("reject", unchanged(g, "c-1", COUNT_OF, ["pear"], ok(0)))


@fixture3
def r_v12_count_of_changes_the_root(g: Group):
    """The format's shop-2, version 12 ("nothing changes"): a `countOf:` that records the home's
    root changed."""
    h = shop12(g)
    g.mark("reject", unchanged(g, "c-1", COUNT_OF, ["apple"], ok(7), changed=[h.root]))


@fixture3
def r_v12_count_of_without_a_dependency(g: Group):
    """§1.3 L582: a `countOf:` as a request reads the items, and its completion records no
    dependency."""
    shop12(g)
    g.mark("reject", unchanged(g, "c-1", COUNT_OF, ["apple"], ok(7), deps=[]))


@fixture3
def r_v12_count_of_allocation_exhausted(g: Group):
    """§2.5, the format's shop-2, version 12 ("It allocates nothing"): a `countOf:` refused
    AllocationExhausted."""
    h = shop12(g)
    k, b = key("carol", S2_SESSION, "c-1"), binding3(COUNT_OF, ["apple"], h.root)
    g.invoke(2, "carol", 1, "c-1", "request", k, b)
    g.mark("reject", g.reply(1, "c-1", {"kind": "notAdmitted", "reason": "AllocationExhausted"}))


@fixture3
def r_v12_fifteen_of_sixteen(g: Group):
    """The format's shop-2, version 12: `enqueueMany: 16` enqueues fifteen instructions."""
    shop12(g)
    g.mark("reject", many(g, "e-1", 16, list(range(1, 16)))[0])


@fixture3
def r_v12_enqueued_out_of_order(g: Group):
    """The format's shop-2, version 12 ("in that order, ordinals 1 to n"): `enqueueMany: 3` enqueues
    1, 3 and 2."""
    shop12(g)
    g.mark("reject", many(g, "e-1", 3, [1, 3, 2])[0])


@fixture3
def r_v12_enqueued_and_changed(g: Group):
    """The format's shop-2, version 12 ("the rest of the state does not change"): an `enqueueMany:`
    that records the home's root changed."""
    h = shop12(g)
    g.mark("reject", many(g, "e-1", 2, changed=[h.root])[0])


@fixture3
def r_v12_seventeen_effects(g: Group):
    """Appendix A L3336, the format's shop-2, version 12 (0 ≤ `n` ≤ 16): `enqueueMany: 17`."""
    shop12(g)
    g.mark("reject", many(g, "e-1", 17)[0])


@fixture3
def r_v12_fifteen_registered(g: Group):
    """§6.4.1 L1607 ("durably register the complete association"): a key of sixteen items is
    registered with the first fifteen."""
    shop12(g)
    _, items = many(g, "e-1", 16)
    g.mark("reject", register_key(g, items, ids=[it["id"] for it in items[:15]]))


@fixture3
def r_v12_backlog_of_no_effect(g: Group):
    """§2.4 L1034 ("Non-effectful mutations ... MUST remain eligible"): `enqueueMany: 0`, which
    enqueues nothing, refused OutboxBacklogExceeded while an item is held."""
    h = shop12(g)
    many(g, "e-1", 1)
    k, b = key("carol", S2_SESSION, "e-2"), binding3(ENQUEUE_MANY, [0], h.root)
    g.invoke(2, "carol", 1, "e-2", "request", k, b)
    g.mark("reject", g.reply(1, "e-2", {"kind": "notAdmitted", "reason": "OutboxBacklogExceeded"}))


@fixture3
def r_v12_keep_items_without_the_list(g: Group):
    """The format's shop-2, version 12 ("It publishes `c + 1` objects, the list and its items"):
    `keepItems: 3` publishes three."""
    shop12(g)
    g.mark("reject", keep_items(g, "k-1", 3, 3)[0])


@fixture3
def r_v12_keep_items_root_unchanged(g: Group):
    """The format's shop-2, version 12 ("changes the home's root, which holds the list"): a
    `keepItems:` that records nothing changed."""
    shop12(g)
    g.mark("reject", keep_items(g, "k-1", 2, changed=[])[0])


@fixture3
def r_v12_kept_item_immutable(g: Group):
    """The format's shop-2, version 12 ("all mutable"): `isDeeplyImmutable` of an item that
    `keepItems:` published answers true."""
    shop12(g)
    _, oids = keep_items(g, "k-1", 1)
    q = {"receiver": oids[1], "selector": "isDeeplyImmutable", "args": [], "declared": []}
    g.mark("reject", q_read(g, 2, "q-1", q, True) - 1)


@fixture3
def r_v12_price_list_without_the_list(g: Group):
    """The format's shop-1 and shop-2, version 12: a price list of three entries publishes three
    objects, as versions 1 to 11 state it, and not four."""
    shop12(g)
    g.mark("reject", price_list(g, "p-1", 3, 3))


@fixture3
def r_v11_price_list_with_the_list(g: Group):
    """The format ("Versions 1 to 11 state `c`"): in version 11 a price list of three entries
    publishes four objects."""
    shop12(g, 11)
    g.mark("reject", price_list(g, "p-1", 3, 4))


@fixture3
def r_v11_count_of_request(g: Group):
    """The format's version 12: `countOf:` as a request, in a version 11 history (unsupported)."""
    shop12(g, 11)
    g.mark("reject", unchanged(g, "c-1", COUNT_OF, ["apple"], ok(7)))


@fixture3
def r_v11_enqueue_many(g: Group):
    """The format's version 12: `enqueueMany:`, in a version 11 history (unsupported)."""
    shop12(g, 11)
    g.mark("reject", many(g, "e-1", 2)[0])


@fixture3
def r_v11_keep_items(g: Group):
    """The format's version 12: `keepItems:`, in a version 11 history (unsupported)."""
    shop12(g, 11)
    g.mark("reject", keep_items(g, "k-1", 2)[0])


@fixture3
def m_v11_recipient_attempt(g: Group):
    """The reader: a recipient event's `attempt`, which version 12 adds, in a version 11 history."""
    a = sold12(g)
    g.version = 11
    dispatching9(g, a, 1)
    seq = deliver(g, a, "created")
    g.events[seq - 1]["attempt"] = 1
    g.mark("line", seq + 1)


@fixture3
def m_v11_recipient_sent(g: Group):
    """The reader: a recipient event's `sent`, which version 12 adds, in a version 11 history."""
    a = sold12(g)
    g.version = 11
    dispatching9(g, a, 1)
    seq = deliver(g, a, "created")
    g.events[seq - 1]["sent"] = time_of(seq)
    g.mark("line", seq + 1)


@fixture3
def m_v12_recipient_without_attempt(g: Group):
    """The reader: a recipient event of version 12 with no `attempt` ("both always present")."""
    a = sold12(g)
    dispatching9(g, a, 1)
    seq = call(g, a, 1, "created")
    del g.events[seq - 1]["attempt"]
    g.mark("line", seq + 1)


@fixture3
def m_v12_recipient_without_sent(g: Group):
    """The reader: a recipient event of version 12 with no `sent`, its answer a fault ("whatever the
    answer")."""
    a = sold12(g)
    dispatching9(g, a, 1)
    seq = call(g, a, 1, "unavailable")
    del g.events[seq - 1]["sent"]
    g.mark("line", seq + 1)


@fixture3
def m_v12_sent_after_handled(g: Group):
    """The reader: a call sent later than the event's own `time`, at which it was handled."""
    a = sold12(g)
    dispatching9(g, a, 1)
    seq = call(g, a, 1, "created")
    g.events[seq - 1]["sent"] = time_of(seq) + 1
    g.mark("line", seq + 1)


@fixture3
def m_v12_resolve_without_finding(g: Group):
    """The reader: a reconcile of version 12 that resolves, with no `finding`, its answer refused
    (the format: "whatever the answer")."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    g.mark("line", reconcile(g, a, "resolve", "refused") + 1)


@fixture3
def m_v12_another_with_finding(g: Group):
    """The reader: a reconcile of version 12 with another, and a `finding`, which it does not carry
    (the format: "One with `another` carries none")."""
    a = sold12(g, "nonIdempotent")
    dispatching9(g, a, 1)
    unresolved12(g, a)
    g.mark("line", reconcile(g, a, "another", "retryable", "notOrdered") + 1)


@fixture3
def m_v11_finding(g: Group):
    """The reader: a reconcile's `finding`, which version 12 adds, in a version 11 history."""
    stock11(g, "nonIdempotent")
    a = sell9(g, "o-1")
    registered9(g, a)
    dispatching9(g, a, 1)
    deliver(g, a, "lost")
    unresolved12(g, a)
    g.mark("line", reconcile(g, a, "resolve", "resolved", "ordered") + 1)


# ----- version 13 (TM9): several recovery lineages (TESSERA v1.6 §6.4.3, §6.4.4, §2.3) -----------

# The highest session issued before lineage 1 is fenced, and one of lineage 2 (above it).
FENCE = 20
NEW = 21
FENCE_2 = 30


class Lineage(Group):
    """One group of one recovery lineage of a version 13 history (the format, 'What version 13
    changes from version 12'): a `Group` of version 12 whose events stand among those of the other
    lineages ([`World`]). Its machines' connections have numbers of their own (100 for each lineage
    before), its ranges and blocks are the lineage's, and an answer of a home of a restored group names
    the lineages and carries `LATE` for a key that a `late` entry names."""

    def __init__(self, world, n: int, group: int):
        super().__init__(13)
        self.world = world
        self.events = world.events
        self.marks = world.marks
        self.n = n
        self.grp = group
        self.origin = None
        self.dispatch = world.dispatch

    def home(self, n: int, operations: str = "stock-1", initial=None, group=None) -> Home:
        h = super().home(n, operations, initial, self.grp)
        self.begin(h)
        h.lineages = {}
        h.records = {}
        h.late = {}
        h.restored = False
        # Each lineage's allocation is its own: a new home's objects are not an old one's.
        h.root = oid_at(n, h.oids[0])
        h.items = oid_at(n, h.oids[0] + 1)
        h.next_oid = h.oids[0] + 2
        return h

    def begin(self, h: Home):
        """The first reservations of the home's allocation in this lineage, and no block yet."""
        h.group = self.grp
        h.oids = [((self.n - 1) << 20) + 1, self.n << 20]
        h.effects = [((self.n - 1) << 16) + 1, self.n << 16]
        h.blocks = 0
        h.next_effect = {}

    def block(self, home: int, serials=None) -> tuple[int, int]:
        h, term = self.homes[home], self.term_of(home)
        lo, eff = h.oids[0] + h.blocks * 16384, h.effects[0] + h.blocks * 256
        h.blocks += 1
        h.next_effect[term] = eff
        h.next_oid = max(h.next_oid, lo + 2)
        record = {
            "term": term,
            "serials": serials or [lo, lo + 16383],
            "effects": [eff, eff + 255],
        }
        return self.entry(home, "allocationBlock", record)

    def alloc(self, home: int, n: int = 1) -> list:
        h = self.homes[home]
        h.next_oid += n
        return [oid_at(home, h.next_oid - n + i) for i in range(n)]

    # The machines of this lineage.

    def conn(self, connection: int) -> int:
        return connection + 100 * (self.n - 1)

    def invoke(self, home, caller, conn, attempt, op, k=None, b=None, query=None) -> int:
        seq = super().invoke(home, caller, self.conn(conn), attempt, op, k, b, query)
        self.events[seq - 1]["lineage"] = self.n
        return seq

    def close_request(self, home, caller, conn, attempt, session, certified) -> int:
        seq = super().close_request(home, caller, self.conn(conn), attempt, session, certified)
        self.events[seq - 1]["lineage"] = self.n
        return seq

    def stale(self, home: int, conn: int, attempt: str, minimum=None) -> int:
        return self.ev(
            {
                "kind": "invoke",
                "caller": "reader",
                "connection": self.conn(conn),
                "attempt": attempt,
                "op": "readStale",
                "node": 2,
                "home": home,
                "lineage": self.n,
                "query": self.homes[home].count(),
                "minimum": minimum,
            }
        )

    def reply(self, conn: int, attempt: str, response: dict) -> int:
        return super().reply(self.conn(conn), attempt, response)

    def reserve(self, home: int, what: str, rng: list, number=None) -> int:
        seq = super().reserve(home, what, rng, number)
        self.events[seq - 1]["group"] = self.grp
        return seq

    def ask(self, home: int, conn: int, attempt: str, op: str, k: dict, b: dict, answer) -> int:
        """A keyed delivery and its answer, a kind or a whole response; returns the reply's seq."""
        self.invoke(home, k["caller"], conn, attempt, op, k, b)
        return self.reply(conn, attempt, {"kind": answer} if isinstance(answer, str) else answer)

    def observed(self, home: int, conn: int, attempt: str, k: dict, b: dict, code, answer) -> int:
        """A lookup answered from a logged observation; returns the reply's seq."""
        self.invoke(home, k["caller"], conn, attempt, "lookup", k, b)
        self.status(home, k, code)
        return self.reply(conn, attempt, {"kind": answer} if isinstance(answer, str) else answer)

    def read_count(self, home: int, conn: int, attempt: str, result: int, lineages=None) -> int:
        """A strict read of the count; returns the reply's seq."""
        h = self.homes[home]
        self.invoke(home, "dave", conn, attempt, "query", query=h.count())
        _, r = self.read(home, result, h.count())
        response = {"kind": "read", "result": result, "revision": r}
        if self.origin is not None or lineages:
            response.update({"lineages": lineages or [None, self.n], "late": None})
        return self.reply(conn, attempt, response)

    # What the home records.

    def complete(self, home: int, k: dict, b: dict, outcome: tuple, **kw) -> tuple[int, int]:
        seq, rev = super().complete(home, k, b, outcome, **kw)
        h = self.homes[home]
        h.lineages[kid(k)] = self.n
        h.records[kid(k)] = (b, self.last_effects)
        return seq, rev

    def fence(self, home: int, **change) -> tuple[int, int]:
        """The home's `fence`: every fence the authority recorded before this lineage, and the first
        reservations of its allocation here."""
        h = self.homes[home]
        record = {
            "control": "fence",
            "lineage": self.n,
            "fences": [f for f in self.world.fences if f[0] < self.n],
            "oids": h.oids,
            "effectIds": h.effects,
            "new": not h.restored,
        }
        return self.entry(home, "sessionControl", {**record, **change})

    def in_service(self, home: int) -> tuple[int, int]:
        return self.entry(home, "sessionControl", {"control": "inService", "lineage": self.n})

    def proved(self, home: int, issuer: int, *runs) -> tuple[int, int]:
        record = {"control": "complete", "issuer": issuer, "runs": [list(r) for r in runs]}
        return self.entry(home, "sessionControl", record)

    def not_admitted(self, home: int, issuer: int, k: dict, session=None) -> tuple[int, int]:
        record = {
            "control": "notAdmitted",
            "issuer": issuer,
            "session": k["session"] if session is None else session,
            "key": {"hex": h384(tce(key3_tce(home, k))).hex()},
        }
        return self.entry(home, "sessionControl", record)

    def found_late(self, home: int, source, k: dict, **change) -> tuple[int, int]:
        """A `late` entry of the key that `source`'s home completed; from here on this home answers
        it so, with `LATE`."""
        there, h = source.homes[home], self.homes[home]
        rev, outcome, receipt = there.done[kid(k)]
        b, effects = there.records[kid(k)]
        issuer = there.lineages[kid(k)]
        if outcome[0] == "committed":
            out = {"kind": "committed", "result": outcome[1]}
            record = bytes.fromhex(receipt)
        else:
            out = {"kind": "rejected", "reason": outcome[1], "detail": outcome[2]}
            record = tce([21, outcome[1], detail_tce(outcome[1], outcome[2])])
        entry = {
            "control": "late",
            "issuer": issuer,
            "key": k,
            "binding": {"hex": h384(bind3_tce(b)).hex()},
            "outcome": out,
            "receipt": {"hex": receipt},
            "effects": [e["effectId"] for e in effects],
        }
        seq, r = self.entry(home, "sessionControl", {**entry, **change})
        h.done[kid(k)] = (r, outcome, receipt)
        h.lineages[kid(k)] = issuer
        h.completed_at = rev
        h.records[kid(k)] = (b, effects)
        h.late[kid(k)] = late_tce(home, k, issuer, record, self.n, r)
        return seq, r

    def decided(self, home: int, k: dict) -> tuple[int, int]:
        digest = h384(tce(key3_tce(home, k))).hex()
        record = {"control": "decided", "key": {"hex": digest}}
        return self.entry(home, "sessionControl", record)

    def beside(self, home: int, k: dict) -> dict:
        """What stands beside an answer about the key: nothing in a group that began with nothing."""
        h = self.homes[home]
        if self.origin is None:
            return {}
        late = h.late.get(kid(k))
        return {
            "lineages": [h.lineages[kid(k)], self.n],
            "late": None if late is None else {"hex": late},
        }

    def resp(self, home: int, k: dict) -> dict:
        return {**super().resp(home, k), **self.beside(home, k)}

    def retired_resp(self, home: int, k: dict) -> dict:
        outcome = self.homes[home].done[kid(k)][1]
        disposition = "wasCommitted" if outcome[0] == "committed" else "wasRejected"
        return {"kind": "retiredRequest", "disposition": disposition, **self.beside(home, k)}

    def backup(self) -> dict:
        """What the group holds now, and the position."""
        return {
            "group": self.grp,
            "position": [self.gindex[self.grp], self.gterm[self.grp]],
            "homes": copy.deepcopy(self.homes),
            "versions": dict(self.versions),
            "pub_of": dict(self.pub_of),
        }


def late_tce(home: int, k: dict, issuer: int, record: bytes, serving: int, revision: int) -> str:
    """LATE = [51, KEY, lineage, H(TCE(record)), [servingLineage, homeRevision]] (code 51)."""
    return tce([51, key3_tce(home, k), issuer, h384(record), [serving, revision]]).hex()


class World:
    """A version 13 history being written: the groups of every lineage, one sequence of events, and
    what the identity authority recorded."""

    def __init__(self):
        self.events: list[dict] = []
        self.marks = {}
        self.fences: list = []
        self.groups: list[Lineage] = []
        self.dispatch = "none"
        self.edit = None

    def group(self, lineage: int, group: int) -> Lineage:
        g = Lineage(self, lineage, group)
        self.groups.append(g)
        return g

    def restore(self, b: dict, lineage: int, group: int, homes=None, term=None) -> Lineage:
        """A group of a later lineage that begins with the backup `b`: its homes, or those named."""
        g = self.group(lineage, group)
        g.origin = {"group": b["group"], "position": b["position"]}
        g.gindex[group] = b["position"][0]
        g.gterm[group] = b["position"][1] + 1 if term is None else term
        g.versions, g.pub_of = dict(b["versions"]), dict(b["pub_of"])
        for n, h in copy.deepcopy(b["homes"]).items():
            if homes is None or n in homes:
                g.homes[n] = h
                g.begin(h)
                h.restored = True
        return g

    def ev(self, d: dict) -> int:
        seq = len(self.events) + 1
        self.events.append({"seq": seq, "time": 1000 * seq, **d})
        return seq

    def mark(self, name: str, seq: int) -> int:
        self.marks[name] = seq
        return seq

    def fenced(self, lineage: int, session: int, by: int) -> int:
        self.fences.append([lineage, session])
        return self.ev(
            {"kind": "lineage", "act": "fenced", "lineage": lineage, "session": session, "by": by}
        )

    def service(self, lineage: int) -> int:
        return self.ev({"kind": "lineage", "act": "inService", "lineage": lineage})

    def write(self, name: str, directory: str = HERE):
        profile = {**V3_PROFILE, "dispatch": self.dispatch}
        if self.dispatch == "nonProduction":
            profile["recipient"] = "idempotent"
        header = {
            "format": "tessera-history",
            "version": 13,
            "timeline": TIMELINE,
            "maxBatch": 1,
            "profile": profile,
            "groups": [
                {
                    "group": g.grp,
                    "lineage": g.n,
                    "voters": 3,
                    "from": g.origin,
                    "homes": [
                        {
                            **h.spec(),
                            "initial": None if h.restored else h.initial,
                            "oids": h.oids,
                            "effectIds": h.effects,
                        }
                        for h in g.homes.values()
                    ],
                }
                for g in sorted(self.groups, key=lambda g: g.grp)
            ],
        }
        if self.edit is not None:
            self.edit(header)
        with open(os.path.join(directory, name), "w", encoding="utf-8") as f:
            f.write(json.dumps(header, separators=(", ", ": ")) + "\n")
            for e in self.events:
                f.write(json.dumps(e, separators=(", ", ": ")) + "\n")


FIXTURES13 = {}


def fixture13(fn):
    """A version 13 fixture (`a-v13-*`, `r-v13-*`), or a history the reader refuses (`m-*`)."""
    FIXTURES13[fn.__name__.replace("_", "-") + ".jsonl"] = fn
    return fn


def buys(g: Lineage, caller: str, session: int, token: str) -> tuple[dict, dict]:
    """A key and its sale at home 2."""
    root = g.homes[2].root if 2 in g.homes else oid_at(2, 1)
    return key(caller, session, token), binding3("sellOneFor:", [token], root)


def sells(g: Lineage, conn: int, caller: str, session: int, token: str, answered=True) -> int:
    """A sale at home 2 that commits, answered or its reply lost; returns the completion's seq."""
    k, b = buys(g, caller, session, token)
    h = g.homes[2]
    g.invoke(2, caller, conn, token, "request", k, b)
    h.stock -= 1
    seq, _ = g.complete(2, k, b, ("committed", h.stock, [ship(token)]))
    if answered:
        g.reply(conn, token, g.resp(2, k))
    return seq


# What lineage 1 did: alice's sale a-1 (session 5) before the backup, bob's b-1 (session 6) after it.
A1 = key("alice", 5, "a-1")
B1 = key("bob", 6, "b-1")
# Never admitted anywhere, under bob's session.
B2 = key("bob", 6, "b-2")


def backed_up(w: World, dispatch: str = "none") -> tuple[Lineage, dict]:
    """Lineage 1, home 2 of group 1, stock-1, replenished with 5: a-1 sold, a backup, and b-1 sold
    after it. Returns the group and the backup."""
    w.dispatch = dispatch
    one = w.group(1, 1)
    h = one.home(2)
    one.open(2)
    stock_request(one, 2, "r-1", "replenish:", [5], ("committed", 5, []))
    h.stock = 5
    sells(one, 1, "alice", 5, "a-1")
    b = one.backup()
    sells(one, 2, "bob", 6, "b-1")
    return one, b


def restored(w: World, dispatch: str = "none") -> tuple[Lineage, Lineage]:
    """[`backed_up`], lineage 1 fenced at session 20, and lineage 2 begun from the backup as group
    2, its home's fence installed and nothing else."""
    one, b = backed_up(w, dispatch)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    return one, two


def begins(w: World, g: Lineage, home: int):
    """A home that begins in the restored group, which the authority has declared in service: its
    `fence` with `new`, its `inService`, its leader's block and its creation, in this order."""
    g.fence(home)
    g.in_service(home)
    g.block(home)
    g.create(home)


def serves(w: World, g: Lineage, home: int = 2):
    """The return to service, the home's `inService`, and its leader's block."""
    w.service(g.n)
    g.in_service(home)
    g.block(home)


def in_service(w: World, dispatch: str = "none") -> tuple[Lineage, Lineage]:
    one, two = restored(w, dispatch)
    serves(w, two)
    return one, two


def waits(g: Lineage, home: int):
    """T_retire credited since a verified inclusion of everything so far."""
    g.include(home)
    g.tick(home, RETIRE_SPAN)


def unreconciled() -> dict:
    return {"kind": "notAdmitted", "reason": "Unreconciled"}


def shed() -> dict:
    return {"kind": "notAdmitted", "reason": "QueueFull"}


@fixture13
def a_v13_restored(w: World):
    """§7.6 'For a restoration', §6.4.3, §1.4 rules 5 and 6: lineage 2 begins from a backup of
    lineage 1, which goes on. Before the fence its home answers OutcomeUnknown and Unavailable. Until
    the return to service it refuses a new session's request Unreconciled, and one to close it, says
    OutcomeUnknown to a close of an old one, and a stale read names its lineage and a revision from
    the fence on. Then a new session's sale commits on the state of the
    backup, a-1 is answered from it with the lineages [1, 2], and of b-1 and of a key never
    admitted the home says OutcomeUnknown, at every attempt, shed or not. A machine of lineage 1
    commits between the fence and the end of its lease, and gives a late answer after it."""
    one, b = backed_up(w)
    two = w.restore(b, 2, 2)
    k1, b1 = buys(two, "bob", 6, "b-1")
    kn, bn = buys(two, "erin", NEW, "e-1")
    two.ask(2, 1, "x-1", "lookup", A1, buys(two, "alice", 5, "a-1")[1], "outcomeUnknown")
    two.ask(2, 1, "x-2", "request", k1, b1, "outcomeUnknown")
    two.invoke(2, "dave", 2, "x-3", "query", query=two.homes[2].count())
    two.reply(2, "x-3", {"kind": "unavailable"})
    two.stale(2, 3, "x-4")
    two.reply(3, "x-4", {"kind": "unavailable"})
    w.fenced(1, FENCE, 2)
    _, f = two.fence(2)
    sells(one, 5, "carol", 7, "c-1")
    late, blate = buys(one, "carol", 7, "c-1")
    one.invoke(2, "carol", 5, "late", "request", late, blate)
    one.status(2, late, 1)
    two.ask(2, 1, "x-5", "request", kn, bn, unreconciled())
    two.ask(2, 1, "x-6", "request", k1, b1, "outcomeUnknown")
    two.ask(2, 1, "x-7", "lookup", kn, bn, "outcomeUnknown")
    for attempt, session, answer in (
        ("x-7a", NEW, unreconciled()),
        ("x-7b", NEW, {"kind": "outcomeUnknown"}),
        ("x-7c", 5, {"kind": "outcomeUnknown"}),
    ):
        two.close_request(2, "erin", 7, attempt, session, False)
        two.reply(7, attempt, answer)
    two.stale(2, 3, "x-8")
    two.reply(3, "x-8", stale_of(4, f, 2))
    two.stale(2, 3, "x-9", {"lineage": 1, "timeline": TIMELINE, "revision": 1})
    two.reply(3, "x-9", {"kind": "noCachedValue"})
    serves(w, two)
    one.reply(5, "late", one.resp(2, late))
    one.ask(2, 6, "gone", "lookup", late, blate, "outcomeUnknown")
    sells(two, 4, "erin", NEW, "e-1")
    two.read_count(2, 2, "x-10", 3)
    ka, ba = buys(two, "alice", 5, "a-1")
    two.observed(2, 1, "x-11", ka, ba, 1, two.resp(2, ka))
    two.observed(2, 1, "x-12", ka, binding3("sellOneFor:", ["other"], ba["receiver"]), 1, "requestIdConflict")
    two.ask(2, 1, "x-13", "lookup", k1, b1, "outcomeUnknown")
    two.ask(2, 1, "x-14", "request", *buys(two, "bob", 6, "b-2"), "outcomeUnknown")
    two.ask(2, 1, "x-15", "request", *buys(two, "erin", NEW, "e-2"), shed())
    two.observed(2, 1, "x-16", *buys(two, "erin", NEW, "e-3"), 0, {"kind": "unrecorded", "revision": two.homes[2].revision + 1})


def stale_of(result: int, revision: int, lineage: int) -> dict:
    return {
        "kind": "stale",
        "result": result,
        "revision": revision,
        "timeline": TIMELINE,
        "lineage": lineage,
    }


def reconciled(w: World) -> tuple[Lineage, Lineage]:
    """[`in_service`], b-1 found late, and the table proved complete for every session to 20."""
    one, two = in_service(w)
    two.found_late(2, one, B1)
    two.proved(2, 1, (1, FENCE))
    return one, two


@fixture13
def a_v13_reconciled(w: World):
    """§6.4.4, findings 43 and 48: b-1 found late is answered Committed with the receipt of then, the
    late entry's revision and LATE; another binding is a conflict; the state lacks its change. With
    the table complete, a key never admitted is ClosedSession, and an attempt under an old session
    may be shed. A person decides. The keys retire, b-1 still with LATE, and the sessions to 20 are
    compacted to a range that names b-1's session admitted (§1.5, condition 5)."""
    one, two = reconciled(w)
    kb, bb = buys(two, "bob", 6, "b-1")
    two.observed(2, 1, "x-1", kb, bb, 1, two.resp(2, kb))
    two.observed(2, 1, "x-2", kb, binding3("sellOneFor:", ["other"], bb["receiver"]), 1, "requestIdConflict")
    two.read_count(2, 2, "x-3", 4)
    two.observed(2, 1, "x-4", *buys(two, "bob", 6, "b-2"), 3, "closedSession")
    two.ask(2, 1, "x-5", "request", kb, bb, shed())
    two.close_request(2, "bob", 3, "x-6", 6, False)
    two.reply(3, "x-6", {"kind": "closed"})
    two.decided(2, B1)
    two.close_range(2, 1, FENCE)
    for k in (key("alice", 5, "r-1"), A1, B1):
        two.retire(2, k)
    two.observed(2, 1, "x-7", kb, bb, 4, two.retired_resp(2, kb))
    waits(two, 2)
    two.compact_range(2, 1, FENCE, [5, 6])
    two.observed(2, 1, "x-8", kb, bb, 7, {"kind": "sessionRetired", "disposition": "hadAdmissions"})
    two.observed(2, 1, "x-9", *buys(two, "carol", 7, "c-9"), 6, {"kind": "sessionRetired", "disposition": "noAdmissions"})
    sells(two, 4, "erin", NEW, "e-1")


@fixture13
def a_v13_proof_for_one_key(w: World):
    """§6.4.4 'Proof for one key', §7.6: a proof of non-admission for b-2 makes its lookup
    ClosedSession, and does nothing else: b-1 of the same session stays OutcomeUnknown, and an
    attempt of b-2 is answered OutcomeUnknown where it is shed."""
    _, two = in_service(w)
    two.not_admitted(2, 1, B2)
    two.observed(2, 1, "x-1", *buys(two, "bob", 6, "b-2"), 3, "closedSession")
    two.ask(2, 1, "x-2", "lookup", *buys(two, "bob", 6, "b-1"), "outcomeUnknown")
    two.ask(2, 1, "x-3", "request", *buys(two, "bob", 6, "b-2"), "outcomeUnknown")
    # The fence closed the session at the home already, and a request to close it is no attempt.
    two.close_request(2, "bob", 3, "x-4", 6, False)
    two.reply(3, "x-4", {"kind": "closed"})
    two.close_request(2, "bob", 3, "x-5", 6, False)
    two.reply(3, "x-5", shed())


def refused_after_the_backup(w: World) -> tuple[Lineage, Lineage, dict, dict]:
    """A sale that changes its mind is rejected in lineage 1 after the backup, and lineage 2 serves."""
    one, b = backed_up(w)
    k = key("carol", 7, "c-1")
    bind = binding3("sellOneThenChangeMindFor:", ["c-1"], one.homes[2].root)
    g_request(one, 2, "carol", 3, "c-1", k, bind, ("rejected", 1, CHANGED))
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    serves(w, two)
    return one, two, k, bind


@fixture13
def a_v13_late_rejection(w: World):
    """Finding 43: a request recorded as rejected and found late is answered Rejected with LATE,
    whose record is the REJ; retired, it keeps LATE."""
    one, two, k, bind = refused_after_the_backup(w)
    two.found_late(2, one, k)
    two.observed(2, 1, "x-1", k, bind, 2, two.resp(2, k))
    two.retire(2, k)
    two.observed(2, 1, "x-2", k, bind, 4, two.retired_resp(2, k))


def twice(w: World) -> tuple[Lineage, Lineage, Lineage]:
    """[`reconciled`] with a proof for a key of bob's, a backup of lineage 2, erin's e-1 after it, and
    lineage 3 begun from that backup, in service."""
    one, two = in_service(w)
    two.found_late(2, one, B1)
    two.not_admitted(2, 1, B2)
    b = two.backup()
    two.homes[2].stock = 4
    sells(two, 4, "erin", NEW, "e-1")
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.homes[2].stock = 4
    three.fence(2)
    serves(w, three)
    return one, two, three


@fixture13
def a_v13_restored_twice(w: World):
    """§6.4.4 'Restoring more than once', §7.6 'restoring twice': lineage 3 begins from a backup of
    lineage 2. The proof for b-2 and the finding of b-1 that lineage 2 committed keep their force,
    LATE names lineage 2 as the one that found it, and the answer [1, 3]. A key that only lineage 1's
    log could tell of, and e-1 of lineage 2, are OutcomeUnknown, until each lineage's own log proves
    its sessions."""
    _, two, three = twice(w)
    three.observed(2, 1, "x-1", *buys(three, "bob", 6, "b-2"), 3, "closedSession")
    three.observed(2, 1, "x-2", *buys(three, "bob", 6, "b-1"), 1, three.resp(2, B1))
    three.observed(2, 1, "x-3", *buys(three, "alice", 5, "a-1"), 1, three.resp(2, A1))
    three.ask(2, 1, "x-4", "lookup", *buys(three, "carol", 7, "c-9"), "outcomeUnknown")
    e1 = key("erin", NEW, "e-1")
    three.ask(2, 1, "x-5", "lookup", *buys(three, "erin", NEW, "e-1"), "outcomeUnknown")
    three.found_late(2, two, e1)
    three.proved(2, 1, (1, FENCE))
    three.proved(2, 2, (NEW, FENCE_2))
    three.observed(2, 1, "x-6", *buys(three, "erin", NEW, "e-1"), 1, three.resp(2, e1))
    three.observed(2, 1, "x-7", *buys(three, "carol", 7, "c-9"), 3, "closedSession")
    sells(three, 4, "frank", FENCE_2 + 1, "f-1")


@fixture13
def a_v13_first_backup_again(w: World):
    """The same, lineage 3 begun from lineage 1's backup: what lineage 2 did is none of its state,
    and e-1 of lineage 2 is found late there as b-1 of lineage 1 is."""
    one, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    serves(w, two)
    sells(two, 4, "erin", NEW, "e-1")
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    serves(w, three)
    three.found_late(2, one, B1)
    e1 = key("erin", NEW, "e-1")
    three.found_late(2, two, e1)
    three.proved(2, 1, (1, 10), (11, FENCE))
    three.proved(2, 2, (NEW, FENCE_2))
    three.observed(2, 1, "x-1", *buys(three, "erin", NEW, "e-1"), 1, three.resp(2, e1))
    three.read_count(2, 2, "x-2", 4)


@fixture13
def a_v13_new_home(w: World):
    """§6.4.3 ("That home did not exist in the old lineage, so its table is complete for those
    sessions"), §7.6 'new-lineage home', the format: home 3 begins in lineage 2, beside the restored
    home 2 in its group, with its fence and its inService before its creation. A key under an old
    session is ClosedSession on lookup and may be shed; its answers name lineage 2 twice, and a
    read [null, 2]."""
    _, two = restored(w)
    three = two.home(3)
    serves(w, two)
    begins(w, two, 3)
    k = key("bob", 6, "b-7")
    bind = binding3("replenish:", [2], three.root)
    two.observed(3, 1, "x-1", k, bind, 3, "closedSession")
    two.ask(3, 1, "x-2", "request", k, bind, shed())
    kn = key("erin", NEW, "e-1")
    g_request(two, 3, "erin", 2, "e-1", kn, bind, ("committed", 2, []))
    two.read_count(3, 2, "x-3", 2)


def lost(w: World) -> tuple[Lineage, Lineage]:
    """Home 3 is created in lineage 1 after the backup, and bob's b-7 commits there. Lineage 2 begins
    without it and lists it again: it begins empty there, and an earlier lineage had it."""
    one, b = backed_up(w)
    one.home(3)
    one.open(3)
    k, bind = lost_key(one)
    g_request(one, 3, "bob", 3, "b-7", k, bind, ("committed", 2, []))
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.home(3)
    two.fence(2)
    serves(w, two)
    return one, two


def lost_key(g: Lineage, token: str = "b-7") -> tuple[dict, dict]:
    return key("bob", 6, token), binding3("replenish:", [2], g.homes[3].root)


def begins_again(g: Lineage, home: int):
    """The home that was lost: as [`begins`], and its fence is not `new`."""
    g.fence(home, new=False)
    g.in_service(home)
    g.block(home)
    g.create(home)


@fixture13
def a_v13_lost_home(w: World):
    """§6.4.3 ("That home did not exist in the old lineage"): home 3 did, and was lost with it. It
    begins empty in lineage 2 and is incomplete for lineage 1's sessions: of a key that lineage 1
    completed, and of one never admitted, it says OutcomeUnknown. Once the old machines' b-7 is
    committed as late and the sessions are proved, the other key is ClosedSession."""
    one, two = lost(w)
    begins_again(two, 3)
    k, bind = lost_key(one)
    other, _ = lost_key(one, "b-8")
    two.ask(3, 1, "x-1", "lookup", k, bind, "outcomeUnknown")
    two.ask(3, 1, "x-2", "request", other, bind, "outcomeUnknown")
    kn, bn = key("erin", NEW, "e-1"), binding3("replenish:", [2], two.homes[3].root)
    g_request(two, 3, "erin", 2, "e-1", kn, bn, ("committed", 2, []))
    two.found_late(3, one, k)
    two.proved(3, 1, (1, FENCE))
    two.observed(3, 1, "x-3", other, bind, 3, "closedSession")


@fixture13
def a_v13_again_changes_nothing(w: World):
    """The format: "except a `fence` or an `inService` that the home has committed already, which
    changes nothing": each again, at the next index and the revision that the home has."""
    _, two = restored(w)
    two.homes[2].revision -= 1
    two.fence(2)
    serves(w, two)
    two.homes[2].revision -= 1
    two.in_service(2)
    sells(two, 4, "erin", NEW, "e-1")


@fixture13
def a_v13_abandoned_oids(w: World):
    """§1.1.1 'Spent OIDs' ("it lies in a range of an allocation incarnation that has been
    abandoned"): at home 2 of lineage 2 an OID of lineage 1's first range, never given out, is
    ObjectGone, and one of the home's new range NotYetPublished; a range reserved in lineage 1 after
    the backup is not in the home's state, and the other home of the group names home 2 for it. A
    further range of lineage 2 is number 2 of its own. A second range that lineage 1's home had taken
    before the backup is abandoned with the first."""
    second = [(7 << 20) + 1, 8 << 20]
    one = w.group(1, 1)
    one.home(2)
    one.open(2)
    one.reserve(2, "oids", second)
    one.entry(2, "rangeReservation", {"kind": "oids", "number": 2, "range": second})
    b = one.backup()
    one.reserve(2, "oids", [(5 << 20) + 1, 6 << 20])
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.home(3)
    two.fence(2)
    serves(w, two)
    begins(w, two, 3)
    own = [(900_000, 11), ((1 << 20) + 9_000, 10), ((7 << 20) + 5, 11), ((5 << 20) + 7, 11)]
    for n, (serial, reason) in enumerate(own):
        k, bind = send_to(oid_at(2, serial), "erin", NEW, f"g-{n}", [])
        two.invoke(2, "erin", 1, f"g-{n}", "request", k, bind)
        position = two.homes[2].revision
        two.complete(2, k, bind, ("rejected", reason, [ref(bind["receiver"]), 2, position]))
        two.reply(1, f"g-{n}", two.resp(2, k))
    for n, serial in enumerate([900_000, (5 << 20) + 7]):
        k, bind = send_to(oid_at(2, serial), "erin", NEW, f"h-{n}")
        awaits(two, 3, 2, f"h-{n}", k, bind, 11, 2)
    two.reserve(2, "oids", [(3 << 20) + 1, 4 << 20])
    two.entry(2, "rangeReservation", {"kind": "oids", "number": 2, "range": [(3 << 20) + 1, 4 << 20]})


def item13(g: Lineage, k: dict) -> dict:
    """The outbox item of a sale at home 2, by its effect ID and the instruction's place."""
    rev = g.homes[2].done[kid(k)][0]
    return {"key": k, "id": g.homes[2].records[kid(k)][1][0]["effectId"], "order": [2, rev, 1]}


@fixture13
def a_v13_outbox_of_two_lineages(w: World):
    """§6.4.1 L1637, the format ("A home of a restored group dispatches nothing"), finding 43: the item
    of a-1 was pending at the backup, and lineage 1 takes it to compacted before it is fenced. Lineage
    2's own stays as it was. Of b-1, found late, the effect is held here and no item, and a new sale's
    item stays pending."""
    one, b = backed_up(w, "nonProduction")
    through13(one, item13(one, A1))
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    serves(w, two)
    two.found_late(2, one, B1)
    sells(two, 4, "erin", NEW, "e-1")


def through13(g: Lineage, it: dict):
    """The item registered, dispatched once, created, resolved and compacted."""
    registered9(g, it)
    dispatching9(g, it, 1)
    call(g, it, 1, "created")
    resolved9(g, it, 1)
    compacted9(g, it, 1)


@fixture13
def a_v13_shop_2_kept(w: World):
    """Two groups backed up at different positions (shop-2): home 3 keeps an entry of a catalogue
    that home 2 published after its own backup. In lineage 2 home 2 has not that catalogue, and
    another at the same revision: the reference that home 3 kept still names the object of lineage
    1, under whose OID nothing is published in lineage 2, and not the new one."""
    shops = [w.group(1, 1), w.group(1, 2)]
    shops[0].home(2, "shop-2")
    shops[1].home(3, "shop-2")
    shops[0].open(2)
    shops[1].open(3)

    def publishes(g: Lineage, token: str, session: int, conn: int) -> list:
        oids = g.alloc(2, 3)
        k = key("carol", session, token)
        bind = binding3("publishCatalogue:of:", [1, 4], g.homes[2].root)
        g_request(g, 2, "carol", conn, token, k, bind, ok(ref(oids[0])), published=oids, changed=[])
        return oids

    first = shops[0].backup()
    old = publishes(shops[0], "p-1", 5, 1)
    k = key("carol", 5, "k-1")
    bind = binding3("keepFirstOf:", [ref(old[0])], shops[1].homes[3].root, declares(old[0]))
    g_request(shops[1], 3, "carol", 2, "k-1", k, bind, ok(True))
    query = s2_query(shops[1], 3, "firstOf:", [ref(old[0])], declares(old[0]))
    q_read(shops[1], 3, "q-1", query, ref(old[1]))
    second = shops[1].backup()
    w.fenced(1, FENCE, 2)
    two, three = w.restore(first, 2, 3), w.restore(second, 2, 4)
    two.fence(2)
    three.fence(3)
    w.service(2)
    two.in_service(2)
    three.in_service(3)
    two.block(2)
    # Nothing of lineage 2 stands at revision 3 but what the home committed there.
    publishes(two, "p-2", NEW, 1)
    query = s2_query(three, 3, "labelOfKept", [], declares(old[1]))
    three.invoke(3, "dave", 5, "q-2", "query", query=query)
    _, p = two.publication(2)
    three.noop(3)
    detail = [ref(old[1]), 2, p]
    three.reply(5, "q-2", {"kind": "queryFailed", "reason": 11, "detail": detail})


@fixture13
def a_v13_complete_in_the_backup(w: World):
    """§6.4.4 ("on that record alone"), the format: the state that lineage 3 began with holds the
    sessions to 20 complete, and its fence records it again: a key never admitted under one is
    ClosedSession, an attempt may be shed, and the sessions are compacted. A backup of lineage 3 holds
    it still, though lineage 3 wrote no `complete`; and a session of lineage 2 stays unknown."""
    _, two = reconciled(w)
    for k in (key("alice", 5, "r-1"), A1, B1):
        two.retire(2, k)
    b = two.backup()
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    serves(w, three)
    three.observed(2, 1, "x-1", *buys(three, "bob", 6, "b-2"), 3, "closedSession")
    three.ask(2, 1, "x-2", "request", *buys(three, "bob", 6, "b-1"), shed())
    three.ask(2, 1, "x-3", "lookup", *buys(three, "erin", NEW, "e-1"), "outcomeUnknown")
    b = three.backup()
    three.close_range(2, 1, FENCE)
    waits(three, 2)
    three.compact_range(2, 1, FENCE, [5, 6])
    w.fenced(3, FENCE_2, 4)
    four = w.restore(b, 4, 4)
    four.fence(2)
    serves(w, four)
    four.observed(2, 1, "x-1", *buys(four, "bob", 6, "b-2"), 3, "closedSession")


@fixture13
def a_v13_new_home_restored(w: World):
    """§6.4.4 ("What the image records for a session issued before the image's own lineage is such
    proof as well"): home 3 began in lineage 2, complete for lineage 1's sessions, and is so in
    lineage 3 from its fence on, with no proof written."""
    _, two = restored(w)
    two.home(3)
    serves(w, two)
    begins(w, two, 3)
    b = two.backup()
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    three.fence(3)
    w.service(3)
    three.in_service(2)
    three.in_service(3)
    bind = binding3("replenish:", [2], three.homes[3].root)
    three.observed(3, 1, "x-1", key("bob", 6, "b-7"), bind, 3, "closedSession")
    three.ask(3, 1, "x-2", "lookup", key("erin", NEW, "e-7"), bind, "outcomeUnknown")


@fixture13
def a_v13_complete_written_again(w: World):
    """§6.4.4 ("may be recorded as complete again"), where the format says that it is not written a
    second time (a note)."""
    _, two = reconciled(w)
    b = two.backup()
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    three.proved(2, 1, (1, FENCE))


@fixture13
def a_v13_proof_written_again(w: World):
    """The same of a proof for one key (a note)."""
    _, _, three = twice(w)
    three.not_admitted(2, 1, B2)


@fixture13
def a_v13_first_checkpoint(w: World):
    """§1.5, the format ("its first checkpoint ... its cut the position's index, and no `cut` entry
    tells of it"): an inclusion of lineage 2 names the position's index, and a-1, which the state
    held, retires T_retire after it."""
    _, two = in_service(w)
    includes_the_first(two)
    two.tick(2, RETIRE_SPAN)
    retires(two, A1)


def includes_the_first(g: Lineage, back: int = 0) -> int:
    """An inclusion of the checkpoint that the group began with, or of one cut `back` entries before
    it, with no cut entry; returns its seq."""
    g.reading += 100_000
    record = {
        "control": "inclusion",
        "cut": g.origin["position"][0] - back,
        "holders": [1, 2, 3],
        "committed": g.index_of(2),
        "reading": g.reading,
    }
    return g.entry(2, "checkpointControl", record)[0]


def retires(g: Lineage, k: dict) -> int:
    """A retirement of the committed key at home 2, with no checkpoint before it."""
    digest = h384(tce(key3_tce(2, k))).hex()
    keys = [{"keyDigest": digest, "key": k, "disposition": "wasCommitted"}]
    return g.entry(2, "retirement", {"keys": keys})[0]


@fixture13
def a_v13_new_group(w: World):
    """§6.4.3, the format ("in a restored group alone"): home 4 begins in a group of lineage 2 that
    began with nothing, and records neither fence nor inService: it holds the fence from its
    creation on, and names no lineages."""
    _, two = restored(w)
    four = w.group(2, 3)
    four.home(4)
    four.open(4)
    serves(w, two)
    root = four.homes[4].root
    old, new = key("bob", 6, "b-7"), key("erin", NEW, "e-1")
    bind = binding3("replenish:", [2], root)
    four.observed(4, 11, "y-1", old, bind, 3, "closedSession")
    g_request(four, 4, "erin", 12, "e-1", new, bind, ("committed", 2, []))
    four.read_count(4, 13, "y-2", 2)


@fixture13
def a_v13_backup_at_an_idle_fence(w: World):
    """A backup of lineage 2 that ends at a fence which changed nothing, whose index is the
    position's all the same. Before the fence of either stand only a tick and a NoOp, which say
    nothing of the home."""
    _, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.tick(2)
    two.noop(2)
    two.fence(2)
    two.homes[2].revision -= 1
    two.fence(2)
    b = two.backup()
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    serves(w, three)
    three.homes[2].stock = 4
    sells(three, 4, "frank", FENCE_2 + 1, "f-1")


@fixture13
def a_v13_compacted_on_the_fence(w: World):
    """§6.4.3 step 2, §1.5 'Certified coverage': the sessions to 20 compacted with no closeRange,
    on the fence that closed them (a note)."""
    _, two = reconciled(w)
    for k in (key("alice", 5, "r-1"), A1, B1):
        two.retire(2, k)
    two.compact_range(2, 1, FENCE, [5, 6])


@fixture13
def a_v13_decided_twice(w: World):
    """Of a second decision about one finding the format says nothing (a note)."""
    _, two = reconciled(w)
    two.decided(2, B1)
    two.decided(2, B1)


@fixture13
def a_v13_unreconciled_after_service(w: World):
    """A machine that does not know the return to service refuses a request Unreconciled, after
    another has served (a note)."""
    _, two = in_service(w)
    sells(two, 4, "erin", NEW, "e-1")
    two.ask(2, 1, "x-1", "request", *buys(two, "erin", NEW, "e-2"), unreconciled())


@fixture13
def a_v13_sent_after_service(w: World):
    """§6.4.3 ("An already authorized external attempt may also still arrive"): a call under an
    attempt that lineage 1 authorized before the fence, sent after the return to service (a
    note)."""
    one, b = backed_up(w, "nonProduction")
    it = item13(one, B1)
    registered9(one, it)
    dispatching9(one, it, 1)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    serves(w, two)
    call(one, it, 1, "created")


@fixture13
def a_v13_old_leader_sends_late(w: World):
    """§6.4.2 L1651 in two lineages: the restored home takes an item that it finds dispatching to
    unresolvedDelivery, in the first term of its log, and lineage 1's leader, which holds the
    attempt and knows nothing of that, sends it before its lease ends."""
    w.dispatch = "nonProduction"
    one = w.group(1, 1)
    h = one.home(2)
    one.open(2)
    stock_request(one, 2, "r-1", "replenish:", [5], ("committed", 5, []))
    h.stock = 5
    sells(one, 1, "alice", 5, "a-1")
    it = item13(one, A1)
    registered9(one, it)
    dispatching9(one, it, 1)
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    obc(two, (it, "unresolvedDelivery", 1))
    w.ev({"kind": "fault", "what": "suspend", "node": 1, "lineage": 1, "detail": "resumed"})
    call(one, it, 1, "created")


@fixture13
def a_v13_retried_across_observations_in_a_row(w: World):
    """§2.3 L966: lineage 1 made two observations of publication in a row, and what waited then is
    not judged by the retries at lineage 2, which come in another order."""
    one = w.group(1, 1)
    h = one.home(2)
    one.open(2)
    stock_request(one, 2, "r-1", "replenish:", [5], ("committed", 5, []))
    h.stock = 5
    sells(one, 1, "alice", 5, "a-1")
    one.publication(2)
    one.publication(2)
    sells(one, 2, "bob", 6, "b-1")
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    serves(w, two)
    kb, ka = buys(two, "bob", 6, "b-1"), buys(two, "alice", 5, "a-1")
    for conn, (k, bind) in ((1, kb), (2, ka)):
        two.invoke(2, k["caller"], conn, k["token"], "request", k, bind)
        two.status(2, k, 1)
        two.reply(conn, k["token"], two.resp(2, k))


# --- the identity authority's steps


@fixture13
def r_v13_fence_falls(w: World):
    """§6.4.3 "only increases": lineage 2 is fenced at a session below lineage 1's fence."""
    in_service(w)
    w.mark("reject", w.fenced(2, FENCE - 1, 3))


@fixture13
def r_v13_fenced_twice(w: World):
    """A lineage fenced already is fenced again."""
    in_service(w)
    w.mark("reject", w.fenced(1, FENCE, 3))


@fixture13
def r_v13_service_of_a_fenced_lineage(w: World):
    """§6.4.3 step 6: the return to service is declared of the lineage that was fenced."""
    restored(w)
    w.mark("reject", w.service(1))


@fixture13
def r_v13_old_lineage_answers_after_service(w: World):
    """§6.4.3 ("No old read or mutation may establish a new ordering point after the fence"): a
    strict read invoked at a machine of lineage 1 after the return to service is answered."""
    one, _ = in_service(w)
    w.mark("reject", one.read_count(2, 7, "x-1", 3))


@fixture13
def r_v13_old_lineage_runs_after_service(w: World):
    """The same of a mutation, whose reply is lost: its one delivery came after the return to
    service, and lineage 1 committed it."""
    one, _ = in_service(w)
    w.mark("reject", sells(one, 7, "carol", 7, "c-1", answered=False))


# --- the home's fence


@fixture13
def r_v13_fence_not_the_authoritys(w: World):
    """§6.4.3: the home installs a fence below the one the authority recorded."""
    _, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    w.mark("reject", two.fence(2, fences=[[1, FENCE - 1]])[0])


@fixture13
def r_v13_fence_leaves_a_lineage_out(w: World):
    """§7.6 'restoring twice' ("It is not enough that the numeric S_fence survived"): the fence of
    lineage 3 names lineage 2 alone."""
    _, two = in_service(w)
    b = two.backup()
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    w.mark("reject", three.fence(2, fences=[[2, FENCE_2]])[0])


@fixture13
def r_v13_fence_new_at_a_restored_home(w: World):
    """§6.4.3: a restored home whose fence says that it begins in this lineage would take its table
    for complete."""
    _, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    w.mark("reject", two.fence(2, new=True)[0])


@fixture13
def r_v13_fence_new_at_a_lost_home(w: World):
    """§6.4.3: a home that was lost with lineage 1, and begins empty in lineage 2, calls itself new."""
    _, two = lost(w)
    w.mark("reject", two.fence(3, new=True)[0])


@fixture13
def r_v13_lost_home_says_closed(w: World):
    """§1.4 rule 4: that home says ClosedSession of a key that no proof covers."""
    one, two = lost(w)
    begins_again(two, 3)
    k, bind = lost_key(one, "b-8")
    two.invoke(3, "bob", 1, "x-1", "lookup", k, bind)
    w.mark("reject", two.status(3, k, 3)[0])


@fixture13
def r_v13_lost_home_sheds_an_old_session(w: World):
    """§1.4 rule 6: it sheds an attempt under a session of lineage 1, as if nothing could have run."""
    one, two = lost(w)
    begins_again(two, 3)
    w.mark("reject", two.ask(3, 1, "x-1", "request", *lost_key(one), shed()))


@fixture13
def r_v13_lost_home_compacts_an_old_session(w: World):
    """§1.5, condition 5: it compacts a session of lineage 1, of which no proof covers anything."""
    _, two = lost(w)
    begins_again(two, 3)
    waits(two, 3)
    w.mark("reject", two.compact(3, 7, "noAdmissions")[0])


@fixture13
def r_v13_lost_home_restored_again(w: World):
    """§6.4.4: lineage 3 begins from lineage 2's backup, which has the home again. Nothing in that
    state proves lineage 1's sessions complete, and the home says ClosedSession of a key of them."""
    one, two = lost(w)
    begins_again(two, 3)
    b = two.backup()
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    three.fence(3)
    w.service(3)
    three.in_service(2)
    three.in_service(3)
    k, bind = lost_key(one, "b-8")
    three.invoke(3, "bob", 1, "x-1", "lookup", k, bind)
    w.mark("reject", three.status(3, k, 3)[0])


@fixture13
def r_v13_fence_with_other_ranges(w: World):
    """The fence installs other first reservations than the header gives the home."""
    _, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    w.mark("reject", two.fence(2, oids=[1, 1 << 20])[0])


@fixture13
def r_v13_fence_before_the_authoritys(w: World):
    """§6.4.3 step 2: the home's fence is seen committed before the authority recorded it."""
    _, b = backed_up(w)
    two = w.restore(b, 2, 2)
    w.fences.append([1, FENCE])
    w.mark("reject", two.fence(2)[0])
    w.fences.clear()
    w.fenced(1, FENCE, 2)


@fixture13
def r_v13_entry_before_the_fence(w: World):
    """§6.4.3 step 3: the leader takes a block before the home's fence."""
    _, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    w.mark("reject", two.block(2)[0])
    two.fence(2)


@fixture13
def r_v13_refused_before_the_fence(w: World):
    """§7.6 L2688 as finding 49 decides it: a refusal before the authority had fenced lineage 1."""
    _, b = backed_up(w)
    two = w.restore(b, 2, 2)
    w.mark("reject", two.ask(2, 1, "x-1", "request", *buys(two, "bob", 6, "b-1"), unreconciled()))
    w.fenced(1, FENCE, 2)
    two.fence(2)


@fixture13
def r_v13_stale_before_the_fence(w: World):
    """The same, "diagnostic access included": a stale read at the revision of the backup, which
    stands before the home's fence."""
    _, two = restored(w)
    two.stale(2, 3, "x-1")
    w.mark("reject", two.reply(3, "x-1", stale_of(4, two.homes[2].revision - 1, 2)))


# --- the return to service


@fixture13
def r_v13_in_service_before_the_authority(w: World):
    """§6.4.3 step 6: the home's inService is seen committed before the authority declared it."""
    _, two = restored(w)
    w.mark("reject", two.in_service(2)[0])
    w.service(2)


@fixture13
def r_v13_in_service_never_declared(w: World):
    """The same, and the authority never declares it."""
    _, two = restored(w)
    w.mark("reject", two.in_service(2)[0])


@fixture13
def r_v13_in_service_again_advances(w: World):
    """The format: an inService committed already "changes nothing", and this one advances the
    home's revision."""
    _, two = in_service(w)
    w.mark("reject", two.in_service(2)[0])


@fixture13
def r_v13_admitted_before_service(w: World):
    """§6.4.3 steps 4 and 6: a new session's sale commits before the home's inService."""
    _, two = restored(w)
    two.block(2)
    w.service(2)
    w.mark("reject", sells(two, 4, "erin", NEW, "e-1"))
    two.in_service(2)


@fixture13
def r_v13_observed_before_service(w: World):
    """Finding 44: a status lookup is observed before the home's inService, its reply lost."""
    _, two = restored(w)
    w.service(2)
    k, b = buys(two, "alice", 5, "a-1")
    two.invoke(2, "alice", 1, "x-1", "lookup", k, b)
    w.mark("reject", two.status(2, k, 1)[0])
    two.in_service(2)


@fixture13
def r_v13_answered_before_the_authority(w: World):
    """The same by time: a query is answered with a failure before the authority declared the return
    to service, where it is Unavailable."""
    _, two = restored(w)
    h = two.homes[2]
    two.invoke(2, "dave", 2, "x-1", "query", query={**h.count(), "selector": "sellOneFor:", "args": ["q"]})
    w.mark("reject", two.reply(2, "x-1", MRR))
    serves(w, two)
    two.noop(2)


@fixture13
def r_v13_shed_before_service(w: World):
    """Finding 44: a new session's request is refused QueueFull before the return to service."""
    _, two = restored(w)
    w.mark("reject", two.ask(2, 1, "x-1", "request", *buys(two, "erin", NEW, "e-1"), shed()))
    serves(w, two)


def closes_before_service(w: World, session: int, answer: dict):
    """A request to close `session` answered so before the return to service."""
    _, two = restored(w)
    two.close_request(2, "erin", 3, "x-1", session, False)
    w.mark("reject", two.reply(3, "x-1", answer))
    serves(w, two)
    return two


@fixture13
def r_v13_close_shed_before_service(w: World):
    """The format: a request to close a session of lineage 2 is refused with another reason than
    Unreconciled."""
    closes_before_service(w, NEW, {"kind": "notAdmitted", "reason": "SessionUnverified"})


@fixture13
def r_v13_close_of_an_old_session_refused(w: World):
    """The format ("To every other delivery about a key or a session it says `outcomeUnknown`"): one to
    close a session of lineage 1 is refused."""
    closes_before_service(w, 6, shed())


@fixture13
def r_v13_close_unavailable_before_service(w: World):
    """The same: one is answered Unavailable, as a query is."""
    closes_before_service(w, NEW, {"kind": "unavailable"})


@fixture13
def r_v13_closed_before_service(w: World):
    """The same: one to close a session of lineage 1, which the fence closed, is answered closed."""
    closes_before_service(w, 6, {"kind": "closed"})


@fixture13
def r_v13_close_of_an_old_session_unreconciled_later(w: World):
    """The same once the home serves: of a session of lineage 1 no machine of lineage 2 says
    Unreconciled."""
    _, two = in_service(w)
    two.close_request(2, "bob", 3, "x-1", 6, False)
    w.mark("reject", two.reply(3, "x-1", unreconciled()))


@fixture13
def r_v13_unreconciled_lookup(w: World):
    """Finding 44: a status lookup answered Unreconciled, where it is OutcomeUnknown."""
    _, two = restored(w)
    w.mark("reject", two.ask(2, 1, "x-1", "lookup", *buys(two, "erin", NEW, "e-1"), unreconciled()))
    serves(w, two)


@fixture13
def r_v13_unreconciled_at_the_first_lineage(w: World):
    """A home that was never restored is in service, and refuses nothing as Unreconciled."""
    one, _ = backed_up(w)
    w.mark("reject", one.ask(2, 3, "x-1", "request", *buys(one, "carol", 7, "c-1"), unreconciled()))


@fixture13
def r_v13_read_before_service(w: World):
    """Finding 44: a strict read is observed before the home's inService, its reply lost."""
    _, two = restored(w)
    w.service(2)
    query = two.homes[2].count()
    two.invoke(2, "dave", 2, "x-1", "query", query=query)
    w.mark("reject", two.read(2, 4, query)[0])
    two.in_service(2)


# --- what runs


@fixture13
def r_v13_runs_twice(w: World):
    """§1.4, §7.6: b-1 committed in lineage 1 after the backup, and runs again in lineage 2."""
    _, two = in_service(w)
    w.mark("reject", sells(two, 4, "bob", 6, "b-1", answered=False))


@fixture13
def r_v13_old_session_admitted(w: World):
    """§7.6 "a broken variant that omits installation": a key never admitted, under a session that
    lineage 1 issued, runs in lineage 2."""
    _, two = in_service(w)
    w.mark("reject", sells(two, 4, "bob", 6, "b-2"))


@fixture13
def r_v13_old_session_admitted_when_complete(w: World):
    """§6.4.3: the same once the table is complete: the session stays closed."""
    _, two = reconciled(w)
    w.mark("reject", sells(two, 4, "bob", 6, "b-2"))


@fixture13
def r_v13_later_session_in_the_old_lineage(w: World):
    """§6.4.1: a machine of lineage 1 admits a key under a session above its fence, which a later
    lineage issued."""
    one, _ = restored(w)
    w.mark("reject", sells(one, 7, "erin", NEW, "e-1"))


@fixture13
def r_v13_state_beyond_the_position(w: World):
    """§6.4.3, the format's `from`: lineage 2's first sale finds the count that lineage 1 had after
    the backup."""
    _, two = in_service(w)
    two.homes[2].stock = 3
    w.mark("reject", sells(two, 4, "erin", NEW, "e-1", answered=False))


@fixture13
def r_v13_late_changes_the_state(w: World):
    """Finding 43 ("it changes no object"): after b-1 is found late, a strict read finds the count
    less by it; the reply is lost."""
    _, two = reconciled(w)
    h = two.homes[2]
    two.invoke(2, "dave", 2, "x-1", "query", query=h.count())
    w.mark("reject", two.read(2, 3, h.count())[0])


# --- what the home does not know


@fixture13
def r_v13_unknown_key_observed_closed(w: World):
    """§1.4 'What a restored table does not determine', §7.6: a lookup of a key never admitted is
    observed ClosedSession, though nothing proves it; the reply is lost."""
    _, two = in_service(w)
    k, b = buys(two, "bob", 6, "b-2")
    two.invoke(2, "bob", 1, "x-1", "lookup", k, b)
    w.mark("reject", two.status(2, k, 3)[0])


@fixture13
def r_v13_unknown_key_answered_closed(w: World):
    """The same, answered from no observation."""
    _, two = in_service(w)
    w.mark("reject", two.ask(2, 1, "x-1", "lookup", *buys(two, "bob", 6, "b-2"), "closedSession"))


@fixture13
def r_v13_unknown_key_unrecorded(w: World):
    """§6.4.4 ("It MUST NOT return Unrecorded"): the same observed Unrecorded."""
    _, two = in_service(w)
    k, b = buys(two, "bob", 6, "b-2")
    two.invoke(2, "bob", 1, "x-1", "lookup", k, b)
    w.mark("reject", two.status(2, k, 0)[0])


@fixture13
def r_v13_closed_before_the_backup(w: World):
    """§6.4.3 ("This covers sessions present in the backup image"): lineage 1 closed carol's session
    before the backup, and lineage 2 answers a key of it ClosedSession on that closure; the reply
    is lost."""
    one = w.group(1, 1)
    one.home(2).stock = 0
    one.open(2)
    one.close(2, 7)
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    serves(w, two)
    k, bind = buys(two, "carol", 7, "c-1")
    two.invoke(2, "carol", 1, "x-1", "lookup", k, bind)
    w.mark("reject", two.status(2, k, 3)[0])


@fixture13
def r_v13_shed_under_the_fence(w: World):
    """§7.6 'shedding before reconciliation': a retry of a-1, whose completion is in the restored
    state, is refused QueueFull."""
    _, two = in_service(w)
    w.mark("reject", two.ask(2, 1, "x-1", "request", *buys(two, "alice", 5, "a-1"), shed()))


@fixture13
def r_v13_shed_after_a_proof_for_one_key(w: World):
    """§6.4.4 ("An attempt shed before the slot, this key's included, is still answered
    OutcomeUnknown")."""
    _, two = in_service(w)
    two.not_admitted(2, 1, B2)
    w.mark("reject", two.ask(2, 1, "x-1", "request", *buys(two, "bob", 6, "b-2"), shed()))


def restored_from(w: World, b: dict) -> Lineage:
    """Lineage 2 fenced at session 30, and lineage 3 begun from `b`, in service."""
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    serves(w, three)
    return three


@fixture13
def r_v13_complete_after_the_backup(w: World):
    """§6.4.4, the format ("What the home's state holds as `complete`"): lineage 2 proved the sessions
    to 20 complete after its backup, so that the state of lineage 3 does not hold it, and a key never
    admitted is observed ClosedSession there; the reply is lost."""
    one, two = in_service(w)
    two.found_late(2, one, B1)
    b = two.backup()
    two.proved(2, 1, (1, FENCE))
    three = restored_from(w, b)
    k, bind = buys(three, "bob", 6, "b-2")
    three.invoke(2, "bob", 1, "x-1", "lookup", k, bind)
    w.mark("reject", three.status(2, k, 3)[0])


@fixture13
def r_v13_new_homes_own_session(w: World):
    """§6.4.4 (the image proves the sessions "issued before the image's own lineage"): a home that
    began in lineage 2 is complete for lineage 1's sessions and not for lineage 2's own, of which
    lineage 3 observes one ClosedSession."""
    _, two = restored(w)
    two.home(3)
    serves(w, two)
    begins(w, two, 3)
    b = two.backup()
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    three.fence(3)
    w.service(3)
    three.in_service(2)
    three.in_service(3)
    k = key("erin", NEW, "e-7")
    bind = binding3("replenish:", [2], three.homes[3].root)
    three.invoke(3, "erin", 1, "x-1", "lookup", k, bind)
    w.mark("reject", three.status(3, k, 3)[0])


@fixture13
def r_v13_incomplete_run_compacted(w: World):
    """§1.5, condition 5, §6.4.4: every completion under sessions 1 to 20 that the home holds is
    retired, the range is certified and the delay has passed, and no proof covers it."""
    _, two = in_service(w)
    two.close_range(2, 1, FENCE)
    two.retire(2, key("alice", 5, "r-1"))
    two.retire(2, A1)
    w.mark("reject", two.compact_range(2, 1, FENCE, [5])[0])


@fixture13
def r_v13_incomplete_session_compacted(w: World):
    """The same of one session, alone, with a proof for one key of it."""
    _, two = in_service(w)
    two.not_admitted(2, 1, key("carol", 7, "c-1"))
    waits(two, 2)
    w.mark("reject", two.compact(2, 7, "noAdmissions")[0])


# --- proofs


@fixture13
def r_v13_complete_lacks_a_completion(w: World):
    """§6.4.4: the table is said complete to session 20, and the home lacks b-1."""
    _, two = in_service(w)
    w.mark("reject", two.proved(2, 1, (1, FENCE))[0])


@fixture13
def r_v13_complete_by_the_later_lineage(w: World):
    """§7.6 'restoring twice': lineage 2's log as proof for sessions that lineage 1 issued."""
    _, _, three = twice(w)
    w.mark("reject", three.proved(2, 2, (1, FENCE))[0])


@fixture13
def r_v13_complete_beyond_the_fence(w: World):
    """A proof by lineage 1 of a session above its fence."""
    one, two = in_service(w)
    two.found_late(2, one, B1)
    w.mark("reject", two.proved(2, 1, (1, FENCE + 1))[0])


@fixture13
def r_v13_complete_by_the_serving_lineage(w: World):
    """A proof by lineage 2, which no fence has ended, of its own sessions."""
    _, two = in_service(w)
    w.mark("reject", two.proved(2, 2, (NEW, NEW))[0])


@fixture13
def r_v13_not_admitted_but_ran(w: World):
    """§6.4.4: a proof of non-admission for b-1, which lineage 1 completed."""
    _, two = in_service(w)
    w.mark("reject", two.not_admitted(2, 1, B1)[0])


@fixture13
def r_v13_not_admitted_of_another_session(w: World):
    """A proof under session 7 by the digest of b-2, a key of session 6 that was asked for."""
    _, two = in_service(w)
    two.ask(2, 1, "x-1", "lookup", *buys(two, "bob", 6, "b-2"), "outcomeUnknown")
    w.mark("reject", two.not_admitted(2, 1, B2, session=7)[0])


@fixture13
def r_v13_not_admitted_by_a_lineage_without_the_session(w: World):
    """A proof by lineage 2 of a key whose session lineage 1 issued."""
    _, _, three = twice(w)
    w.mark("reject", three.not_admitted(2, 2, key("carol", 7, "c-9"))[0])


@fixture13
def r_v13_late_never_completed(w: World):
    """§6.4.4 ("A completion is recovered for a key only from an entry shown committed"): b-2 found
    completed, which no lineage completed."""
    one, two = in_service(w)
    w.mark("reject", two.found_late(2, one, B1, key=B2)[0])


@fixture13
def r_v13_late_in_the_state(w: World):
    """Finding 43: a-1 found late, whose completion the backup holds."""
    one, two = in_service(w)
    w.mark("reject", two.found_late(2, one, A1)[0])


def late_with(w: World, **change):
    one, two = in_service(w)
    w.mark("reject", two.found_late(2, one, B1, **change)[0])


@fixture13
def r_v13_late_with_another_outcome(w: World):
    """b-1 found late with another result than lineage 1 recorded."""
    late_with(w, outcome={"kind": "committed", "result": 2})


@fixture13
def r_v13_late_with_another_binding(w: World):
    """b-1 found late with the digest of another binding."""
    late_with(w, binding={"hex": h384(b"another").hex()})


@fixture13
def r_v13_late_without_its_effect(w: World):
    """b-1 found late with no effect, where its completion recorded one."""
    late_with(w, effects=[])


@fixture13
def r_v13_late_with_another_receipt(w: World):
    """carol's c-1, whose reply was lost, found late with a-1's receipt."""
    one, b = backed_up(w)
    sells(one, 5, "carol", 7, "c-1", answered=False)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    receipt = {"hex": one.homes[2].done[kid(A1)][2]}
    w.mark("reject", two.found_late(2, one, key("carol", 7, "c-1"), receipt=receipt)[0])


@fixture13
def r_v13_late_receipt_not_the_one_given(w: World):
    """b-1 found late with a receipt that says the same under another manifest than the one that
    bob got from lineage 1."""
    one, two = in_service(w)
    receipt = one.homes[2].done[kid(B1)][2]
    other = receipt.replace(MANIFEST.hex(), h384(b"another manifest").hex())
    w.mark("reject", two.found_late(2, one, B1, receipt={"hex": other})[0])


@fixture13
def r_v13_late_by_another_lineage(w: World):
    """b-1 found late as lineage 2 completed it, in lineage 3; lineage 1 did."""
    one, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    w.restore(b, 2, 2).fence(2)
    w.fenced(2, FENCE_2, 3)
    three = w.restore(b, 3, 3)
    three.fence(2)
    w.mark("reject", three.found_late(2, one, B1, issuer=2)[0])


@fixture13
def r_v13_decided_of_no_finding(w: World):
    """A person's decision about a-1, of which no late entry tells."""
    _, two = in_service(w)
    w.mark("reject", two.decided(2, A1)[0])


# --- denials


@fixture13
def r_v13_committed_request_denied(w: World):
    """§7.6 ("proof that stops at the backup cut must not yield ClosedSession"): b-1, which
    lineage 1 committed and answered, is observed ClosedSession in lineage 2; the reply is lost."""
    _, two = in_service(w)
    k, b = buys(two, "bob", 6, "b-1")
    two.invoke(2, "bob", 1, "x-1", "lookup", k, b)
    w.mark("reject", two.status(2, k, 3)[0])


@fixture13
def r_v13_committed_request_answered_closed(w: World):
    """The same answered, from no observation."""
    _, two = in_service(w)
    w.mark("reject", two.ask(2, 1, "x-1", "lookup", *buys(two, "bob", 6, "b-1"), "closedSession"))


@fixture13
def r_v13_session_answered_without_admissions(w: World):
    """§1.5, §6.4.4: a key never admitted under bob's session is answered SessionRetired with
    NoAdmissions, where b-1 ran under it."""
    _, two = in_service(w)
    answer = {"kind": "sessionRetired", "disposition": "noAdmissions"}
    w.mark("reject", two.ask(2, 1, "x-1", "lookup", *buys(two, "bob", 6, "b-2"), answer))


@fixture13
def r_v13_closed_as_before_the_backup(w: World):
    """§6.4.4: lineage 1 observed and answered ClosedSession for a key before the backup; a machine of
    lineage 2 answers it so again, from no observation of its own."""
    one = w.group(1, 1)
    one.home(2).stock = 0
    one.open(2)
    one.close(2, 7)
    k, bind = buys(one, "carol", 7, "c-1")
    one.observed(2, 1, "g-1", k, bind, 3, "closedSession")
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    serves(w, two)
    w.mark("reject", two.ask(2, 1, "x-1", "lookup", k, bind, "closedSession"))


@fixture13
def r_v13_receipt_changed_across(w: World):
    """§1.4 'Across restoration', finding 48: a-1's receipt in lineage 2 names another manifest
    than the one lineage 1 gave."""
    _, two = in_service(w)
    k, b = buys(two, "alice", 5, "a-1")
    r = two.resp(2, k)
    r["receipt"] = {"hex": r["receipt"]["hex"].replace(MANIFEST.hex(), h384(b"another").hex())}
    w.mark("reject", two.observed(2, 1, "x-1", k, b, 1, r))


@fixture13
def r_v13_range_leaves_out_the_late(w: World):
    """§1.5 (the record of a compaction "counts what reconciliation recovered from the fenced
    lineage"): the retired range names session 5 admitted and not 6, whose b-1 was found late."""
    _, two = reconciled(w)
    two.close_range(2, 1, FENCE)
    for k in (key("alice", 5, "r-1"), A1, B1):
        two.retire(2, k)
    w.mark("reject", two.compact_range(2, 1, FENCE, [5])[0])


# --- what stands beside an answer


def retried(w: World, k: dict, change) -> None:
    """b-1 found late, and a lookup of `k` answered with its response changed by `change`."""
    _, two = reconciled(w)
    response = two.resp(2, k)
    change(response, two)
    b = buys(two, k["caller"], k["session"], k["token"])[1]
    w.mark("reject", two.observed(2, 1, "x-1", k, b, 1, response))


@fixture13
def r_v13_answer_without_lineages(w: World):
    """Finding 48: a restored home answers a-1 and names no lineages."""

    def change(r, _):
        del r["lineages"], r["late"]

    retried(w, A1, change)


def new_home_reads(w: World) -> tuple[Lineage, int]:
    """A home that begins in lineage 2 answers a strict read; the reply's seq."""
    _, two = restored(w)
    two.home(3)
    serves(w, two)
    begins(w, two, 3)
    return two, two.read_count(3, 2, "x-1", 0)


@fixture13
def r_v13_new_home_without_lineages(w: World):
    """The format ("Every home of a group with a `from` writes both fields, one that was created there
    among them"): home 3 of lineage 2 writes neither."""
    _, seq = new_home_reads(w)
    del w.events[seq - 1]["response"]["lineages"], w.events[seq - 1]["response"]["late"]
    w.mark("reject", seq)


@fixture13
def r_v13_new_home_names_the_old_lineage(w: World):
    """Home 3's completion, answered with lineage 1 as the one that completed it."""
    two, _ = new_home_reads(w)
    k, bind = key("erin", NEW, "e-1"), binding3("replenish:", [2], two.homes[3].root)
    two.invoke(3, "erin", 4, "e-1", "request", k, bind)
    two.complete(3, k, bind, ("committed", 2, []))
    w.mark("reject", two.reply(4, "e-1", {**two.resp(3, k), "lineages": [1, 2]}))


@fixture13
def r_v13_lineages_from_a_group_from_nothing(w: World):
    """The format ("a home of any other group writes neither"): home 4 of lineage 2 begins in a group
    whose `from` is null, and names lineages."""
    _, two = restored(w)
    four = w.group(2, 3)
    four.home(4)
    four.open(4)
    serves(w, two)
    w.mark("reject", four.read_count(4, 13, "y-1", 0, [None, 2]))


@fixture13
def r_v13_answer_names_the_serving_lineage_twice(w: World):
    """Finding 48: a-1, which lineage 1 completed, answered with the lineages [2, 2]."""
    retried(w, A1, lambda r, _: r.update({"lineages": [2, 2]}))


@fixture13
def r_v13_read_names_the_old_lineage(w: World):
    """§2.3: a strict read's reply names lineage 1 as the one that serves."""
    _, two = in_service(w)
    w.mark("reject", two.read_count(2, 2, "x-1", 4, [None, 1]))


@fixture13
def r_v13_first_lineage_names_lineages(w: World):
    """The format: "A home that was never restored writes neither field"."""
    one, _ = backed_up(w)
    w.mark("reject", one.read_count(2, 3, "x-1", 3, [None, 1]))


@fixture13
def r_v13_late_missing(w: World):
    """Finding 43: b-1 answered Committed without LATE ("never the receipt alone")."""
    retried(w, B1, lambda r, _: r.update({"late": None}))


@fixture13
def r_v13_late_names_the_old_revision(w: World):
    """LATE of b-1 with the revision of the completion in the place of the late entry's."""

    def change(r, g):
        receipt = bytes.fromhex(r["receipt"]["hex"])
        r["late"] = {"hex": late_tce(2, B1, 1, receipt, g.n, r["revision"] - 1)}

    retried(w, B1, change)


@fixture13
def r_v13_late_beside_a_restored_key(w: World):
    """LATE beside a-1, whose change the restored state holds."""

    def change(r, g):
        r["late"] = {"hex": g.homes[2].late[kid(B1)]}

    retried(w, A1, change)


@fixture13
def r_v13_late_answered_at_the_old_revision(w: World):
    """The format: "The `revision` of such an answer is that of the `late` entry", and here it is the
    receipt's."""
    retried(w, B1, lambda r, g: r.update({"revision": g.homes[2].completed_at}))


@fixture13
def r_v13_retired_without_late(w: World):
    """Finding 43 ("LATE ... goes with that answer too"): b-1 retired and answered without it."""
    _, two = reconciled(w)
    two.retire(2, B1)
    answer = {**two.retired_resp(2, B1), "late": None}
    w.mark("reject", two.observed(2, 1, "x-1", *buys(two, "bob", 6, "b-1"), 4, answer))


@fixture13
def r_v13_late_rejection_over_the_receipt(w: World):
    """`LATE` of a rejection taken over the receipt, where its record is the REJ."""
    one, two, k, bind = refused_after_the_backup(w)
    _, r = two.found_late(2, one, k)
    answer = two.resp(2, k)
    receipt = bytes.fromhex(answer["receipt"]["hex"])
    answer["late"] = {"hex": late_tce(2, k, 1, receipt, 2, r)}
    w.mark("reject", two.observed(2, 1, "x-1", k, bind, 2, answer))


# --- allocation, time and the log


@fixture13
def r_v13_block_of_the_abandoned_range(w: World):
    """§1.1.1: lineage 2's leader takes the next block of lineage 1's reservation."""
    _, two = restored(w)
    w.service(2)
    two.in_service(2)
    w.mark("reject", two.block(2, [16385, 32768])[0])


@fixture13
def r_v13_block_of_abandoned_effect_ids(w: World):
    """The same of effect IDs: the block's OIDs are the lineage's own, and its effect IDs are not."""
    _, two = restored(w)
    w.service(2)
    two.in_service(2)
    h = two.homes[2]
    record = {"term": 2, "serials": [h.oids[0], h.oids[0] + 16383], "effects": [257, 512]}
    w.mark("reject", two.entry(2, "allocationBlock", record)[0])


@fixture13
def r_v13_effect_of_the_abandoned_block(w: World):
    """§1.1.1: lineage 2 records an effect under the next ID of the block that lineage 1's leader
    held at the backup, in the same term, which lineage 1 did not give out."""
    one, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2, term=1)
    two.fence(2)
    serves(w, two)
    two.homes[2].next_effect[1] = 100
    w.mark("reject", sells(two, 4, "erin", NEW, "e-1", answered=False))


@fixture13
def r_v13_range_given_again(w: World):
    """§1.1.1: the authority reserves lineage 2 the range that it had reserved lineage 1."""
    _, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.homes[2].oids = [1 << 19, 1 << 21]
    w.mark("reject", two.fence(2)[0])


@fixture13
def r_v13_event_reserves_an_old_range(w: World):
    """The same by an event, of effect IDs."""
    _, two = in_service(w)
    w.mark("reject", two.reserve(2, "effectIds", [60_000, 60_100]))


@fixture13
def r_v13_abandoned_oid_not_yet_published(w: World):
    """§1.1.1 'Spent OIDs': an OID of lineage 1's range, never published, recorded NotYetPublished."""
    _, two = in_service(w)
    k, bind = send_to(oid_at(2, 900_000), "erin", NEW, "g-1", [])
    two.invoke(2, "erin", 1, "g-1", "request", k, bind)
    position = two.homes[2].revision
    detail = [ref(bind["receiver"]), 2, position]
    w.mark("reject", two.complete(2, k, bind, ("rejected", 10, detail))[0])


@fixture13
def r_v13_time_across_the_restoration(w: World):
    """§1.5 'What it is' ("the time between a backup and its restoration is not credited"): lineage
    2, in the same term, retires a-1 by the difference of its leader's first reading and lineage 1's
    last."""
    one = w.group(1, 1)
    h = one.home(2)
    one.open(2)
    stock_request(one, 2, "r-1", "replenish:", [5], ("committed", 5, []))
    h.stock = 5
    sells(one, 1, "alice", 5, "a-1")
    one.include(2)
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2, term=1)
    two.reading = one.reading
    two.fence(2)
    two.tick(2, RETIRE_SPAN)
    digest = h384(tce(key3_tce(2, A1))).hex()
    keys = [{"keyDigest": digest, "key": A1, "disposition": "wasCommitted"}]
    w.mark("reject", two.entry(2, "retirement", {"keys": keys})[0])


@fixture13
def r_v13_begins_at_another_index(w: World):
    """The format: a restored group's entries "begin at the index after the position's"."""
    _, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.gindex[2] += 1
    w.mark("reject", two.fence(2)[0])


@fixture13
def r_v13_position_not_in_the_log(w: World):
    """The header: lineage 2 began at a position that group 1's log does not hold (at no event)."""
    restored(w)

    def edit(header):
        header["groups"][1]["from"]["position"][1] += 5

    w.edit = edit
    w.mark("reject", 0)


@fixture13
def r_v13_restored_home_begins_anew(w: World):
    """The header: home 2 of lineage 2 has an initial, though group 1 had created it (at no
    event)."""
    restored(w)

    def edit(header):
        header["groups"][1]["homes"][0]["initial"] = {"count": 0}

    w.edit = edit
    w.mark("reject", 0)


@fixture13
def r_v13_object_of_two_oids(w: World):
    """§1.1.1 ("Reconstructing an existing object preserves its OID"; shop-2): a query of lineage 1
    named the first entry of a catalogue, and one of lineage 2 names it by another OID that the
    catalogue's publication published. The reply is lost."""
    one = w.group(1, 1)
    one.home(2, "shop-2")
    one.open(2)
    oids = one.alloc(2, 5)
    k = key("carol", 5, "p-1")
    bind = binding3("publishCatalogue:of:", [2, 4], one.homes[2].root)
    g_request(one, 2, "carol", 1, "p-1", k, bind, ok(ref(oids[0])), published=oids, changed=[])
    first = s2_query(one, 2, "firstOf:", [ref(oids[0])])
    q_read(one, 2, "q-1", first, ref(oids[1]))
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    serves(w, two)
    two.invoke(2, "dave", 5, "q-2", "query", query=first)
    w.mark("reject", two.read(2, ref(oids[2]), first)[0])


@fixture13
def r_v13_checkpoint_before_the_first(w: World):
    """The format: an inclusion of lineage 2 names an index below the position's, of which no `cut`
    entry tells."""
    _, two = in_service(w)
    w.mark("reject", includes_the_first(two, 1))


@fixture13
def r_v13_checkpoint_of_the_old_group(w: World):
    """The same, and a `cut` entry of lineage 1 tells of it: the state that the group began with is
    "its first checkpoint", and lineage 1's were other machines'."""
    one, _ = backed_up(w)
    one.entry(2, "checkpointControl", {"control": "cut"})
    cut = one.index_of(2) - 1
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    w.mark("reject", includes_the_first(two, b["position"][0] - cut))


@fixture13
def r_v13_late_not_in_the_first_checkpoint(w: World):
    """The format ("includes what the state held"), §1.5 conditions 2 and 3: b-1, found late after
    the position, retires on the inclusion of the state that the group began with."""
    _, two = reconciled(w)
    includes_the_first(two)
    two.tick(2, RETIRE_SPAN)
    w.mark("reject", retires(two, B1))


# --- deliveries, stale reads and effects


@fixture13
def r_v13_connection_of_two_lineages(w: World):
    """The format: "A connection's number is used once in the whole history"."""
    _, two = in_service(w)
    seq = two.invoke(2, "alice", 1, "x-1", "lookup", *buys(two, "alice", 5, "a-1"))
    w.events[seq - 1]["connection"] = 1
    w.mark("reject", seq)


@fixture13
def r_v13_lineage_not_listed(w: World):
    """An invocation at a machine of a lineage of which the header lists no group."""
    one, _ = backed_up(w)
    seq = one.invoke(2, "alice", 1, "x-1", "lookup", *buys(one, "alice", 5, "a-1"))
    w.events[seq - 1]["lineage"] = 2
    w.mark("reject", seq)


@fixture13
def r_v13_stale_names_the_old_lineage(w: World):
    """§2.3: a machine of lineage 2 answers a stale read as of lineage 1."""
    _, two = in_service(w)
    two.stale(2, 3, "x-1")
    w.mark("reject", two.reply(3, "x-1", stale_of(4, two.homes[2].revision, 1)))


@fixture13
def r_v13_stale_at_the_old_lineages_position(w: World):
    """§2.3 'Across a restoration': a minimum position of lineage 1 is answered in lineage 2, where
    it is NoCachedValue."""
    _, two = in_service(w)
    two.stale(2, 3, "x-1", {"lineage": 1, "timeline": TIMELINE, "revision": 2})
    w.mark("reject", two.reply(3, "x-1", stale_of(4, two.homes[2].revision, 2)))


@fixture13
def r_v13_late_effect_in_the_outbox(w: World):
    """Finding 43 ("the effects are held here and never dispatched"): lineage 1 had registered b-1's
    effect, and the home of lineage 2, which found b-1 late, changes it as an item of its own."""
    one, b = backed_up(w, "nonProduction")
    it = item13(one, B1)
    registered9(one, it)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    two.found_late(2, one, B1)
    w.mark("reject", obc(two, (it, "registered", 0)))


@fixture13
def r_v13_late_effect_authorized(w: World):
    """The same at the journal: after the return to service an attempt of b-1's effect is
    authorized."""
    one, b = backed_up(w, "nonProduction")
    it = item13(one, B1)
    registered9(one, it)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    two.found_late(2, one, B1)
    serves(w, two)
    w.mark("reject", authorize(two, it, attempt=1))


@fixture13
def r_v13_restored_item_registered(w: World):
    """§6.4.1 L1637, the format: a journal event is about an item of a group that began with nothing,
    and here one that lineage 2 enqueued is registered."""
    _, two = in_service(w, "nonProduction")
    sells(two, 4, "erin", NEW, "e-1")
    w.mark("reject", register(two, item13(two, key("erin", NEW, "e-1"))))


@fixture13
def r_v13_restored_item_authorized(w: World):
    """The same: an attempt of it is authorized."""
    _, two = in_service(w, "nonProduction")
    sells(two, 4, "erin", NEW, "e-1")
    w.mark("reject", authorize(two, item13(two, key("erin", NEW, "e-1")), attempt=1))


@fixture13
def r_v13_restored_item_sent(w: World):
    """The same of a recipient event."""
    _, two = in_service(w, "nonProduction")
    sells(two, 4, "erin", NEW, "e-1")
    w.mark("reject", call(two, item13(two, key("erin", NEW, "e-1")), 1, "created"))


@fixture13
def r_v13_fenced_by_an_earlier_lineage(w: World):
    """§6.4.3 ("creates a new recovery lineage"): lineage 2 is fenced, and lineage 1 takes its
    place."""
    in_service(w)
    w.mark("reject", w.fenced(2, FENCE_2, 1))


@fixture13
def r_v13_service_declared_twice(w: World):
    """§6.4.3 step 6: the return to service of lineage 2 is declared again."""
    in_service(w)
    w.mark("reject", w.service(2))


@fixture13
def r_v13_fence_in_the_first_lineage(w: World):
    """The format: the records of a restored home "in a restored group alone"."""
    one, _ = backed_up(w)
    w.mark("reject", one.fence(2)[0])


@fixture13
def r_v13_in_service_in_a_group_from_nothing(w: World):
    """The same of an inService, in a group of lineage 2 that began with nothing."""
    _, two = restored(w)
    four = w.group(2, 3)
    four.home(4)
    four.open(4)
    serves(w, two)
    w.mark("reject", four.in_service(4)[0])


@fixture13
def r_v13_new_home_created_before_its_fence(w: World):
    """The format ("A home that begins in the group commits both, its `fence` with `new`, before its
    `homeCreate`"): home 3 is created and then fenced."""
    _, two = restored(w)
    two.home(3)
    serves(w, two)
    w.mark("reject", two.create(3)[0])
    two.fence(3)
    two.in_service(3)


@fixture13
def r_v13_new_home_takes_a_block_before_its_fence(w: World):
    """§1.1.1, the format: the `fence` installs home 3's first reservations, and its leader takes a
    block from them before it."""
    _, two = restored(w)
    two.home(3)
    serves(w, two)
    w.mark("reject", two.block(3)[0])
    two.fence(3)
    two.in_service(3)
    two.create(3)


@fixture13
def r_v13_new_home_created_before_service(w: World):
    """The same between the two."""
    _, two = restored(w)
    two.home(3)
    serves(w, two)
    two.fence(3)
    two.block(3)
    w.mark("reject", two.create(3)[0])
    two.in_service(3)


@fixture13
def r_v13_fence_again_advances(w: World):
    """The format: a fence committed already "changes nothing", and this one advances the home's
    revision."""
    _, two = restored(w)
    w.mark("reject", two.fence(2)[0])


@fixture13
def r_v13_in_service_of_another_lineage(w: World):
    """An inService of lineage 1 at a home of lineage 2."""
    _, two = restored(w)
    w.service(2)
    record = {"control": "inService", "lineage": 1}
    w.mark("reject", two.entry(2, "sessionControl", record)[0])


@fixture13
def r_v13_abandoned_oid_at_another_home(w: World):
    """§1.2 rule 5, §1.1.1 'Spent OIDs': home 3 records NotYetPublished naming home 2 for an OID of
    home 2's abandoned range."""
    _, b = backed_up(w)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.home(3)
    two.fence(2)
    serves(w, two)
    begins(w, two, 3)
    k, bind = send_to(oid_at(2, 900_000), "erin", NEW, "h-1")
    w.mark("reject", awaits(two, 3, 2, "h-1", k, bind, 10, 2))


@fixture13
def r_v13_stale_failure_at_the_old_lineages_position(w: World):
    """§2.3 'Across a restoration': a query that would store, read stale with a minimum position of
    lineage 1, is answered MutationRequiresRequest in lineage 2, where it is NoCachedValue."""
    _, two = in_service(w)
    seq = two.stale(2, 3, "x-1", {"lineage": 1, "timeline": TIMELINE, "revision": 2})
    w.events[seq - 1]["query"] = {**two.homes[2].count(), "selector": "sellOneFor:", "args": ["q"]}
    w.mark("reject", two.reply(3, "x-1", MRR))


@fixture13
def r_v13_stale_failure_of_an_inherited_state(w: World):
    """Finding 49: a stale read fails as sold out, as it does at no revision from the home's fence
    on; before it was replenished, in lineage 1, it did."""
    _, two = in_service(w)
    seq = two.stale(2, 3, "x-1")
    w.events[seq - 1]["query"] = {**two.homes[2].count(), "selector": "sellOneFor:", "args": ["q"]}
    answer = {"kind": "queryFailed", "reason": 1, "detail": SOLD_OUT}
    w.mark("reject", two.reply(3, "x-1", answer))


@fixture13
def r_v13_reservation_of_an_unlisted_home(w: World):
    """A reservation to a home that its group does not have."""
    _, two = in_service(w)
    w.mark("reject", two.reserve(9, "oids", [(3 << 20) + 1, 4 << 20]))


@fixture13
def r_v13_reply_to_nobody(w: World):
    """§1.4: a second reply on a connection whose one delivery is answered."""
    _, two = in_service(w)
    two.ask(2, 1, "x-1", "lookup", *buys(two, "bob", 6, "b-1"), "outcomeUnknown")
    w.mark("reject", two.reply(1, "x-1", {"kind": "outcomeUnknown"}))


@fixture13
def r_v13_entry_of_an_unlisted_group(w: World):
    """An entry of a group that the header does not list."""
    _, two = in_service(w)
    seq, _ = two.noop(2)
    w.events[seq - 1]["group"] = 7
    w.mark("reject", seq)


@fixture13
def r_v13_term_below_the_position(w: World):
    """The format: a restored group's entries stand "in terms not below the position's"."""
    one, _ = backed_up(w)
    one.new_term(2)
    w.events[-2]["lineage"] = 1
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2, term=1)
    w.mark("reject", two.fence(2)[0])


@fixture13
def r_v13_root_given_out_again(w: World):
    """§1.1.1 ("An OID MUST NOT be allocated twice across ... recovery lineages"): home 3 was created
    in lineage 1 after the backup, and begins anew in lineage 2 with the same root."""
    one, b = backed_up(w)
    root = one.home(3).root
    one.open(3)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.home(3).root = root
    two.fence(2)
    serves(w, two)
    two.fence(3, new=False)
    two.in_service(3)
    w.mark("reject", two.create(3)[0])


def registered_before_the_backup(w: World) -> tuple[Lineage, dict, dict]:
    """Lineage 1 sells a-1 and registers its item; the backup."""
    w.dispatch = "nonProduction"
    one = w.group(1, 1)
    h = one.home(2)
    one.open(2)
    stock_request(one, 2, "r-1", "replenish:", [5], ("committed", 5, []))
    h.stock = 5
    sells(one, 1, "alice", 5, "a-1")
    it = item13(one, A1)
    registered9(one, it)
    return one, one.backup(), it


@fixture13
def r_v13_restored_home_dispatches(w: World):
    """The format ("A home of a restored group dispatches nothing"): the restored home takes an item
    that it holds registered to dispatching, under the attempt that the journal authorized to lineage
    1's leader."""
    one, b, it = registered_before_the_backup(w)
    dispatching9(one, it, 1)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    w.mark("reject", obc(two, (it, "dispatching", 1)))


@fixture13
def r_v13_unresolved_beyond_the_position(w: World):
    """The same to unresolvedDelivery, from a state that the item had in lineage 1 after the backup
    alone."""
    one, b, it = registered_before_the_backup(w)
    dispatching9(one, it, 1)
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    w.mark("reject", obc(two, (it, "unresolvedDelivery", 1)))


@fixture13
def r_v13_unresolved_under_another_attempt(w: World):
    """The same of an item that the restored home holds dispatching under attempt 1."""
    one, _, it = registered_before_the_backup(w)
    dispatching9(one, it, 1)
    b = one.backup()
    w.fenced(1, FENCE, 2)
    two = w.restore(b, 2, 2)
    two.fence(2)
    w.mark("reject", obc(two, (it, "unresolvedDelivery", 2)))


@fixture13
def r_v13_registered_again_in_the_old_lineage(w: World):
    """§6.4.1 L1631 ("The home MUST NOT register the item again on its own"): lineage 1's leader
    registers an item again that the journal forgot and its home holds registered; that lineage 2
    holds the same item pending, from an earlier backup, does not excuse it."""
    one, b = backed_up(w, "nonProduction")
    it = item13(one, A1)
    w.fenced(1, FENCE, 2)
    w.restore(b, 2, 2).fence(2)
    registered9(one, it)
    journal(one, "forget", "forgotten", effectId=it["id"])
    w.mark("reject", register(one, it))


@fixture13
def r_v13_another_operation_specification(w: World):
    """The header: home 2 runs stock-1 in lineage 1 and shop-1 in lineage 2 (at no event)."""
    restored(w)

    def edit(header):
        header["groups"][1]["homes"][0]["operations"] = "shop-1"

    w.edit = edit
    w.mark("reject", 0)


# --- the reader


@fixture13
def m_v13_late_without_lineages(w: World):
    """The reader: `late` beside an answer without `lineages`."""
    _, two = in_service(w)
    k, b = buys(two, "alice", 5, "a-1")
    r = two.resp(2, k)
    del r["lineages"]
    w.mark("line", two.observed(2, 1, "x-1", k, b, 1, r) + 1)


@fixture13
def m_v13_read_without_late(w: World):
    """The reader: `lineages` beside a read without `late`, which is null there."""
    _, two = in_service(w)
    seq = two.read_count(2, 2, "x-1", 4)
    del w.events[seq - 1]["response"]["late"]
    w.mark("line", seq + 1)


@fixture13
def m_v13_invoke_without_lineage(w: World):
    """The reader: an invocation of version 13 that names no lineage."""
    one, _ = backed_up(w)
    seq = one.invoke(2, "alice", 1, "x-1", "lookup", *buys(one, "alice", 5, "a-1"))
    del w.events[seq - 1]["lineage"]
    w.mark("line", seq + 1)


@fixture13
def m_v13_from_the_same_lineage(w: World):
    """The reader: a group that began from one of its own lineage."""
    restored(w)

    def edit(header):
        header["groups"][1]["lineage"] = 1
        header["groups"][1]["homes"][0]["home"] = 9

    w.edit = edit
    w.mark("line", 1)


@fixture13
def m_v12_restored_header(w: World):
    """The reader: the header of version 13 in a history of version 12."""
    restored(w)
    w.edit = lambda header: header.update({"version": 12})
    w.mark("line", 1)


def m_v2_invocation_home(h: Hist):
    """The reader: a field of version 3, an invocation's home, in a version 2 history."""
    h.version = 2
    h.preamble()
    replenish(h, 1, 1)
    first = next(e for e in h.events if e["kind"] == "invoke")
    first["home"] = HOME
    h.mark("line", first["seq"] + 1)


def m_v2_publication_observation(h: Hist):
    """The reader: a record of version 3, an observation of publication (§2.3, TM5's slice 5e1),
    in a version 2 history."""
    h.version = 2
    h.preamble()
    replenish(h, 1, 1)
    seq, _ = h.entry("strictObservation", {"observation": "publication"})
    h.mark("line", seq + 1)


# The version 1 and 2 histories the reader refuses, each naming its line.
MALFORMED = {
    "m-v2-invocation-home.jsonl": m_v2_invocation_home,
    "m-v2-publication-observation.jsonl": m_v2_publication_observation,
}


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
    for name, fn in MALFORMED.items():
        h = Hist()
        fn(h)
        h.write(name)
        print(f"{name}: malformed at line {h.marks['line']}")
    for name, fn in FIXTURES3.items():
        g = Group()
        fn(g)
        g.write(name)
        if name.startswith("r-"):
            print(f"{name}: reject at seq {g.marks['reject']}")
        elif name.startswith("m-"):
            print(f"{name}: malformed at line {g.marks['line']}")
        else:
            print(f"{name}: accept")
    for name, fn in FIXTURES13.items():
        w = World()
        fn(w)
        w.write(name)
        if name.startswith("r-"):
            print(f"{name}: reject at seq {w.marks['reject']}")
        elif name.startswith("m-"):
            print(f"{name}: malformed at line {w.marks['line']}")
        else:
            print(f"{name}: accept")


if __name__ == "__main__":
    main()
