# The history format of TESSERA's gate runs (version 2)

The image's gate runs (milestone TM2 onward) write what happened in each run as a **history**, and
a checker written apart from the implementation reads it (TESSERA §7.1: "a checker written
independently of the implementation"; §7.2's oracle; §7.8's model; the branch's decision T27).
This file is the only interface between the two: the checker is written from the specification
and this format, never from the Smalltalk.

## Versions

The header's `version` names the version a history is written in. The checker reads versions 1
and 2, and refuses in a history what its version does not know. A version 1 history keeps its
meaning: nothing below changes a record, a response or a field of version 1.

**What version 2 changes from version 1** (milestone TM4: retirement, session closure and
compaction, the ledger of elapsed time, checkpoints, further reservations; TESSERA §1.5, §1.1.1):

- **The header**: `"version": 2`; `profile` gains `oids` and `effectIds`, the home's first
  reservations, and `retireMicros` and `inclusionLagMicros`, the intervals the run used.
- **The responses** `closedSession`, `retiredRequest` and `sessionRetired` are part of the format.
  The version 1 reader already read them, as `checker.md` proposed; they mean the same in both.
- **The entries** `retirement`, `sessionControl`, `tick`, `checkpointControl` and
  `rangeReservation` are new. The version 1 reader's proposals for some of them (the types
  `retirement` with one `key`, `sessionClose` and `sessionCompact`) were never part of the format
  and are not read: an entry's `type` is the log entry's type.
- **A status observation's answer** may also be 8 or 9, `RetiredRequest` with its disposition
  (below).
- **The log is whole**: the entries are the home's committed log from its first entry, none left
  out, including those a compaction of the log dropped during the run.
- **A key's caller and token** are fixed as the bytes of the `KEY` record (below), because a
  retirement names a key by the digest of that record.

## The file

JSON Lines (UTF-8), one JSON object per line. The first line is the **header**; every later line
is an **event**. Events appear in the order the harness observed them, which is a total order of
observation and not a clock: `seq` numbers them from 1, increasing by one. An event other than an
entry also carries `time`, the simulated time it happened at, for the reader; the order is `seq`'s.

```json
{"format": "tessera-history", "version": 2, "operations": "stock-1", "timeline": 1, "home": 2,
 "initial": {"count": 0}, "voters": 3, "maxBatch": 1,
 "profile": {"blockSerials": 16384, "blockEffects": 256, "reserveSerials": 10000,
             "reserveEffects": 16, "oids": [1, 1048576], "effectIds": [1, 65536],
             "retireMicros": 60000000, "inclusionLagMicros": 12800000}}
```

- `operations` names the operation specification below; `initial` its starting state.
- `voters` is the group's size (1 in a one-replica run); `maxBatch` the batch bound (§7.1).
- `profile` gives the allocation values in force; a gate run may shrink them (Appendix A).
- Version 2: `oids` and `effectIds` are the first ranges the identity authority reserved to the
  home, the configuration's, as `[low, high]` by serial (below), `low` ≤ `high`. They are the
  home's reservations number 1; `rangeReservation` entries add the others (§1.1.1).
- Version 2: `retireMicros` is `T_retire` and `inclusionLagMicros` the inclusion lag bound, in
  microseconds, as the run used them (Appendix A: a gate run may scale `T_retire` to no less than
  60 seconds and may shorten the bound, and reports both). The timer's rate bound is Appendix A's,
  1.01.

## Values

A ManyTalk value is written as: an Integer as a JSON number (one beyond ±2^53 as
`{"int": "<decimal>"}`); a String as a JSON string; a Symbol as `{"sym": "<name>"}`; a ByteArray
as `{"hex": "<lowercase hex>"}`; an Array as a JSON array; `nil`, `true`, `false` as JSON
`null`, `true`, `false`. An OID is the hex of its 16 bytes, its serial (the
number §1.1.1's blocks and ranges count) the low 64 bits of those 128; a live reference is
`{"ref": "<oid hex>", "timeline": 1}`.

A request key is `{"caller", "session", "token"}`; the timeline and the home are the header's. In
version 2 it stands for edition 16's `KEY = [10, timelineId, homeId, callerIdentity, sessionId,
token]` (R6) with `callerIdentity` the UTF-8 bytes of `caller`, and `token` the UTF-8 bytes of a
String token or the bytes of a ByteArray one. Its **digest** is `H(TCE(KEY))` (R0), 48 bytes,
written as hex. A receipt's `KEY` holds the same bytes.

## Events

**`invoke`**: a caller hands a delivery to the group.

```json
{"seq": 7, "kind": "invoke", "caller": "alice", "connection": 3, "attempt": "a-7",
 "op": "request", "key": {"caller": "alice", "session": 5, "token": "order-a"},
 "binding": {"receiver": "<oid hex>", "selector": "sellOneFor:", "args": ["order-a"]}}
