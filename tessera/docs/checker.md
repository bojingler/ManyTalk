# The checker of TESSERA's gate histories (Phase 0a, Phase 0b's staging and Phase 0c)

A checker written apart from the implementation (TESSERA §7.1: "a checker written independently of
the implementation"; TESSERA's decision T27): the oracle of §7.2 and the executable model of
§7.8, in Rust, from the specification (`spec/TESSERA_foundation_specification.md`, edition 18's
`spec/TESSERA-A1-edition-18.md`, and for the status answers 8 and 9 the port's edition MT-1,
[edition.md](edition.md) §2, decision T40) and the history format
([history-format.md](history-format.md), versions 1 to 13) alone. Its authors read no line of the
Smalltalk. It lives in `crates/mt-conformance`:

| File | What |
|---|---|
| `tests/tessera_support/json.rs` | a JSON reader of its own (ADR-007: no JSON crate) |
| `tests/tessera_support/history.rs` | the format's JSON Lines, versions 1 to 13, into Rust values; malformed input, and what the history's version does not know, is an error naming its line |
| `tests/tessera_support/tce.rs` | edition 18's `TCE-1` (R1), R2's values and R6's `KEY`, `BIND` and `QUERY` with their declared dependencies, for receipts (R7), read observations (R8) and retirements |
| `tests/tessera_support/sha384.rs` | edition 18's `H` (R0), SHA-384, for the digests of keys, bindings and queries |
| `tests/tessera_support/oracle.rs` | the oracle of §7.2 for one home and `stock-1` or `shop-1`, in version 3 for each home of the group and the log that binds them, in version 4 for each group's log, in version 5 each completion's dependency set, in version 6 the identity authority's reservations as events, in version 7 the closure of a certified range of sessions, in version 8 the compaction of a run of sessions to a retired range with its record of dispositions, in version 9 the refusal `OutboxBacklogExceeded` and `stock-1`'s `replenish:reorderingBelow:`, in version 10 `stock-1`'s `sellOneFor:andOneFor:`, and in version 12 the price list's `c + 1` objects |
| `tests/tessera_support/oracle/outbox.rs` | version 9's outbox lifecycle against the test journal and the test recipient, over the whole history (§6.4.1, §6.4.2, §6.4.5), the associations of keys that own several items (version 10; L1607 to L1609), a journal that does not know an item (version 11; L1627, L1631), and a call to the recipient by the attempt it was sent under and the time it was sent (version 12; L1613, L1631, L1649, L1651) |
| `tests/tessera_support/oracle/lineages.rs` | version 13: a history of several recovery lineages, each judged with what its groups inherited, what a restored home may say of an earlier one's keys, the proofs, what stands beside an answer, and the identity authority's steps (§6.4.3, §6.4.4, §1.4, §2.3) |
| `tests/tessera_support/oracle/shop2.rs` | `shop-2`: the shelves each home's log publishes, in every group, and what a turn or a query that reaches them gives (§1.1.3, §1.1.4, §1.2), with version 6's `republish:` and version 12's requests `countOf:`, `enqueueMany:` and `keepItems:` |
| `tests/tessera_oracle.rs` | the oracle on the fixtures, and on a directory of gate histories |
| `tests/fixtures/tessera/` | one small history per case (`a-*` accepted, `r-*` rejected, `m-*` refused by the reader; `*-v2-*` for the checks version 2 adds, `*-v3-*` for version 3's, `*-v4-*` for version 4's and `shop-2`, `*-v5-*` for version 5's, `*-v6-*` for version 6's, `*-v7-*` for version 7's, `*-v8-*` for version 8's, `*-v9-*` for version 9's, `*-v10-*` for version 10's, `*-v11-*` for version 11's, `*-v12-*` for version 12's, `*-v13-*` for version 13's, `*-shop-1*` for `shop-1`, `*-stale-*` for stale reads), written by `generate.py`; `gate/` holds gate runs' histories as they were written |
| `tests/tessera_model.rs` | the executable model of §7.8 for 0a, on `stateright` |
| `tests/tessera_staging_model.rs` | the executable model of §7.8's staging progress (L2821–L2842) and its staging faults, on `stateright` (TM5) |
| `tests/tessera_query_model.rs` | the executable model of §7.8's queries with declared dependencies and the joined query after a publication (L2839, L2840) and their faults, on `stateright` (TM5) |
| `tests/tessera_reclaim_model.rs` | the executable model of §7.8's session reclamation (L2805, L2846, L2848, L2850) and its faults, on `stateright` (TM6) |
| `tests/tessera_outbox_model.rs` | the executable model of §7.8's outbox items (L2810, L2815, L2819, L2873) against the test journal and recipient, and their faults, on `stateright` (TM6) |
| `tests/tessera_trust_model.rs` | the executable model of machine trust (§6.5.3, §6.5.4): the floor, enrollment, key rotation and the ending of channels, and its faults, on `stateright` (TM7) |
| `tests/tessera_verdict_model.rs` | what the voters of a fenced lineage show of its log (§6.4.4), as a pure function, and the executable model that judges it in every state after the fence, with its faults, on `stateright` (TM9) |
| `tests/fixtures/tessera/verdicts.txt` | evidence and verdicts, a case a line, for every implementation of those rules: the image's tests hold the same lines (`TesseraVerdictCasesTest`) |

Scope: Phase 0a — one home in one group of three voters (or one), the operation specifications
`stock-1` and `shop-1`, `maxBatch` a parameter (default 1); stale reads (§2.3); and from TM4, with
version 2 of the format, the home's retirement, session closure (with the invocation `close`) and
compaction, its ledger of elapsed time and checkpoints, and its further reservations (§1.5,
§1.1.1); and from TM5, with version 3, several homes in one group (§1.1.2), each checked over its
own history, with bindings and queries that carry declared dependencies (below, 'Several homes'),
from slice 5e1 observations of publication (§2.3), and from slice 5e2 the rejections
`NotYetPublished` and `ObjectGone` at one home that name another home and rest on its observation
of publication (§1.2 rule 5); and from slice 5j, with version 4, several groups (the format's
'Several groups'), each group's log checked as version 3's is, and the operation specification
`shop-2` (from version 2, a home alone in its group running it), whose turns and queries read,
test and store into objects of other homes, declared or not (§1.1.3, §1.1.4, §1.2 rules 2, 5 and
7; below, '`shop-2` and several groups'); from the port's slice 5q, with version 5, each
completion's dependency set (TESSERA v1.6 §1.3 L582, §2.1 L923; below, 'The dependency set'); and
from slice tessera-checker-gaps, with version 6, the identity authority's further reservations as
events, by which an OID resolves to its home whether or not that home's log holds its range
(§1.1.1, §1.1.2, §1.2 rule 5), and `shop-2`'s `republish:` (§1.1.3; below, 'Reservations and
`republish:`'); from TM6's slice 6c, with version 7, the closure of a certified range of
sessions (§1.5; below, 'Range closures'); from TM6's slice 6d, with version 8, the compaction of
a run of sessions to a retired range, with its record of dispositions (§1.5; below, 'Retired
ranges'); from TM6's slice 6h, with version 9, the outbox lifecycle against the test journal
and the test recipient of NonProduction mode, and the refusal `OutboxBacklogExceeded` (§6.4.1,
§6.4.2, §6.4.5, §2.4; below, 'The outbox lifecycle'); and from TM6's slice 6j, with version 10,
`stock-1`'s two sales in one request, whose key owns two items through the lifecycle (§6.4.1 L1607
to L1609, §7.6 L2674 and L2675; below, 'Two effects in one request'); and from TM6's slice 6m, with
version 11, a journal that does not know an item, which its home takes to `UnresolvedDelivery`
(TESSERA v1.6's third draft, §6.4.1 L1627 to L1631; below, 'A journal that does not know an
item'); and from TM6's slice 6o, with version 12, the attempt each call to the recipient was sent
under and when (§6.4.2 L1649), and three more requests of `shop-2`, one with up to sixteen effects
(Appendix A L3336; below, 'The attempt a call was sent under'); and from TM9, with version 13, a
group restored from a backup in a new recovery lineage while the old one may still run (§6.4.3,
§6.4.4, §2.3; below, 'Several lineages').
A history whose `operations` names another specification, or a home of one, is refused as
unsupported: the oracle cannot compute its results again (§7.2, L2144).

## Running it on a directory of histories

```sh
TESSERA_HISTORIES=/path/to/histories cargo test -p mt-conformance --test tessera_oracle \
    histories_in_tessera_histories -- --nocapture
```

Every `*.jsonl` under the directory, recursively, is read and checked, whatever its version; each
verdict is printed, and
the test fails naming every history rejected, with each finding: the check, the event (`seq`), and
why. With `TESSERA_HISTORIES` unset the test passes with a note. The fixtures and the model run
with `cargo test -p mt-conformance --test tessera_oracle`, `--test tessera_model`,
`--test tessera_staging_model`, `--test tessera_query_model`, `--test tessera_reclaim_model` and
`--test tessera_outbox_model`; the fixtures
are rewritten by `python3 -B crates/mt-conformance/tests/fixtures/tessera/generate.py`.

TM3's gate across processes (`crates/manytalk/tests/tessera_nodes.rs`) includes this module by
its path and checks the history its run wrote (`check_file`): the checker is the same code and
reads the same format, and the gate fails unless it accepts.

## What the oracle checks

Its input is the operation specification, the invocations with their keys, bindings and arguments,
and the committed log as the evidence §7.2 lets it use. It never takes a logged answer as an
expected result (L2144): every outcome, read, status and receipt is computed again from the
operation specification (`stock-1` or `shop-1`) over the log's order, and compared with what the
log records and with what each caller received. Where `shop-1` leaves a part open (the detail of a
shipment of an absent label, the answer of `countOf:` for one, the OID of a new object), the
recorded part is taken, and what the specification fixes of it is checked.

- **One serial history** (§0.1): the log's order, each entry advancing the home revision by one.
  Each authoritative response is placed where it can stand — the completion answers the deliveries
  of its key, a logged status observation a lookup or a retry, a read observation a strict read, a
  `NoOp` a query's failure (§2.3, §6.2) — at the earliest position after every response received,
  and every entry the harness saw committed, before its delivery was invoked. A key's completion
  must come after a delivery that could run it was invoked: a request presenting the binding that
  ran, not refused.
- **Exact outcomes** (L2144): each completion is the operation specification's at its position; a
  rejection publishes, changes and enqueues nothing (§1.4); each committed request has the
  instructions its specification gives (a `stock-1` sale one `shipOrder`, from version 10 two
  sales in one request two, a `shop-1` shipment one `ship`, every other request none), in order,
  and the outbox nothing else; no key is applied twice (§0.2).
- **`shop-1`** (the format's statement): `stock:count:` answers the label's count afterwards;
  `ship:of:` is rejected with reason 1 for an absent label (any detail) and with `not enough
  <label>` for a count below `n`, and otherwise takes `n`, enqueues `[#ship, label, n]` and answers
  1; `bytesOfSize: n` answers `n` zero bytes; `countOf:` reads the count and fails for an absent
  label. A publication commits with no instruction and publishes exactly the objects it states,
  `publishPriceList: c of: s` `c` of them through version 11 and `c + 1` from version 12 (the list
  and its `c` entries), answering `c`, and `publishNew:count:` one, answering a live reference to it
  in the home's timeline, under an OID that no earlier transition published (§1.1.1: no OID is
  allocated twice) and that lies inside the home's reservations held when the transition commits
  (§1.1.1, version 2). As a query, a request that would store stops with `MutationRequiresRequest`
  (§2.3), or fails as its request is rejected.
- **Exact receipts**: every receipt of a key is the same bytes (§1.4), and is canonical `TCE-1`
  holding R7's `RCPT`: the key's timeline, home, session and token (in version 2 its caller
  identity too), `H(TCE(BIND))` of the binding
  that ran (R6, encoded as edition 18's `BIND-06` writes a selector), the completion's revision,
  the outcome `stock-1` gives encoded by R2 and R7, and the completion's effect IDs in order.
- **Responses**: every `committed`, `rejected` and `read` carries what the operation specification
  gives; `Committed` or `Rejected` answer the binding that ran, `RequestIdConflict` another (§1.4).
  Each op is answered only with the kinds the format gives it: a keyed delivery never with
  `unavailable` (§1.4, 'One meaning per response' and rule 5: a lookup that cannot be completed is
  answered `OutcomeUnknown`, and "`Unavailable(reason)` ... is not a substitute for
  `OutcomeUnknown`"), a strict query or a stale read never with a key's status, a close only with
  `closed` or a refusal.
- **The status order of §1.4**, over authoritative responses and by the positions found, not by
  the order replies arrived: each response reports the status standing at its position, computed
  from the log by the rules of the outcome decision in their order (1 `SessionRetired` once the
  session is compacted, 2 `RetiredRequest` once the key is retired, 3 the completion, 4
  `ClosedSession` once the session is closed and the key has no completion). `Unrecorded` answers
  only a status lookup and names a logged observation of the key. `RetiredRequest` stands only at
  an observation after the key's completion and its retirement, and its disposition is the
  completion's outcome; `ClosedSession` only after a close of the key's session, for a key with no
  completion; `SessionRetired` only after a compaction of the session, and a disposition it carries
  is the compaction's (from version 8 that of the record whose run holds the session, below), and
  none once given is followed by one (§1.5). A logged status observation's
  answer is the status at its own revision: R8's code, edition 18's 4 or the port's edition's 8 or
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
  verified inclusion of the close that first closed it (from version 7 its own or a range's,
  below). Its disposition is `HadAdmissions` exactly when a key of the session completed at the
  home (§1.5 'The disposition of a compacted session'). No key is admitted under a closed session
  (§1.5 'Closing a session'). Condition 3 concerns merges, which the profile disables, and
  condition 5 a restored home, which only version 13 has (below, 'Several lineages').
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
- **Closing a session** (version 2; §1.4 rule 4, §1.5 'Closing a session'): `closed` answers a
  close only where the log holds a `sessionControl` `close` of the session (from version 7 also a
  `closeRange` whose range holds it), and stands at the first such entry after what came before its
  invocation, or, where the session was closed before that,
  at the point of its invocation: a key of the session whose every delivery that could run it was
  invoked after `closed` was received must not have run before the close in the log, and no key is
  admitted after the close (the check of compaction's "no key is admitted under a closed session").
  A lookup after it reports `ClosedSession` for a key with no completion. A close that is not
  `certified` is a caller's request: where the home holds a session record, the completion of the
  first outcome under the session before its close, the requester is the caller it names (§1.4 'A
  caller's close', §1.5 'At a caller's request': "a request to close from any other caller is
  refused as unauthorized"). A `certified` close rests on the identity authority's certification and
  closes any session, recorded or not (§1.5 'On the identity authority's certification').
- **Stale reads** (§2.3 'Stale reads'): outside every order, and not placed. A `stale` answer is the
  query's result against the state at the revision it names, which the committed log holds (a
  revision committed and applied, from the log's first), in the header's timeline; with a minimum
  position, in its lineage and timeline at a revision no lower than its revision; and every `stale`
  answer of a history names one lineage (before version 13 a run restores nothing). A `queryFailed`
  or `mutationRequiresRequest` is the query's answer at some revision the log holds, no lower than the
  minimum; a minimum of another timeline is answered `noCachedValue`. A stale read stores nothing: a
  query that would store gets `mutationRequiresRequest`, never a result; and no logged observation
  is taken to answer a stale read. `noCachedValue` and `unavailable` say nothing of the state and
  are always allowed. Monotonic reads follow from the minimum alone, as §2.3 states them ("a caller that
  passes the highest revision at which it has been answered never reads an older state"); without
  a minimum a stale read may read an older state than its caller has seen, on its connection or
  another.
- **Non-authoritative responses** stand outside the order (L2146) and are checked against rules 5
  and 6 of §1.4: a delivery answered `notAdmitted`, `bindingNotRetained`, `malformed`,
  `unauthorized` or `redirect` (§2.3: a follower redirects, and the delivery proposed nothing)
  never runs its key, so a key every one of whose deliveries was refused must not be
  found recorded (L2161); a refusal never names a reason that §1.4 requires recorded; work that
  allocates nothing (`stock-1`'s `replenish:` and `sellOneThenChangeMindFor:`, `shop-1`'s
  `bytesOfSize:`) is never refused with `AllocationExhausted` (L2484). A sender that reused an
  attempt ID is reported as the sender's fault, in a note, and not against the home (L2161).
- **Spent, from the revision** (§1.1.1, L2162): an OID is spent at a position when the committed
  prefix through it published it, or holds it in an allocation block of a term earlier than the
  term of the entry at the position. `NotYetPublished` for an OID spent or published there, and
  `ObjectGone` for one not spent, are rejected. Nothing of a leader's allocation is used: two runs
  with one committed prefix get the same answers.
- **Allocation by term** (§1.1.1): each block is committed in its own term, above every earlier
  one; every effect ID and every OID a completion publishes comes from a block of the entry's term
  committed before it, and none twice.
- **The log's own order**: one home (in version 3, each home's entries), revisions consecutive,
  terms not decreasing, indices not decreasing, the members of one entry (a batch) no more than
  `maxBatch` (§1.2), the keys of one retirement no more than 256 (Appendix A: up to 256 records per
  control entry).
- **Observations of publication** (version 3, TM5's slice 5e1; §2.3 'Observations of publication',
  L956–L968): a `strictObservation` `publication` records its revision alone (§2.1 L921). It
  advances its home's revision as every entry does, changes no state, and answers no caller of its
  home: no lookup, retry, query or failure is placed at it. Like every entry it comes after its
  home's creation (check `placement`). Its place among the home's entries that take its slot of
  serialized admission (a `mutationCompletion`, a `strictObservation` of any kind, a `noOp` and a
  `sessionControl` `close`, the format's list, version 7's `closeRange` and version 8's
  `compactRange`) follows TESSERA v1.6's L966 'Within two entries':
  the next one is an observation "unless its preceding state-dependent entry was one and other
  work waits for the slot: a ready attempt, or a transition of the home's own control work, which
  then goes first. Where no other work waits, an observation follows an observation, and the
  leader makes no entry between them to make room for it." Two in a row are therefore legal, and
  the oracle rejects what the history shows against the rule (check `publication`):
  - a `noOp` of the home between two of its observations of publication, all three in one term
    (so no new leader's first entry, §2.1), at `maxBatch` 1, that confirms no strict query of the
    home: none was invoked before the `noOp` was seen committed whose reply is absent, a failure,
    `mutationRequiresRequest` or `unavailable` (§2.3 'A failure is ordered as a result is'). It is
    an entry made to make room for the second (§7.2 L2306: "`B` may make no entry before it");
  - two observations in a row, in one term, while an attempt of the home was ready and waited: a
    key `K2` of the home decided after the second, in that term, whose binding declares nothing
    (ready once queued, §2.5 'Service in order'), with one delivery that could run it (any other
    refused); and a key `K1` of a home of the group decided in that term at an index below the
    first's, each delivery of which that could run it came after `K2`'s on the same channel, its
    caller and `connection`, whose records arrive in order (§6.5.4 'Records': "A replayed or
    reordered record is refused"). `K2`'s delivery reached the leader before `K1`'s, so before the
    first observation, and the leader chose the second only once the first was committed and
    applied (§1.2 'Serialized admission'). The finding stands at the second observation.

  Where only the order of invocation across channels suggests that such an attempt waited (a
  delivery of `K2` invoked before the first delivery of a key that a completion at or before the
  first observation answered), the oracle notes it and accepts. A tick (L966: "Ticks are not
  counted"), a compaction, an allocation block, a checkpoint's control, a retirement, a
  reservation, a home's creation and the entries of the group's other homes are not counted.
- **Rejections naming another home** (version 3, TM5's slice 5e2; §1.2 rule 5 'By an observation of
  publication at its home', §2.3, §7.2 L2162 and L2280–L2283): a completion at home `A` recorded
  `NotYetPublished` (10) or `ObjectGone` (11) whose detail, R7's `[qualified reference, homeId,
  position]`, names a home `B` other than `A` and a position `p` is decided from `B`'s log, since "a
  checker that holds the log finds the same answers from the revision" (§2.3 'What it records'). The
  detail names the binding's receiver `x` in the turn's timeline, and the binding declares `x`, for
  reading or for testing (a send to a cross-home object that the request does not declare is
  `UndeclaredRead`, rule 7, and the fact is staged only for an OID that the request declares, rule
  5); where one of these fails, check `outcome`. `B` is a home of the header, whose log the history
  holds (otherwise unsupported: a home of another group, §1.1.2). `x` lies in a range reserved to
  `B` (check `range`; TESSERA v1.6 §1.2 rule 5 'The decision': the rejection names another home
  "only where the OID lies in a range reserved to it"; below, 'The home of an OID'). `B`'s entry
  at revision `p` is an observation of publication, committed before `A`'s entry in the log, and
  seen committed after the first invocation of a delivery that could have run the key (a request
  presenting its binding, not refused): its request is sent after the attempt's staging began,
  which follows the delivery's arrival, and it answers no request received after its evaluation
  (check `observed`). Nothing is published under `x` in `B`'s state through `p`, and the reason is
  11 exactly where the prefix of `B` through `p` shows `x` spent, in a block of a term earlier than
  the term of `B`'s entry at `p` (§1.1.1; check `spent`). An OID that such a rejection finds spent
  is never published at `B` afterwards (check `never-published`, at `B`'s entry that publishes it;
  §1.1.1 'Spent OIDs': nothing ever will be). A rejection naming `A` itself keeps the rule of
  'Spent, from the revision' above: the home's own state at the serialization point.
- **The home of an OID** (version 3; TESSERA v1.6 §1.2 rule 5 'An OID that no home holds', §1.1.1,
  §1.1.2: "the range reservation record resolves any OID to its home"; an OID's bits do not name
  its home, the administrator's answer to the port's finding 10). A home's reserved ranges are the
  header's first (number 1) and those its `rangeReservation`s add, wherever they stand in its log:
  the identity authority reserves a range before the home's state holds it, and never withdraws
  it. The format gives them as serials of the home (its 'Several homes'), so a range of `B` holds
  the OIDs whose upper half is `B` and whose serial lies in it. A `NotYetPublished` or
  `ObjectGone` naming another home `B` for an OID in no range of `B` is a defect (check `range`).
  One naming the turn's own home `A`, at revision `p` of its state, is decided as one of `A`'s
  objects where that state holds a range containing the OID (the header's, or a
  `rangeReservation` of `A` at or below `p`); otherwise the OID is of no range `A` holds, so of no
  block of `A` (§1.1.1: a block takes its OIDs from the home's reservations), and never spent
  there: the reason must be 10 (check `spent`), and the OID must not lie in a range of another
  home that the history shows reserved before the key's first delivery that could run it was
  invoked (check `range`). The lookup that decides such an OID is made after the attempt's staging
  began and finds every range reserved before then ('The fact': "A range that held the OID before
  the attempt began would therefore still be found"). A range is shown reserved by the `seq` of
  the first entry of its home seen committed that holds it (its `rangeReservation`) or allocates
  from it (a block); the header's first ranges are shown by no entry of their own. The same holds
  of a strict query's failure, from the query's invocation. In version 6 a home's ranges are the
  header's first and those of the identity authority's `reservation` events, whatever its log
  holds, and an event's `seq` shows when its range was reserved (below, 'Reservations and
  `republish:`').

## Several homes (version 3)

A group's homes share its log, its terms and its leader, and nothing else (§1.1.2: a home is the
unit of strict atomicity). The oracle therefore checks each home of the header's `homes` by itself,
with every check above, over the home's own history: the entries of the home, the invocations
addressed to it (`home`) and their replies (a reply is its invocation's, by connection and attempt,
as in every version). **Per home** means:

- its results follow from its own operation specification and starting state, and a result that
  only another home's state explains is the home's wrong outcome;
- a key is its home's: `KEY`'s `homeId` is the home's (R6), so the same caller, session and token
  at two homes are two keys, each with its completion, its receipt (whose `KEY` names its home) and
  its status; a retirement names a key by its digest at its home;
- its OIDs and effect IDs come from its own reservations (the header's first, its
  `rangeReservation`s) and its own allocation blocks, of its own terms' leaders;
- its retirements, ticks (and so its credited time), checkpoints, inclusions and closed sessions
  are its own: a close at one home closes the session there alone (§1.5 'Closed here, and open
  elsewhere');
- an entry's `revision` is its home's: each home's first entry is at revision 1, and each entry of
  the home advances it by one, leaving the other homes' revisions as they are; a reply, a minimum
  position or a stale answer names a revision of its delivery's home;
- its creation, `placementControl` `homeCreate`, is its first entry other than its allocation
  blocks, once: no completion, observation or other entry of the home precedes it (check
  `placement`; §1.1.2 'Creating a home', §2.1). It publishes the home's root, as an installation
  does in versions 1 and 2;
- real time is the home's: §0.1 asks "for each home" for one legal serial history respecting real
  time, and the oracle places each home's responses on its own log.

What binds the homes is checked across them: every entry and every invocation names a home the
header lists; the log is one sequence of indices, with one term at each index and terms not
decreasing, and an entry (a batch) carries transitions of one home (§1.2 'Home batches'); no OID is
published, and no effect ID recorded, by two homes (§1.1.1: no ID is allocated twice across homes,
the identity authority's ranges are disjoint; §1.1.2: an object belongs to the one home whose
commit published it); and the stale reads of the whole history name one recovery lineage (before
version 13). In `stock-1` and `shop-1` a send to an object that another home published (a receiver of another home)
is §1.1.4's and refused as unsupported, unless it is recorded `NotYetPublished` or `ObjectGone`
naming that home, which the other home's log decides (above, 'Rejections naming another home');
`shop-2`'s sends to other homes' objects are decided (below).

**Declared dependencies.** A binding's and a query's `declared` (edition 18's R6, §1.2 rule 2) is
read, carried and compared; what it allows is checked in `shop-2` alone (below): `BIND` and `QUERY`
encode it, so a
receipt's binding digest and a read observation's subject include it, and two bindings that differ
in `declared` alone are different bindings (edition 18's `BIND-09`), so that a retry under the same
key with another `declared` is answered `RequestIdConflict`. Its staging is slice 5b's; of the
observations of
publication the oracle checks what the log shows (above, from slice 5e1), and from slice 5e2 that
a rejection resting on one names an OID the binding declares. Version 3's refusals of
a delivery, `notAdmitted` with `UnstagedDependency` or `LimitExceeded(stagedBytes)` (§1.2 rules 3
and 6), stand outside the order as every refusal does: the key they refuse does not run on them.

## `shop-2` and several groups (version 4)

**Several groups** (slice 5j; the format's 'Several groups', §1.1.2). Groups share nothing but the
identity authority and the objects one publishes for another to read. The header lists each group
once, in the order of the IDs, with its voters and its homes, and a home in one group alone; each
entry names its group (the reader refuses a version 4 history otherwise, and a group or an entry's
group before version 4). Each group's log is checked as version 3's is: one sequence of indices,
one term at each index and terms not decreasing, an index holding one home's entry, each home's
revisions its own; the entries of two groups are interleaved in the file and their order says
nothing. Every entry names a group of the header, and a home of that group (check `log-order`).
Each home is checked by itself, with its group's voters, as in version 3. A decision that names a
home of another group is taken from that home's entries, at the revision named, whatever group
holds them: a rejection or a query's failure `NotYetPublished` or `ObjectGone` (as 'Rejections
naming another home' above, but the observation's index is compared with the turn's only within a
group), and a declared object's flag and value. A version 4 history of one group means what the
same history means in version 3 (the fixtures check two of version 3's written so).

**`shop-2`** (the format's statement; §1.1.3, §1.1.4's table, §1.2 rules 2, 5 and 7, R5.6). The
state is `shop-1`'s and `kept`; every operation of `shop-1` gives what it gives there. A publication
(`publishCatalogue:of:`, `publishChainOf:`, `publishBlob:`, `publishShelfHolding:`, and from slice
5j's second round `publishLink:holding:`, `publishLeaves:` and `publishHolderOf:`;
`publishMarkedShelf`) commits with no instruction, publishes at least its graph's root, and answers
a live reference to the root, under an OID among those it publishes, fresh and inside the home's
reservations; `publishMarkedShelf` keeps the root, `keepNewShelf` keeps a new mutable shelf of the
home's own, `keep:` and `keepFirstOf:` what they name or reach. What every object of a graph holds
follows from the publishing request's selector and arguments, which its completion records, so the
oracle computes it from the publishing home's log, in whichever group: a link of
`publishLink: label holding: x` is labelled `label` and holds `x` (or nil), so that `sumAlong:`
follows a chain of links from home to home; `publishLeaves: n` publishes a root holding `n` leaves
labelled 1 to `n`; and a holder of `publishHolderOf: x` holds a new list of `x`'s entries, which
are `x`'s objects and of `x`'s home (through holders of holders), so that its `firstOf:` answers
`x`'s first entry and a declaration of the holder covers the entries and not `x`. A turn or a query
reaches objects as each operation says (`labelOf:`, `sumOfLabelsIn:`, `firstOf:`, `sumAlong:`,
`relabel:`, `isImmutable:`, `countAt:of:`, `testIfMarked:`, the reads of what is kept, and
`publishHolderOf:`, which reads `x` and tests each entry's flag); each reach is decided in this
order:

- an object of the home's own is read from the home's state at the serialization point: published
  there or `NotYetPublished`/`ObjectGone` by the home's own rule (above), a store into one deeply
  immutable `ImmutabilityViolation` (4);
- an object of another home that the request does not declare for reading or testing, directly by
  a live reference or for reading through the closure of a declared deeply immutable object
  (rule 2), is `UndeclaredRead` (9), whatever it is;
- one that the recorded rejection or failure names as `NotYetPublished` or `ObjectGone`, with its
  home and a revision there, is decided from that home's log as above;
- otherwise the object's home publishes it in the history, and where the two homes share a group,
  at an index before the turn's (§1.2 rule 4: staging fetched it from an applied prefix), or the
  turn must have been recorded with reason 10 or 11 (check `outcome`); a home the history does not
  hold is refused as unsupported;
- what staging found is the flag the publishing transition gives (a home's root and what its
  creation, `stock:count:` and `keepNewShelf` publish mutable, a publication's objects deeply
  immutable): a mutable object is `CrossHomeTransaction` (3, as a query `CrossHomeQuery`, recorded
  as 3) when sent to and `false` when tested; a deeply immutable one `true` when tested, its value
  when read under a declaration for reading, `UndeclaredRead` (9) when read under one for testing
  alone, and `ImmutabilityViolation` (4) when stored into (§1.1.3); a holder or a link takes its
  referent's flag (4 where staged mutable), and a holder of `publishHolderOf:` each entry's, after
  its read of `x` (3, 9, 10 or 11 where `x` is of another home).

The reads of what is kept (`labelOfKept`, `keptLabelsAnd:`, `sumOfKept`, `isKeptImmutable`,
`countOfKept:`, `relabelKept`) are requests, and queries where the history sends them as ones;
`relabelKept` as a request does to the kept shelf what `relabel:` does, which reads the shelf and
stores its label (§1.1.4: both sends): a mutable shelf of the home's own takes the label, the result
left open, and `labelOfKept` answers it afterwards. In version 2 (one home alone in its group, its
bindings declaring nothing) the home's own objects are read as they are. A query that would store,
publish or keep stops with `mutationRequiresRequest` (R5.6), after the reads before the store, but
`relabelKept` as the format says it, whatever is kept; the query `isDeeplyImmutable` answers a
published object's flag; a stale read stages nothing, so an object of another home is
`UndeclaredRead` to it (§2.3 'Only its home'). Results, details and reasons are compared with the
log's and the callers' responses; a read of a `shop-2` request publishes nothing (check `outcome`).

**Objects of a graph by OID.** The format leaves open how many objects a graph publishes beside its
root and which OID each takes. The oracle knows the root from the publication's result, and another
object only from a later result or detail that names it (`firstOf:`, a rejection naming it), which
binds the object to that OID: an OID the publishing transition published, naming no other object
of any graph, and an object has one OID (§1.1.1; check `outcome` where a result breaks it). The
homes are checked again while results at one home bind objects that another reads (at most eight
rounds; the last round's findings stand). An outcome that rests on an OID of a graph that no result
has named, whose object, value and closures are open, is taken as recorded, with a note.

## The dependency set (version 5)

**Version 5** (the format's 'What version 5 changes from version 4'; TESSERA v1.6 L918) writes
version 4's layout whatever the shape, one home in one group included. The reader refuses in it the
header's top-level `home`, `homes`, `voters`, `operations` and `initial`, an `installation`, a
`strictObservation` of publication (version 5 types it `publicationObservation`) and a
`mutationCompletion` without `dependencies`; versions 1 to 4 know neither `publicationObservation`,
nor `dependencies`, nor the refusal `LimitExceeded(dependencySet)`. A version is 16 bytes in hex.

**A completion's dependencies** (§1.3 L582: "each published object of the turn's own home that it
read, tested, or stored into, counted once"; L583: a rejection bears them as a commit does; §2.1
L923 and L925). On every completion, committed or rejected (check `dependencies`):

- each object once, in the order of the OIDs' bytes (the format), and at most 10,000 (Appendix A
  L3332; §7.2 L2205: a turn at the bound commits);
- each a published object of the completion's own home in the state the evaluation read, through
  the revision before the completion: not an object the completion publishes (the format: "Not in
  it: what the evaluation published"), not one of another home (by the other homes' publications
  and ranges: "an object staged from another home is not in it"), not an OID under which the home
  has published nothing yet;
- every object of `changed` among them (the format: "Every object of `changed` is in it");
- one object named by two completions, with no completion between them whose `changed` holds it,
  named with one version (the format; L925: an unexpected version mismatch is a consistency
  fault);
- what the operation specification reads, tests or stores into of the home's own, for a request
  to the home's root. `stock-1`'s `replenish:`, `sellOneFor:` and block request read the count;
  `shop-1`'s and `shop-2`'s `stock:count:` and `ship:of:` read the items; `shop-2`'s reads of what
  is kept read it, and its committed `keep:`, `keepFirstOf:`, `keepNewShelf` and
  `publishMarkedShelf` store into it. Such a completion names at least one object; which object
  holds the count, the items or `kept` the format leaves open, so the root is not required.
  `shop-2`'s `labelOf:`, `sumOfLabelsIn:`, `firstOf:`, `sumAlong:`, `relabel:`,
  `publishHolderOf:` and `keepFirstOf:` of a shelf the home has published name that shelf;
  `isImmutable:` and version 6's `republish:` of a published object of the home, and
  `testIfMarked:` while something is kept, name the object whose flag they test (§1.2 rule 2: a
  turn tests the object it sends `publishDeeplyImmutable` to).

**The refusal `LimitExceeded(dependencySet)`** (§2.5 row 1: a request is refused naming a bound it
passes; Appendix A L3332) stands only at a home whose log publishes more than 10,000 objects: a
dependency set holds published objects of the turn's own home, so at a smaller home none passes the
bound (check `not-admitted`).

## Reservations and `republish:` (version 6)

**Version 6** (slice tessera-checker-gaps; the format's 'What version 6 changes from version 5')
is version 5 with the event `reservation`, a further range the identity authority reserved to a
home, and `shop-2`'s `republish:`. The reader refuses the event before version 6, and from
version 6 one numbered below 2 (a home's first range, number 1, is the header's `oids` and
`effectIds`), one whose `what` is neither `oids` nor `effectIds`, and one whose range is not
`[low, high]` with `low` ≤ `high`.

**The identity authority's reservations** (TESSERA v1.6 §1.1.1 'Reservations are monotone';
check `reservation`), by home and kind: each listed home's first is the header's; the events:

- one event per range (the format: "the authority answering a number it already reserved again
  ... writes none"): a number the home holds, the header's or an earlier event's, named again is
  a defect, and named with another range one that §1.1.1 forbids besides;
- numbered 2, 3, … in order after the header's first, per home and kind (an event for a home the
  header does not list is noted, its numbers from 2);
- disjoint from the home's other ranges of that kind, the header's first among them (the format
  writes every range as serials of the home's key, so two homes' ranges never meet);
- a `rangeReservation` entry names the header's first or a range an event with a smaller `seq`
  reserved to its home under the same number (a home takes a range the authority has reserved to
  it), and a home's log may pass a number over (the format: "a home's log need not hold every
  range reserved to it"; before version 6 the log's numbers run 2, 3, … in order). That a block
  lies in ranges reserved before it then follows from the home's own check (`reservation`: every
  block inside the ranges its log took before it).

**The home of an OID** (the format's 'OIDs and reservations'; §1.1.2: "the range reservation
record resolves any OID to its home"; §1.2 rule 5 L453, 'Looked up at once', §7.2 L2293): an OID is
of the home whose range holds it, the header's first or an event's, whatever its log holds. A
`NotYetPublished` or `ObjectGone` naming another home `B` needs the OID in `B`'s first range or in
one an event reserved to `B` before the reply that records the decision (check `range`): the
lookup that names `B` is answered before the evaluation that uses it. One naming the turn's own
home needs the OID in no range of another home reserved before the key's first delivery that
could run it was invoked, by its event, or for a header's first range by its home's first entry
seen committed that allocates from it or names it (check `range`), as in version 3. This decides
the history version 5 could not: an OID of a range only the authority's record holds, `B`'s log
never taking it, named for `B`.

**`republish: x`** (the format's `shop-2`; §1.1.3 'No in-place conversion' and 'The same in every
home', L324–L325, L342; §1.1.4 L365; §7.2 L2239, L2380–L2383) sends `publishDeeplyImmutable` to
`x`, which needs `x`'s flag and reads none of its state, so it is decided as the flag test is:
`x` deeply immutable, of the home or staged so under a declaration of either kind, commits with
`x` as its result and no instruction, and publishes nothing; `x` published mutable,
`ImmutabilityViolation` (4) naming `x`, of the home or of another home declared for reading or
for testing, never `CrossHomeTransaction`; of another home declared for neither, `UndeclaredRead`
(9); nothing published under the OID, `NotYetPublished` or `ObjectGone` naming it, decided as
'Rejections naming another home' and 'The home of an OID' above say. It allocates nothing, so it
is never refused with `AllocationExhausted`, and a published object of the home it is sent to is
in its dependency set. Before version 6 it is no operation of `shop-2`.

## Range closures (version 7)

**Version 7** (TM6's slice 6c; the format's 'What version 7 changes from version 6') is version 6
with the `sessionControl` record `{"control": "closeRange", "range": [low, high]}`, the closure of
a certified range of sessions (RSC). The reader refuses it before version 7, and from version 7
one whose range is not `[low, high]` with `low` ≤ `high`. Every history of versions 1 to 6 reads
and is judged as before.

**What a range closure does** (TESSERA v1.6 §1.5 'Evidence for closing a session at a home' L832,
'Monotonic IDs, retired ranges, and horizons' L865 to L868, condition 4; §1.4 rules 1 and 4). Each
session's first closure at the home is the earlier of its own `close` and the first `closeRange`
whose range holds it (L866: a range closes "those sessions of the range that are not already
closed at the home, and no others"; a session already closed "keeps that closure and the delay
that runs from it"); a session the home never saw is closed by a range like any other (L865). So:

- from the entry on no key of a session it closed is admitted (check `admission`; §1.5 'Closing a
  session');
- a key with no completion is `ClosedSession` there until its session is compacted, and a
  compacted session stays `SessionRetired` whatever range later holds it (check `status-order`,
  and `observation` for a logged answer; §1.4's order: "`SessionRetired` is final");
- a compaction's condition 4 is measured from the verified inclusion of the first closure, its own
  `close` where that came first, the range's otherwise (check `compaction`; L868: "each measured
  from verified inclusion of the `SessionClose` that first covered that ID");
- a `closed` answer to a close stands at a range that holds the session, as at its own `close`, or
  where the range committed before the close was invoked, at the invocation (check `unexplained`
  for a `closed` that no closure explains); a range closure needs no `close` invocation before it
  (the home asks the identity authority itself, L882);
- a range closure takes the home's slot of serialized admission, as a `close` does (above,
  'Observations of publication');
- each home's ranges are its own (§1.1.2): a range at one home closes nothing at another.

**A range the coverage already holds.** The ranges closed so far are the home's certified coverage
(L867). A `closeRange` whose range the coverage already holds closes nothing and starts or restarts
no delay. The specification allows it: condition 4 ("A later `SessionClose` that covers the
session again changes nothing"), L866 ("Closing a certified range again, or a wider range that
contains it, therefore restarts nothing"), L867 (the home commits the coverage "whether or not the
closure closes any session"), and §7.3 step 10 (L2550: "Present the same certification again:
nothing may change"), whose "nothing" is the closures, the delays, the coverage and the count,
none of which such an entry changes. The oracle accepts it, with a note (check `closure`), since
the format says that "the same range again is not committed".

**A compaction measured from the range.** A home that measured a session's compaction from the
inclusion of a range that holds it, where the session's own close came earlier, would compact no
earlier than condition 4 allows: the first inclusion that holds the range holds the earlier close
too. That is a restarted delay (L866; §7.3 step 9: "No closure may restart the delay of a session
that an earlier closure covered", and step 10), a loss of progress that a history cannot tell from
a home that compacts late, and not a finding.
The violation is the converse: a session that the range first closed, compacted once `T_retire`
is credited since an inclusion before the range's (the fixtures show both).

**Not checked of a range closure.** The history carries no certification, as it carries none for a
certified `close`, so the checker cannot judge that the identity authority closed every session of
the range at the authority (L832, L834: a session closed at a home at its caller's request and
still open at the authority is in no certified range; L877), that the home resolved its inherited
proposals before closing, or that it asked for certification at the profile's interval and count
(L867, L882), cleared the count, or committed a certified range as soon as it held it. The
compaction of a run to a retired range is version 8's (below, 'Retired ranges').

## Retired ranges (version 8)

**Version 8** (TM6's slice 6d; the format's 'What version 8 changes from version 7') is version 7
with the `sessionControl` record `{"control": "compactRange", "range": [low, high], "admitted":
[s, ...]}`, the compaction of a run of closed sessions to the retired range
`SessionRetiredRange(low, high)` (SRR). The reader refuses it before version 8, and in version 8
one whose range is not `[low, high]` with `low` ≤ `high` or whose `admitted` is not an array of
session IDs in ascending order, each once. Every history of versions 1 to 7 reads and is judged
as before: a `compact` keeps its meaning.

**What a compaction of a run does** (TESSERA v1.6 §1.5 'The disposition of a compacted session'
L849 to L860, 'Monotonic IDs, retired ranges, and horizons' L868 to L870, 'Pinned sessions' L875
to L879; §1.4 rule 1). Its **run** is the sessions of its range that no earlier compaction retired,
neither a `compact` nor a `compactRange` (L857: "those of its range that were not already retired
when it commits"), sessions the home never saw among them (L869); what an earlier compaction
inside the range retired is absorbed and keeps its record. So, from the entry on:

- a key of a session of the run answers `SessionRetired` with the disposition of this entry's
  record, `HadAdmissions` where a key was admitted under its session at the home and
  `NoAdmissions` otherwise (as the home's completions give it), or with none; never with the other
  one (check `disposition` for a reply, `observation` for a logged answer, `status-order` for a
  status other than `SessionRetired`);
- a session retired earlier keeps the disposition of the record that retired it, whatever range
  absorbs it later (L857: "A disposition is read only from the record of the compaction that
  retired the session, which is the one record whose run holds it"; §7.3 step 12, L2552: "a token
  of B must never read `NoAdmissions` from them");
- no key of a session of the run is admitted (check `admission`; §1.5 'Compacting a closed
  session': "After compaction, every request bearing `sessionId` returns `SessionRetired`");
- a `compactRange` takes the home's slot of serialized admission, as the format's list says from
  version 8 (above, 'Observations of publication').

**What the oracle decides a history can show** (check `compaction` unless named otherwise), each
from the specification:

- *A run holding a session open at the home*: neither its own `close` nor a `closeRange` closed it
  before the entry. Condition 1 ("`SessionClose(sessionId)` is committed at the home") fails, and
  L875 says a session still open pins: "no retired range may contain it".
- *A run holding a session inside its delay*: `T_retire` is not credited since the verified
  inclusion of the closure that first closed it, its own `close` where that came first, the first
  `closeRange` that holds it otherwise (condition 4; L868: "Condition 4 holds for a run when it
  holds for every ID in it, each measured from verified inclusion of the `SessionClose` that first
  covered that ID"). A session that a wider range first closed is measured from that range.
- *A run with a completion not retired* (condition 2).
- *A range outside the certified coverage*: a session of `[low, high]` that no `closeRange` before
  the entry holds and no `compactRange` before it holds either. L865 lets a home close a range on
  the authority's certification, L877 says a session open at the authority pins at every home
  "because no certified range can contain it", and L2884 names the broken variant: "a retired range
  that contains a pinned session or a session still open at the authority, or that is committed
  without the authority's certification" (§7.3 step 6, L2546: a range "without the authority's
  certification" must be refused). A session closed at its caller's request and compacted alone,
  a `compact`, is not coverage: a range that absorbs its marker needs a certification of it, which
  §7.3 step 10 (L2550) presents before the range absorbs the markers.
- *`admitted` naming a session with no admission* (check `disposition`): its disposition is
  `NoAdmissions` (L851: "A session of the run that the home never saw has this disposition").
- *`admitted` leaving out a session with an admission* (check `disposition`): its keys would read
  `NoAdmissions`, which "proves ... that the key never ran there" (L851).
- *`admitted` naming a session outside the run* (check `disposition`): outside the range, or of the
  range and retired by an earlier compaction. "A record names the sessions of its run under which a
  key was admitted" (L857), and the runs of two records never overlap.

A run that retires no session, one that only absorbs `compact`s and ranges, is still an entry and
keeps no record (L857: "A compaction whose run is empty retires no session and records nothing";
§7.3 step 10: such a range "must add no record of dispositions"); its `admitted` must then be
empty, by the last rule above. Conditions 3 and 5 are not in the format, as for a `compact`.

**Not checked of a retired range.** The history carries no disposition period and no disposition
bound (Appendix A: 30 days, which a gate run may scale to no less than 60 seconds and must report;
65,536 units of 8 bytes), so a `SessionRetired` with no disposition is accepted at any time after
the compaction, and neither the period (L858), the anchor of a record's period (§1.5 'Anchors': the
first tick whose committed position covers the compaction), the bound's units (L859: two for each
sub-run, one for the baseline, one for each session named), the dropping of the oldest record
first, nor that a record which alone passes the bound is not kept, is checked. Header fields for
the period and the bound would let the checker require the disposition until the period has passed
by the ledger while the bound holds. Nor is what a history cannot show at a point: that no marker
remains once the range that absorbs it is eligible (L2547, §7.3 step 7), that the ranges on either
side of a pin are joined once it clears (L879, L882), that the upper end of a growing range
advances (§7.3 step 9), or that the home's session-retirement records stay within their bound
(L882): each is a progress obligation of the run, and a history ends at any point. The horizon is
a retired range (L871) and is checked as one; the merging of retired ranges and coverage records
as home state is not in the format.

## The outbox lifecycle (version 9)

**Version 9** (TM6's slice 6h; the format's 'What version 9 changes from version 8') is version 8
with the profile's `dispatch`, `"none"` or `"nonProduction"` with the `recipient`'s kind
(`"idempotent"`, `"nonIdempotent"` or `"seenBeforeCreate"`, the defect of §7.6 L2673), the entry
`outboxControl` (OBC, §6.4.1 L1627), the events `journal` and `recipient`, and `stock-1`'s
`replenish: n reorderingBelow: t`. The reader refuses each of them in versions 1 to 8; in version
9 a profile without `dispatch`, a `recipient` beside `"none"` or none beside `"nonProduction"`, an
`outboxControl` with no change, a state outside the lifecycle, or a change without its effect ID
or attempt, a journal call with an answer its op does not have (`authorized` with an attempt from
1), a call other than `reconcile` without its home, and a dispatch whose op is neither
`createIfAbsent` nor `create` or whose `order` is not three numbers; and a version above 9. The
refusal `OutboxBacklogExceeded`, which version 9 defines, is read in every version as the version 1
reader read it, a refusal's reason (the version 1 fixture `r-l2148-every-delivery-refused` holds
it), and judged from version 9 alone. Every history of versions 1 to 8 reads and is judged as
before; in them `replenish:reorderingBelow:` is no operation of `stock-1`, refused as unsupported.

**`replenish: n reorderingBelow: t`** (the format's `stock-1`; §7.3 L2507): the count grows by
`n`, and while it is then below `t` the instruction `[#shipOrder, 'reorder']` is enqueued; the
result is the count. It reads the count (a dependency from version 5), and as a query it stops with
`MutationRequiresRequest`.

**What the history shows.** An item is pending from the committed completion that enqueued it
(each of its `effects`) until a change of its home names it; the lifecycle is L1618's, Pending →
Registered → Dispatching (attempt n) → Resolved → compacted, with UnresolvedDelivery beside
Dispatching, "left only by reconciliation, which either resolves the item or authorizes one further
attempt" (L1627). The leader's calls to the journal and the recipient are events at the time the
journal or the recipient handles them, with the answer the leader got; an entry is written once it
is known committed, so its `seq` bounds its commit from above. A change seen committed before the
journal's answer that allows it was committed before that answer, which the oracle finds; the
converse it cannot find, since an entry written late hides how early it committed.

**What the oracle decides a history can show** (`oracle/outbox.rs`; checks `outbox` for the home's
changes, `journal` for the journal's calls and answers, `recipient` for the dispatches,
`not-admitted` for the refusal), each from the specification:

- *A change out of the lifecycle's order, or naming an item that does not exist*: no committed
  completion of the entry's home enqueued the effect ID at a lower revision, or the item was
  compacted before (the format: "A compacted item has left the outbox ... and no change names it
  again"). The `attempt` of a `dispatching` change is above the item's last, of an
  `unresolvedDelivery` its current one, and of any other the item's last (0 before any).
- *Registered before the journal registered it*: no `register` of the item's key at its home naming
  the effect ID answered `registered`, and no `lookup` found it registered or later, before the
  change (§6.4.1 L1613: "home commit and atomic application → durable registration of complete
  association → authorized external dispatch").
- *Dispatching under n before an authorization of n*: no `authorize` of the item answered
  `authorized` with n, and no `lookup` found n its last attempt, before the change.
- *Leaving unresolvedDelivery without reconciliation*: to `dispatching` or to `resolved` with no
  `reconcile` of the item (answered `retryable` or `resolved` as the step needs, or lost or
  ambiguous with that resolution) after the authorization of its attempt (L1627); and, for a
  recipient without idempotency, a further attempt from `dispatching` with none (§6.4.2 L1649: "Do
  not authorize concurrent or replacement attempts automatically").
- *Resolved before the journal resolved it*: no `report` answered `resolved`, no `reconcile`
  resolved it, and no `lookup` found it resolved or acknowledged, before the change.
- *Compacted before the compaction evidence*: no `acknowledge` answered `acknowledged`, and no
  `lookup` found it acknowledged, before the change.
- *An item that leaves the outbox other than by `compacted`*: there is no discard (§6.4.5 L1800: "a
  committed instruction leaves the outbox only by being resolved"; §1.5: "The item itself is
  compacted only under §6.4.1"; §2.4 L1031). The format has no record that removes an item but
  `compacted`, so a discard can show itself only as a compaction of an item not resolved.
- *A registration of other than the complete association* (check `journal`; §6.4.1 L1607, L1609;
  §7.6 L2674: "register the original complete association"): a `register` of a key that no
  committed completion of the home holds; a call naming an effect ID of no item, or of another
  home's; and the registrations of a key judged by what the journal holds of it (below, 'Two
  effects in one request': since slice tessera-checker-v10 a `register` of another association is
  a finding only where it takes effect, in every version).
- *An attempt the journal must not authorize* (check `journal`): an `authorized` answer for an
  effect that no registration that took effect holds (L1613), once the effect is resolved, or under
  a number at or below one the journal had given or shown (the format: "one more than the effect's
  last"); and, for a recipient without idempotency, attempt n with fewer than n − 1 reconciliations
  allowing another before it (L1649: "durably authorize at most one outbound attempt"): a second
  attempt while one is outstanding, or after an unknown outcome without a reconciliation.
- *A dispatch not under the latest authorization* (check `recipient`; versions 9 to 11, whose event
  names no attempt: from version 12 a call is judged by its own, below, 'The attempt a call was sent
  under'): no answer of the journal authorized the effect before it, or its latest attempt was since
  closed by a `report` or a reconciliation that took effect, before another was authorized: a blind
  retry (L1649: "suspends blind retry"). For a recipient without idempotency, a second dispatch
  under one attempt after one that made an order or may have (any but `unavailable`). A call is
  noted when it reaches the recipient, so one after the latest attempt's outcome was reported
  unknown is taken for that attempt's late packet where it can be one: no call of it reached the
  recipient before, and no reconciliation's finding covered it since (L1649: "A worker lease
  expiring does not prove its earlier packet cannot arrive"; §6.4.1 L1631: "An attempt that an
  earlier reconciliation's finding covered stays answered"). At an idempotent recipient a
  reconciliation that allows another attempt makes no such finding, nor does one that resolves the
  item where an order was made, and the packet "can still arrive" (L1631, v1.6's ninth draft): it is
  accepted. Until that draft the oracle refused it in versions 9 to 11; no fixture had one.
- *A further attempt over an order* (check `journal`): at a recipient without idempotency, a
  `reconcile` that allows another attempt and takes effect after a call of the effect made its
  order, answered `created` or `exists`, or `lost` or `ambiguous`, which took effect (§6.4.5;
  v1.6's fifth draft, §6.4.2 L1649: "only where reconciliation establishes that no attempt
  authorized for the item made an order").
- *A second order, or an order seen before it is made* (check `recipient`; §6.4.2 L1641 to L1647):
  from an idempotent recipient or the defect, `created` after a dispatch that made the order or may
  have (`created`, `exists`, lost, ambiguous), and `exists` for an effect ID that no earlier
  dispatch created. The defect "seen before create" of §7.6 L2673 shows itself so: its `crashed`
  marks the ID seen and creates nothing, and the next dispatch finds it `exists`.
- *What the profile's recipient does not have* (check `recipient`): `createIfAbsent` to a recipient
  without idempotency or `create` to another, `crashed` from any but the defect; and an
  instruction's `[homeId, revision, ordinal]` that is not its item's (L1637).
- *In a run whose dispatch is `none`*, any `outboxControl`, journal call or dispatch (check
  `outbox`; the format: "no item leaves the outbox", Phase 0a).
- *`OutboxBacklogExceeded`* (check `not-admitted`; §2.4 L1033, L1034, §7.3 items 2 and 3): to a
  lookup or a close (retry lookups and control transitions remain eligible); to a request that
  enqueues no instruction in any state its evaluation may have read, from the state after the
  home's entries seen committed before its invocation through the log's end (`stock-1`'s sale at a
  count of 0, its reorder whose count would not be below the threshold, a shipment of more than is
  held, and every other request: "a mutation whose turn enqueues an effect only on a condition that
  it finds false" stays eligible); and while no home of the group held an item from the group's
  last entry seen committed before the invocation on (§2.4: "When a home or group reaches its
  outbox quota"). **The quota itself** the history does not let the oracle judge: the header
  carries neither the quotas nor an item's charge, so the oracle judges only that the outbox was
  not empty. Under Appendix A an empty outbox holds any request's items (32 MiB per home, 256 MiB
  per group; an outbox record of at most 256 KiB per request). A proposal of another home of the
  group that held quota and was then excluded from the log is not in the history, and is taken to
  be none. That the refusal records nothing against its key is the check of every refusal (L2161).

**Not checked of the outbox lifecycle.**

- Orders that only an entry's commit would show: that the home commits before it registers (a
  registration before the completion's entry is seen is no finding), and any step whose entry is
  written after the answer that allows it. Entries that carried their commit's time would let the
  oracle check both ways.
- The journal beyond what is listed (from version 10 also its quarantine, below): that a
  `report` answers `stale` exactly for an attempt not the latest and `retryable` or `unresolved` by
  the recipient's kind; that a `lookup` answers the journal's state; that an `acknowledge` is
  refused for an effect not resolved.
- The recipient's `rejected` (other instruction data under an ID) and the instruction data, which
  the event does not carry; a recipient without idempotency's own answers (each `create` makes an
  order; the attempts are judged instead).
- The cause of an `unresolvedDelivery` (a crash, a timeout or an ambiguous response, L1649): it is
  accepted from `dispatching` under the same attempt.
- The content of a registration beyond its effect IDs (the binding, result evidence and
  committed-transition evidence of L1607), the dispatch mode an item records and its never being
  re-targeted (§6.4.5 L1789), and the fences of a restoration (§6.4.3; from version 13 below,
  'Several lineages').
- The quotas and each item's charge (§2.4 L1031, §7.3 item 1), beyond the empty outbox above.
- Progress: that items are registered once the journal recovers, from the item alone (§7.3 step 8),
  dispatched, resolved and compacted, and that effect-producing admission resumes (§7.3 item 4,
  §7.8 'Scoped progress'). A history ends at any point.
- The order of dispatch (§6.4.1 'Dispatch order': none is guaranteed, "neither across requests
  nor across the ordinals of one request"). That the items of one key are registered in one entry
  (the format) is checked from version 10, below; before it no operation enqueues more than one
  instruction a request.

## Two effects in one request (version 10)

**Version 10** (TM6's slice 6j; the format's 'What version 10 changes from version 9') is version
9 with `stock-1`'s request `sellOneFor: a andOneFor: b`. It is an operation of the specification,
not a field or a record, so the reader reads every line of version 10 as version 9's and reads the
request in every version; the oracle refuses it before version 10 as no operation of `stock-1`
(check `unsupported`), as it refuses version 9's `replenish:reorderingBelow:` before version 9.
Every history of versions 1 to 9 reads and is judged as before, but for what a key of several
items adds below, which a history before version 10 cannot show.

**`sellOneFor: a andOneFor: b`** (the format's `stock-1`; §7.6 L2674: "two effects in one
request"): below a count of 2, `sellOneFor:`'s application failure, rejected with reason 1 and the
detail `[#signal, #TesseraSoldOut, 'sold out']`, nothing changed; otherwise the count falls by 2,
`[#shipOrder, a]` and `[#shipOrder, b]` go to the outbox in that order, ordinals 1 and 2, and the
result is the count (check `outcome`, and `outbox` for the effects' ordinals). It reads the count
in both outcomes (a dependency from version 5). As a query it fails as its request is rejected
below 2 and otherwise stops with `MutationRequiresRequest` (§2.3), as a sale does. It allocates
effect IDs, so `AllocationExhausted` may refuse it; and `OutboxBacklogExceeded` stands for it only
where its evaluation may have read a count of 2 or more (§2.4 L1034, §7.3 item 3).

**One key, several items** (`oracle/outbox.rs`; §6.4.1 L1607 to L1609, §7.6 L2674 and L2675).
It is the first operation whose key owns more than one item. Every rule of 'The outbox lifecycle'
holds per item, by its effect ID: a journal's answer, a change or a dispatch of one item stands
for no other item of its key. What the key adds rests on what the journal holds of it: the
association of the first `register` of the key at its home that took effect (answered
`registered`, or `lost` or `ambiguous`, while nothing of the key had taken effect before; L1609:
"The journal is keyed by the stable logical request key"). The oracle decides, from the
specification, that a history can show these as violations:

- *A first registration of other than the complete association* (check `journal`; L1607:
  "durably register the complete association"; §7.6 L2674: "register the original **complete**
  association"): the association that takes effect first leaves out an item of the key, names its
  effect IDs other than in ordinal order (the outbox record `requestKey → [(ordinal, effectId,
  canonicalInstruction), ...]`), or names an item of another key, or of none. The journal then
  holds it, and quarantines the complete one (L1609), which could never be registered.
- *Another association answered `registered`* (check `journal`; L1609: "A different binding or
  effect set for that key is quarantined; it cannot authorize a second set"): a `register` of the
  key naming other effect IDs than those the journal holds. Its effect IDs, where no association
  the journal holds names them, have no registration that took effect, so an attempt of theirs
  authorized afterwards is a finding too (version 9's rule), whatever the quarantined call was
  answered.
- *A quarantine the journal must not answer* (check `journal`): `quarantined` to a register of the
  very association the journal holds (L1609: "Re-registration of the same association is
  idempotent"), or of a key it holds nothing of (the format: `quarantined` is "another association
  under a registered key").
- *Items of one key registered apart* (check `outbox`; the format: "The items of one key are
  registered together, in one entry"): an `outboxControl` that registers an item of a key and not
  every other item of the key. Each entry that does so is a finding.
- *Either item out of its own lifecycle*: version 9's rules, per item (above): registered, each
  item dispatched under its own authorized attempt, resolved on its own `report`, reconciliation
  or lookup, compacted on its own compaction evidence, and dispatched naming its own `[homeId,
  revision, ordinal]` (L1637), the two items of one key sharing the revision and differing in the
  ordinal.

A `register` of another association once the journal holds the key's, answered `quarantined` or
refused `unavailable`, is accepted: §7.6 L2675 has the gate attempt "to replace the binding or
effect set of a journaled key", and the history writes such an attempt as a `register` call,
which the oracle cannot tell from a leader's error; the journal's quarantine is what L1609 asks.
Version 9's checker rejected every `register` of another association; since this slice it is a
finding only where the journal takes it, as above (no fixture of version 9 changes its verdict).

**Not checked of a key with several items.**

- The binding a registration carries, and its result and committed-transition evidence (L1607):
  the `register` event names the key and its effect IDs alone, so another binding under the same
  effect set, which L1609 also quarantines, is not judged.
- The instructions a registration carries: the event has no instruction data, so "all
  instructions" (L1607) is judged by the effect IDs and their order alone.
- Who made a quarantined attempt: the leader's error and §7.6 L2675's attempt look alike.
- The order in which the items of one key are dispatched, resolved or compacted: none is
  guaranteed across the ordinals of one request (§6.4.1 'Dispatch order'), so each goes alone.
- What the journal holds of a key beyond its `register` calls: a `lookup` shows an effect's state,
  not the association that holds it.

## A journal that does not know an item (version 11)

**Version 11** (TM6's slice 6m; the format's 'What version 11 changes from version 10'; TESSERA
v1.6's third draft, §6.4.1 L1627 to L1631) is version 10 with the `journal` event's op `forget`, the
test making the journal fail its assumption (§6.3), which names an `effectId` and no home and is
answered `forgotten`, `unknown` (an effect the journal did not know) or a fault; and with
`authorize`'s answer `unknown` (no registration names the effect). The reader refuses both in
versions 1 to 10, a `forget` without its effect ID or with another op's answer, `unknown` to any op
but `authorize`, `forget` and `lookup`. Every history of versions 1 to 10
reads and is judged as before: each fixture of versions 9 and 10 read as version 11 gets the same
verdict, but the version 9 one with two sales in one request, which version 11 accepts as version 10
does.

**What the journal knows** (`oracle/outbox.rs`). For each effect ID the oracle keeps whether the
journal knows it: a registration of it took effect (answered `registered`, lost or ambiguous, as the
association the journal holds of its key) or a lookup found it registered or later, and no `forget`
has taken effect since. A `forget` takes effect where it is answered `forgotten`, or lost or
ambiguous while the journal knew the effect. From then the journal knows neither the effect nor the
registration that named it (the format), so the association it held of the effect's key is dropped,
until a registration of the effect takes effect again. Every later call for the effect is judged
against that state. The oracle decides, from L1627 to L1631 and the format, that a history can show
these as violations:

- *The journal's answers for an effect it does not know* (check `journal`): after a `forget` that
  took effect, a `lookup` answered other than `unknown`, an `authorize` other than `unknown`, a
  `report` other than `stale`, an `acknowledge` or a `reconcile` other than `refused` (a fault
  stands for any; the format: "as for an effect it never registered"). A reconciliation whose answer
  was lost or ambiguous allows nothing for such an effect, since the journal refuses it.
- *A `forget` answered against what the journal knew* (check `journal`): `forgotten` for an effect
  it did not know (no registration of it took effect, or it was forgotten and not registered since),
  `unknown` for one it knew; and `unknown` to an `authorize` of an effect the journal knows.
- *`registered` to `unresolvedDelivery` without its evidence* (check `outbox`): an item the home
  holds `registered` goes to `unresolvedDelivery` under its last attempt, 0, only after a `lookup`
  of it answered `unknown` that follows a `forget` of it that took effect, both before the change
  (L1627: "An item enters it from `Registered` as well"; L1631: "Where a lookup finds no
  registration at the journal for an item that the home has recorded as `Registered` or later ... An
  item not yet `Resolved` goes to `UnresolvedDelivery`"). Versions 9 and 10 refuse the change, as
  before: a history of theirs holds no `forget`. From `pending` it is refused as before (L1631
  speaks of an item `Registered` or later), and from `resolved`: a resolved item stays resolved.
- *The item registered again* (check `journal`; L1631: "The home MUST NOT register the item again on
  its own, because an attempt may have been authorized and dispatched under the registration that
  was lost"): a `register` of the home naming an effect ID the journal has forgotten while its home
  holds the item `registered` or later, whatever the call is answered. Only reconciliation could
  authorize a new registration, and the test journal refuses to reconcile an effect it does not
  know.
- *Left without reconciliation, or compacted without evidence* (check `outbox`): version 9's rules
  hold for a forgotten item as for any, judged against the forgotten journal's answers. An
  `unresolvedDelivery` item goes nowhere, since no reconciliation of it can take effect, and a
  `resolved` item whose record the journal forgot before it acknowledged the resolution is never
  compacted (v1.6's sixth draft, L1633: such an item "is compacted once the journal acknowledges
  it in the new registration", which the test journal does not make).

**What the oracle decided, and why.**

- From `dispatching` under n, `unresolvedDelivery` under n is accepted as in version 9, after a
  `forget` or without one: the change has other causes (§6.4.2 L1649: "A crash, timeout, or
  ambiguous response produces `UnresolvedDelivery(effectId)`"), which the history does not tell
  apart. The format's evidence is required where nothing else allows the change, from `registered`.
- A `resolved` item that the journal acknowledged before it forgot the item is compacted: the home
  holds the journal's compaction evidence (L1629), given while the journal knew the item.
- An item still pending at its home when the journal forgets it is registered again as any pending
  item is: L1631 speaks of an item "that the home has recorded as `Registered` or later", and no
  attempt of an item its home holds pending has been authorized. Once registered again, the journal
  knows the effect again.
- A change seen after a `forget` that rests on an answer given before it (an authorization, a
  report's resolution, an acknowledgement) is accepted: an entry is written once it is known
  committed, so it may have committed before the `forget`.

**Not checked of a journal that does not know an item.**

- What the journal still holds of the other effects of a forgotten effect's key: the format says the
  journal no longer knows the effect "nor the registration that named it", not what it answers of
  the others. Their answers are judged as before, and the quarantine of a later `register` of the
  key is not judged.
- Whether the journal answers `unknown` to an `authorize` of an effect it never registered: the
  format's "from version 11, after a `forget` of it" leaves it open, and it is accepted.
- The `attempt` a `lookup` answered `unknown` gives, and a `lookup` answered `unknown` for an effect
  the journal knows, which version 9 does not judge either ('The outbox lifecycle'); such a lookup
  is no evidence for a change.
- Whether a journal numbers the attempts of an effect registered again after a `forget` from 1: the
  oracle keeps the highest attempt shown before, and would refuse it.
- Progress: that a home finds out at all that the journal does not know an item (a history ends at
  any point).
- A new registration that a reconciliation makes after the loss (L1633): the test journal makes
  none. The executable model of the outbox has one ('What the outbox model checks').

## The attempt a call was sent under (version 12)

**Version 12** (TM6's slice 6o; the format's 'What version 12 changes from version 11') is version
11 with two fields of the `recipient` event, one of the operator's `reconcile`, three requests of
`shop-2`, and another count of the objects `publishPriceList: c of: s` publishes. `attempt` is the
attempt the call was sent under, and `sent` the time its leader sent it; the event's `seq` and
`time` stay those of the handling. The reader requires both, whatever the answer, `attempt` from 1
and `sent` no later than the event's `time`, and refuses either in versions 9 to 11 and a version
above 12. It requires the `time` of a `journal` and a `recipient` event, which no version before
uses. A `reconcile` with `resolve` says what it rests on, `finding`, `"ordered"` or `"notOrdered"`:
the reader requires it whatever the answer, and refuses it with `another` and in versions 9 to 11.
Every history of versions 1 to 11 reads and is judged as before, and an outbox history of versions 9
to 11 written as version 12, its calls under the latest attempt and sent as they are handled, and
its resolutions with the finding that is true of them, gets the same verdict
(`a_prompt_call_is_judged_as_before_version_12`).

**Before and after** (`oracle/outbox.rs`). A call may be handled long after it was sent, by when its
leader is deposed, its attempt reported and a later one authorized and handled. So the oracle judges
it by its own attempt, and compares `sent` with the `time` of the journal's answers: one with an
earlier time came before the sending, one with a later time after it. Of equal times the history
does not say it; the oracle then takes the order that the specification allows, where one does. An
entry has no time: it was committed by the time of the next event that has one, and nothing says how
long before.

**Who knew what.** No event names the leader that made a call. Two leaders can hold authorizations
of one item only if the item's group had two terms, and a leader commits an entry of its term before
it serves (§2.1 L907). So where the home's change of an item was seen committed before a call was
sent, and every entry of the group's log up to that change is of one term, the leader that sent the
call is the one that made the change, and knew it. In any other case the sender may be a deposed
leader that knows nothing of it, or one whose journal's answer was still on its way, and the oracle
accepts the call with a note.

The oracle decides, from the specification, that a history can show these as violations. A call has
at most one of them, the first in this order (check `recipient` at the call, but where said):

- *Not authorized when it was sent* (§6.4.1 L1613: "durable registration of complete association →
  authorized external dispatch"; the format: "each dispatch is under an authorized attempt"), at
  either recipient: no `authorize` answered `authorized` with the call's attempt at or before
  `sent`. Where a `lookup` had shown the attempt by then and no answer had authorized it, a
  recipient without idempotency makes it a finding (§6.4.2 L1649: "an attempt that the journal shows
  authorized and whose outcome the home has not recorded, whoever made it ... a leader does not
  resume it as its own"; §7.8 L2874); at an idempotent one it is accepted and noted.
- *Sent after the registration's loss was found* (§6.4.1 L1631: "only reconciliation authorizes
  anything further for it ... Its leader gives up the attempts that it holds unsent and reports
  them"), at either recipient, a call again included: the attempt was authorized before a `forget`,
  a lookup was answered `unknown`, the home committed the item `unresolvedDelivery` after it, and
  the call was sent after that change by the leader that made it, as above. Sent after the lookup's
  answer in any other case, it is accepted and noted.
- *Sent, though its leader held it unsent when the item became unresolved*, at either recipient
  (§6.4.2 L1651: "An attempt that a leader holds unsent when its item enters `UnresolvedDelivery` is
  never sent: the leader gives it up and reports it to reconciliation"; §7.8 L2877): the home
  committed the item `unresolvedDelivery` under the attempt or a later one, the leader that did so
  then sent the attempt's call, and no call of the attempt reached the recipient before it or was
  sent by then. No reconciliation releases it: not one that resolves the item on an order found, nor
  one that allows another attempt, which an idempotent recipient may have without any finding
  (L1631). Where the group's log has several terms until then, the sender may be a deposed leader,
  and the call is accepted and noted. Where such a call is in flight at a reconciliation that has to
  exclude it, the finding is the call's: the reconciliation relied on the leader's report.
- *On its way, or held, when a reconciliation resolved the item stating that no order was made*
  (`notOrdered`), at either recipient, *or allowed another attempt*, at a recipient without
  idempotency (L1649: "none that a leader or a worker holds unsent, and none in flight"; L1651: such
  a resolution "needs the finding above that a further attempt needs, since an attempt that arrived
  after it would make the order that it denies: idempotency prevents a second order, not the first";
  §7.8 L2876): a call of an attempt authorized before such a `reconcile` took effect, handled after
  it. Sent at or before the reconciliation's time, it was in flight, or at an equal time held
  unsent, and the finding is the reconciliation's (check `journal`, at the `reconcile`): what it had
  to establish was not so. Sent later, it was held unsent, and the finding is the call's. The answer
  of the call and who sent it do not matter. An attempt "that an earlier reconciliation's finding
  covered stays answered" (L1631), so of several such reconciliations the first is judged. One let
  stand as an idempotent recipient was allowed another attempt is not answered, "since it can still
  arrive, and a later finding covers it": it is judged against a later `notOrdered` as any attempt
  authorized before it (§7.8 L2880 has the fault after a second loss; a history shows it without
  one).
- *A second call under one attempt*, at a recipient without idempotency (L1649: "durably authorize
  at most one outbound attempt ... suspends blind retry"), unless the one handled before was
  answered `unavailable`, which changed nothing, at or before the second was sent.
- *After a definite outcome*, at a recipient without idempotency: a `report` of `created`, `exists`
  or `rejected` of the attempt took effect, and no call of it but refused ones had reached the
  recipient.
- *Sent again while its home holds the item unresolved*, at a recipient without idempotency: a call
  of the attempt was refused, or sent before, the home committed the item `unresolvedDelivery`, and
  the leader that did so then sent the attempt's call again (L1649: "suspends blind retry"; L1627:
  "`UnresolvedDelivery` is left only by reconciliation").

**What a resolution rests on, and that it stands** (check `journal`, at either recipient):

- A `reconcile` with `resolve` that took effect as `ordered` where no call had made an order by then
  (`created`, `exists`, or `lost` or `ambiguous`, which took effect): there is no order to find
  (L1651: "One that rests on an order found").
- One that took effect as `notOrdered` where a call had made one (L1651; L1649: "that no attempt
  authorized for the item made an order").
- A further attempt allowed (a `reconcile` with `another` that took effect) or authorized after a
  `reconcile` that resolved the item. Without a loss the item is resolved (L1618, L1627: it "either
  resolves the item or authorizes one further attempt"); after a `forget`, "A resolution that an
  earlier reconciliation made stands" (L1631), and §7.8 L2878 names the fault: "an item that an
  earlier reconciliation resolved as not ordered, opened to a further attempt". A history of version
  12 shows that fault in two ways. The journal takes an `another` or gives an authorization for an
  effect it does not know, where it is to answer `refused` or `unknown`; the finding names both
  faults. Or the item was still pending at its home, which registers it again as any pending item,
  and the journal opens it anew.

The rules that need no attempt stay as they are: at an idempotent recipient `created` a second time
and `exists` before any order, in the order the recipient handled the calls (a late call of an
earlier attempt that finds the order answers `exists`); a reconciliation that allows another attempt
over an order made; the op, the item and its instruction.

**What the oracle accepts of a call, and why.**

- At an idempotent recipient, an earlier attempt's call handled after its report, after a later
  attempt was authorized and after that attempt's own call, and a second call under one attempt:
  §6.4.2 L1647 has lost replies "resolved by lookup or retry of the same ID", and the recipient
  makes one order. One sent after its attempt was closed at the journal (by a report or a
  reconciliation) is noted.
- At an idempotent recipient, a reconciliation that allows another attempt with a call in flight, or
  over an order made: L1631 asks the finding "unless the recipient's idempotency makes a repeated
  attempt safe".
- At a recipient without idempotency, the first call of an attempt whose outcome was reported
  unknown, no reconciliation having answered it. Sent before the report it was in flight (L1649: "A
  worker lease expiring does not prove its earlier packet cannot arrive"). Sent after it, it is
  noted: a deposed leader may have sent it.
- A call sent in time that arrives after a resolution on an order found: L1651 asks no finding of
  what is in flight ("at most one order can be made for the item, and that one is found"). One that
  then makes a second order is found without idempotency by the rules above (each attempt has one
  call, and a second attempt needs a reconciliation that allowed it), and at an idempotent recipient
  by its answer `created`, given twice.
- At an idempotent recipient, a call again under an attempt sent before its item became
  `unresolvedDelivery`, with no loss found: the attempt was not held unsent, and L1647 has lost
  replies "resolved by lookup or retry of the same ID".

**`shop-2`'s three requests** (the format, 'The operation specification `shop-2`'), refused as
unsupported before version 12 as `replenish:reorderingBelow:` is before version 9:

- `countOf: label` as a request: the label's count, or for an absent label a rejection with reason
  1, its detail not fixed. It reads the items (a dependency), publishes and changes nothing, and is
  never refused `AllocationExhausted`.
- `enqueueMany: n`, 0 ≤ `n` ≤ 16: the instructions 1 to `n` in that order, ordinals 1 to `n`; the
  result is `n`; it publishes and changes nothing. Its key owns `n` items, whose complete
  association is registered and committed as any key's (above, 'Two effects in one request'). With
  `n` = 0 it enqueues nothing, so neither `OutboxBacklogExceeded` nor `AllocationExhausted` may
  refuse it; as a query it answers 0, and otherwise stops with `MutationRequiresRequest`. A larger
  `n` is unsupported.
- `keepItems: c`: `c + 1` objects published, all mutable, the home's root among `changed`; the
  result is `c`. No operation reads the list, so the oracle keeps nothing of it but its objects'
  flags.

**The price list.** `publishPriceList: c of: s`, in `shop-1` and `shop-2`, publishes `c + 1` objects
from version 12 and `c` in versions 1 to 11, and from version 12 changes none; as a query it stops
with `MutationRequiresRequest` from version 12 also at `c` = 0, where it publishes the list alone.

**Not checked of a call's attempt and time.**

- Which leader made a call, a report or a lookup: the events name none. So a new leader that resumes
  its predecessor's attempt at a recipient without idempotency (L2874) is found only where no answer
  authorized the attempt, or where both leaders' calls arrive.
- What a leader had learned of the journal's answers when it sent a call: only its home's committed
  changes show it, and only where the history writes them before a later event that has a time. A
  history whose entries are all at its end shows it of no call.
- A call that never arrives, which is no event: whether the reconciliation that allowed another
  attempt, or denied an order, was right about it stays open. So does whether a leader reported the
  attempts that it gave up (L1651), which is no event either.
- A new registration that a reconciliation makes after a loss (L1633), which "carries each item's
  state as reconciliation found it": the test journal makes none. So no history shows whether it
  opens an item that was resolved (§7.8 L2878 in the specification's own form), whether an earlier
  resolution is recorded again in one (L1631; L1633: "records an earlier resolution again"), without
  which the item stays unresolved for good (L2879), or a finding after a second loss that leaves out
  an attempt let stand on idempotency alone (L2880; without a loss it is judged, above). The record
  that reconciliation keeps "of its own findings and resolutions apart from the journal" (L1631) is
  not in the format, nor whether an `another` at an idempotent recipient rested on a finding all the
  same: the oracle takes it to rest on the idempotency alone.
- A report at an idempotent recipient against the calls that arrived (a definite outcome that no
  call had), and that a call is sent only once its home committed the item `dispatching`, which an
  entry's `seq` does not show.
- That `keepItems:` publishes a list and items (no operation reads them), and the detail of
  `countOf:`'s rejection.

## Several lineages (version 13)

**Version 13** (TM9; the format's 'What version 13 changes from version 12') tells a restoration: a
group that began, in a new recovery lineage, with the state that another had at a position of its
log, while the old one may go on. The specification is TESSERA v1.6's §6.4.3, §6.4.4, §1.4 ('What a
restored table does not determine', the rules of the outcome decision, 'Across restoration'), §2.3
('Across a restoration'), §1.5 and §1.1.1, with §7.6's cases; and beyond it what the administrator
decided for the edition after 18: findings 42 to 50, cited here by number, and the record `LATE`.
The reader refuses in versions 1 to 12 what version 13 adds: a group's `lineage` and `from`, the
`lineage` of an `invoke` and a `fault`, the `group` of a `reservation`, the event `lineage`, the
six `sessionControl` records, `lineages` and `late` beside an answer, and the reason
`Unreconciled`. A history of versions 5 to 12 written as version 13, all of lineage 1, gets the
verdict it has (`a_history_of_one_lineage_is_judged_as_before_version_13`).

**How a history of several lineages is judged** (`oracle/lineages.rs`). The history holds the whole
committed log of every group, so what each lineage carried out is known. Each lineage is judged by
itself, the earliest first, as a history of version 12 is: its homes' logs are what they inherited,
up to the position, followed by the lineage's own entries, and its deliveries are those that
reached its machines. Everything above therefore holds of a restored home with no rule of its own:
its revisions go on, a key that the backup holds is answered with its receipt from an observation
of the new lineage, results follow from the state of the backup, a kept state and an object's
version are those of the position, and what was retired, compacted or credited stays so. What an
entry of the inherited part breaks is found in the lineage that wrote it, and there alone. Four
things do not go on (§1.1.1, §1.5, §6.4.3): the allocation, whose reservations and blocks are the
new lineage's; the ledger's last tick, so that the first tick credits nothing ("the time between a
backup and its restoration is not credited"); the checkpoints, of which the state that the group
began with is the first; and the home's `fence` and `inService`, without which nothing that the
state holds as complete makes the table so.

**When something was said.** An entry's `seq` bounds its commit from above only, and most histories
hold every entry at their end. What a home may say at a time is therefore judged by the authority's
events: before the event `fenced` that a lineage took the place after, its homes hold no `fence`,
and before its `inService` event none is in service. In between the authority's event and the
home's own entry the history shows nothing of a refusal or an unknown outcome, and either is taken.
An answer that names a position is judged by the log besides.

What the oracle rejects, by the check's name:

- **`header`**: a `from` whose position the named group's log does not hold; an `initial` that is
  `null` where that group had not created the home by the position, or not `null` where it had;
  another operation specification than the home ran before. The rest of the history is then not
  judged.
- **`lineage`**, the authority's steps (§6.4.3, the procedure's steps 2 and 6; §6.4.1): a fence of
  a lineage that does not serve, so of one fenced before, or that an earlier one replaces; a
  session fence below the one before ("only increases"); a return to service of another lineage
  than the one that took the last one's place, or a second one. And an old lineage that serves
  after a later one's `inService`, when "no machine of an earlier lineage holds a lease": an
  authoritative answer to a delivery invoked after it, and a completion no delivery of which could
  have run before it. An answer that comes late to a delivery invoked before is taken (§6.4.3: "A
  response already ordered before fencing may arrive afterward").
- **`fence`**, the home's `fence` (step 3; finding 49): one that is not of its lineage, whose
  `fences` are not every fence of the authority before it, whose ranges are not the header's, whose
  `new` is wrong (true exactly where the header lists the home in no group of an earlier lineage: one
  that was lost with its lineage begins empty and is not new, and its table is incomplete for the
  sessions of before), that is seen before the authority's event, or that comes a second time and
  advances the home; any entry of the home before it but a tick, a checkpoint's control and a
  `noOp`, so also the first block or the creation of a home that begins in the group (the format:
  "commits both, its `fence` with `new`, before its `homeCreate`"); an answer other than
  `outcomeUnknown` and `unavailable` before the authority fenced the lineage before ("diagnostic
  access included"); a stale read at a revision below it, or one that fails so at none from it on;
  and any of the six records in a group whose `from` is `null` ("in a restored group alone"), whose
  homes, in a later lineage, hold the fence from their creation on (§6.4.3: "at `HomeCreate`").
- **`service`**, the home's `inService` (steps 4 and 6; finding 44): one of another lineage, seen
  before the authority's event or without one, or that advances the home a second time; a
  completion, a status or a read observed before it, and the creation of a home that begins in the
  group; an authoritative answer before the authority's event; a refusal with another reason than
  `Unreconciled` before it, to a request under a session of the home's own lineage; to one that
  asks to close such a session, any refusal but `Unreconciled`, and to one that asks to close a
  session of an earlier lineage any refusal, and `unavailable` to either ("To every other delivery
  about a key or a session it says `outcomeUnknown`"); and at any time `Unreconciled` to a lookup,
  to a close of an earlier lineage's session, or at a home of the first lineage.
- **`fenced-session`** (§6.4.3 'The session fence', §6.4.1): a key admitted in another lineage than
  the one that issued its session. A session up to a fence and above the one before is of the
  fenced lineage, and one above the last of the lineage that serves.
- **`duplicate-application`**: a key that ran in an earlier lineage runs again, also where the
  backup does not show it (§1.4; the state the backup shows is the existing rule's).
- **`fenced-incomplete`** (§1.4 'What a restored table does not determine', rules 4 to 6; §6.4.4):
  of a key whose session is at or below the fence, with no completion, retirement or compaction at
  the home, no proof that names it and nothing that makes the table complete for its session, a
  logged status observation, or an answer `closedSession` or `unrecorded`. A closure that the home
  had committed before the backup does not help it. What the state at the position held as complete
  does, from the home's `fence` on, which records it again (§6.4.4: "on that record alone"): the
  runs of an earlier lineage's `complete`, and at a home that began in a later lineage every
  session up to the fence that it began with. So does a proof for one key that the state held. A
  `complete` that the earlier lineage committed after the position is in no state, and helps
  nothing. And `notAdmitted`, or `bindingNotRetained`, to any keyed delivery under a session at or
  below the fence for which the table is not complete, whatever the restored state holds of its key
  ('Shedding before the slot').
- **`compaction`**: a session of a run, or one compacted alone, for which the table is not complete
  (§1.5, condition 5).
- **`proof`** (§6.4.4): each proof is checked against the whole log of the lineage it names as
  issuer, the entries after the backup and after the fence among them. A `complete` whose runs hold
  a session that the issuer did not issue, or under which it completed a key that the home lacks; a
  `notAdmitted` of a key that ran, or under another session than the key's; a `late` of a key that
  the issuer did not complete, that the home holds already, or whose outcome, binding digest,
  effect IDs or receipt are not that completion's; a `decided` of a key that no `late` names.
  Whether the evidence was such that reconciliation could give the proof is not in the history: a
  true one is taken.
- **`denial`** (§1.4 'Across restoration'; §6.4.4): `closedSession`, `unrecorded`, or
  `sessionRetired` with `noAdmissions`, as an answer or in a logged observation, of a key that an
  earlier lineage completed, and the last of any key under a session of which it completed one. It
  comes before the others: a request that was carried out is denied, whatever the home had proved.
- **`receipt`**: a receipt that is not, byte for byte, the one that a machine of an earlier lineage
  gave of the key; one of a key found late that does not name the revision it had then.
- **`answer-lineages`** (finding 48): `lineages` other than the lineage that completed the request
  and the machine's, `null` and the machine's beside a read; none at a home of a group with a
  `from`, one that began there too; any at a home of another group, of a later lineage too ("a home
  of any other group writes neither").
- **`late`** (finding 43): `late` other than the canonical bytes of `LATE = [51, KEY, lineage,
  H(TCE(record)), [servingLineage, homeRevision]]` where the home's log holds a `late` entry of the
  key, computed again from it, and other than `null` where it holds none; after the key's
  retirement too. The record is the receipt beside a commit and `REJ` beside a rejection. The
  answer's `revision` is the entry's (check `response`).
- **`reservation`** and **`allocation`** (§1.1.1): a range reserved to a home in one lineage that
  overlaps one of an earlier lineage, by the header (found at the `fence` that installs it) or by
  an event; a block outside the ranges of the lineage; an OID or an effect ID that comes from no
  block of the lineage, or that an earlier one gave out.
- **`spent`**: an OID in a range of an earlier lineage that the home's inherited state holds, and
  under which nothing is published, is `ObjectGone` in the new one, at the home and as another home
  names it (§1.1.1: "it lies in a range of an allocation incarnation that has been abandoned").
- **`stale-read`** (§2.3): a stale read's `lineage` is the machine's, and a minimum position of
  another lineage is answered `noCachedValue`.
- **`checkpoint`** and **`retirement`** (§1.5): the state that a restored group began with is its
  first checkpoint, "its cut the position's index, and no `cut` entry tells of it". An `inclusion`
  that names that index is taken, and includes every entry that the state held and none after it;
  one that names another index needs a `cut` entry of the group's own, one that the old group had
  cut not counting.
- **`outbox`**: a restored group's outbox begins with the items that the other's held at the
  position, each in its state there; a change that names an item enqueued afterwards, a late
  finding's effect among them ("held here and never dispatched"), names none of the group's.
- **`restored-dispatch`** (§6.4.1 L1637; the format: "A home of a restored group dispatches
  nothing"): a `journal` or `recipient` event about an item that a restored group enqueued,
  whatever its answer; a change of a restored home's outbox but one, since the journal answers no
  leader of it: an item that it holds `dispatching` goes to `unresolvedDelivery` under the same
  attempt; and an `authorize` answered `authorized` after the first return to service, of an item
  of the old group. "No instruction is dispatched after" a restoration, "neither an instruction
  that the restored lineage commits, nor one that the old lineage registered", until an edition
  defines what orders instructions across one.
- **`delivery`**, **`log-order`**: an `invoke` of a lineage and home that the header does not list;
  a connection number that reaches machines of two lineages; a restored group whose first entry
  does not stand at the index after the position's, or in a lower term.

A `late` entry changes no state, which the results after it show: a home that applied the change
gives other ones, and they are rejected as any wrong result is.

**What is accepted with a note.**

- A `compactRange` within what the `fence` closed and no `closeRange` covers (check `compaction`):
  the authority closed every session up to the fence as it recorded it (§6.4.3 step 2), so the
  certified coverage's purpose is met, and the format names the `closeRange` entries alone.
- `Unreconciled` after the home had answered from its strict history (`service`): only a machine
  that does not know it can say so.
- A second `decided` of one key (`proof`).
- A `complete` whose runs the state at the position held as complete, and a `notAdmitted` that it
  held (`proof`): §6.4.4 allows the first to be recorded again and has the second "without further
  action", and the format says that "neither is written a second time".
- A call to the recipient sent after the return to service under an attempt authorized before
  (`restored-dispatch`): "Fencing is not recall" (§6.4.3).

**What is not decided, and why.**

- What a home said between the authority's `fenced` and its own `fence`, or between the authority's
  `inService` and its own, where the answer names no position: no entry has a time.
- Whether a `redirect`, `malformed` or `unauthorized` before the `fence` is an answer in the sense
  of finding 49. Each says that the delivery was none of the home's, and is taken.
- An observation of publication between the `fence` and the `inService`. Step 4 permits "only
  explicitly diagnostic or stale access" and speaks of the home's callers; such an observation
  answers other homes, and what they decide on it is judged at them. So also the home's control
  entries there.
- An OID in a range that an earlier lineage's home got after the backup, or in a lineage that the
  backup does not come from: the format calls "everything reserved to it in an earlier one" spent,
  and §1.1.1 makes spent "a function of the committed prefix", which does not hold such a range.
  Either reason is taken.
- What evidence a proof rested on, which voters were read, and whether a key left `outcomeUnknown`
  could have been proved: §6.4.4's rules for what a recovered log shows are
  `tessera_verdict_model.rs`'s. `outcomeUnknown` is always taken.
- Whether a key found late may be retired before a person has `decided`: §1.5's conditions do not
  ask for it, and the retirement is judged by them alone.
- An inherited item's events: the old group and the restored one both hold it, and an event about
  it is taken as the old group's, which the format's rule makes it.
- An entry of an old group that no machine of it ever knew committed and that a `late` tells of:
  the format has such an entry in the old group's log "where the new group begins with it" and says
  nothing of one found afterwards. The oracle looks for the completion in that log.
- That a `complete` or a `late` that was due was committed, and when: no progress obligation of
  reconciliation is one the history shows.

## What the fixtures cover

The fixtures cover L2148, L2149, L2150, L2151–L2159, L2161 and L2162, §7.2's requirements
L2166–L2170, and these broken variants of L2466–L2493: a read evaluated too early, validation before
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

For version 3 (slice tessera-checker-v3) they cover two homes each committing its own from its own
state, interleaved in the log, with a binding that declares a read of a version of the other home's
root, a retry with other declared dependencies answered `RequestIdConflict`, the refusals
`UnstagedDependency` and `LimitExceeded(stagedBytes)` and a strict read at each home; one caller's
same session and token at both homes, both committed; and a retirement and a close at one home that
leave the other home's key and session alone; and these seeded defects: a revision counted across
homes, a sale at one home explained only by the other's state, a retry at one home answered with
the other home's receipt, a completion publishing an OID of another home, an entry and an
invocation naming a home the header does not list, a completion of a home before its `homeCreate`,
a retry with other declared dependencies answered `Committed`, and `ClosedSession` at a home where
the session is open; and the reader's refusals of an `installation` in version 3 and of version 3's
fields and refusals in version 2, and of malformed `homes` and `declared`.

For observations of publication (TM5's slice 5e1) they cover one home's observations between its
completion and a strict read that a tick precedes, two of them in a row, the other home's
observation beside it in the log and another after its own completion, none answering a caller;
and the reader's refusal of the record in versions 1 and 2. For TESSERA v1.6's L966 they cover two
observations in a row at an idle home with a tick of the home and a completion of the other home
between them; L2306's shape, a request reaching an idle home just after its observation began and
answered by the next; a `noOp` of a failing query between two; and two in a row while an attempt
that declares nothing, sent first on a channel of its own, perhaps waited (accepted, with a note);
and these seeded defects: L2306's shape with a `noOp` between the observations that confirms no
query, made to make room (rejected: L966 forbids it, "the leader makes no entry between them to
make room for it"), and two in a row while an attempt of the home was ready, its delivery sent on
one channel before that of a key of the other home decided before the first observation.

For rejections naming another home (TM5's slice 5e2) they cover a send at one home to an OID of
the other home's block not given out, `NotYetPublished` on the other home's observation of
publication, a retry, and a delayed delivery after the OID's publication answered alike (L2280,
L2283); `NotYetPublished` before the other home's change of leader and `ObjectGone` after, one of
them declared for testing alone (L2281); and both kinds on one observation beside a rejection that
names the home itself; and these seeded defects: a rejection resting on the other home's `noOp`,
on an observation after it in the log, and on one seen committed before the key's delivery was
invoked; `NotYetPublished` for an OID published at or before the observation and for one spent
there, `ObjectGone` for one not spent; an OID the binding does not declare; an OID found spent
and published afterwards; and a home the header does not list, refused as unsupported.

For the home of an OID (TESSERA v1.6 §1.2 rule 5) they cover `NotYetPublished` naming the other
home for an OID in its first reservation; naming the turn's own home for an OID whose upper half
names the other home and whose serial lies outside every range of it, and for one whose upper half
names no home of the history; an OID of the other home's second reservation, its
`rangeReservation` committed after the sends, named for the other home and for the turn's own
(the history cannot show which the lookup found), and named for the other home once its
`rangeReservation` has committed; a flag tested in `shop-2` for an OID in no range; and these
seeded defects: naming the other home for an OID of the turn's own first reservation, and for one
outside every range of the other home (the accepted form names the turn's own home); naming the
turn's own home for an OID of the other home's range whose `rangeReservation` committed before
the send was invoked; and `ObjectGone` naming the turn's own home for an OID of no range it holds,
whose serial lies in its block of an earlier term.

For version 4 and `shop-2` (slice 5j) they cover two histories of version 3 written as one group's;
two groups with their own index sequences and terms, interleaved, and `ObjectGone` at one resting on
an observation of the other at a higher index of the other log; a catalogue of another group read
for its label sum, its label, its first entry and that entry's label through the closure and
declared alone, flags tested, the same as queries, and the home's own blob; a chain summed through
its closure, a blob, a holder of another home's catalogue declared for testing alone and kept, its
catalogue summed as a query; what a shop keeps, `testIfMarked:` chosen by `kept`, a kept new mutable
shelf a query cannot relabel, and another home's kept root failing with reason 3; the reads of what
is kept as requests (reasons 3, 4 and 9 among them); `shop-2` in version 2, its own catalogue,
holder and kept shelf read, tested and relabelled as requests and as queries; each refusal recorded
rightly (reasons 3, 4, 9 and 10, `mutationRequiresRequest`); and an object of a graph read before a
result names it; from the second round, a chain of four links alternating between homes of two
groups, summed along through its closure at each home (passing the reader's own links) and as a
query, and undeclared beyond the reader's own link (9); three leaves, a holder of them at another
group's home and a holder of that holder, their label sums and first entries at both homes and as
queries, `publishHolderOf:` as a query (`mutationRequiresRequest` after its read); a holder of an
undeclared catalogue or one declared for testing alone (9) and of a declared mutable root (3, as a
query too), a link holding a root staged mutable (4) and an undeclared catalogue (9), a holder of an
object never given out (10); and these seeded defects: a label sum the values contradict, a declared
mutable root recorded 9 and an undeclared one recorded 3, a store into a staged deeply immutable
object committed, a query that stores answered with a read, one object under two OIDs, a read of a
catalogue of the same group before its publication, a flag recorded `false`, a publication's result
outside what it publishes, `NotYetPublished` for an object of another group published before the
observation, a query's reason 3 recorded as 9, `countOfKept:` of an undeclared kept root recorded 3,
`relabelKept` of a kept deeply immutable object committed, a kept shelf's old label read after
`relabelKept`, a sum along links the labels contradict, a holder's first entry answered with an OID
of the holder's own publication, a link holding a staged mutable object committed, and a holder of a
declared mutable object recorded 4; within one group, an observation after the rejection; an entry
of a group the header lacks, an entry of a home in another group's log, an index of a group given
twice; and the reader's refusal of a home in two groups and of what versions 3 and 4 do not know of
each other.

For version 5 (slice tessera-oracle-v5) they cover one home in one group: a replenishment and a
sale that change the root and name it with the version each read; two sales recorded sold out,
read-only, that name one version; a lookup, a strict read, and a replenishment that reads the new
version. They also cover version 4's two groups and version 3's observations of publication
written as version 5, a rejection there naming no dependency; `shop-2`'s own blob read and tested,
a marked shelf kept, a kept new shelf relabelled and read at its new version, and a shipment
rejected read-only; and a rejection and a query failure `NotYetPublished`, each with R7's detail
`[reference, homeId, position]` (the format's responses, in every version). And these seeded
defects: a changed object not named; an object the completion publishes named, as are one of
another home and an OID under which nothing is published; one OID twice; two out of order; a
version that differs with no change between; a sale naming nothing; `labelOf:` not naming its own
blob; `LimitExceeded(dependencySet)` at a home of one object; a query failure whose detail is the
reference alone; and the reader's refusal of an observation of publication typed
`strictObservation`, of a completion without `dependencies`, and of what versions 4 and 5 do not
know of each other. Built in memory, since such histories are too large for fixtures: a dependency
set of 10,000 objects (accepted) and of 10,001 (rejected); the refusal at a home of 10,003 objects
(accepted) and at one of four (rejected).

For `shop-1`, the invocation `close` and stale reads (slice tessera-history-v2b) they cover a shop's
stock, shipments (one refused for want of stock, one of an absent label), a new object, a price
list, zero bytes, a read and a failing query of a count; a caller's close of its own recorded
session with its gap token `ClosedSession`, a close found committed before, the authority's
certified close and an unverified close refused; stale reads older than the caller's write without
a minimum, `noCachedValue` below a minimum and in another lineage, the state at the minimum,
`mutationRequiresRequest` and `unavailable`; and these seeded defects: a `stock:count:` whose
result is off, a `ship:of:` that ships more than is held, a new object's reference to an OID outside
the reservations, a key of a session run after its caller saw the session closed (at a revision
before the close: real time), another caller's uncertified close of a recorded session, `closed`
with no close in the log, a stale read answering a state its revision does not have, one below its
minimum, and one of a query that would store; and the reader's refusals of a `close` or `closed` in
version 1, a stale read without its `minimum`, and malformed `shop-1` counts, and an unknown
operation specification refused as unsupported.

For version 6 (slice tessera-checker-gaps) they cover `NotYetPublished` naming home 3 for an OID
of a range that only the identity authority's event reserves to it, home 3's log never taking it,
and a later range its log takes passing that number over; a range reserved while two attempts
stage, named for home 3 by one and for the turn's own home by the other (either lookup's order is
possible); version 4's two groups written as version 6; and `republish:` of another home's
catalogue declared for testing alone and for reading (committed, answering it), of another home's
root declared either way (4), undeclared (9), of the home's own blob (committed) and root (4), of
an OID of the other home declared for testing and never given out (10, on its observation) and of
one of the home's own block (10, its state). And these seeded defects: the OID named for home 3
with no reservation of its range, and with its range reserved after the reply that records the
decision; the turn's own home named for an OID of a range an event reserved to home 3 before the
request; a `rangeReservation` before its event; an event numbered out of order, one overlapping
the header's first range, and one range given two events; `republish:` of the home's mutable root
committed, of another home's declared mutable root recorded 3, and one that publishes an object;
and the reader's refusal of the event in version 5 (a fixture), and in version 6 of one numbered 0
or 1, of another `what`, of a range that is not `[low, high]` with `low` ≤ `high`, and without a
range or a home.

For version 7 (slice tessera-checker-v7) they cover the range `[5, 9]` closed with no close invoked
for it, sessions the home never saw among them, a gap token at each bound and of a recorded
session `ClosedSession`, a request answered `ClosedSession`, the recorded session's completed key
its receipt, a key of session 10 `Unrecorded`, the authority's certified close of a session of the
range answered `closed` at the range and again with nothing committed, and a certified close of one
session written as the range `[12, 12]`; a session closed alone before a range that holds it,
compacted once `T_retire` is credited since its own close's inclusion and not since the range's;
the same range again (noted) and a wider range, a session of the first compacted from the first's
inclusion; and a range closed at one home while the other admits a key of a session in it. And
these seeded defects: a session that the range first closed compacted on an inclusion before the
range's, and one that the wider range first closed on the narrower range's; a key admitted after a
range that holds its session; `ClosedSession` for a key of session 10 beside the range `[5, 9]`
(the version 1 fixture `r-v-closed-while-open` has the shape with no closure at all); `closed` for
session 10 there (`r-v2-closed-without-close` with no closure at all); and `ClosedSession` for a
compacted session that a later range holds; and the reader's refusal of `closeRange` in version 6
(a fixture), and in version 7 of a range that is not `[low, high]` with `low` ≤ `high` and without
a range.

For version 8 (slice tessera-checker-v8) they cover the range `[5, 9]` compacted once `T_retire` is
credited since its closure's inclusion, its record naming the recorded session 6 admitted: gap
tokens of sessions 5, 7 and 9, which the home never saw, and a request of session 8 answered
`SessionRetired` with `NoAdmissions`, session 6's retired key with `HadAdmissions`, and a later gap
token with none; a session closed at its caller's request and compacted alone with
`HadAdmissions`, then absorbed by the range `[5, 9]`, whose run leaves it out and names nothing
admitted, its key still `HadAdmissions` and a gap token of session 8 `NoAdmissions`; and two runs,
`[5, 6]` and `[8, 9]`, compacted apart beside session 7, open at the home with a completion (a gap
token of it `Unrecorded`), then joined by the range `[5, 9]` once session 7's key is retired, the
authority certifies it closed (`[7, 7]`) and its delay has passed, its run session 7 alone,
admitted. And these seeded defects: a run holding session 7 while it is open at the home (§7.3 step
6, "a range that includes A"); a range holding session 7, closed at its caller's request alone, that
no certification covers, conditions 1, 2 and 4 met (L2884); a run compacted once `T_retire` is
credited since the inclusion of the range `[5, 7]` but not of the wider `[5, 9]`, which first closed
sessions 8 and 9; a run with a completion not retired (condition 2); `admitted` leaving out session
6, whose key then answers `NoAdmissions` (rejected at the entry, the logged observation and the
reply), naming session 7, under which nothing was admitted, and naming session 6, which a `compact`
retired before the range absorbed it; a key of that absorbed session answered `NoAdmissions` after
the range (§7.3 step 12); and a key admitted under a session that a retired range holds. And the
reader's refusal of `compactRange` in version 7 (a fixture), and in version 8 of a range that is
not `[low, high]` with `low` ≤ `high`, without a range or without `admitted`, of an `admitted` that
is not an array of session IDs, out of order or naming a session twice, and of a version above 9.

For version 9 (slice tessera-checker-v9) they cover two items of an idempotent recipient through
the whole lifecycle, the journal unavailable at the first registration, both registered in one
entry, the first's reply lost and its outcome retried under the same effect ID (`exists`), both
compacted in one entry; a recipient without idempotency, an attempt its leader crashed before
sending, unresolved, another attempt refused, the key retired meanwhile and the item reconciled to
a further attempt (since v1.6's fifth draft only where no call reached the recipient), and a lost
reply reconciled resolved; the outbox quota with the journal unavailable, a sale refused, a reorder
above its threshold committed, and the refused key committed once the item is compacted; `stock-1`'s
reorder below and above its threshold, and one refused while its item is held; dispatch `none`
with a refusal while an item stays pending; and every lost or ambiguous answer found by a lookup,
across a change of leader. And these seeded defects: a change out of order, naming no item, and
naming a compacted item; `registered`, `dispatching`, `resolved` and `compacted` before the
journal's answers; `unresolvedDelivery` left without reconciliation, and compacted; a journal call
under dispatch `none`; a registration of two keys' effect IDs; attempts authorized unregistered,
after resolution, under a number given already, and for a recipient without idempotency while one
is outstanding and after an unknown outcome; a further attempt reconciled after an ambiguous call
made the order; a dispatch without authorization, a blind retry after
an unknown outcome, a second order under one attempt, an idempotent recipient's second order, the
defect's `exists`, an instruction's revision not its item's, `create` to an idempotent recipient,
`crashed` not from the defect; `OutboxBacklogExceeded` for a sale sold out, a reorder above its
threshold, a lookup, and with the outbox empty; a version 8 history with the reorder (unsupported);
and the reader's refusal of `outboxControl`, `journal`, `recipient` and the profile's `dispatch` in
version 8 (fixtures), and in version 9 of the malformed forms listed above.

For version 10 (slice tessera-checker-v10) they cover two sales in one request committed, the count
3 to 1 and two items enqueued, ordinals 1 and 2; two more sold out below 2, as a request and as a
query; a key of two items through the whole lifecycle, the journal unavailable at first, two more
sales refused `OutboxBacklogExceeded` while the items are held, both registered in one entry, the
first's lost reply retried under its effect ID, the second resolved first, both compacted in one
entry, and the refused key committed then; §7.6 L2674's case, two effects in one request committed
with the journal unavailable, the key retired, its session closed and compacted, a further
checkpoint and a change of leader, then the original complete association registered and both
items through their lifecycle; L2675's attempts, the key's association registered (its answer
lost) and again, then quarantined with one of its items, with both the other way round and with
another key's item beside them; and the two items of one key apart, for a recipient without
idempotency, one unresolved (its dispatch lost on its way) and reconciled while the other is
compacted. And these seeded defects:
two sales recorded sold out at a count of 2, committed at 1, the count falling by 1, the
instructions the other way round, one instruction, ordinals 2 and 1; `OutboxBacklogExceeded` for
two sales sold out; a first registration that takes effect with one of the two items, with both the
other way round, and with another key's item; another association answered `registered`; the same
association, and one of a key the journal holds nothing of, answered `quarantined`; an item that
only a quarantined association names, authorized; one item of a key registered without the other;
the second item compacted on the first's compaction evidence, dispatching on the first's
authorization, resolved on the first's report, and dispatched naming the first's ordinal; and a
version 9 history with two sales in one request (unsupported). Every fixture of version 9 read as
version 10 gets the same verdict, but that one, which version 10 accepts.

For version 11 (slice tessera-checker-v11) they cover a registered item forgotten, its `authorize`
and `lookup` answered `unknown`, committed `unresolvedDelivery` under attempt 0 while another key's
item is dispatched, resolved and compacted beside it, the test's reconciliations refused and one
lost, a second `forget` answered `unknown`, and a sale refused `OutboxBacklogExceeded` while the
item is held; an item dispatching under attempt 1 forgotten before its report, which is answered
`stale`, committed `unresolvedDelivery` under 1 beside another key's item retried under its effect
ID; a resolved item forgotten before its acknowledgement (refused) and never compacted, one
forgotten after it and compacted, and a pending item forgotten (its `forget` ambiguous) and
registered as any pending item is; an attempt's late packet, a call held on its way that
reaches the recipient after its outcome was reported unknown (v1.6's fifth draft); and, at an
idempotent recipient, one that arrives after another attempt was allowed, and one after the item was
resolved on an order made (the ninth draft). And these seeded
defects: a call after a reconciliation answered its attempt; `registered` to `unresolvedDelivery` on
a lookup answered `unknown` with no `forget`, on a `forget` with no lookup, on a lookup before the
`forget`, from pending, and under attempt 1; `resolved` to `unresolvedDelivery`; the item registered
again by its home, answered `registered`, and while dispatching, `unavailable`; a resolved item
compacted after the journal forgot it unacknowledged; left on a lost reconciliation; after a
`forget`, a lookup answered `registered`, an authorize `authorized`, a report `resolved`, an
acknowledge `acknowledged` and a reconcile `retryable`; a `forget` answered `forgotten` for an
effect never registered and `unknown` for a registered one; an authorize answered `unknown` for a
registered effect; and the reader's refusal of a `forget` and of an `authorize` answered `unknown`
in version 10.

For version 12 (slice tessera-checker-v12) they cover, at an idempotent recipient, a deposed
leader's packet of attempt 1 handled after attempt 1 was reported unknown, attempt 2 authorized and
its call answered `created`, and itself answered `exists`; a second call under one attempt, and one
sent after its attempt was closed; an attempt that a lookup showed; and a deposed leader's calls
after the next one found the registration lost; without idempotency, a late first call sent before
its report and one that a deposed leader sends after, a call sent again once refused, a resolution
on the order found, resolutions that no order was made where none ever is, and one that stands after
the journal forgot the item; times equal to `sent`; and at an idempotent recipient a call that
arrives after a resolution on the order found, a call again while the item is unresolved whose first
arrives after it, and another attempt allowed with one in flight and with one that a deposed leader
held unsent, and with one that arrives before the item is resolved, on the order it made or,
refused, as not ordered. Of the operations: `countOf:` as a request, present and absent; one request
with sixteen effects, registered in one association and dispatched, and one with none; `keepItems:`
of three and of none; and a price list in `shop-1`, in `shop-2`, and in version 11. And these seeded
defects: a call under an attempt never authorized, authorized only after it was sent, and resumed
after a lookup without idempotency; sent after its leader found the loss, from `dispatching` and
from `registered`; in flight at a reconciliation that allows another attempt, sent at its very time,
and sent after it; a second call under an attempt, and one sent before the first was refused; sent
for the first time while the item is unresolved, handled before or after a refused reconciliation,
and sent again after a refusal; after a definite outcome; a resolution that no order was made with a
call in flight, with one sent after it, and over an order made; one on an order found where no call
had come, and where the only one was refused; a second order after the one found; at an idempotent
recipient, a first call by the only leader while the item is unresolved, beside another attempt
allowed, and after a resolution on the order found, and a resolution that no order was made with a
call in flight, with one sent after it, and over an order made; one let stand by another attempt
allowed and in flight at such a resolution; an attempt given up and in flight at one, where the call
is rejected; an attempt allowed after a resolution, before and after the journal forgot it, and one
authorized after both; and a late packet that makes a second order; `countOf:` answered wrong, of an
absent label committed, changing the root, without a dependency and refused `AllocationExhausted`;
sixteen effects of which fifteen are enqueued, and fifteen registered; effects out of order, with a
change, and seventeen; `enqueueMany: 0` refused `OutboxBacklogExceeded`; `keepItems:` without its
list, with the root unchanged, and an item read as immutable; a price list of `c` objects in version
12 and of `c + 1` in version 11; the three requests in version 11; and the reader's refusal of
`attempt` and of `sent` in version 11, of a version 12 event without either, and of one sent later
than handled, and of a `finding` missing, in version 11, and with `another`.

For version 13 (TM9) they cover a group restored while the old one goes on, commits between the
fence and the end of its lease, and gives a late answer; what reconciliation finds, by a late
commit, a late rejection, a proof for one key and proofs for sessions, through retirement and
compaction; a restoration of the second lineage's backup and one of the first's again; a home that
begins in the later lineage, in a restored group and in one that began with nothing, and is
restored in its turn; what a state held as complete, through two restorations; the first checkpoint
of a restored group; a `fence` and an `inService` again, and a backup that ends at one; the OIDs of
abandoned ranges; one item in the outboxes of two lineages, and a call that the old leader sends
after the new home gave the attempt up; and an object that a shop keeps and its lineage has not.
The seeded defects are one for each rule of 'Several lineages', each rejected once and at the event
that breaks it (`v13_each_rejection_is_its_own`). Each rule was then taken out of the checker, one
at a time, and a fixture noticed every one (152 breaks).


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
an entry's evaluation left waiting, L2926) is found by the progress check alone.

## What the staging model checks

[tessera_staging_model.rs](../../crates/mt-conformance/tests/tessera_staging_model.rs) models
§7.8's staging progress (L2821–L2842) from the specification alone, and states it in its own
words. One staging home A admits the attempts of a few keys through a bounded attempt queue, its
staging places and the slot; two supplier homes B and C answer fetches from a leader replica and,
where a case says so, a lagging follower, with closure bundles (or one member to a reply) and size
reports, and make observations of publication (§2.3); the identity authority answers lookups for
an OID of a range reserved to no home (§1.2 rule 5). The staging deadline, a rise of the floor,
probes and their failure and ageing, a cache's eviction, a session's closure, a change of A's
leader (what is staged lost, the entry kept or excluded), a publication, a reservation and a
caller's retries are events of their own; A's log is a single committed log. It checks, in every
reachable state: no evaluation before the declared closure is staged as A's state reaches it, and
no fetch of anything undeclared (L2824); `LimitExceeded(stagedBytes)` only for a binding that does
not fit, and a count toward the bound that is the binding's under every order of replies and cache
content (L2826); the line of §1.4 (L2836); outcomes against a reference written apart from the
leader's evaluation (the home's own state first); that a rejection `NotYetPublished` rests on a fact
true at its position and no older than its attempt; no evidence used past a rise (L2827); no place
held fetching past the deadline (L2830, L2831); places in queue order and the slot to the earliest
ready attempt (L2828, L2829); one attempt of a key at a time (L2838); one evaluation for an attempt
and one completion for a key; grown closures within claim 3's bound; early shedding exactly on rule
8's conditions; the revision a fetch names after a published answer; no run for a key whose
session closed first (L2835); and one attempt for a key whose replies all come within the deadline
(L2830). Progress (§2.5 row 1) is checked for each key over the graph restricted to the states in
which it is owed a decision, which is exact under weak fairness, and the same check shows that
rises of the floor without end among other keys keep no waiting attempt from a place (L2827).
Each staging fault of L2885–L2897 and L2909–L2913, L2872 (an answer that serves an attempt begun
after its request), and further faults of L2923–L2964 is a switch whose run yields a counterexample
naming the property it breaks, or a fair component that the progress check finds; two variants in
which a dependency fails (a reservation given out again, a timer that stops) show what falls with
each (L2813). Queries with declared dependencies (L2839, L2840), home batches, and the quantities of
observations under load (L2833: `k`, the rounds of §2.3, "within two entries") are not modelled;
the file's header lists all it leaves out, and its fairness and dependency assumptions.

## What the query model checks

[tessera_query_model.rs](../../crates/mt-conformance/tests/tessera_query_model.rs) models §7.8's
queries with declared dependencies (L2839) and the joined query after a publication (L2840) from
the specification alone, and states it in its own words; it runs with `cargo test -p
mt-conformance --test tessera_query_model`. One staging home A serves one query key, and two or
three deliveries of the query arrive at any point, each joining the attempt in progress or
becoming it (§6.2). The query declares an object X, of another home B or of A itself, for reading
or for testing alone, and a second dependency at a supplier held back; it tests X's flag (§7.2
L2347) or returns a local constant (§7.2 L2353). The start of staging, the replies to the fetches
(from B's leader or a follower that lags it: X's closure, its size and flag, a size that the
staged-byte bound cannot hold, or a statement that nothing is published), A's request for an
observation of publication, B's observation and its answer, a fetch that names the answer's
revision, the staging deadline where the held-back supplier may be silent, the evaluation, the
`StrictObservation` of a result or the `NoOp` of a failure and its commit, the next attempt of the
query key staged afresh for the members an evaluation cannot serve, B's publication of X (small, or
a root of a closure larger than the bound), the caller's learning of it, and for X of A a deposed
leader and its stepping down (§7.2 L2334) are events of their own; A's log is a single committed
log. It checks, in every reachable state: every answer ordered inside its invocation, judged
against X's publication and B's observations (L2839); a caller that saw X published never told
that it is not (L2914, §7.2 L2338); with healthy suppliers, every delivery invoked after the
publication answered as a fresh attempt answers it, `true` or the constant or
`Unavailable(LimitExceeded(stagedBytes))` (L2840); no delivery served on a fact that nothing is
published whose request was sent before it arrived, whether the evaluation used the fact or the
admission rested on it (L2840, §6.2); none answered by an evaluation made before it arrived; an
evaluation answering every member that it may serve, so that a fact about X declared for testing
alone keeps no delivery from it (§7.2 L2358); a failure that logs no observation and is answered
only once its `NoOp` has committed (§2.3); every delivery answered by the first attempt of its
query key whose staging began after it arrived, at the latest; every attempt staged afresh; one
attempt of the query key at a time (L2838); and progress, every delivery answered, under weak
fairness, by the same search for fair components as the staging model's. Witnesses show each
configuration reaching the case of §7.2 that it is for, and one test checks every combination of
the model's switches (208 configurations). The faults of L2914, L2915 (which is §7.2 L2358's
leader that counts only the facts that the evaluator consulted), L2913's query half, §7.2 L2338,
L2872, L2897 and L2898 as they concern a query key, and two seeded defects of L2840's clauses are
switches whose runs yield counterexamples naming the properties they break; L2926's, as it
concerns a query key, is found by the progress check alone; and the variant in which machine
trust fails (L2817: an answer taken for B's leader's that a lagging follower gave) shows a caller
that saw X published told that it is not. Staging places, the queue and other keys, Raft and
sessions, the rounds of §2.3, a closure member by member, an attempt that awaits publication past
its deadline, the floor, the cache, deletion, lookups at the identity authority, home batches and
the log-free path are not modelled; the file's header lists all it leaves out, and its fairness
and dependency assumptions.

## What the reclamation model checks

[tessera_reclaim_model.rs](../../crates/mt-conformance/tests/tessera_reclaim_model.rs) models §7.8's
session reclamation from the specification alone, and states it in its own words; it runs with
`cargo test -p mt-conformance --test tessera_reclaim_model`. An abstract identity authority issues
sessions in order, closes them at their callers' request or at the end of `T_session`, and certifies
only closed runs. One home with abstract Raft (a commit is an event apart from its proposal, and a
change of leader keeps a prefix of what was proposed) commits completions, closures on a caller's
evidence, closures of certified ranges with their coverage, the records of verified inclusions,
retirements, and compactions to markers and to retired ranges with their records of dispositions. A
pin without a time bound (an incomplete table, never reconciled) sits under the sessions. Time
passes in units of the tick interval, with the ledger of §1.5 and its anchors (verified inclusion;
the first tick that covers a compaction's commit). Urgency stands for the profile's bounds. In
stream mode sessions are issued without end above the pin and fold into their ranges, so the state
space is finite. It checks, in every reachable state: nothing retired or compacted before its delay
of real time from inclusion; no record of dispositions dropped before its period from its commit
unless the bound forces it; the disposition bound; every record's run retires a session, and no two
runs overlap; the session-retirement records within L882's bound; nothing compacted while
incomplete, and no range holding a session open at the authority or outside coverage; closure only
on evidence; early certification only on the count; §1.4's status order, every status true of its
key, and no key run twice or after its session closed; under a leader that stays, reclamation within
the lag bound and one delay (L2850). Progress (§2.5, row 5) is checked by the same search for fair
components as the 0a model's, under churn (L2848) and late inclusion (L2850) too. For L2846 it shows
a cycle that issues sessions, records that do not grow with the run's window, and a home restricted
to markers that does. The faults of L2858–L2868, L2874–L2884, L2890, L2903, L2971/L2980, L2976,
L2977, L2979 and L2982, and two variants of the dependencies (a timer past its rate bound; an
authority that forgets an open session), each yield a counterexample naming the property they break,
or a fair component. The claims L2899–L2902 are shown to fail. Recovery, checkpoint replacement,
terms shorter than the tick interval, §2.4's budgets, admission and staging, and the outbox are not
modelled; the file's header lists all it leaves out, with its fairness and dependency assumptions.

## What the outbox model checks

[tessera_outbox_model.rs](../../crates/mt-conformance/tests/tessera_outbox_model.rs) models §7.8's
outbox lifecycle from the specification alone, and states it in its own words; it runs with `cargo
test -p mt-conformance --test tessera_outbox_model`. One home, or two homes of one group, admit
effect-producing requests whose completions enqueue one or two items, a mutation that enqueues an
effect only on a condition it finds false, a mutation without effects, a strict read and a retry;
each item is charged at its size to its home's and its group's outbox quotas until it is compacted,
and a general budget holds completions until they are retired. Each home's leader registers a key's
complete association with the test journal from the outbox item alone, asks for authorization,
dispatches to the test recipient (idempotent, without idempotency, or the broken recipient that
writes "seen" before it creates the order), reports, asks for the acknowledgement and compacts. Each
home-side change is an `OutboxControl` commit; a change of leader loses what the leader learned, and
a new leader resumes by looking each item up at the journal, taking an open attempt it did not get
as possibly dispatched. The journal and the recipient going down, lost and ambiguous answers and
replies, a lost dispatch, a timer that fires while a dispatch may still arrive, a crash between seen
and create, the gate's replacement attempt and the operator's reconciliation are events; Raft is one
committed log. It checks, in every reachable state: the journal holds each key's complete
association and no other; no dispatch before registration or outside an open authorization; one
attempt outstanding at a recipient without idempotency; at most one order per effect ID; a
resolution on an attempt's outcome only with its order; no order for an effect resolved as not
ordered (D); no send by a leader of an attempt that it held unsent when its item entered
`UnresolvedDelivery` (H); `UnresolvedDelivery` left only after a reconciliation; compaction
only after an acknowledged resolution; the home's changes in lifecycle order and each backed by a
journal answer; neither quota exceeded; and `OutboxBacklogExceeded` only after evaluation and only
for items that do not fit. Progress (rows 1, 2, 3 and 5 of §2.5) is checked per obligation over the
reachable graph, exact under weak fairness, with §7.3's drain test, two effects in one request (§7.6
L2674), a group quota shared by two homes, and L2819's scoped progress, in which one delivery stays
unresolved for ever while work without effects, the read, the retry and the reclamation of the
item's own completion and session complete. A sweep runs 429 fault combinations, a
worker of a deposed leader among the faults, and at the recipient without idempotency a timer that
fires for an attempt still held unsent.
L2873 and outbox items charged to the general budget are found by the progress check alone; L2891, a
second authorization, a dispatch before registration, compaction before acknowledgement, a blind
retry out of `UnresolvedDelivery`, quota checks skipped at the home and at the group, a new leader
that dispatches under an attempt it found, a reconciliation on a timeout, a partial association and
an accepted replacement each yield a counterexample naming the properties they break. The journal
that loses an authorization it gave (L2815, §6.3 L1553) shows an effect dispatched twice, and the
seen-before-create recipient that crashes (§7.6 L2673) shows an effect resolved with no order.
Reconciliation decides by one rule before a loss and after one (§6.4.2 L1649, v1.6's fifth draft).
It resolves an item on its order, and opens it to one further attempt only where the recipient holds
no order and no attempt can still be dispatched or arrive: none in flight, none a leader holds
unsent and has not reported, none a worker of a deposed leader holds (a change of leader may leave
such a worker holding the leader's authorization, which it sends later). On the same finding it may
resolve the item as not ordered instead; an idempotent recipient is allowed a further attempt
whatever may still arrive, and needs the finding for that resolution as well (L1651, v1.6's eighth
draft). A leader whose timer fires for an attempt it holds unsent, or that finds the registration
lost, may send it until its home holds the item `UnresolvedDelivery`; then it gives it up for good
and reports it to reconciliation, at either kind of recipient (L1651). The journal's loss of a key's
whole registration (§6.4.1 L1631) is an event as well. The leader notices it at a lookup that finds
no registration, never registers the key again on its own, takes an item not yet `Resolved` to
`UnresolvedDelivery`, from `Registered` or from `Dispatching`, gives up and reports what it holds
unsent as for any item that enters that state, and compacts a `Resolved` item only on an
acknowledgement it already held. After the loss the same finding covers what each registration that
was lost authorized, the leader's reports part of it. Reconciliation records its decisions at the
journal and the leader learns them by lookup (L1627, v1.6's sixth draft); after a loss the operator
makes the new registration once it resolves an item of the key, records an earlier resolution again,
or opens an item to a further attempt, and records later decisions in it (L1633, v1.6's ninth
draft). It carries the key's whole association, each item resolved, quarantined or open to one
further attempt, and the journal authorizes nothing for an item it shows resolved or quarantined, a
property of its own (A); a later reconciliation takes a quarantined item further (a key of two items
shows it), and a `Resolved` item the journal had not acknowledged is compacted only once the journal
acknowledges it in the new registration. The operator keeps a record of its own findings and
resolutions, which no loss touches (L1631, v1.6's ninth draft): an item it had resolved it carries
resolved again, which alone has it make the new registration, and the item reaches its compaction,
after a second loss as well. An attempt that a reconciliation's finding covered stays answered, and
a later finding leaves it out; one let stand on the recipient's idempotency alone is not answered,
and a later finding covers it. So an item whose dispatch was lost is no longer quarantined for ever:
wherever reconciliation comes every obligation is owed, the sweep's 429 combinations included, and
row 3 is suspended only where reconciliation never comes. Every property holds, and so do (R), a key
whose items its home holds `Registered` or later is registered again only by reconciliation, and
(P), no attempt is authorized before the home commits `Registered` (L1627). A registration again on
the home's own, a compaction on no evidence, a new registration on no finding, L2875's on a finding
of what the recipient holds and what is in flight alone, L2881's attempt authorized while the home
holds the item `Pending`, a reconciliation that overlooks an attempt a leader or a worker holds
unsent, a new registration that does not carry what reconciliation found, and a compaction on
evidence outside the journal, which breaks (C), each yield a counterexample naming the properties
they break. So do L2876's resolution that no order was made on a finding of what the recipient holds
alone, which breaks (D) with the attempt in flight, held by a worker or held by the leader, and
after a loss at each recipient; L2877's leader that sends an attempt it gave up and reported (H),
beside a further attempt (a second order without idempotency) and after a resolution that no order
was made (D, at each recipient); L2878's operator that keeps no record and, after a loss, opens an
item it had resolved as not ordered to a further attempt, at each recipient, which breaks (A), (D)
and (L); L2879's, that makes no new registration for an earlier resolution, so that the item stays
`UnresolvedDelivery` for good, at each recipient, found by the progress check alone; and L2880's,
that after a second loss leaves out of its finding that no order was made an attempt let stand on
idempotency alone, which breaks (D). A send after the loss was found is L2877's fault after a loss,
and breaks the same (47 tests in about 30 s; slice 6n's findings against L1631's text are in the
design record). The checker's reading of version 11 has the journal refuse a reconciliation of a
forgotten effect, as the implementation's test journal does (the profile's difference 30), so the
histories show none of the reconciliation paths the model runs.
Moves, restoration, Production mode, allocation, the ledger and session records, and dispatch order
are not modelled; the file's header lists all it leaves out, and its fairness and dependency
assumptions.

## What the trust model checks

[tessera_trust_model.rs](../../crates/mt-conformance/tests/tessera_trust_model.rs) models the rules
of §6.5.3 for the credential floor, enrollment and key rotation, and §6.5.4's opening and ending of
a channel, from the specification alone; it runs with `cargo test -p mt-conformance --test
tessera_trust_model`. §7.8 assumes machine trust (L2817), so this model is the port's own addition.
Cryptography is abstract: a key is a name, and a request names only keys that its sender holds. One
issuer with its records, one to three machines, a network that loses, replays, holds back and
reorders, a second party with a copied secret or private key, an operator, and crashes of the issuer
and of each machine are explored exhaustively within small bounds. It checks, in every reachable
state: one certified key and one holder; no key certified twice, for one machine or two; floors that
only rise, carry a retired suite on, and do not depend on the order of arrival; nothing given out
that a crash forgets; one transition for an order, and its repeat answered; nothing for a secret
alone after the first enrollment, and no enrollment or rotation for a key alone; no machine locked
out, by running its own rules from every state; no channel kept, and nothing acted on, under a
credential that the floor refuses, and a channel at once between two machines that it accepts; the
contested mark set by each refusal for a key, and by no request of an honest machine but a late one
over a replaced key; nothing for an excluded machine; a transition whole or not at all; a floor list
within its bound; no rise that refuses a machine in reach that asked in time; nothing that forces the
floor up held up for more than an opening deadline; and at most three credentials of a machine
standing. A new secret after a lost master secret is among the events, with a rotation under way too,
and for a machine that has not learned yet that it was provisioned again. While its rotation has no
answer a machine renews over its old key, as it should (L1929), or does not. A small model beside it
counts the epochs in time: at most three stand, and no credential serves past two rotation periods.

Each broken rule is a test of its own (`fault_…`) that names the properties it must break. Of the
ten variants of §7.10 from L3222 to L3231 nine are among them, and the file's header has the table;
the tenth, a sender that waits for a peer that does not read, is `TesseraConnectionsTest`'s. Three
more break what the eleventh draft added. A run of its own shows what the SHOULD of L1929 is for: of
two machines that ask for a key rotation while the floor's list is full, and do not renew meanwhile, a
forced rise refuses one though it asked in time. Where both renew, none is refused (L3090). Nothing
that the model checks is open in the text; a test `finding_…` would show it.
Four longer runs are ignored by default (`-- --include-ignored`, about a minute). Roles, the bounds
on pending connections, signed statements, a second lineage and fairness are not modelled; the
file's header lists all it leaves out.

## What the verdict model checks

[tessera_verdict_model.rs](../../crates/mt-conformance/tests/tessera_verdict_model.rs) holds a second reconciliation beside
the port's `TesseraVerdicts`, written from §6.4.4 alone: from what each voter of a fenced lineage left behind to what is
shown committed, what is shown not committed, and what stays open. Its model lets a group of three run into the fence with
every step of a voter apart from the next — the durable write, the validation, the record of eligibility with the commit
position, a stop, a loss, a rebuild, a checkpoint of its own or a leader's — and judges each state after the fence for every
set of voters that could not be read. Nothing is shown committed that was not (V1), nothing shown not committed that was (V2),
no answered key is proved not admitted (V3), and no evidence that a history leaves is refused as contradictory (V5). Twelve
deliberate faults are each found with a shortest run: those of L2992 to L2997, L2736 and L2740, and four that §7.8 does not
list. One of these is worth knowing: a voter that compares a candidate's log only with the validated part of its own lets two
entries be committed at one index.

The two reconciliations share the 241 cases of `verdicts.txt` and nothing else. After a change of the rules:
`MANYTALK_UPDATE_GOLDEN=1 cargo test -p mt-conformance --test tessera_verdict_model` writes the file anew, and the lines go
into the image's class; a test on either side fails until both agree. How tight the verdicts are is printed and not
required: some entries stay open although every history of the model agrees on them, most of them because a voter may have
been rebuilt, which the evidence does not show once it is over.

## Assumptions

- **Trusted dependencies** (§6.3, §7.8): the identity authority never issues an ID twice and never
  withdraws, moves or gives out again a reservation (the log's reservations are checked against
  that, not the authority); the directory names one group for the home and a delivery reaches the
  leader of the latest term; a voter's storage keeps what it acknowledged; every message is
  attributed to its true sender (§6.5, assumed and not modelled); every timer keeps the rate bound
  (§1.5 'What is trusted'), and an inclusion's holders did verify their copies. Before version 9
  the journal plays no part in the checks; from version 9 the test journal's and the test
  recipient's answers, as the history writes them, are checked against their contracts (§6.4.1,
  §6.4.2) as far as 'The outbox lifecycle' says, and taken as the leader got them.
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
  inclusion before a retirement or a compaction is in it; in version 3, the group's whole log, every
  home's entries. The `seq` order is real time (the format:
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
  - `shop-1` leaves open what `stock:count:` publishes (for a new label, the histories show one
    object of the map's representation), the detail of a shipment of an absent label and the answer
    of `countOf:` for one: the oracle checks none of them, and takes the recorded detail into the
    receipt. A query of `shop-1`'s requests is read as their evaluation would store or fail.
  - A close not `certified` with no session record at the home is taken to rest on a verified
    statement of issuance naming the requester, which the format does not carry.
  - A stale read's revision is one the log holds, from its first entry; revision 0, before the
    home's first entry, is no applied state (`noCachedValue`).
  - A status lookup is a logged read, but it belongs to an identified mutating request, and so
    does a retry that a lookup's observation answers: §1.4 governs both, and one the home cannot
    complete is answered `OutcomeUnknown` (rule 5; L773 makes `Unavailable` no substitute there).
    §2.4's "use `Unavailable(resourceExhausted)` or equivalent for reads" is a strict read's. The
    administrator confirmed this reading on 2026-12-04: "reads" there meant every logged read,
    and the text is to be clarified.
  - In a receipt, the key's token is the UTF-8 of a String token; the caller identity and the
    manifest identity are checked for their form only.
  - A failing query is confirmed by a `NoOp` at `maxBatch = 1`; with batches, by any entry.
  - Version 3: the format gives a home's reservations by serial and, from TM5's slice 5a4, reads
    an OID's home from its upper 64 bits ('Several homes'). TESSERA v1.6 resolves an OID's home
    from the range reservation record alone (§1.1.2; §1.2 rule 5), and the administrator's answer
    to the port's finding 10 is that an OID's bits do not name its home. The checker reads the
    format's ranges as holding the OIDs of their home: a range of `B` holds the OIDs whose upper
    half is `B` and whose serial lies in it, and an OID whose serial lies in no range of the home
    its upper half names is of no home. It judges by them a rejection that names another home,
    which must name the home of a range holding the OID, at any position of that home's log (the
    identity authority may have reserved it before the home's log records it, §1.1.1), and one
    that names the turn's own home (above, 'The home of an OID'). Otherwise an OID is of the home
    whose transition published it, an ID is checked against its own home's blocks and
    reservations by serial, and no OID or effect ID may be of two homes as 16 bytes.
  - Version 3, TESSERA v1.6 §1.2 rule 5: a range is shown reserved before a turn's attempt began
    where an entry of its home that holds it or allocates from it was seen committed (its `seq`)
    before the first invocation of a delivery that could run the key; the identity authority
    records a reservation before the home's state holds it and before the home allocates from it
    (§1.1.1). The header's first ranges carry no time: the format does not say when they were
    reserved, so the oracle takes one as shown by its home's first block, as any other.
  - Version 3, TESSERA v1.6 §2.3 L966: the format's `connection` is "the channel the reply comes
    back on"; the checker takes it, with the invocation's `caller`, as the secure channel of
    §6.5.4, whose records arrive in order or are refused, so that a delivery invoked before
    another on it reached the leader first, and as one channel across the homes of a group, whose
    leader serves them all. A transport that delivers one message twice (§1.4 'What an attempt
    is') changes nothing: the finding needs the waiting key to have one delivery that could run it.
  - Version 3, a rejection naming another home: the OID its detail names is the binding's
    receiver, the one object the operation specifications send to (a flag test or
    `publishDeeplyImmutable` of another object does not occur in them). It is declared by a live
    reference in the turn's timeline, for reading or for testing (§1.2 rule 7: a send to an object
    declared for testing alone "is decided first by what staging found"); a version reference
    (Phase 2) does not declare it, and no closure holds an unpublished OID (a frozen graph
    references only published objects, §1.1.3, and Phase 0 deletes nothing).
  - Version 3: of rule 5's "whose request the staging home's leader sent after the attempt's
    staging began" the format shows only the entry's `seq`, after its commit: the observation must
    be seen committed after the first invocation of a delivery that could have run the key. An
    observation evaluated after that invocation but before the attempt's staging began is not
    caught; the format writes neither the request nor the start of staging.
  - Version 3: a rejection naming a home the header does not list (a home of another group: a
    world of several groups writes its first group's history) cannot be decided and is refused as
    unsupported.
  - Version 3: a declared dependency's entries are encoded in the order the history gives, the
    request's; R6 requires that order to be the ascending order of the references' bytes, with no
    reference twice, which the checker does not check.
  - Version 4: an entry's `seq` follows its commit in every group, so a rejection's observation at
    a home of another group is still seen committed after the key's first delivery that could run
    it; only the index comparison is a group's.
  - `shop-2`: how many objects a publication publishes beside its root is open (at least the root);
    which OID an object of a graph takes is fixed only by a result or a detail that names it, and
    an outcome resting on an unnamed one is taken as recorded (above). `keepNewShelf`'s shelf is
    mutable and of the home's own; what its completion publishes is left open, as for
    `stock:count:`, and not checked.
  - `shop-2`: a staged object's flag is its publishing transition's (the format's 'Mutable and
    deeply immutable'). `relabel:` (and `relabelKept`) of an object of another home declared for
    testing alone is `UndeclaredRead` where it is deeply immutable, as the format says, but
    `CrossHomeTransaction` where it is mutable, as §1.1.4's table has it ("What staging found of a
    declared object therefore comes before the kind of its declaration"), where the format says
    `UndeclaredRead` for "declared for testing alone or not at all"; `relabelKept` as a query
    stops with `mutationRequiresRequest` as the format says, without reading `kept` first.
  - `shop-2`: what `countAt:of:` and `countOfKept:` give for an object other than another home's
    root, a read of what is kept where `kept` is nil or a value, `firstOf:` of a list whose first
    entry is no shelf, a store into a mutable object of the home's own other than a shelf, and
    `publishShelfHolding:` or `publishLink:holding:` of another home's object as a query (whether
    it stops before the referent's flag), and `publishHolderOf:` as a query where an entry's flag
    would refuse the publication, the format does not say; such an evaluation is refused as
    unsupported. `publishHolderOf:` as a query reads `x` first, as the format orders its steps
    ("reads `x`'s contents ... and publishes"), so the read's failure is the query's.
  - Version 5: the dependency set's bound is Appendix A's 10,000, which the header does not carry;
    the bound's check and the refusal's rest on it, and a run with a scaled bound would need a
    header field for it.
  - Version 5: of "two dependencies on one object with no completion between them that changed
    it", the checker takes the earlier completion's own change as between them, so the next
    completion naming the object may name a new version; and only a completion's `changed` changes
    an object, since the format writes no other change of an object.
  - Version 5: a `version` is compared only with the versions other completions name (above); the
    checker does not compute `C(TCE(OBJ))` (edition 18 R0, R3).
  - `shop-2`: a link's referent and a holder's entries are objects of their own publications,
    not of the link's or the holder's graph, and the holder's entries bind to OIDs that the
    publication of `x`'s graph published; how many objects `publishLink:holding:`,
    `publishLeaves:` (its root, list and leaves would be 2 + `n`) and `publishHolderOf:` publish
    beside their root is open, as for every publication, and only the root is required.
  - `shop-2`: its reads and flag tests (`labelOf:`, `sumOfLabelsIn:`, `firstOf:`, `sumAlong:`,
    `isImmutable:`, `countAt:of:`, `testIfMarked:` and the reads of what is kept but
    `relabelKept`) allocate and publish nothing;
    whether a store into `kept` or a label allocates, the format leaves open.
  - A query's failure naming another home is decided as a turn's rejection, without the check that
    its observation follows the query's delivery (a query has no key whose deliveries it joins).
  - Version 6, "a reservation with a smaller `seq` than the reply that records a decision about
    it": the reply is the first `committed` or `rejected` reply to a delivery of the key, and where
    the history holds none, the completion's own entry, which also follows the decision; for a
    query's failure, its reply. The header's first ranges carry no time and hold at every
    position, as in versions 3 to 5; when they were reserved is shown, for a rejection that names
    the turn's own home, by their home's first entry that allocates from one or names it.
  - Version 6: an event's `seq` is taken to follow the authority's reservation promptly, so that a
    reservation the decision rested on comes before the reply in the history. The `time` of an
    event is the reader's and not checked (from version 12 a call's `sent` is compared with it).
  - Version 6: a home's log may hold its ranges under numbers that skip some, since it "need not
    hold every range reserved to it", where the format's record `rangeReservation` (from version
    2) says the ranges are numbered "2, 3, … in order"; the log's numbers are checked against the
    events, and in order only before version 6. A repeat in the log of a number it holds still
    names the same range and changes nothing.
  - Version 6, `republish:`: a request alone, as the format defines it; as a query it is refused
    as unsupported, since §1.1.3 'Context' has the publishing primitives stop with
    `MutationRequiresRequest` outside a turn while §1.1.4 has a query that tests a flag fail as a
    turn would be rejected, and which comes first is not said. It allocates nothing (§1.1.3: it
    answers its receiver or aborts), so a refusal `AllocationExhausted` of it is a defect.
  - Version 7: a `closeRange` takes the home's slot of serialized admission, where the format's
    list ('Observations of publication') names a session's `close` alone: it is a `SessionClose` of
    `[lo, hi]` (§1.5 L865), which version 6 wrote for one session as that session's `close`.
  - Version 7: the certified coverage is the union of the `closeRange` ranges; a `close` entry
    does not say whether it rests on a certification or on a caller's request, and is not taken as
    coverage. The coverage decides the note on a range closed again, and from version 8 whether a
    retired range is certified.
  - Version 7: a `closeRange` whose range the coverage already holds is accepted with a note
    (above, 'Range closures'), where the format says that the same range again is not committed.
  - Version 8: a retired range must lie within the certified coverage together with the ranges
    retired before (the format), and a `compact` is no range: a range that absorbs the marker of a
    session that no certification covers is rejected (above, 'Retired ranges').
  - Version 8: the run of a `compactRange` is computed from the log before it, the format's
    definition; `admitted` is compared with the sessions of the run under which a completion
    committed before the entry (§1.5 L849: "none committed and none was recorded as rejected").
  - Version 8: a `compactRange` takes the home's slot of serialized admission, and a `compact`
    does not, as the format's list has them (above, 'Observations of publication'). §1.2 counts
    retirement and session closure among the state-dependent transitions (L526), and says nothing
    of a compaction apart; counting one more entry in the slot only breaks a run of observations
    of publication, so the oracle's findings there can only be fewer.
  - Version 8: a `compact` of a session that an earlier compaction retired has an empty run and
    keeps no record (L857); it is accepted, its conditions checked as before, and the session keeps
    the first record's disposition.
  - Version 9: a lookup's answer stands for the call's whose answer the leader lost: a `lookup`
    that found the effect registered or later for `registered`, one that found its last attempt n
    (dispatching, retryable, unresolved, resolved or acknowledged) for `dispatching` under n, one
    that found it resolved or acknowledged for `resolved`, acknowledged for `compacted`. A call
    answered lost or ambiguous took effect but told the leader nothing: a step that rests on it
    alone is a finding.
  - Version 9: the `attempt` of a `registered` change, "the item's last", is 0; a change from
    `registered` to `resolved` (a new leader that finds the effect resolved) is out of the
    lifecycle's order, and the home writes `dispatching` under the lookup's attempt first.
  - Version 9: from `unresolvedDelivery` to `dispatching`, the attempt is above the item's last,
    where the format says n + 1: a lost authorization may have taken a number.
  - Version 9: an `outboxControl` takes the home's slot of serialized admission, as the format's
    list has it; the format's version 9 adds "as a retirement does", where its list leaves a
    retirement out (above, Version 8 on `compact`).
  - Version 9: how the leader learns of a reconciliation is not in the format; a `reconcile` event
    after the authorization of the item's attempt, that took effect, stands for it. For a recipient
    without idempotency, each further authorization needs one reconciliation allowing another; their
    count is checked, not which attempt each one followed.
  - Version 9: an effect ID names one item of the history (the identity authority's ranges are
    disjoint, §1.1.1), so a `reconcile`, which names no home, is the item's.
  - Version 12: `time` does not fall from one event to the next, as the format's scale has it, and
    an entry is written, and so was committed, no later than the next event that has a time; the
    oracle compares `sent` with both and does not check that the times rise.
  - Version 12: a lookup's answer stands for the authorization whose answer was lost only at an
    idempotent recipient. A call sent under an attempt that its leader learned from a `lookup`
    names that attempt.
  - Version 12: the first call of an attempt that the history shows is taken for its first. One sent
    before its item became `unresolvedDelivery` and lost on its way is no event, so a call again
    after the change, which L1647 allows at an idempotent recipient, would be taken for an attempt
    held unsent and rejected. L1651 has an item of such a recipient in that state after a loss,
    where only reconciliation authorizes anything further (L1631); the oracle does not require the
    loss.

## Not yet checked

- **The disposition period and bound** (§1.5 'For how long', 'A bound'): a compaction's record, a
  `compact`'s or (version 8) a `compactRange`'s whose run is not empty, is kept at least the period
  after the compaction commits, measured from the first tick whose committed position covers it,
  unless the disposition bound forces an earlier drop. The header carries neither the period nor
  the bound, so `sessionRetired` with no disposition is accepted at any time after the compaction,
  and the bound's drops are not checked. Header fields for the period and the bound would let the
  checker require the disposition until the period has passed by the ledger while the records stay
  within the bound.
- **Retired ranges** (§1.5 'Monotonic IDs, retired ranges, and horizons'): from version 8 the
  compaction of a run is checked (above, 'Retired ranges'); not the progress obligations of a
  history's end (L2547, L879, L882, §7.3 steps 7 and 9), nor the bound on a home's
  session-retirement records (L882). What the history cannot show of a range closure is listed
  above ('Range closures').
- **The evidence for a close** beyond the session record: a verified statement of issuance and the
  authority's certification are not in the format (`certified` is taken at its word), nor are
  administrative closes, nor that the leader resolved its inherited proposals before closing; a
  `sessionControl` `close` with no `close` invocation is accepted, as is a `closeRange` with none
  (version 7). Nor is a refused close shown to have committed nothing, since a close of the session
  may come by another route.
- **The inclusion lag** (§1.5 'The lag and its bound'): a commit's time is not on the leader's
  timer, so the lag is not measured; that a home leaves no committed transition waiting longer than
  the bound is §7.3's, as is what a home needs for inclusion.
- **The ledger's sampling** (§1.5 'Ticks'): a tick when waiting begins, at doubling offsets and then
  once in each tick interval, and one for each event a delay runs from, are progress obligations;
  the header does not carry the tick interval, and the checker checks only what a tick in the log
  may credit.
- **Several lineages** (version 13): what 'Several lineages' above lists as not decided.
- Of declared dependencies, outside `shop-2`: what one allows a turn to read and sends and queries
  to another home's objects (refused as unsupported); in every specification their staging (a
  refusal `UnstagedDependency` or `LimitExceeded(stagedBytes)` stands outside the order), the
  order and uniqueness of `declared` (R6), and a version reference's read (Phase 2).
- **The outbox lifecycle** (version 9): what 'The outbox lifecycle' above lists as not checked,
  (version 10) what 'Two effects in one request' lists of a key with several items, (version 11)
  what 'A journal that does not know an item' lists, and (version 12) what 'The attempt a call was
  sent under' lists.
- Of observations of publication, all but their place in their home's log: their answers travel to
  the homes that asked and are in no entry and no reply (§2.3 L968: "the leader holds them until the
  entry is applied, as it holds a reply"), so they cannot be compared with the prefix through the
  entry that would decide them (§1.1.1 'Spent OIDs'). The requests are not in the format either,
  so none of these is checked: that an observation answers every request received before its
  evaluation and none after (L967), within two entries of the request's arrival (L966); one
  request at a time from a staging home, no queue position, and the rounds' bound (L958–L964).
- Of TESSERA v1.6's L966, whether other work waited for the slot when the leader chose an
  observation after an observation. The format shows no delivery's arrival at the leader, no
  attempt's readiness, no transition of control work held for the slot and no moment of choice,
  and the entries' `seq` follows their commit (in a history written across processes, the end of
  the run). The oracle decides only what one channel's order shows (above), and notes what the
  order of invocations across channels suggests. Not checked: an attempt that declares an object
  of another home and whose staging completed before the choice; one sent on another channel or
  by another caller; control work (a retirement, a compaction, a reservation, a checkpoint; the
  format's list of the slot's entries holds only a session's close, while §1.2 counts the home's
  control transitions among its state-dependent ones); with batches (`maxBatch` above 1), an entry
  made to make room, since a `noOp` may confirm a batch's members; and L2305's bound, at most one
  observation for every two state-dependent entries and one more while `B`'s queue is kept full,
  beyond the cases above, since a full queue is not shown.
  A rejection that rests on one at another home is decided from the observation's entry (above,
  from slice 5e2), and only as far as the format shows (above, 'Readings the format leaves open').
- Of the rejections `NotYetPublished` and `ObjectGone` (§1.2 rule 5): a strict query's failure
  with either naming another home (§2.3 'Queries that read across homes') is decided as a turn's is
  (from slice 5j), but that its observation follows the query's delivery is not checked. Of
  TESSERA v1.6's 'An OID that no home holds': when the identity authority reserved a range, which
  the history shows only from its home's entry that holds it or allocates from it; so a rejection
  naming the turn's own home for an OID of another home's range that no entry shows reserved
  before the key's first delivery is accepted (the lookup may have preceded the reservation), and
  one naming another home is accepted for a range of it whatever its position (before version 6;
  version 6's events show when each further range was reserved, above). The lookup, its answer's
  revision at the authority home, and a cache of the range reservation record are not in the
  format. A send to an OID of no range that the binding does not declare keeps rule 7's
  `UndeclaredRead` where its upper half names another home of the history, and the turn's own
  home's rule otherwise. That an attempt which declared an OID published at
  the other home is not rejected (L2282, L2284: the fetch names the answer's revision) is a
  completion of a send to another home's object, §1.1.4's, refused as unsupported.
- Across the homes of version 3: real time between homes (an entry answers only deliveries received
  before its evaluation, §6.2, and the group's log orders the evaluations of all its homes, so a
  response of one home received before a delivery to another bounds where that delivery is
  answered), beyond a rejection's observation at another home seen committed after the key's
  first delivery that could run it (from slice 5e2); that the ticks of one leader read one timer
  across homes; that two homes' reservations are disjoint (the format gives them by serial, and
  its example repeats them); and that the group's indices leave no gap.
- Of version 4: that an invocation's `node` is a replica of its home's group, and that replica IDs
  are the world's; that a read of an object of another group was staged after its publication
  committed (real time between groups, which an entry's `seq` alone does not order: within a group
  the index does); the profile's values per group (the header gives one).
- Of `shop-2`: the value of an object of a graph before a result names its OID (taken as
  recorded); how many objects a publication publishes beside its root, and what `keepNewShelf`
  and `stock:count:` publish; a completion's `changed`, but for version 12's operations; what the
  format leaves to the implementing
  session (above, 'Readings the format leaves open').
- Of version 5's dependency set (§1.3 L582), beyond what is checked above:
  - that a version is the checksum `C(TCE(OBJ))` of the object as the home's prefix gave it. The
    format writes no object's class, shape version, flags, format or slots, nor the version an
    object was published with, so neither an object's first version nor a version after a change
    can be computed.
  - that the set holds nothing the evaluation did not read, test or store into.
  - which object holds `stock-1`'s count, `shop-1`'s items or `shop-2`'s `kept`: only that the set
    is not empty.
  - objects reached through a shelf (a list's entries, a chain's links, a holder's entries, a kept
    shelf's referents), and flag tests other than those listed above.
  - that `changed` is not empty where an evaluation stored.
  - the charge toward the transition bound (`dependencyCharge`, L582), which the format does not
    carry.
- Of version 6's reservations: that the events are complete (a range reserved and never written
  leaves its OIDs of no home, and a rejection naming its home is then found wrong); when a home's
  first ranges were reserved, beyond its first entry that allocates from one; the lookup at the
  authority, its answer and a leader's cache of ranges, which are not in the format; and that a
  further reservation was asked for at the profile's threshold (§1.1.1) or answered at all, which
  §2.5 states as progress. The ranges of effect IDs are checked for their numbers, disjointness and
  `rangeReservation` entries, and resolve nothing.
- Log-free reads are not in the format. A stale answer's revision shows that its entry had
  committed before the reply was received; the oracle does not use that to order strict responses,
  since a stale read stands outside every order. Which replica answered a stale read, and whether it
  had applied the revision, are not checked beyond the log holding it; nor that a stale read
  proposed no entry: a read observation that names its query in full is not told from a strict
  query's.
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
