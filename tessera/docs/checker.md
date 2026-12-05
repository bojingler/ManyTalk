# The checker of TESSERA's gate histories (Phase 0a)

A checker written apart from the implementation (TESSERA §7.1: "a checker written independently of
the implementation"; the branch's decision T27): the oracle of §7.2 and the executable model of
§7.8, in Rust, from the specification (`spec/TESSERA_foundation_specification.md`, edition 16's
`spec/TESSERA-A1-edition-16.md`, and for the status answers 8 and 9 the port's edition MT-1,
[edition.md](edition.md) §2, decision T40) and the history format
([history-format.md](history-format.md), versions 1 to 3) alone. Its authors read no line of the
Smalltalk. It lives in `crates/mt-conformance`:

| File | What |
|---|---|
| `tests/tessera_support/json.rs` | a JSON reader of its own (ADR-007: no JSON crate) |
| `tests/tessera_support/history.rs` | the format's JSON Lines, versions 1 to 3, into Rust values; malformed input, and what the history's version does not know, is an error naming its line |
| `tests/tessera_support/tce.rs` | edition 16's `TCE-1` (R1), R2's values and R6's `KEY`, `BIND` and `QUERY` with their declared dependencies, for receipts (R7), read observations (R8) and retirements |
| `tests/tessera_support/sha384.rs` | edition 16's `H` (R0), SHA-384, for the digests of keys, bindings and queries |
| `tests/tessera_support/oracle.rs` | the oracle of §7.2 for one home and `stock-1` or `shop-1`, and in version 3 for each home of the group and the log that binds them |
| `tests/tessera_oracle.rs` | the oracle on the fixtures, and on a directory of gate histories |
| `tests/fixtures/tessera/` | one small history per case (`a-*` accepted, `r-*` rejected, `m-*` refused by the reader; `*-v2-*` for the checks version 2 adds, `*-v3-*` for version 3's, `*-shop-1*` for `shop-1`, `*-stale-*` for stale reads), written by `generate.py`; `gate/` holds gate runs' histories as they were written |
| `tests/tessera_model.rs` | the executable model of §7.8 for 0a, on `stateright` |
| `tests/tessera_staging_model.rs` | the executable model of §7.8's staging progress (L2792–L2813) and its staging faults, on `stateright` (TM5) |
| `tests/tessera_query_model.rs` | the executable model of §7.8's queries with declared dependencies and the joined query after a publication (L2810, L2811) and their faults, on `stateright` (TM5) |

Scope: Phase 0a — one home in one group of three voters (or one), the operation specifications
`stock-1` and `shop-1`, `maxBatch` a parameter (default 1); stale reads (§2.3); and from TM4, with
version 2 of the format, the home's retirement, session closure (with the invocation `close`) and
compaction, its ledger of elapsed time and checkpoints, and its further reservations (§1.5,
§1.1.1); and from TM5, with version 3, several homes in one group (§1.1.2), each checked over its
own history, with bindings and queries that carry declared dependencies (below, 'Several homes'),
from slice 5e1 observations of publication (§2.3), and from slice 5e2 the rejections
`NotYetPublished` and `ObjectGone` at one home that name another home and rest on its observation
of publication (§1.2 rule 5).
A history whose `operations` names another specification, or a home of one, is refused as
unsupported: the oracle cannot compute its results again (§7.2, L2131).

## Running it on a directory of histories

```sh
TESSERA_HISTORIES=/path/to/histories cargo test -p mt-conformance --test tessera_oracle \
    histories_in_tessera_histories -- --nocapture
```

Every `*.jsonl` under the directory, recursively, is read and checked, whatever its version; each
verdict is printed, and
the test fails naming every history rejected, with each finding: the check, the event (`seq`), and
why. With `TESSERA_HISTORIES` unset the test passes with a note. The fixtures and the model run
with `cargo test -p mt-conformance --test tessera_oracle`, `--test tessera_model` and
`--test tessera_staging_model`; the fixtures
are rewritten by `python3 -B crates/mt-conformance/tests/fixtures/tessera/generate.py`.

TM3's gate across processes (`crates/manytalk/tests/tessera_nodes.rs`) includes this module by
its path and checks the history its run wrote (`check_file`): the checker is the same code and
reads the same format, and the gate fails unless it accepts.

## What the oracle checks

Its input is the operation specification, the invocations with their keys, bindings and arguments,
and the committed log as the evidence §7.2 lets it use. It never takes a logged answer as an
expected result (L2131): every outcome, read, status and receipt is computed again from the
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
- **Exact outcomes** (L2131): each completion is the operation specification's at its position; a
  rejection publishes, changes and enqueues nothing (§1.4); each committed request has the
  instructions its specification gives (a `stock-1` sale one `shipOrder`, a `shop-1` shipment one
  `ship`, every other request none), in order, and the outbox nothing else; no key is applied twice
  (§0.2).
- **`shop-1`** (the format's statement): `stock:count:` answers the label's count afterwards;
  `ship:of:` is rejected with reason 1 for an absent label (any detail) and with `not enough
  <label>` for a count below `n`, and otherwise takes `n`, enqueues `[#ship, label, n]` and answers
  1; `bytesOfSize: n` answers `n` zero bytes; `countOf:` reads the count and fails for an absent
  label. A publication commits with no instruction and publishes exactly the objects it states,
  `publishPriceList: c of: s` `c` of them, answering `c`, and `publishNew:count:` one, answering a
  live reference to it in the home's timeline, under an OID that no earlier transition published
  (§1.1.1: no OID is allocated twice) and that lies inside the home's reservations held when the
  transition commits (§1.1.1, version 2). As a query, a request that would store stops with
  `MutationRequiresRequest` (§2.3), or fails as its request is rejected.
- **Exact receipts**: every receipt of a key is the same bytes (§1.4), and is canonical `TCE-1`
  holding R7's `RCPT`: the key's timeline, home, session and token (in version 2 its caller
  identity too), `H(TCE(BIND))` of the binding
  that ran (R6, encoded as edition 16's `BIND-06` writes a selector), the completion's revision,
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
- **Closing a session** (version 2; §1.4 rule 4, §1.5 'Closing a session'): `closed` answers a
  close only where the log holds a `sessionControl` `close` of the session, and stands at the first
  such entry after what came before its invocation, or, where the session was closed before that,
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
  answer of a history names one lineage (the run restores nothing). A `queryFailed` or
  `mutationRequiresRequest` is the query's answer at some revision the log holds, no lower than the
  minimum; a minimum of another timeline is answered `noCachedValue`. A stale read stores nothing: a
  query that would store gets `mutationRequiresRequest`, never a result; and no logged observation
  is taken to answer a stale read. `noCachedValue` and `unavailable` say nothing of the state and
  are always allowed. Monotonic reads follow from the minimum alone, as §2.3 states them ("a caller that
  passes the highest revision at which it has been answered never reads an older state"); without
  a minimum a stale read may read an older state than its caller has seen, on its connection or
  another.
- **Non-authoritative responses** stand outside the order (L2133) and are checked against rules 5
  and 6 of §1.4: a delivery answered `notAdmitted`, `bindingNotRetained`, `malformed`,
  `unauthorized` or `redirect` (§2.3: a follower redirects, and the delivery proposed nothing)
  never runs its key, so a key every one of whose deliveries was refused must not be
  found recorded (L2148); a refusal never names a reason that §1.4 requires recorded; work that
  allocates nothing (`stock-1`'s `replenish:` and `sellOneThenChangeMindFor:`, `shop-1`'s
  `bytesOfSize:`) is never refused with `AllocationExhausted` (L2468). A sender that reused an
  attempt ID is reported as the sender's fault, in a note, and not against the home (L2148).
- **Spent, from the revision** (§1.1.1, L2149): an OID is spent at a position when the committed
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
  L961–L973): a `strictObservation` `publication` records its revision alone (§2.1 L926). It
  advances its home's revision as every entry does, changes no state, and answers no caller of its
  home: no lookup, retry, query or failure is placed at it. Among a home's entries that take its
  slot of serialized admission (a `mutationCompletion`, a `strictObservation` of any kind, a `noOp`
  and a `sessionControl` `close`, the format's list), no observation of publication follows another
  (check `publication`; L971 'Within two entries': the leader makes one "unless its preceding
  state-dependent entry was one"). A tick (L971: "Ticks are not counted"), a compaction, an
  allocation block, a checkpoint's control, a retirement, a reservation, a home's creation and the
  entries of the group's other homes are not counted. That a home makes at most one for every two
  of its state-dependent entries, and one more (L972 'Coalesced'), follows from it. Like every
  entry it comes after its home's creation (check `placement`).
- **Rejections naming another home** (version 3, TM5's slice 5e2; §1.2 rule 5 'By an observation of
  publication at its home', §2.3, §7.2 L2149 and L2265–L2268): a completion at home `A` recorded
  `NotYetPublished` (10) or `ObjectGone` (11) whose detail, R7's `[qualified reference, homeId,
  position]`, names a home `B` other than `A` and a position `p` is decided from `B`'s log, since "a
  checker that holds the log finds the same answers from the revision" (§2.3 'What it records'). The
  detail names the binding's receiver `x` in the turn's timeline; `x` is of `B`, its upper 64 bits
  naming `B` (the format's 'Several homes'); and the binding declares `x`, for reading or for
  testing (a send to a cross-home object that the request does not declare is `UndeclaredRead`, rule
  7, and the fact is staged only for an OID that the request declares, rule 5); where one of these
  fails, check `outcome`. `B` is a home of the header, whose log the history holds (otherwise
  unsupported: a home of another group, §1.1.2). `B`'s entry at revision `p` is an observation of
  publication, committed before `A`'s entry in the log, and seen committed after the first
  invocation of a delivery that could have run the key (a request presenting its binding, not
  refused): its request is sent after the attempt's staging began, which follows the delivery's
  arrival, and it answers no request received after its evaluation (check `observed`). Nothing is
  published under `x` in `B`'s state through `p`, and the reason is 11 exactly where the prefix of
  `B` through `p` shows `x` spent, in a block of a term earlier than the term of `B`'s entry at `p`
  (§1.1.1; check `spent`). An OID that such a rejection finds spent is never published at `B`
  afterwards (check `never-published`, at `B`'s entry that publishes it; §1.1.1 'Spent OIDs':
  nothing ever will be). A rejection naming `A` itself keeps the rule of 'Spent, from the revision'
  above: the home's own state at the serialization point.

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
commit published it); and the stale reads of the whole history name one recovery lineage. A send
to an object that another home published (a receiver of another home) is §1.1.4's, Phase 0b's, and
refused as unsupported, unless it is recorded `NotYetPublished` or `ObjectGone` naming that home,
which the other home's log decides (above, 'Rejections naming another home').

**Declared dependencies.** A binding's and a query's `declared` (edition 16's R6, §1.2 rule 2) is
read, carried and compared, and nothing else of it is checked: `BIND` and `QUERY` encode it, so a
receipt's binding digest and a read observation's subject include it, and two bindings that differ
in `declared` alone are different bindings (edition 16's `BIND-09`), so that a retry under the same
key with another `declared` is answered `RequestIdConflict`. What a declared dependency allows a
turn to read (`UndeclaredRead`, reason 9) and its staging are slice 5b's; of the observations of
publication the oracle checks what the log shows (above, from slice 5e1), and from slice 5e2 that
a rejection resting on one names an OID the binding declares. Version 3's refusals of
a delivery, `notAdmitted` with `UnstagedDependency` or `LimitExceeded(stagedBytes)` (§1.2 rules 3
and 6), stand outside the order as every refusal does: the key they refuse does not run on them.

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
completion, a `noOp` that took the slot first and a strict read that a tick precedes, the other
home's observation beside it in the log and another after its own completion, none answering a
caller; and this seeded defect: two observations of one home with only a tick of the home and a
completion of the other home between them; and the reader's refusal of the record in versions 1
and 2.

For rejections naming another home (TM5's slice 5e2) they cover a send at one home to an OID of
the other home's block not given out, `NotYetPublished` on the other home's observation of
publication, a retry, and a delayed delivery after the OID's publication answered alike (L2265,
L2268); `NotYetPublished` before the other home's change of leader and `ObjectGone` after, one of
them declared for testing alone (L2266); and both kinds on one observation beside a rejection that
names the home itself; and these seeded defects: a rejection resting on the other home's `noOp`,
on an observation after it in the log, and on one seen committed before the key's delivery was
invoked; `NotYetPublished` for an OID published at or before the observation and for one spent
there, `ObjectGone` for one not spent; an OID the binding does not declare; an OID whose upper
half names another home than the one named; an OID found spent and published afterwards; and a
home the header does not list, refused as unsupported.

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

## What the staging model checks

[tessera_staging_model.rs](../../crates/mt-conformance/tests/tessera_staging_model.rs) models
§7.8's staging progress (L2792–L2813) from the specification alone, and states it in its own
words. One staging home A admits the attempts of a few keys through a bounded attempt queue, its
staging places and the slot; two supplier homes B and C answer fetches from a leader replica and,
where a case says so, a lagging follower, with closure bundles (or one member to a reply) and size
reports, and make observations of publication (§2.3); the identity authority answers lookups for
an OID of a range reserved to no home (§1.2 rule 5). The staging deadline, a rise of the floor,
probes and their failure and ageing, a cache's eviction, a session's closure, a change of A's
leader (what is staged lost, the entry kept or excluded), a publication, a reservation and a
caller's retries are events of their own; A's log is a single committed log. It checks, in every
reachable state: no evaluation before the declared closure is staged as A's state reaches it, and
no fetch of anything undeclared (L2795); `LimitExceeded(stagedBytes)` only for a binding that does
not fit, and a count toward the bound that is the binding's under every order of replies and cache
content (L2797); the line of §1.4 (L2807); outcomes against a reference written apart from the
leader's evaluation (the home's own state first); that a rejection `NotYetPublished` rests on a fact
true at its position and no older than its attempt; no evidence used past a rise (L2798); no place
held fetching past the deadline (L2801, L2802); places in queue order and the slot to the earliest
ready attempt (L2799, L2800); one attempt of a key at a time (L2809); one evaluation for an attempt
and one completion for a key; grown closures within claim 3's bound; early shedding exactly on rule
8's conditions; the revision a fetch names after a published answer; no run for a key whose
session closed first (L2806); and one attempt for a key whose replies all come within the deadline
(L2801). Progress (§2.5 row 1) is checked for each key over the graph restricted to the states in
which it is owed a decision, which is exact under weak fairness, and the same check shows that
rises of the floor without end among other keys keep no waiting attempt from a place (L2798).
Each staging fault of L2848–L2857 and L2869–L2873, L2843 (an answer that serves an attempt begun
after its request), and further faults of L2883–L2923 is a switch whose run yields a counterexample
naming the property it breaks, or a fair component that the progress check finds; two variants in
which a dependency fails (a reservation given out again, a timer that stops) show what falls with
each (L2784). Queries with declared dependencies (L2810, L2811), home batches, and the quantities of
observations under load (L2804: `k`, the rounds of §2.3, "within two entries") are not modelled;
the file's header lists all it leaves out, and its fairness and dependency assumptions.

## What the query model checks

[tessera_query_model.rs](../../crates/mt-conformance/tests/tessera_query_model.rs) models §7.8's
queries with declared dependencies (L2810) and the joined query after a publication (L2811) from
the specification alone, and states it in its own words; it runs with `cargo test -p
mt-conformance --test tessera_query_model`. One staging home A serves one query key, and two or
three deliveries of the query arrive at any point, each joining the attempt in progress or
becoming it (§6.2). The query declares an object X, of another home B or of A itself, for reading
or for testing alone, and a second dependency at a supplier held back; it tests X's flag (§7.2
L2331) or returns a local constant (§7.2 L2337). The start of staging, the replies to the fetches
(from B's leader or a follower that lags it: X's closure, its size and flag, a size that the
staged-byte bound cannot hold, or a statement that nothing is published), A's request for an
observation of publication, B's observation and its answer, a fetch that names the answer's
revision, the staging deadline where the held-back supplier may be silent, the evaluation, the
`StrictObservation` of a result or the `NoOp` of a failure and its commit, the next attempt of the
query key staged afresh for the members an evaluation cannot serve, B's publication of X (small, or
a root of a closure larger than the bound), the caller's learning of it, and for X of A a deposed
leader and its stepping down (§7.2 L2318) are events of their own; A's log is a single committed
log. It checks, in every reachable state: every answer ordered inside its invocation, judged
against X's publication and B's observations (L2810); a caller that saw X published never told
that it is not (L2874, §7.2 L2322); with healthy suppliers, every delivery invoked after the
publication answered as a fresh attempt answers it, `true` or the constant or
`Unavailable(LimitExceeded(stagedBytes))` (L2811); no delivery served on a fact that nothing is
published whose request was sent before it arrived, whether the evaluation used the fact or the
admission rested on it (L2811, §6.2); none answered by an evaluation made before it arrived; an
evaluation answering every member that it may serve, so that a fact about X declared for testing
alone keeps no delivery from it (§7.2 L2342); a failure that logs no observation and is answered
only once its `NoOp` has committed (§2.3); every delivery answered by the first attempt of its
query key whose staging began after it arrived, at the latest; every attempt staged afresh; one
attempt of the query key at a time (L2809); and progress, every delivery answered, under weak
fairness, by the same search for fair components as the staging model's. Witnesses show each
configuration reaching the case of §7.2 that it is for, and one test checks every combination of
the model's switches (208 configurations). The faults of L2874, L2875 (which is §7.2 L2342's
leader that counts only the facts that the evaluator consulted), L2873's query half, §7.2 L2322,
L2843, L2857 and L2858 as they concern a query key, and two seeded defects of L2811's clauses are
switches whose runs yield counterexamples naming the properties they break; L2886's, as it
concerns a query key, is found by the progress check alone; and the variant in which machine
trust fails (L2788: an answer taken for B's leader's that a lagging follower gave) shows a caller
that saw X published told that it is not. Staging places, the queue and other keys, Raft and
sessions, the rounds of §2.3, a closure member by member, an attempt that awaits publication past
its deadline, the floor, the cache, deletion, lookups at the identity authority, home batches and
the log-free path are not modelled; the file's header lists all it leaves out, and its fairness
and dependency assumptions.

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
    complete is answered `OutcomeUnknown` (rule 5; L781 makes `Unavailable` no substitute there).
    §2.4's "use `Unavailable(resourceExhausted)` or equivalent for reads" is a strict read's. The
    administrator confirmed this reading on 2026-12-04: "reads" there meant every logged read,
    and the text is to be clarified.
  - In a receipt, the key's token is the UTF-8 of a String token; the caller identity and the
    manifest identity are checked for their form only.
  - A failing query is confirmed by a `NoOp` at `maxBatch = 1`; with batches, by any entry.
  - Version 3: the format gives a home's reservations by serial and, from TM5's slice 5a4, reads
    an OID's home from its upper 64 bits ('Several homes'). The checker reads them only for a
    rejection that names another home (TM5's slice 5e2), whose OID must name that home there; it
    does not require the serial in that home's reservations, which the identity authority may
    have extended before the home's log records it (§1.1.1). Otherwise an OID is of the home whose
    transition published it, an ID is checked against its own home's blocks and reservations by
    serial, and no OID or effect ID may be of two homes as 16 bytes.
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
- **The evidence for a close** beyond the session record: a verified statement of issuance and the
  authority's certification are not in the format (`certified` is taken at its word), nor are
  administrative closes, nor that the leader resolved its inherited proposals before closing; a
  `sessionControl` `close` with no `close` invocation is accepted. Nor is a refused close shown to
  have committed nothing, since a close of the session may come by another route.
- **The inclusion lag** (§1.5 'The lag and its bound'): a commit's time is not on the leader's
  timer, so the lag is not measured; that a home leaves no committed transition waiting longer than
  the bound is §7.3's, as is what a home needs for inclusion.
- **The ledger's sampling** (§1.5 'Ticks'): a tick when waiting begins, at doubling offsets and then
  once in each tick interval, and one for each event a delay runs from, are progress obligations;
  the header does not carry the tick interval, and the checker checks only what a tick in the log
  may credit.
- `FencedIncomplete` (L2147) needs restoration, a separate gate (§7.1), and abandoned allocation
  incarnations, which spend a range, do not appear in the format.
- Of declared dependencies, all but their reading, encoding and comparison: what one allows a turn
  to read (`UndeclaredRead`, reason 9), its staging, sends and queries to another home's objects
  (refused as unsupported), and the order and uniqueness of `declared` (R6) are Phase 0b's (slice
  5b and later); certified coverage, retired ranges and the outbox lifecycle 0c's.
- Of observations of publication, all but their place in their home's log: their answers travel to
  the homes that asked and are in no entry and no reply (§2.3 L973: "the leader holds them until the
  entry is applied, as it holds a reply"), so they cannot be compared with the prefix through the
  entry that would decide them (§1.1.1 'Spent OIDs'). The requests are not in the format either,
  so none of these is checked: that an observation answers every request received before its
  evaluation and none after (L972), within two entries of the request's arrival (L971); one
  request at a time from a staging home, no queue position, and the rounds' bound (L963–L969).
  A rejection that rests on one at another home is decided from the observation's entry (above,
  from slice 5e2), and only as far as the format shows (above, 'Readings the format leaves open').
- Of the rejections `NotYetPublished` and `ObjectGone` (§1.2 rule 5): a strict query's failure
  with either naming another home (§2.3 'Queries that read across homes') is not decided: it is
  refused as unsupported where that home publishes the OID in the history, and rejected
  (`unexplained`) otherwise. A rejection naming the turn's own home for an OID whose upper half
  names another home, the lookup at the identity authority of 'An OID that no home holds', keeps
  the own home's rule and its blocks by serial. That an attempt which declared an OID published at
  the other home is not rejected (L2267, L2269: the fetch names the answer's revision) is a
  completion of a send to another home's object, §1.1.4's, refused as unsupported.
- Across the homes of version 3: real time between homes (an entry answers only deliveries received
  before its evaluation, §6.2, and the group's log orders the evaluations of all its homes, so a
  response of one home received before a delivery to another bounds where that delivery is
  answered), beyond a rejection's observation at another home seen committed after the key's
  first delivery that could run it (from slice 5e2); that the ticks of one leader read one timer
  across homes; that two homes' reservations are disjoint (the format gives them by serial, and
  its example repeats them); and that the group's indices leave no gap.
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