```

- `node` is the replica the delivery was handed to.
- `op` is `request` (a keyed request), `lookup` (a status lookup of `key` presenting `binding`),
  `query` (a strict query, with `query` in place of `key` and `binding`: `{"receiver", "selector",
  "args"}`) or `readStale` (a stale read, §2.3: `query` as a strict query's, and `minimum`, the
  minimum position `{"lineage", "timeline", "revision"}` or `null`).
- `attempt` is the delivery's attempt ID (§1.4: fresh per delivery). `connection` is the channel
  the reply comes back on.
- A block request names its operation as `"selector": "<block>"` and `"block": "<the code
  identity's hex>"`.

**`reply`**: a reply the caller received. A reply the network dropped is not a `reply`; see
`dropped`.

```json
{"seq": 12, "kind": "reply", "connection": 3, "attempt": "a-7",
 "response": {"kind": "committed", "result": 0, "revision": 4,
              "receipt": {"hex": "..."}, "effects": [[{"sym": "shipOrder"}, "order-a"]]}}
```

`response.kind` is one of the following:
- `committed` and `rejected`: with `revision`, `receipt` (the canonical bytes of the RCPT,
  edition 16 R7), and either `result` or `reason` (R7's number, 1 to 11) and `detail`. The
  instructions a committed request enqueued are its entry's `effects`; the receipt names their
  effect IDs.
- `requestIdConflict`.
- `unrecorded`: with `revision`.
- `outcomeUnknown`.
- `redirect`: with `leader`, the voter the replica last heard of as leader, or `null` (§2.3: a
  follower redirects; the delivery proposed nothing).
- `notAdmitted`: with `reason` (a string, e.g. `"QueueFull"`, `"LimitExceeded(transitionBytes)"`,
  `"AllocationExhausted"`).
- `bindingNotRetained`, `malformed`, `unauthorized`.
- `closedSession` (§1.4 rule 4): the key's session is closed at the home and the key has no
  completion.
- `retiredRequest` (§1.4 rule 2): with `disposition`, `"wasCommitted"` or `"wasRejected"`, the
  outcome of the key's completion, which a retirement has discarded. A retired key answers so
  whatever binding a delivery presents (rule 2 comes before rule 3).
- `sessionRetired` (§1.4 rule 1): with `disposition`, `"noAdmissions"`, `"hadAdmissions"` or
  `null`, the session's disposition from the record of the compaction that retired it, or none
  once that record is dropped (§1.5).
- For a query: `read` (with `result` and `revision`), `queryFailed` (with `reason` and `detail`),
  `unavailable` and `mutationRequiresRequest`.
- For a stale read: `stale` (with `result`, and the state it was read at: `revision`, `timeline`,
  `lineage`; §2.3: the query's result at that revision of the serial history, never an entry not
  committed or two revisions mixed), `noCachedValue` (the replica has not reached the minimum
  position, or it names another lineage or timeline), and a query's other answers. A stale read
  proposes no entry.

**`dropped`**: the harness dropped a reply (or a delivery) on its way, so the caller saw nothing.
`{"seq", "kind": "dropped", "connection", "attempt", "what": "reply" | "delivery"}`. It is there
for the reader; the checker must not need it.

**`fault`**: a fault the harness injected, for the reader.
`{"seq", "kind": "fault", "what": "crash" | "restart" | "partition" | "heal" | "crashPoint" |
"corrupt" | "rebuild" | "diverge", "node": 1, "detail": "..."}`: `corrupt` is storage handing back
other bytes for an acknowledged entry (§2.1), `rebuild` a stopped voter rebuilt from its peers,
`diverge` a replica's applied version of an object made to differ, which the next transition that
changes it finds (§2.1). A checker must
not rely on these either.

**`entry`**: an entry of the group's committed log, in log order, written once it is known to be
committed. The log is evidence where §7.2 says the oracle decides from the committed prefix (an
OID spent at a revision, §1.1.1, L2149; the revision a status names), for checking the stock and
the outbox, and in version 2 for the conditions of a retirement and a compaction (§1.5). It is
never a source of expected answers (§7.2, L2131). In version 2 the entries are the home's whole
committed log from its first entry: a harness whose nodes compact their log during the run
fetches the entries during the run as well as at its end, merging them by index, so that the
compaction loses none.

```json
{"seq": 30, "kind": "entry", "index": 5, "term": 2, "home": 2, "type": "allocationBlock",
 "revision": 5, "record": {"term": 2, "serials": [16385, 32768], "effects": [257, 512]}}
```

`record` by `type`, in both versions:
- `allocationBlock`: `term`, `serials`, `effects` (each `[low, high]`, empty when low > high).
- `installation`: `root` (oid) and `published` (the OIDs, the root among them).
- `mutationCompletion`: `key`, `binding`, `outcome` (`{"kind": "committed", "result"}` or
  `{"kind": "rejected", "reason", "detail"}`; a committed request's instructions are the record's
  `effects`), `published` (OIDs of objects published),
  `changed` (OIDs of published objects changed), `effects` (`[{"ordinal", "effectId",
  "instruction"}]`).
- `strictObservation`: `{"observation": "status", "key", "answer"}` or `{"observation": "read",
  "query", "result"}`. A status `answer` is R8's answer code: 0 Unrecorded, 1 Committed, 2
  Rejected, 3 ClosedSession, 4 RetiredRequest, 5 SessionRetired, 6 SessionRetiredNoAdmissions, 7
  SessionRetiredHadAdmissions; in version 2 also the port's edition MT-1's 8
  RetiredRequestWasCommitted and 9 RetiredRequestWasRejected (`edition.md` §2, decision T40:
  edition 16's 4 carries no disposition). A read's `query` is the hex of `H(TCE(QUERY))`, R8's
  subject, and its `result` an outcome as a completion's is.
- `noOp`: `{}`.

`record` by `type`, in version 2 only:
- `retirement` (RET, §1.5 'Retirement'): `{"keys": [{"keyDigest", "key", "disposition"}, ...]}`,
  every key the retirement names, at least one: `keyDigest` the hex of the key's digest, which the
  retirement carries; `key` the key itself, where the history's log holds the key's completion (it
  may be absent, and a reader finds the key by computing the digest of each key completed before);
  and `disposition`, `"wasCommitted"` or `"wasRejected"`, the outcome of the key's completion.
- `sessionControl`: `{"control": "close", "session": n}` (SCL, §1.5 'Closing a session'), or
  `{"control": "compact", "session": n, "disposition": "noAdmissions" | "hadAdmissions"}` (SRT,
  'Compacting a closed session'), the disposition the compaction records.
- `tick` (TCK, §1.5 'Ticks'): `{"committed": n, "reading": µs}`, the highest log index its
  leader knew to be committed as it proposed the tick, then its timer's reading in microseconds.
- `checkpointControl`: `{"control": "cut"}` (CPT), a checkpoint's cut: the checkpoint holds the log
  through the index before this entry's. Or `{"control": "inclusion", "cut": n, "holders": [node,
  ...], "committed": n, "reading": µs}` (INC, §1.5 'Inclusion lag'): the verified inclusion of the
  checkpoint whose cut is at `cut`, the last index it holds (its cut entry is at `cut` + 1), on the
  voters `holders` that hold a verified copy; it carries a tick, `committed` and `reading` as a
  `tick`'s, which is the anchor of the delays that run from the inclusion.
- `rangeReservation` (RSV, §1.1.1): `{"kind": "oids" | "effectIds", "number": n, "range": [low,
  high]}`, a further range the identity authority reserved to the home, by serial, `low` ≤ `high`.
  The ranges of a kind are numbered 2, 3, … in order, the header's being 1; an entry that names a
  number already held again names the same range, and changes nothing.

`revision` is the home revision the entry advanced the home to: every entry of the home advances
it by one.

## The operation specification `stock-1`

This is TESSERA §1.2's example, as `Tessera-Examples` runs it.
- **State:** `count`, a non-negative Integer, and the outbox, an ordered list of instructions.
- **`replenish: n`:** `count := count + n`; the result is `count`.
- **`sellOneFor: orderId`** (and the block form `reserveFrom:…`, which a `block` names): if
  `count < 1`, an application failure, recorded as rejected with reason 1 and detail
  `[{"sym": "signal"}, {"sym": "TesseraSoldOut"}, "sold out"]`. Otherwise `count := count - 1`, the
  instruction `[{"sym": "shipOrder"}, orderId]` goes to the outbox in the same transition, and the
  result is `count`.
- **`sellOneThenChangeMindFor: orderId`:** an application failure with detail `[{"sym":
  "signal"}, {"sym": "Error"}, "the buyer changed their mind"]`; nothing changes.
- **Query `count`:** answers `count`.

A key runs at most once (§1.4). A retry of a key presenting its binding gets the key's recorded
response, receipt byte for byte; one presenting another binding gets `requestIdConflict`. Once
the key is retired, every delivery of it gets `retiredRequest` (§1.4 rule 2), and it never runs
again (§1.5).

## How the histories are made

`python3 tessera/tools/export_histories.py`, from the repository's root, builds the project's
image, runs its simulated scenarios (`TesseraGroupTest exportHistories`), and writes each history
to `tessera/build/histories/<scenario>.jsonl` (or the directory `--out` names), for the checker's
`TESSERA_HISTORIES`: `TESSERA_HISTORIES=$PWD/tessera/build/histories cargo test -p mt-conformance
--test tessera_oracle -- --nocapture` checks each one ([checker.md](checker.md)).

TM3's gate across processes (`crates/manytalk/tests/tessera_nodes.rs`) writes its own: its caller,
`TesseraNodeCaller` in a process of its own, records an `invoke` for each delivery once its
connection is made and a `reply` for each response; a delivery that found no node listening
reached nothing and is not recorded. A delivery it sends without reading the answer, the gate's
lost reply, is an `invoke` followed by a `dropped` (`reply`). It records a `fault` (`crash`) once
it sees a killed node gone, and a `fault` (`restart`) once a restarted node answers again. At
the end it asks a node for the group's committed log (the wire's
`entries`) and writes the history between a line `>>> tessera-history <name>` and a line
`<<< tessera-history`, the entries after its events. `time` is then milliseconds since the
caller started, on its monotonic clock. Version 2 asks for the log whole: where the nodes compact
their log during the run, the caller must fetch it during the run as well, merging by index. The
test hands the history to the checker and fails unless it is accepted.
