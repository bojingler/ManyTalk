# The checker of TESSERA's gate histories (Phase 0a)

A checker written apart from the implementation (TESSERA §7.1: "a checker written independently of
the implementation"; the branch's decision T27): the oracle of §7.2 and the executable model of
§7.8, in Rust, from the specification (`spec/TESSERA_foundation_specification.md`, edition 16's
`spec/TESSERA-A1-edition-16.md`, and for the status answers 8 and 9 the port's edition MT-1,
[edition.md](edition.md) §2, decision T40) and the history format
([history-format.md](history-format.md), versions 1 and 2) alone. Its authors read no line of the
Smalltalk. It lives in `crates/mt-conformance`:

| File | What |
|---|---|
| `tests/tessera_support/json.rs` | a JSON reader of its own (ADR-007: no JSON crate) |
| `tests/tessera_support/history.rs` | the format's JSON Lines, versions 1 and 2, into Rust values; malformed input, and what the history's version does not know, is an error naming its line |
| `tests/tessera_support/tce.rs` | edition 16's `TCE-1` (R1), R2's values and R6's `KEY`, `BIND` and `QUERY`, for receipts (R7), read observations (R8) and retirements |
| `tests/tessera_support/sha384.rs` | edition 16's `H` (R0), SHA-384, for the digests of keys, bindings and queries |
| `tests/tessera_support/oracle.rs` | the oracle of §7.2 for one home and `stock-1` |
| `tests/tessera_oracle.rs` | the oracle on the fixtures, and on a directory of gate histories |
| `tests/fixtures/tessera/` | one small history per case (`a-*` accepted, `r-*` rejected; `*-v2-*` for the checks version 2 adds), written by `generate.py`; `gate/` holds gate runs' histories as they were written |
| `tests/tessera_model.rs` | the executable model of §7.8 for 0a, on `stateright` |

Scope: Phase 0a — one home in one group of three voters (or one), the operation specification
`stock-1`, `maxBatch` a parameter (default 1); and from TM4, with version 2 of the format, the
home's retirement, session closure and compaction, its ledger of elapsed time and checkpoints, and
its further reservations (§1.5, §1.1.1).

## Running it on a directory of histories

```sh
TESSERA_HISTORIES=/path/to/histories cargo test -p mt-conformance --test tessera_oracle \
    histories_in_tessera_histories -- --nocapture
```

Every `*.jsonl` under the directory, recursively, is read and checked; each verdict is printed, and
the test fails naming every history rejected, with each finding: the check, the event (`seq`), and
why. With `TESSERA_HISTORIES` unset the test passes with a note. The fixtures and the model run
with `cargo test -p mt-conformance --test tessera_oracle` and `--test tessera_model`; the fixtures
are rewritten by `python3 -B crates/mt-conformance/tests/fixtures/tessera/generate.py`.

TM3's gate across processes (`crates/manytalk/tests/tessera_nodes.rs`) includes this module by
its path and checks the history its run wrote (`check_file`): the checker is the same code and
reads the same format, and the gate fails unless it accepts.

## What the oracle checks

Its input is the operation specification, the invocations with their keys, bindings and arguments,
and the committed log as the evidence §7.2 lets it use. It never takes a logged answer as an
expected result (L2131): every outcome, read, status and receipt is computed again from `stock-1`
over the log's order, and compared with what the log records and with what each caller received.

- **One serial history** (§0.1): the log's order, each entry advancing the home revision by one.
  Each authoritative response is placed where it can stand — the completion answers the deliveries
  of its key, a logged status observation a lookup or a retry, a read observation a strict read, a
  `NoOp` a query's failure (§2.3, §6.2) — at the earliest position after every response received,
  and every entry the harness saw committed, before its delivery was invoked. A key's completion
  must come after a delivery that could run it was invoked: a request presenting the binding that
  ran, not refused.
- **Exact outcomes** (L2131): each completion is `stock-1`'s at its position; a rejection publishes,
  changes and enqueues nothing (§1.4); each committed sale has exactly one instruction, in order,
  and the outbox nothing else; no key is applied twice (§0.2).
- **Exact receipts**: every receipt of a key is the same bytes (§1.4), and is canonical `TCE-1`
  holding R7's `RCPT`: the key's timeline, home, session and token (in version 2 its caller
  identity too), `H(TCE(BIND))` of the binding
  that ran (R6, encoded as edition 16's `BIND-06` writes a selector), the completion's revision,
  the outcome `stock-1` gives encoded by R2 and R7, and the completion's effect IDs in order.
- **Responses**: every `committed`, `rejected` and `read` carries what `stock-1` gives;
  `Committed` or `Rejected` answer the binding that ran, `RequestIdConflict` another (§1.4).
- **The status order of §1.4**, over authoritative responses and by the positions found, not by
  the order replies arrived: each response reports the status standing at its position, computed
  from the log by the rules of the outcome decision in their order (1 `SessionRetired` once the
  session is compacted, 2 `RetiredRequest` once the key is retired, 3 the completion, 4
  `ClosedSession` once the session is closed and the key has no completion). `Unrecorded` answers
  only a status lookup and names a logged observation of the key. `RetiredRequest` stands only at
  an observation after the key's completion and its retirement, and its disposition is the
  completion's outcome; `ClosedSession` only after a close of the key's session, for a key with no
  completion; `SessionRetired` only after a compaction of the session, and a disposition it carries
  is the compaction's, and none once given is followed by one (§1.5). A logged status observation's
  answer is the status at its own revision: R8's code, edition 16's 4 or the port's edition's 8 or
  9 for `RetiredRequest`, and 5 or the disposition's 6 or 7 for `SessionRetired`.
- **Retirement** (version 2; §1.5 'Retirement'): each key a retirement names meets the four
  conditions. (1) Its completion is committed before the retirement: a key named by its digest
  alone is the key completed before it whose `H(TCE(KEY))` that is, and a key given is one whose
  digest the retirement carries (R0, R6); a key retired twice no longer has its completion. (2) A
  verified inclusion in a qualifying manifest holds the completion: an `inclusion` before the
  retirement whose `cut` is at or above the completion's index. (3) `T_retire` (`retireMicros`)
  has elapsed since that inclusion by the ledger: the credited time since the inclusion's tick,
  the anchor (§1.5 'Anchors'), divided by the rate bound 1.01, is at least `T_retire`. (4) The
  retirement is the transition that names it. The disposition recorded is the completion's outcome
  (§1.4: `WasCommitted` or `WasRejected`), and a retired key never completes again (§1.5: "A retired
  key is never executed as new").
- **Compaction** (version 2; §1.5 'Compacting a closed session'): (1) the session is closed before;
  (2) every completion under it is retired; (4) `T_retire` has elapsed, by the ledger, since the
  verified inclusion of the close that first closed it. Its disposition is `HadAdmissions` exactly
  when a key of the session completed at the home (§1.5 'The disposition of a compacted session').
  No key is admitted under a closed session (§1.5 'Closing a session'). Condition 3 concerns merges,
  which the profile disables, and condition 5 a restored home, which the format does not have.
- **The ledger of elapsed time** (version 2; §1.5 'Ticks', 'Credited time'): every tick, a `tick`
  or the tick an `inclusion` carries, has a committed position below its own index (its leader
  takes the position as it proposes the tick); within one term the readings do not decrease (one
  leader's timer, which cannot be set or stepped, Appendix A) and neither do the committed
  positions (what a leader knows committed does not shrink). A tick that follows a tick of its own
  term in the log credits the difference of their readings; the first tick of a term credits
  nothing, and nothing is credited between terms; no reading of one leader is compared with
  another's.
- **Checkpoints** (version 2; §1.5 'Inclusion lag', Appendix A 'Checkpoints'): an `inclusion` names
  a cut below its own index whose cut entry, at `cut` + 1, precedes it, and voters that make the
  manifest qualify: at least two distinct voters (one in a one-voter group), no more than the
  group has. The leader records an inclusion only once the manifest qualifies.
- **Reservations** (version 2; §1.1.1 'Reservations are monotone', 'Allocation by term'): the
  ranges of each kind are numbered 2, 3, … in order after the header's first; a held number named
  again names the same range (a reservation is never withdrawn, shrunk, moved or given out again);
  a new range is disjoint from every earlier one; every allocation block's serials and effect IDs
  lie inside the reservations held when it commits.
- **The header** (version 2; Appendix A): `T_retire` is no less than 60 seconds, and the inclusion
  lag bound no more than 1 hour.
- **Non-authoritative responses** stand outside the order (L2133) and are checked against rules 5
  and 6 of §1.4: a delivery answered `notAdmitted`, `bindingNotRetained`, `malformed`,
  `unauthorized` or `redirect` (§2.3: a follower redirects, and the delivery proposed nothing)
  never runs its key, so a key every one of whose deliveries was refused must not be
  found recorded (L2148); a refusal never names a reason that §1.4 requires recorded; work that
  allocates nothing is never refused with `AllocationExhausted` (L2468). A sender that reused an
  attempt ID is reported as the sender's fault, in a note, and not against the home (L2148).
- **Spent, from the revision** (§1.1.1, L2149): an OID is spent at a position when the committed
  prefix through it published it, or holds it in an allocation block of a term earlier than the
  term of the entry at the position. `NotYetPublished` for an OID spent or published there, and
  `ObjectGone` for one not spent, are rejected. Nothing of a leader's allocation is used: two runs
  with one committed prefix get the same answers.
- **Allocation by term** (§1.1.1): each block is committed in its own term, above every earlier
  one; every effect ID and every OID a completion publishes comes from a block of the entry's term
  committed before it, and none twice.
- **The log's own order**: one home, revisions consecutive, terms not decreasing, indices not
  decreasing, the members of one entry (a batch) no more than `maxBatch` (§1.2), the keys of one
  retirement no more than 256 (Appendix A: up to 256 records per control entry).

The fixtures cover L2135, L2136, L2137, L2138–L2146, L2148 and L2149, §7.2's requirements
L2153–L2157, and these broken variants of L2450–L2477: a read evaluated too early, validation before
the inherited prefix, a transient refusal recorded, a read answered from no logged observation (0a's
form of stale evidence), `ClosedSession` while the session is open, a status lookup that executes,
a regressing status, the completion read again after the observation, a high-water mark of
allocation and a new leader with no block of its own, a reply on another delivery's connection, an
answer from an observation evaluated before the delivery, and the refusal of work that allocates
nothing. The fixtures that retire, close or compact are written in version 2, as §1.5 allows them.

For version 2 they cover a retirement whose `T_retire` is credited across a change of leader, with
answers 8 and 9 and a retired key answered `RetiredRequest` under another binding; further
reservations with a repeat; and these seeded defects: `RetiredRequest` from an observation before
the retirement, `RetiredRequest` and a retirement with the other disposition, a retired key that
completes again, a retirement with no inclusion before it, one before `T_retire` is credited (the
time between terms not counted), one of a digest no completed key has, a compaction before
`T_retire`, a tick whose committed position is its own index, a timer run back, an inclusion of no
cut entry and one on one voter, a block outside every reservation, a reservation number out of
order and one given again with another range, and a `T_retire` below 60 seconds; and the reader's
refusals of what a history's version does not know. `gate/tm4-retirement.jsonl` is the gate run
across processes in which a key retires (TM4's slice 4g), accepted.

## What the model checks

[tessera_model.rs](../../crates/mt-conformance/tests/tessera_model.rs) states it in its own words:
invocation, refusal, proposal, commit, application, reply and retry as separate events; an abstract
Raft with inherited and excluded proposals and readiness; serialized admission; coalescing by key;
allocation blocks of a term with a deposed leader still allocating, exhaustion and extension; every
durable status with non-authoritative answers at arbitrary points; `maxBatch`. It checks, in every
reachable state, authority (no committed entry lost), no duplicate application, exact outcomes and
outbox, exact responses, the status order, real time, reads and allocation; and progress (§2.5, row
1) over the reachable graph under the published fairness assumption. Each seeded defect yields a
counterexample naming the property it breaks, and a seeded progress defect (members received after
an entry's evaluation left waiting, L2886) is found by the progress check alone.

## Assumptions

- **Trusted dependencies** (§6.3, §7.8): the identity authority never issues an ID twice and never
  withdraws, moves or gives out again a reservation (the log's reservations are checked against
  that, not the authority); the directory names one group for the home and a delivery reaches the
  leader of the latest term; a voter's storage keeps what it acknowledged; every message is
  attributed to its true sender (§6.5, assumed and not modelled); every timer keeps the rate bound
  (§1.5 'What is trusted'), and an inclusion's holders did verify their copies. The journal plays
  no part in the checks.
- **Fairness** (the model, §7.8): after the last fault, every enabled step of the leader, the
  delivery of every message and reply, a caller's retry of an undecided key, and the identity
  authority's extension of a spent reservation while it is available are weakly fair. Elections,
  lost replies, retries while a delivery is outstanding, lookups, a deposed leader's allocations
  and the control entries are bounded and never assumed. No premise says that a key is eventually
  admitted; a key is owed a decision only while its dependencies hold, and the model asserts it.
- **Conclusions are checked, never premised**: the oracle finds the serial history and does not
  assume one; the model's progress is a search for fair components, not a premise of admission.
- **The format's evidence**: the entries are the complete committed log of the home through every
  revision a reply names, written once known committed, so the harness's `seq` of an entry is after
  its commit; in version 2, the whole log from its first entry, so that every completion, tick and
  inclusion before a retirement or a compaction is in it. The `seq` order is real time (the format:
  "a total order of observation").
- **Readings the format leaves open**, decided from the specification:
  - An OID's serial, against a block's `serials`, is its low 64 bits big-endian; an effect ID is the
    hex of 16 bytes (or a number, its serial).
  - A status observation's `answer` is R8's `OBS` code (0–7; in version 2 also 8 and 9), or a name
    (`"committed"`), or `{"kind": "sessionRetired" | "retiredRequest", "disposition": …}`.
  - The rate bound is Appendix A's 1.01: the header does not carry it.
  - A manifest qualifies on verified copies on at least two voters (Appendix A 'Checkpoints'); in a
    one-voter group, which the default profile does not have, on its one voter.
  - The numbering of reservations, the cut at `cut` + 1, and the `KEY`'s bytes (`caller` and a
    String `token` as UTF-8) are the format's; the caller identity in a receipt is checked against
    them in version 2, for its form only in version 1.
  - A read observation's `query` is the query, or the hex of `H(TCE(QUERY))` (R8's subject), and
    its `result` a value or `{"kind": "committed", "result": …}`; a committed reply, and a committed
    outcome in an entry, may leave out the instructions, which are the entry's `effects`.
  - An installation's `published` may name its root again.
  - `queryFailed`'s `reason` is R7's number or its name.
  - A block request (`"<block>"`) is a sale whose order is its last argument.
  - The position that `NotYetPublished` or `ObjectGone` names for the home's own OID is its state
    at the serialization point: the revision before the entry, or the entry's own.
  - In a receipt, the key's token is the UTF-8 of a String token; the caller identity and the
    manifest identity are checked for their form only.
  - A failing query is confirmed by a `NoOp` at `maxBatch = 1`; with batches, by any entry.

## Not yet checked

- **The disposition period** (§1.5 'For how long'): a compaction's record is kept at least the
  period after the compaction commits, measured from the first tick whose committed position covers
  it, unless the disposition bound forces an earlier drop. The header carries neither the period nor
  the bound, so `sessionRetired` with no disposition is accepted at any time after the compaction.
  A header field for the period (and the bound) would let the checker require the disposition until
  the period has passed by the ledger.
- **Range closes, certified coverage and retired ranges** (§1.5 'Monotonic IDs, retired ranges, and
  horizons'): the format's `sessionControl` closes and compacts one session; a `SessionClose` of
  `[lo, hi]`, coverage, retired ranges, horizons and their records of dispositions do not appear.
- **The evidence for a close** (a session record, a verified statement of issuance or the
  authority's certification, §1.5 'Evidence for closing a session at a home') and that the leader
  resolved its inherited proposals before closing are not in the format.
- **The inclusion lag** (§1.5 'The lag and its bound'): a commit's time is not on the leader's
  timer, so the lag is not measured; that a home leaves no committed transition waiting longer than
  the bound is §7.3's, as is what a home needs for inclusion.
- **The ledger's sampling** (§1.5 'Ticks'): a tick when waiting begins, at doubling offsets and then
  once in each tick interval, and one for each event a delay runs from, are progress obligations;
  the header does not carry the tick interval, and the checker checks only what a tick in the log
  may credit.
- `FencedIncomplete` (L2147) needs restoration, a separate gate (§7.1), and abandoned allocation
  incarnations, which spend a range, do not appear in the format.
- Bindings with declared dependencies, other homes, staging, observations of publication and
  queries across homes are Phase 0b's; certified coverage, retired ranges and the outbox lifecycle
  0c's. Stale reads and log-free reads are not in the format.
- The oracle trusts the log for which keys ran where no response shows it; a key that ran without
  any observable effect is not otherwise visible. It does not check the manifest identity inside a
  receipt.
- A completion answers only the deliveries received before its evaluation (§6.2); the format
  names neither when an entry was evaluated nor which node proposed it, so a retry answered by the
  completion after a change of leader, with no logged observation, is caught only where real time
  forbids it (a response to the key received before the retry was invoked). Entries that named
  the node that proposed them would let the oracle require a delivery answered by a completion to
  have been handed to that node.
- An answer from an observation evaluated before its delivery arrived is caught only where
  something observable completed between them; with serialized admission in one home that cannot
  happen, so the model does not seed it.
- The model's Raft drops a deposed leader's unreplicated entries at its deposition, so it does not
  show an excluded entry resurrected by a later leader that held it. It runs retirement, closure
  and compaction as control entries, without checkpoints, the ledger or the conditions of §1.5 that
  rest on them; the oracle checks those on histories alone.
