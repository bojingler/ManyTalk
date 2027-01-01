# The history format of TESSERA's gate runs (version 13)

The image's gate runs (milestone TM2 onward) write what happened in each run as a **history**, and
a checker written apart from the implementation reads it (TESSERA §7.1: "a checker written
independently of the implementation"; §7.2's oracle; §7.8's model; TESSERA's decision T27).
This file is the only interface between the two: the checker is written from the specification
and this format, never from the Smalltalk.

## Versions

The header's `version` names the version a history is written in. The checker reads versions 1
to 13, and refuses in a history what its version does not know. A history keeps the meaning of its
version: nothing below changes a record, a response or a field of an earlier version.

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
- **The invocation `close`** and its reply `closed` (below): a request to close a session at the
  home, from its caller or relaying the identity authority's certification (§1.4 'A caller's
  close', §1.5 'Closing a session'). A version 1 history holds neither.

**What version 3 changes from version 2** (milestone TM5: several homes in one group; TESSERA
§1.1.2):

- **The header**: `"version": 3`, and `homes`, every home the run opened in the group, in the
  order they opened: `{"home", "operations", "initial", "oids", "effectIds"}` each, its ID, the
  operation specification its root runs and that specification's starting state, and its first
  reservations as version 2's `profile` gave them. The header has no `home`, `operations` or
  `initial`, and `profile` no `oids` or `effectIds`; the rest of `profile` holds for every home.
- **Every invocation names its home**: `home`, one of the header's homes, the home its delivery is
  addressed to, whatever its `op`. A reply is its invocation's, by `connection`.
- **The entries are the group's log**: every home's committed entries, in one index sequence from
  the log's first entry, each with its `home`, one of the header's. An entry's `revision` is its
  home's: an entry of a home advances that home's revision by one, and leaves the others'.
- **A home's creation** is an entry of type `placementControl` with the record `{"control":
  "homeCreate", "root", "published"}` (§1.1.2 'Creating a home'; §2.1: `HomeCreate` is a
  `PlacementControl` transition), where versions 1 and 2 write the same entry as `installation`
  with the same `root` and `published`. Version 3 has no `installation`.
- **A binding and a query carry `declared`**, edition 18's declared dependencies (BIND's and
  QUERY's last element, §1.2 rule 2), always present, `[]` when the request declares nothing.
- **Two refusals** of a delivery (§1.2, rules 3 and 6): `notAdmitted` with `"UnstagedDependency"`
  or `"LimitExceeded(stagedBytes)"`.
- What stays a home's own: its keys, its operation specification and state, its allocation blocks
  and reservations, its retirements, ticks, checkpoints and inclusion records, and the sessions
  closed at it (below, 'Several homes').
- Version 3 is milestone TM5's. Its later slices may add to it (the staging of declared
  dependencies, observations of publication), each addition named here with its slice, and none
  changes what a history of an earlier slice means.

**What version 4 changes from version 3** (TM5's follow-up slice 5j: several groups in the
simulated world, T50):

- **The header**: `"version": 4`, and `groups`, every group the run opened, in the order of
  their IDs: `{"group", "voters", "homes"}` each, its ID, its number of voters and its homes as
  version 3's `homes` gives them. The header has no `homes` and no `voters`; `timeline`,
  `maxBatch` and `profile` hold for every group.
- **Every entry names its group**: `group`, one of the header's, and `index` and `term` are that
  group's; its `home` is one of that group's homes. The entries are every group's committed log,
  each group's in the order of its indexes; the order of two groups' entries in the file says
  nothing (below, 'Several groups').
- **An invocation's `node`** names a replica of the group of its `home`. Replica IDs are the
  world's, so that two groups' replicas never share one.
- Everything else is version 3's.

Until slice 5q, which version a simulated run was written in followed from its shape: a run of
one home in one group in version 2, of several homes in one group in version 3, and of several
groups in version 4.

**What version 5 changes from version 4** (TM5's follow-up slice 5q: the dependency set,
TESSERA v1.6 §1.3 L582, §2.1 L923; and slice 5o's entry type, L918):

- **The layout is version 4's, whatever the run's shape**: `"version": 5`, the header's `groups`,
  every entry naming its group. A run of one home in one group is one group of one home: version
  5 has no `home`, `homes`, `voters`, `operations` or `initial` at the header's top, and no
  `installation`.
- **A `mutationCompletion` carries `dependencies`**, its dependency set (§1.3 L582): `[{"oid",
  "version"}, ...]`, each published object of the completion's own home that its evaluation read,
  tested or stored into, once, in the order of their OIDs' bytes; `version` is the hex of
  `C(TCE(OBJ))` of the version the evaluation read, the object's expected version (§2.1, L923).
  It is always present, `[]` where the evaluation read no published object of its home. A
  rejected request's completion carries its dependency set as a committed one's does (L583). Not
  in it: what the evaluation published (a completion's `published`), and objects of other homes,
  staged or not (the binding's `declared` names those it declared). Every object of `changed`
  is in it, since the evaluation stored into it. The version of an object is the one the home's
  prefix gave it: two dependencies on one object with no completion between them that changed it
  name the same `version`.
- **A refusal**: `notAdmitted` with `"LimitExceeded(dependencySet)"`, a dependency set past its
  bound of 10,000 objects (Appendix A L3332; the reason's spelling is the port's, as for the other
  bounds), nothing recorded.
- **An observation of publication** is an entry of type `publicationObservation` (TESSERA v1.6
  L918: the type `PublicationObservation`), its record `{"observation": "publication"}` as in
  versions 3 and 4, where its type was `strictObservation`. In version 5 a `strictObservation`
  is a status lookup or a read.
- Everything else is version 4's.

**What version 6 changes from version 5** (slice tessera-checker-gaps, 2026-12: the two
histories version 5 could not decide, tessera/ROADMAP.md 'Left open by TM5'):

- **The identity authority's further reservations are events**: `reservation` (below, 'Events'),
  every range numbered 2 or later that the authority reserves to a home during the run; the
  header's `oids` and `effectIds` stay a home's first (number 1). A home's OIDs and effect IDs are
  those of the ranges reserved to it, whether or not its log holds them yet:
  the authority's range reservation record is what resolves an OID to its home (§1.1.2, §1.2 rule
  5, L453), and a home records a `rangeReservation` entry only for a range it takes. Below,
  'OIDs and reservations'.
- **`shop-2` gains the request `republish: x`** (below), `publishDeeplyImmutable` sent to `x`.
- `"version": 6`. Everything else is version 5's.

**What version 7 changes from version 6** (TM6's slice 6c, 2026-12: a home asks the identity
authority for the certification of closed runs of sessions, and closes them by range):

- **The closure of a certified range is a record of its own**: a `sessionControl` entry `{"control":
  "closeRange", "range": [low, high]}`, `low` ≤ `high` (RSC; §1.5 'Evidence for closing a session at
  a home', L832, 'Monotonic IDs, retired ranges, and horizons', L865 to L867). At this entry the
  home closes every session of `[low, high]` that it had neither closed nor compacted before, those
  it never saw among them, and records the whole range as certified coverage. A session of the range
  that the home had closed before keeps that first closure, from whose inclusion its compaction is
  measured; one it had compacted stays compacted. A range that closes nothing new is still an entry
  (the coverage changes), and the same range again is not committed. In version 6 such an entry of
  one session was written as that session's `close`, and one of more sessions could not be written.
  In version 7 every closure on the identity authority's certification is a `closeRange`, one of a
  single session `[s, s]` (§1.5 L832: a certification of one session is a range of one); a caller's
  close is a `close`. A range the coverage already holds whole is not committed again; one it holds
  in part is, closing the part not yet closed and covering the whole.
- **A closure need not follow a delivery.** The home asks the identity authority itself, at an
  interval and after a count of closures (§1.5 L882), and closes the ranges the answer certifies: a
  `closeRange` entry may have no `close` invocation before it. The certification itself is not in
  the history, as it is not for a certified `close` either.
- `"version": 7`. Everything else is version 6's.

**What version 8 changes from version 7** (TM6's slice 6d, 2026-12: a home compacts runs of
closed sessions to retired ranges):

- **The compaction of a run of sessions is a record of its own**: a `sessionControl` entry
  `{"control": "compactRange", "range": [low, high], "admitted": [s, ...]}`, `low` ≤ `high`, the
  `SessionRetiredRange(low, high)` of §1.5 ('Monotonic IDs, retired ranges, and horizons', L868 to
  L870; 'The disposition of a compacted session', L857). Its **run** is the sessions of `[low,
  high]` that no earlier compaction retired — neither a `compact` nor a `compactRange` — and it
  retires them, those the home never saw among them; the earlier compactions inside the range are
  absorbed, and their sessions keep the dispositions their own records gave them. `admitted` names,
  in ascending order, the sessions of the run under which a key was admitted at the home; every
  other session of the run has `noAdmissions`. A key of a session of the run answers
  `sessionRetired` from this entry on, with the disposition of the record of the compaction that
  retired its session (`hadAdmissions` where `admitted` names it, `noAdmissions` otherwise), until
  that record is dropped (below) and then with none, never the other one.
- **When a home commits one.** The range lies within the home's certified coverage (`closeRange`
  entries before it) together with the ranges retired before; every session of its run is closed
  at the home, by its own `close` or under a `closeRange`, and has had `T_retire` credited since the
  verified inclusion (`inclusion`) of the closure that first closed it (condition 4); no completion
  under a session of the run is left unretired (condition 2). A session still open, still inside
  its delay, or not covered pins: no `compactRange` holds it, and the runs on either side of it are
  compacted apart (§1.5 'Pinned sessions'). A session closed by its caller and not covered is
  compacted alone, a `compact`, as in version 2. A run that retires no session (one that only
  absorbs `compact`s and ranges) is still an entry, and records no disposition: no record is kept
  for it (L857).
- **Records of dispositions.** Each `compact` and each `compactRange` whose run is not empty keeps
  one record, held for at least the profile's disposition period after the entry commits and counted
  against the disposition bound as §1.5 'A bound' counts it: two units for each sub-run of its run
  (a `compact`'s run is one sub-run, its session), one for its baseline, and one for each session it
  names with admissions (a `compact`'s session where it had admissions); where the bound is passed,
  the oldest record goes first, and a record that alone passes the bound is not kept.
- **A refusal** (TM6's slice 6e): `notAdmitted` with `"LimitExceeded(openSessions)"`, the first
  use of a session the home has not recorded while it holds as many recorded open sessions as the
  profile allows (§1.4 L627, L1104; Appendix A L3361). It is never the answer for a recorded
  session, nor to a close, and it records nothing.
- `"version": 8`. Everything else is version 7's. A version 7 history writes a compaction of a run
  whose range and run are one session as that session's `compact`, with its disposition, and cannot
  write any other.

**What version 9 changes from version 8** (TM6's slice 6h, 2026-12: a home registers, dispatches,
resolves and compacts its outbox items with the test journal and the test recipient of
NonProduction mode, §6.4.1, §6.4.2, §6.4.5):

- **The header's `profile`** gains `"dispatch"`: `"none"` where no item leaves the outbox (Phase
  0a; every history before version 9 is of this kind) or `"nonProduction"` where the run has a
  test journal and recipient, and then `"recipient"`: `"idempotent"` (it offers `createIfAbsent`,
  §6.4.2 L1641), `"nonIdempotent"` (each call makes an order, L1649) or `"seenBeforeCreate"` (the
  defect of §7.6 L2673: it marks an effect ID seen before it creates the order).
- **The outbox's control transitions are entries**: type `outboxControl` (OBC; §6.4.1 L1627,
  'Each home-side state change is an OutboxControl transition and may be batched'), record
  `{"changes": [{"effectId": e, "state": s, "attempt": n}, ...]}`, at least one change, `e` an
  effect ID's hex, `s` one of `"registered"`, `"dispatching"`, `"resolved"`,
  `"unresolvedDelivery"`, `"compacted"`. An item is **pending** from the completion that enqueued
  it (its `effects`, each an item) until a change names it. The lifecycle (L1618) is pending →
  registered → dispatching (attempt n) → resolved → compacted; an item dispatching under attempt n
  may be dispatching again under a later attempt, or `unresolvedDelivery` under n, which only
  reconciliation leaves: to `resolved`, or to dispatching under a later attempt (an authorization
  whose answer was lost uses up its number, so attempts need not follow one another). `attempt`
  is the attempt a `dispatching` or `unresolvedDelivery` change names, and otherwise the item's
  last, 0 before any. Where a new leader finds at the journal an attempt its home's entries do not
  record — Registered here, resolved or unresolved there —, one entry carries the item's
  `dispatching` change under that attempt and then its `resolved` or `unresolvedDelivery`; a
  lookup's answer is the evidence for either (below, the `journal` event). The items of
  one key are registered together, in one entry. A compacted item has left the outbox: it no
  longer counts against the outbox quota (§2.4 L1031), and no change names it again. There is no
  discard (§6.4.5 L1800): an item leaves only by `compacted`. Each `outboxControl` entry takes the
  home's slot of serialized admission, as a retirement does.
- **The leader's calls to the journal and the recipient are events**, `journal` and `recipient`
  (below, 'Events'), each with the answer the caller got: a run notes every call a home's leader
  makes, at the time the journal or the recipient handles it.
- **A refusal**: `notAdmitted` with `"OutboxBacklogExceeded"` (§2.4 L1033): an effect-producing
  request whose items do not fit what is left of the outbox quota, refused after its evaluation; it
  records nothing against its key.
- **`stock-1` gains `replenish: n reorderingBelow: t`** (below).
- `"version": 9`. Everything else is version 8's.

**What version 10 changes from version 9** (TM6's slice 6j, 2026-12: §7.6's outbox cases, among
them two effects in one request, L2674):

- **`stock-1` gains `sellOneFor: a andOneFor: b`** (below): two sales in one request, whose
  completion enqueues two instructions, so that one key's association holds two items.
- `"version": 10`. Everything else is version 9's.

**What version 11 changes from version 10** (TM6's slice 6m, 2026-12: TESSERA v1.6's third draft,
a journal that does not know an item, §6.4.1 L1631):

- **The test may make the journal fail its assumption** (§6.3: the journal keeps what it has
  registered and recorded): a `journal` event `forget` (below) after which the journal no longer
  knows an effect, nor the registration that named it.
- **A home that finds the journal does not know an item** it holds `registered` or `dispatching`
  (attempt n) commits it `unresolvedDelivery`: under its last attempt, 0 for an item never
  dispatched, which goes there from `registered` directly (§6.4.1 L1627: "An item enters it from
  `Registered` as well"), or under n. The change's evidence is a `lookup` of the item answered
  `"unknown"` after a `forget` of it. The home never registers the item again (L1631: "The home
  MUST NOT register the item again on its own"), and only reconciliation could take it further,
  which the test journal refuses for an effect it does not know; a `resolved` item stays resolved,
  never compacted without the acknowledgement no journal can give it.
- `"version": 11`. Everything else is version 10's.

**What version 12 changes from version 11** (TM6's slice 6o, 2026-12: what two simulated cases
did and version 11 could not say, and a count it had wrong):

- **A `recipient` event names the attempt its call was sent under and the time it was sent**:
  `attempt` and `sent` (below, the `recipient` event). A call may be handled long after its
  leader sent it, by when the leader is deposed or gone, its attempt reported unknown and a later
  attempt authorized and handled (§6.4.2 L1649: "A worker lease expiring does not prove its
  earlier packet cannot arrive"). In versions 9 to 11 such an event says only when it was handled.
- **The operator's `reconcile` that resolves an item says what it rests on**: `finding`,
  `"ordered"` or `"notOrdered"` (below, the `journal` event; §6.4.2 L1651, v1.6's eighth draft: "A
  resolution stating that no order was made needs the finding above that a further attempt needs",
  at either kind of recipient).
- **`shop-2` gains three requests** (below): `enqueueMany: n`, a request with up to sixteen
  effects; `keepItems: c`, which publishes new mutable objects that the shop keeps; and
  `countOf: label`, until now a query alone.
- **`publishPriceList: c of: s` publishes `c + 1` objects** (below), the list and its `c`
  entries. Versions 1 to 11 state `c`; no history of the port in those versions holds one that
  committed.
- `"version": 12`. Everything else is version 11's.

**What version 13 changes from version 12** (TM9, 2026-12: a group restored from a backup in a new
recovery lineage while the old one may still run; TESSERA §6.4.3, §6.4.4, §2.3 'Across a
restoration', and what the administrator decided for the edition after 18):

- **The header**: `"version": 13`, and `groups` lists the groups of every lineage, ascending by
  number: `{"group", "lineage", "voters", "homes", "from"}`. A group belongs to one lineage, and its
  number never comes back. `from` is `null` for a group that began with nothing, and otherwise
  `{"group": g, "position": [index, term]}`: the group began with the state that group `g`, of an
  earlier lineage, had once it had applied its log through that position. A backup ends there, or
  what the old voters still showed (§6.4.3, steps 3 and 5). `g` may have gone on after it.
- **A home may stand in a group of each lineage**, under the same number. In a restored group its
  `initial` is `null` where `g` had created it by the position: its objects, revision, completions,
  sessions, retirements and effects are then those of `g`'s home at the position. Otherwise it begins
  as `initial` says, and is created by an entry as ever. Its `oids` and `effectIds` are the first
  reservations of its allocation in this lineage; everything reserved to it in an earlier one, and not
  published by the position, is spent (§1.1.1: no allocation goes on from an abandoned incarnation's range).
- **The entries of a restored group** begin at the index after the position's, in terms not below
  the position's. The state that the group began with is its first checkpoint: it stands in every machine's
  store from the start, its cut the position's index, and no `cut` entry tells of it. An `inclusion` may name
  that cut, and includes what the state held.
- **An `invoke` and a `fault` name the lineage** whose machine they reached: `"lineage": n`, which with
  the home names the group. Several lineages' machines can answer at one time. A `reservation` names its
  `group`. A connection's number is used once in the whole history.
- **The event `lineage`**, a step that the identity authority recorded:
  - `{"kind": "lineage", "act": "fenced", "lineage": 1, "session": 1002, "by": 2}`: lineage 1 is
    fenced, and lineage 2 takes its place. `session` is `S_fence`, the highest session issued by then:
    every session up to it and above the fence before was issued in lineage 1, and every one after it
    in a later lineage. The machines of a fenced lineage may go on until their leases end (§6.4.3,
    mechanism 3).
  - `{"kind": "lineage", "act": "inService", "lineage": 2}`: the authority declares the return to
    service (step 6). No machine of an earlier lineage holds a lease from then on.
- **Six more `sessionControl` records**, in a restored group alone. Each advances its home's revision
  by one, except a `fence` or an `inService` that the home has committed already, which changes nothing:
  - `{"control": "fence", "lineage": 2, "fences": [[1, 1002]], "oids": [low, high], "effectIds": [low,
    high], "new": false}`: every fence before this lineage, `[lineage, S_fence]` ascending, installed in
    the home; the first reservations as in the header; `new` says that no earlier lineage had the home, so
    that nothing can have been admitted at it before. It is `false` too where the home was created after
    the backup, was lost with its lineage and begins empty here: the header lists it in a group of an
    earlier lineage. Every session at or below the last fence is closed
    at the home from here on.
    What the home's state holds as `complete` from an earlier lineage is recorded as complete again with
    the fence (§6.4.4: "on that record alone"), and a proof for one key keeps its force: neither is written
    a second time.
  - `{"control": "inService", "lineage": 2}`: the home admits work from here on.

  A home that begins in the group commits both, its `fence` with `new` as above, before its `homeCreate`, and its first
  allocation block after the `fence`, which installs what it may allocate from.
  - `{"control": "complete", "issuer": 1, "runs": [[low, high], ...]}`: proof that the home holds all
    that was admitted under these sessions, which lineage `issuer` issued.
  - `{"control": "notAdmitted", "issuer": 1, "session": n, "key": {"hex": "<digest>"}}`: proof that
    this one key was never admitted.
  - `{"control": "late", "issuer": 1, "key": {...}, "binding": {"hex": "<H(TCE(BIND))>"}, "outcome":
    {...}, "receipt": {"hex": ...}, "effects": ["<effect ID>", ...]}`: the key completed in lineage
    `issuer`, with this outcome and receipt, and this home's state lacks the change. It is evidence for that
    key alone: no object changes, and the effects are held here and never dispatched.
  - `{"control": "decided", "key": {"hex": "<digest>"}}`: a person has decided about such a finding.
- **An answer from a restored home names lineages** (§2.3): `committed`, `rejected` and `retiredRequest`
  carry `"lineages": [completed, serving]`, the lineage that completed the request, in which its receipt's
  revision counts, and the one that answers; `read` carries `[null, serving]`. They carry `"late"` too,
  `null` or `{"hex": ...}`, the canonical bytes of

  ```text
  LATE = [51, KEY, lineage, H(TCE(record)), [servingLineage, homeRevision]]
  ```

  where `lineage` completed the request, `record` is the receipt beside a commit and the `REJ` beside a
  rejection, and `homeRevision` is that of the `late` entry. `LATE` stands beside every answer about a key
  that a `late` entry names, after its retirement too. The `revision` of such an answer is that of the
  `late` entry, and the receipt's is the old one. After a further restoration `LATE` is still the record that
  the finding made, and `lineages` names the lineage that answers. Every home of a group with a `from` writes
  both fields, one that was created there among them; a home of any other group writes neither. Beside `read`,
  `late` is `null`.
- **A reason**: a restored home that is not in service yet answers a request under a session of its own
  lineage `notAdmitted` with `"Unreconciled"`, a request to close such a session too, and a query `unavailable`.
  To every other delivery about a key or a session it says `outcomeUnknown`.
- **A home of a restored group dispatches nothing** (§6.4.1 L1637: the identifier that orders its dispatches is
  not defined yet). A `journal` or `recipient` event is therefore about an item of a group whose `from` is
  `null`, and names no lineage. No machine of such a group authorizes a dispatch any more once a later
  lineage is `inService` (§6.4.3). Of the items that a restored home's state holds, one that was `dispatching`
  there may become `unresolvedDelivery` under the same attempt; no other `outboxControl` is written.
- `"version": 13`. Everything else is version 12's.

Since TM9 the run of a group that was restored is written in version 13, with the old group's run in the
same history. Since TM6's slice 6o every other history a simulated run writes is of version 12 (from slice 6m until
then, version 11; from slice 6j, version 10; from slice 6h, version 9; from slice 6d, version 8;
from slice 6c, version 7; from slice tessera-checker-gaps, version 6). A node's caller across
processes writes version 5, and its retirement and drain runs version 10 since slices 6k and 6k2
(below, 'How the histories are made').

**In every version** the header's `operations` names one of the operation specifications below,
`stock-1`, `shop-1` or (from version 2) `shop-2`, and `initial` is that specification's starting
state; and a stale read (`readStale`, §2.3) is answered `stale`, `noCachedValue` or one of a
query's refusals, as below.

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

- `operations` names the operation specification, `stock-1` or `shop-1` (below), and `initial` its
  starting state in that specification's form: `{"count": n}` for `stock-1`, `{"items": {label:
  count, ...}}` for `shop-1` (each count a non-negative Integer; `{}` for a shop with no items). A
  checker computes every result again from the specification (§7.2, L2144), so it refuses a history
  whose `operations` it does not know as one it cannot decide, without reading its `initial`.
- `voters` is the group's size (1 in a one-replica run); `maxBatch` the batch bound (§7.1).
- `profile` gives the allocation values in force; a gate run may shrink them (Appendix A).
- Version 2: `oids` and `effectIds` are the first ranges the identity authority reserved to the
  home, the configuration's, as `[low, high]` by serial (below), `low` ≤ `high`. They are the
  home's reservations number 1; `rangeReservation` entries add the others (§1.1.1).
- Version 3: `homes` in place of `home`, `operations`, `initial`, `oids` and `effectIds`, as
  above.

```json
{"format": "tessera-history", "version": 3, "timeline": 1, "voters": 3, "maxBatch": 1,
 "profile": {"blockSerials": 16384, "blockEffects": 256, "reserveSerials": 10000,
             "reserveEffects": 16, "retireMicros": 60000000, "inclusionLagMicros": 12800000},
 "homes": [{"home": 2, "operations": "stock-1", "initial": {"count": 0},
            "oids": [1, 1048576], "effectIds": [1, 65536]},
           {"home": 3, "operations": "stock-1", "initial": {"count": 0},
            "oids": [1, 1048576], "effectIds": [1, 65536]}]}
```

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

A request key is `{"caller", "session", "token"}`; the timeline is the header's, and the home the
header's or, in version 3, that of the invocation or entry that holds the key. From version 2 it
stands for edition 18's `KEY = [10, timelineId, homeId, callerIdentity, sessionId,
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
  "args"}`), `readStale` (a stale read, §2.3: `query` as a strict query's, and `minimum`, the
  minimum position `{"lineage", "timeline", "revision"}` or `null`, always present) or, in version
  2, `close` (below).
- A position's `lineage` is the recovery lineage (§6.4.3) as an unsigned integer; a run restores
  nothing, so one history has one lineage. Its `timeline` and `revision` are the header's timeline
  and a home revision.
- `attempt` is the delivery's attempt ID (§1.4: fresh per delivery). `connection` is the channel
  the reply comes back on.
- A block request names its operation as `"selector": "<block>"` and `"block": "<the code
  identity's hex>"`.
- Version 3: `home` (always present), the home the delivery is addressed to; a `binding` and a
  `query` carry `declared`: `[{"mode": "read" | "test", "ref": "<oid hex>", "timeline": t}, ...]`
  in the binding's order, ascending by the references' canonical bytes (edition 18 R6), its
  `[kind, reference]` pairs (kind 1 a read, 2 a test), a read
  of a version reference with `"revision"`, the home revision it names. Two bindings that differ in
  `declared` alone are different bindings (edition 18's BIND-09).

**The invocation `close`** (version 2): a request to close a session at the home.

```json
{"seq": 7, "time": 12000, "kind": "invoke", "caller": "authority", "connection": 5,
 "attempt": "d5", "op": "close", "node": 1, "session": 1002, "certified": true}
```

- `caller` is the requester: the session's own caller, or `authority`, relaying the identity
  authority's certification that the session is closed at the authority.
- `session` is the session to close; it has no key and no binding.
- `certified` (always present) is `true` where the close rests on the authority's certification:
  the home closes any session on it, recorded there or not, and runs no timer of its own (§1.5
  'Evidence for closing a session at a home'). `false` is a caller's request, which needs the
  home's session record, or a statement of the session's issuance that the leader verifies, naming
  the requester (§1.4 'A caller's close'); the format carries no statement, and a request that has
  neither is refused (`notAdmitted` with `SessionUnverified`, or `unauthorized` for another caller).
- Its reply is `closed`, or one of the refusals below. A close commits a `sessionControl` `close`
  entry; a close of a session already closed commits nothing more (§1.5: a later `SessionClose`
  changes nothing).

**`reply`**: a reply the caller received. A reply the network dropped is not a `reply`; see
`dropped`.

```json
{"seq": 12, "kind": "reply", "connection": 3, "attempt": "a-7",
 "response": {"kind": "committed", "result": 0, "revision": 4,
              "receipt": {"hex": "..."}, "effects": [[{"sym": "shipOrder"}, "order-a"]]}}
```

`response.kind` is one of the following. Which kinds answer which `op`:

| `op` | Its answers |
|---|---|
| `request` | `committed`, `rejected`, `requestIdConflict`, `closedSession`, `retiredRequest`, `sessionRetired`; `outcomeUnknown`, `notAdmitted`, `bindingNotRetained`, `redirect`, `malformed`, `unauthorized` |
| `lookup` | those of `request`, and `unrecorded` |
| `query` | `read`, `queryFailed`, `mutationRequiresRequest`; `unavailable`, `redirect`, `malformed`, `unauthorized` |
| `readStale` | `stale`, `queryFailed`, `mutationRequiresRequest`; `noCachedValue`, `unavailable`, `redirect`, `malformed`, `unauthorized` |
| `close` | `closed`; `notAdmitted`, `outcomeUnknown`, `unavailable`, `redirect`, `malformed`, `unauthorized` |

A keyed delivery is never answered `unavailable`: a response to an attempt or a lookup is
authoritative, `outcomeUnknown` or `notAdmitted`, and one whose lookup cannot be completed is
answered `outcomeUnknown` (§1.4, rule 5: "`Unavailable(reason)` ... is not a substitute for
`OutcomeUnknown`").

- `committed` and `rejected`: with `revision`, `receipt` (the canonical bytes of the RCPT,
  edition 18 R7), and either `result` or `reason` (R7's number, 1 to 11) and `detail`. The
  instructions a committed request enqueued are its entry's `effects`; the receipt names their
  effect IDs. A `detail` is written as a value is, except that of reasons 5, 10 and 11, which is
  the array of its elements as R7 gives them, `[reference, homeId]` or `[reference, homeId,
  position]`, the reference written as one (`{"ref", "timeline"}`); so is a completion's and a
  query failure's. The port's writer could not write such a detail until slice 5q, so no history
  written before holds one.
- `requestIdConflict`.
- `unrecorded`: with `revision`.
- `outcomeUnknown`.
- `redirect`: with `leader`, the voter the replica last heard of as leader, or `null` (§2.3: a
  follower redirects; the delivery proposed nothing).
- `notAdmitted`: with `reason`, a string, the reason the specification names, with a bound in
  parentheses: `"QueueFull"`, `"LimitExceeded(transitionBytes)"`, `"LimitExceeded(resultBytes)"`
  (Appendix A, 'Bound exceeded'), `"AllocationExhausted"` (§1.1.1), `"ResourceExhausted"` (§2.4:
  the general normal budget full), `"BindingNotRetained"` (§6.2), `"SessionUnverified"` (§1.4 'A
  session at a home', and for a `close`, §1.5); in version 3 also `"UnstagedDependency"` (§1.2
  rules 3 and 6: a declared dependency not staged, an attempt shed early among them) and
  `"LimitExceeded(stagedBytes)"` (§1.2 rule 6: the declared dependencies do not fit the staged-byte
  bound); in version 5 also `"LimitExceeded(dependencySet)"` (Appendix A L3332); in version 8
  also `"LimitExceeded(openSessions)"` (§1.4 L627, L1104; Appendix A L3361: the first use of a
  session while the home holds as many recorded open sessions as the profile allows, never for a
  recorded session; TM6's slice 6e); in version 9 also `"OutboxBacklogExceeded"` (§2.4 L1033:
  an effect-producing request whose items do not fit what is left of the outbox quota, refused
  after its evaluation; TM6's slice 6h). It says that this delivery proposed nothing and will not
  execute (§1.4). A reason that §1.4 requires recorded is never a refusal.
- `bindingNotRetained`, `malformed`, `unauthorized`. `bindingNotRetained` means what `notAdmitted`
  with `"BindingNotRetained"` means.
- `closedSession` (§1.4 rule 4): the key's session is closed at the home and the key has no
  completion.
- `retiredRequest` (§1.4 rule 2): with `disposition`, `"wasCommitted"` or `"wasRejected"`, the
  outcome of the key's completion, which a retirement has discarded. A retired key answers so
  whatever binding a delivery presents (rule 2 comes before rule 3).
- `sessionRetired` (§1.4 rule 1): with `disposition`, `"noAdmissions"`, `"hadAdmissions"` or
  `null`, the session's disposition from the record of the compaction that retired it, or none
  once that record is dropped (§1.5).
- For a query: `read` (with `result` and `revision`, the revision of its logged observation),
  `queryFailed` (with `reason` and `detail`; its `NoOp` orders it, §2.3), `mutationRequiresRequest`
  (the query would store: a query stores nothing, §2.3; its `NoOp` orders it), and `unavailable`
  (§2.3: a strict read unable to meet its contract, or §2.4's `Unavailable(resourceExhausted)`; the
  format writes no reason). None of `unavailable` says anything of the home's state.
- For a stale read (§2.3 'Stale reads'): `stale`, with `result` and the state it was read at,
  `revision`, `timeline` and `lineage`: the query's result against the home's state at that
  revision, which is committed and applied, so in the log, in the home's timeline; never an entry
  not committed, nor two revisions mixed; with a `minimum`, in its lineage and timeline at a
  revision no lower than its revision. `noCachedValue`: the replica holds no applied state of the home at the
  minimum position, or the minimum names another lineage or timeline, or the replica lacks the code;
  it says nothing of the state. And a query's `queryFailed` and `mutationRequiresRequest`, the
  query's answer at one revision the replica holds, no lower than the minimum, which the reply does
  not name, and `unavailable` (§2.3: a bound passed, or the replica refuses under load). A stale
  read proposes no entry, is not coalesced, and stands outside every order (§2.3): no logged
  observation answers it, and a query that would store is answered `mutationRequiresRequest`,
  never a result. Without a minimum it may read an older state than its caller has seen.
- For a close (version 2): `closed`, the home has committed the session's close (a `sessionControl`
  `close` entry in the log, or from version 7 a `closeRange` entry whose range holds the session),
  or had committed it before. It stands where the close commits: no key of the session is admitted
  after it (§1.5 'Closing a session'), and a key with no completion answers `closedSession` until
  the session is compacted (§1.4 rule 4).

**`dropped`**: the harness dropped a reply (or a delivery) on its way, so the caller saw nothing.
`{"seq", "kind": "dropped", "connection", "attempt", "what": "reply" | "delivery"}`. It is there
for the reader; the checker must not need it.

**`fault`**: a fault the harness injected, for the reader.
`{"seq", "kind": "fault", "what": "crash" | "restart" | "partition" | "heal" | "crashPoint" |
"corrupt" | "rebuild" | "diverge", "node": 1, "detail": "..."}`: `corrupt` is storage handing back
other bytes for an acknowledged entry (§2.1), `rebuild` a stopped voter rebuilt from its peers,
`diverge` a replica's applied version of an object made to differ, which the next transition that
changes it finds (§2.1). A simulated case may name other faults it injects (the histories show,
among others, `withhold`, `authority`, `suspend` and `damageCheckpoint`), with `node` a voter or
`null`. A checker must not rely on these either.

**`reservation`** (version 6): the identity authority reserved a range to a home (§1.1.1).

```json
{"seq": 12, "time": 4000, "kind": "reservation", "home": 2, "what": "oids", "number": 2,
 "range": [10001, 20000]}
```

- `home` is the home the range is reserved to, `what` is `"oids"` or `"effectIds"`, `range` the
  serials `[low, high]` of the home's key, `low` ≤ `high`, and `number` the reservation's number
  among the home's of that kind, 2 or more (the first is the header's `oids` and `effectIds`), as
  a `rangeReservation` entry numbers it. One event per range: the authority answering a number it
  already reserved again (a lost answer, a second leader asking) writes none.
- A `rangeReservation` entry names a range a `reservation` event with a smaller `seq` reserved to
  its home under the same number; a home's log need not hold every range reserved to it.

**`journal`** (version 9): a call of a home's leader to the test journal (§6.4.1, §6.4.5), or the
test's own reconciliation, with the answer the caller got.

```json
{"seq": 40, "time": 91000, "kind": "journal", "home": 2, "op": "authorize",
 "effectId": "<hex>", "answer": "authorized", "attempt": 1}
```

- `op` `"register"`: `key` (as a completion's), `effectIds` (the hexes of the key's effects, in
  ordinal order); the registration of the key's complete association. `answer` `"registered"`
  or `"quarantined"` (another association under a registered key, which authorizes nothing).
- `op` `"authorize"`: `effectId`; `answer` `"authorized"`, with `attempt` the attempt it authorizes
  (1, 2, …, one more than the effect's last), or `"refused"` (none allowed in its state), or
  `"unknown"` (no registration names the effect; a correct home asks only for an effect it
  registered, so from version 11 this follows a `forget` of it).
- `op` `"report"`: `effectId`, `attempt`, `outcome` (`"created"`, `"exists"`, `"rejected"` — the
  recipient's definite answers — or `"unknown"`); `answer` `"resolved"`, `"retryable"` (the
  outcome unknown, the recipient idempotent: another attempt may be authorized), `"unresolved"`
  (the outcome unknown, the recipient without idempotency) or `"stale"` (not the latest attempt).
- `op` `"acknowledge"`: `effectId`; `answer` `"acknowledged"` (the compaction evidence, given for
  a resolved effect) or `"refused"`.
- `op` `"lookup"`: `effectId`; `answer` the effect's state at the journal: `"registered"`,
  `"dispatching"`, `"retryable"`, `"unresolved"`, `"resolved"`, `"acknowledged"` or `"unknown"`,
  and `attempt`, its last; with `"unknown"`, no `attempt`.
- `op` `"reconcile"` (no `home`: the test as the operator, §6.4.5 L1796): `effectId`,
  `"resolution": "resolve" | "another"`; `answer` `"resolved"`, `"retryable"` or `"refused"`.
  From version 12 a `reconcile` with `"resolution": "resolve"` also carries `finding`, whatever the
  answer: `"ordered"` where the operator resolves the item on an order that the recipient holds
  under the effect ID, `"notOrdered"` where the resolution states that no order was made (§6.4.2
  L1651). One with `"another"` carries none: without idempotency it rests on the same finding as
  `"notOrdered"` (L1649), and at an idempotent recipient it needs none (§6.4.1 L1631).
- `op` `"forget"` (version 11; no `home`: the test making the journal fail its assumption, §6.3):
  `effectId`; `answer` `"forgotten"` (or `"unknown"` for an effect it did not know). The journal
  forgets that effect and the registration's bytes; the other effects the registration named stay
  known, each in its state (a registration of the key again would be taken as new, which a correct
  home never sends: the format's 'What version 11 changes'). From then the journal answers a
  `lookup` of the effect `"unknown"`, an `authorize` `"unknown"`, a `report` `"stale"`, and an
  `acknowledge` and a `reconcile` `"refused"`, as for an effect it never registered.
- In each, `answer` may instead be a fault: `"unavailable"` (the call was refused and changed
  nothing), `"lost"` or `"ambiguous"` (the call took effect, and its answer was lost or
  ambiguous; the event's other answer fields are then absent).

**`recipient`** (version 9): a dispatch of a home's leader to the test recipient (§6.4.2).

```json
{"seq": 41, "time": 92000, "kind": "recipient", "home": 2, "op": "createIfAbsent",
 "effectId": "<hex>", "order": [2, 17, 0], "answer": "created"}
```

- `op` `"createIfAbsent"` (an idempotent recipient, or the defect) or `"create"` (one without
  idempotency); `order` the instruction's `[homeId, revision, ordinal]` (§6.4.1 L1637), the
  revision that of the completion that enqueued it.
- `answer` `"created"`, `"exists"` (the same instruction under the effect ID found), `"rejected"`
  (other instruction data under the ID), or a fault as a journal call's, or `"crashed"` (the
  defect's recipient stopped between marking the ID seen and creating the order).
- Version 12: `attempt` and `sent`, both always present, whatever the answer:

  ```json
  {"seq": 57, "time": 95000, "kind": "recipient", "home": 2, "op": "createIfAbsent",
   "effectId": "<hex>", "order": [2, 17, 0], "answer": "exists", "attempt": 1, "sent": 92000}
  ```

  - `attempt` is the attempt the call was sent under: the `attempt` of the journal's `authorized`
    answer that its leader held as it sent the call. A leader that sent under an attempt it
    learned from a `lookup` would write that attempt; no leader of the port does.
  - `sent` is the time the leader sent the call, on the scale of every event's `time` and no later
    than this event's own. The event's place and its `seq` stay those of the handling. An event
    with an earlier `time` than `sent` came before the sending and one with a later `time` after
    it; of an event at the same `time` as `sent`, the history does not say which came first.
  - Calls are handled in any order, whatever the order they were sent in: a call of attempt 1 may
    be handled after attempt 1 was reported, after attempt 2 was authorized and after attempt 2's
    own call. A call still on its way when the run ends is no event.

**`entry`**: an entry of the group's committed log, in log order, written once it is known to be
committed. The log is evidence where §7.2 says the oracle decides from the committed prefix (an
OID spent at a revision, §1.1.1, L2162; the revision a status names), for checking the stock and
the outbox, and in version 2 for the conditions of a retirement and a compaction (§1.5). It is
never a source of expected answers (§7.2, L2144). In version 2 the entries are the home's whole
committed log from its first entry: a harness whose nodes compact their log during the run
fetches the entries during the run as well as at its end, merging them by index, so that the
compaction loses none.

```json
{"seq": 30, "kind": "entry", "index": 5, "term": 2, "home": 2, "type": "allocationBlock",
 "revision": 5, "record": {"term": 2, "serials": [16385, 32768], "effects": [257, 512]}}
```

`record` by `type`, in both versions:
- `allocationBlock`: `term`, `serials`, `effects` (each `[low, high]`, empty when low > high).
- `installation` (versions 1 and 2): `root` (oid) and `published` (the OIDs, the root among them).
- `mutationCompletion`: `key`, `binding`, `outcome` (`{"kind": "committed", "result"}` or
  `{"kind": "rejected", "reason", "detail"}`; a committed request's instructions are the record's
  `effects`), `published` (OIDs of objects published),
  `changed` (OIDs of published objects changed), `effects` (`[{"ordinal", "effectId",
  "instruction"}]`); in version 5 also `dependencies` (`[{"oid", "version"}]`, above).
- `strictObservation`: `{"observation": "status", "key", "answer"}` or `{"observation": "read",
  "query", "result"}`. A status `answer` is R8's answer code: 0 Unrecorded, 1 Committed, 2
  Rejected, 3 ClosedSession, 4 RetiredRequest, 5 SessionRetired, 6 SessionRetiredNoAdmissions, 7
  SessionRetiredHadAdmissions; in version 2 also the port's edition MT-1's 8
  RetiredRequestWasCommitted and 9 RetiredRequestWasRejected (`edition.md` §2, decision T40:
  edition 18's 4 carries no disposition). Since slice 5o the port writes 4 for a retired request
  (TESSERA v1.6 L923: the answer names the status alone, and the disposition is the key's
  retirement, the `retirement` record that names it); a reader still reads 8 and 9 in histories
  written before. A read's `query` is the hex of `H(TCE(QUERY))`, R8's
  subject, and its `result` an outcome as a completion's is.
- `noOp`: `{}`.

`record` by `type`, from version 2 on:
- `retirement` (RET, §1.5 'Retirement'): `{"keys": [{"keyDigest", "key", "disposition"}, ...]}`,
  every key the retirement names, at least one: `keyDigest` the hex of the key's digest, which the
  retirement carries; `key` the key itself, where the history's log holds the key's completion (it
  may be absent, and a reader finds the key by computing the digest of each key completed before);
  and `disposition`, `"wasCommitted"` or `"wasRejected"`, the outcome of the key's completion.
- `sessionControl`: `{"control": "close", "session": n}` (SCL, §1.5 'Closing a session'), or
  `{"control": "compact", "session": n, "disposition": "noAdmissions" | "hadAdmissions"}` (SRT,
  'Compacting a closed session'), the disposition the compaction records; from version 7 also
  `{"control": "closeRange", "range": [low, high]}` (RSC), the closure of a certified range
  (above, 'What version 7 changes'); from version 8 also `{"control": "compactRange", "range":
  [low, high], "admitted": [s, ...]}` (SRR), the compaction of a run of closed sessions to a
  retired range (above, 'What version 8 changes').
- `outboxControl` (OBC; version 9): `{"changes": [{"effectId", "state", "attempt"}, ...]}`
  (above, 'What version 9 changes').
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
  number already held again names the same range, and changes nothing. In version 6 each names a
  range a `reservation` event reserved earlier; the events may run ahead of the log (a range the
  authority reserved that the home has not yet taken), never the reverse.

`record` by `type`, from version 3 on:
- `placementControl`: `{"control": "homeCreate", "root", "published"}`, the home's creation
  (§1.1.2): `root` its root's OID, `published` the OIDs it published, the root among them. It is
  the home's first entry other than its allocation blocks.
- `strictObservation` in versions 3 and 4, besides a status lookup and a read, and
  `publicationObservation` from version 5: `{"observation": "publication"}` (OBP, §2.3 'Observations
  of publication'; TM5's slice 5e1), an observation of publication — since slice 5o of log type
  `PublicationObservation` (TESSERA v1.6 L918), which versions 3 and 4 write as `strictObservation`
  —, which records its revision alone, the entry's `revision` (§2.1). Its answers travel to the
  homes that asked and are not in the log; a reader finds them from the prefix through the entry: an
  OID is published there if the home's creation or a completion at or before the entry published it,
  and spent if nothing is published under it and its serial lies in an allocation block of a term
  earlier than the entry's (§1.1.1, 'Spent OIDs'). It takes the home's slot of serialized admission,
  as a `mutationCompletion`, the other observations, a `noOp`, a session's close (`sessionControl`
  close, and from version 7 `closeRange`), from version 8 a run's compaction (`compactRange`) and
  from version 9 an `outboxControl` do.
  An observation of publication follows another of its home's only where no other work waited for
  the slot (a ready attempt, or a transition of the home's own control work, which then goes first),
  and the home makes no entry between them to make room for it; while work waits, there is at most
  one of them for every two of those entries, and one more (§2.3 L966 'Within two entries',
  'Coalesced'; TESSERA v1.6). Until the port's slice 5l a home that held a request just after an
  observation, with nothing else ready, committed a `noOp` first, as the fourteenth draft of v1.5
  required; histories written since have none there.

`revision` is the home revision the entry advanced the home to: every entry of the home advances
it by one.

## Several homes (version 3)

A group's homes share its log, its terms and its leader, and nothing else (§1.1.2: a home is the
unit of strict atomicity). A key names its home (`KEY`'s `homeId`), so the same caller, session
and token at two homes are two keys; each home's results follow from its own operation
specification and initial state, its OIDs and effect IDs come from its own reservations and
blocks, and a retirement, a tick, a checkpoint or an inclusion record is its home's. A session is
the identity authority's, and its close at a home closes it at that home alone (§1.5 'Closing a
session'). What binds the homes is the one log: every entry has one index and one term, whatever
its home, and an index holds one home's entry (a home batch carries one home's transitions, §1.2
'Home batches'; the simulated runs write no batch).

**OIDs and reservations.** An OID of the port carries a home's key in its upper 64 bits and its
serial in its lower 64 (the port's layout, ADR-T01 B.4), and the authority reserves a home's
ranges only under its key, so two homes' reservations of the same serials, as the header's example
shows, are disjoint ranges of OIDs (§1.1.1): a range is the OIDs of one key whose serials lie in
it. Effect IDs are written the same way. The header's `oids` and `effectIds` are serials of that
home's key. The key does not make an OID an object of that home: an OID is of the home whose
range holds it, by the header's first reservations and the `rangeReservation` entries (§1.1.2,
the range reservation record resolves an OID to its home), and an OID that no range holds is of
no home (§1.2 rule 5, L453 to L456; ADR-T01 finding 10). A reader resolves an OID to its home by
those ranges; the port routes by them since its slice 5m. From version 6 the ranges are the header's
first reservations and those of the `reservation` events, which the `rangeReservation` entries
repeat: an OID is of the home a reservation with a smaller `seq` than the reply that
records a decision about it reserved it to, whether or not that home's log holds the range (the
authority's record decides, §1.2 rule 5 L453, 'Looked up at once', §7.2 L2293). The reply that
records a decision is the first `reply` that answers the key committed or rejected; where no
caller saw one, the completion entry that records it.

## Several groups (version 4)

Groups share nothing but the identity authority and the objects one publishes for another to
read (§1.1.2, §1.2): each has its own log, terms, leader, replicas and homes, and a history's
checks of a log, its terms and its leader are each group's. What binds them is what binds two
homes of one group beyond their log: a declared dependency on another home's object, staged
from that home's replicas, and an answer about publication. A rejection or a query's failure
`NotYetPublished` or `ObjectGone` that names a home of another group (`[reference, homeId,
position]`, edition 18 R7) is decided from that home's entries, at its revision `position`,
whatever group holds them; and a read of another home's object, staged deeply immutable, has the
value its publishing completion gave it, in whichever group.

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
- **`replenish: n reorderingBelow: t`** (from version 9; TM6's slice 6h): `count := count + n`;
  then, only if `count < t`, the instruction `[{"sym": "shipOrder"}, "reorder"]` goes to the outbox
  in the same transition. The result is `count`. Where `count` is at least `t` it enqueues
  nothing: a mutation whose turn enqueues an effect only on a condition that it finds false (§7.3
  L2507, the drain test's item 3).
- **`sellOneFor: a andOneFor: b`** (from version 10; TM6's slice 6j): if `count < 2`, the
  application failure of `sellOneFor:`, with its detail; nothing changes. Otherwise
  `count := count - 2`, and the instructions `[{"sym": "shipOrder"}, a]` and
  `[{"sym": "shipOrder"}, b]` go to the outbox in the same transition, in that order, ordinals 1
  and 2; the result is `count`. Its two items are one key's, registered together (§6.4.1 L1607;
  the `journal` event's association).
- **Query `count`:** answers `count`.

## The operation specification `shop-1`

The shop of the implementing session's simulated cases (receipts, coalescing, allocation, further
ranges), in the implementing session's statement.
- **State:** `items`, a map from a label (a String) to a count (a non-negative Integer), empty at
  the opening (`"initial": {"items": {}}`); the outbox, an ordered list of instructions.
- **`stock: label count: n`** (request): an absent label is added with count `n`; a present one's
  count grows by `n`. The result is the label's count afterwards. What it publishes is left open:
  the histories show an absent label's stock publishing one object of the map's representation, from
  the leader's block, and a present label's none.
- **`ship: n of: label`** (request): an absent label is an application failure (rejected, reason
  1, its detail not fixed here). A count below `n` is an application failure, rejected with reason
  1 and detail `[{"sym": "signal"}, {"sym": "Error"}, "not enough <label>"]`; nothing changes.
  Otherwise the count shrinks by `n`, the instruction `[{"sym": "ship"}, label, n]` goes to the
  outbox in the same transition, and the result is the instruction's ordinal among the request's
  effects, 1.
- **`publishNew: label count: n`** (request): publishes one new deeply immutable object (§1.1.3)
  under a fresh OID from the leader's block; the state above does not change. The result is a live
  reference to it, `{"ref": "<oid hex>", "timeline": <the home's>}`: an OID published by no earlier
  transition, inside the reservations held when the transition commits, and the one OID the
  completion's `published` names.
- **`publishPriceList: c of: s`** (request): publishes `c` new deeply immutable objects of about
  `s` bytes each; the state does not change; the result is `c`. From version 12 it publishes
  `c + 1`: a list, and its `c` entries of about `s` bytes each. The result is still `c`.
- **`bytesOfSize: n`** (request): the state does not change; the result is `n` zero bytes,
  `{"hex": "00…"}` (at 65,527 bytes its `RES` is the result bound, §7.2's largest receipt).
- **Query `countOf: label`**: the label's count; for an absent label the query fails (its answer
  not fixed here).
- As a query, a request that would store (`stock:count:`, `ship:of:` that would ship, the two
  publications) stops with `mutationRequiresRequest` (§2.3); `ship:of:` fails as its request is
  rejected.
- Work that allocates nothing is never refused with `AllocationExhausted` (§1.1.1, §2.5):
  `bytesOfSize:` allocates nothing; `ship:of:` takes an effect ID, the publications OIDs.

## The operation specification `shop-2`

The shop of TM5's staging cases (slices 5b to 5h), in the implementing session's statement:
`shop-1`'s state and operations, and shelves, which a shop publishes deeply immutable (§1.1.3)
and which a turn or a query at another home reads when its request declares them (§1.2). Every
operation of `shop-1` is one of `shop-2`, with the same results.

- **State:** `shop-1`'s `items` and outbox, and `kept`: nil at the opening, or what the last of
  `keep:`, `keepFirstOf:` and `keepNewShelf` stored there. The starting state is written as
  `shop-1`'s, `{"items": {}}`; `kept` starts nil.
- **Shelves.** A shelf has a `label`, an Integer or a String, and `contents`: nil, a byte string,
  a list, or a shelf (or another object, for `publishShelfHolding:`). A publication below freezes
  a graph of shelves and publishes it deeply immutable under fresh OIDs from the leader's block,
  and its result is a live reference to the graph's root: an OID published by no earlier
  transition and among those its completion's `published` names. How many objects the graph
  publishes beside its root, and which OID each takes, are left open. A reader knows the root
  from the result; it knows another object of the graph only from a later result that names it
  (`firstOf:`), whose value is then the one the publishing request gave it.
- **Mutable and deeply immutable.** A home's root, and whatever its creation, `stock:count:` or
  `keepItems:` publishes, is mutable; what a publication of `shop-1` or `shop-2` publishes is
  deeply immutable (§1.1.3), and its value never changes. A declared object of another home is
  staged as one or the other by that home's log (§1.2 rule 4), and nothing else of it matters to
  these operations.
- **`publishCatalogue: c of: s`** (request): publishes the catalogue, a shelf labelled
  `"catalogue"` whose contents are a list of `c` entries, entry `i` (from 1) a shelf labelled `i`
  whose contents are the list `[s zero bytes, a shelf labelled i with no contents]`. The state
  does not change; the result is a live reference to the catalogue.
- **`publishChainOf: n`** (request, `n` ≥ 1): publishes `n` shelves labelled 1 to `n`, each
  holding the next as its contents and the last none. The result is a live reference to the
  first.
- **`publishBlob: s`** (request): publishes a shelf labelled `"blob"` whose contents are `s` zero
  bytes. The result is a live reference to it.
- **`publishShelfHolding: x`** (request): publishes a shelf labelled `"holder"` whose contents
  are `x`, a reference argument. Where `x` is an object of another home, the publication takes its
  flag from what the request declared (§1.1.3, 'The frozen graph must be closed over immutable
  objects'): it commits where `x` was staged deeply immutable, and is rejected
  `ImmutabilityViolation` (reason 4) where it was staged mutable, `UndeclaredRead` (reason 9)
  where the request declares nothing that covers it, and `NotYetPublished` or `ObjectGone`
  (reasons 10, 11) where nothing is published under its OID. The result is a live reference to
  the holder.
- **`publishLink: label holding: x`** (request; slice 5e6): publishes a shelf labelled `label`,
  an Integer, whose contents are `x`, nil or a reference argument, as `publishShelfHolding:`
  publishes its holder, with the same outcomes where `x` is an object of another home. The result
  is a live reference to the link. A chain whose links alternate between two homes is built by
  turns at each, every link holding the last link the other home published.
- **`publishLeaves: n`** (request, `n` ≥ 1; slice 5e5c): publishes a shelf labelled `"leaves"`
  whose contents are a list of `n` shelves labelled 1 to `n`, each with no contents. The result is
  a live reference to it.
- **`countOf: label`** as a request (from version 12; as a query it is `shop-1`'s): the result is
  the label's count, and nothing changes; for an absent label it is an application failure,
  rejected with reason 1, its detail not fixed here. It allocates nothing.
- **`enqueueMany: n`** (request, 0 ≤ `n` ≤ 16; from version 12): the instructions `1`, `2`, …,
  `n`, each an Integer, go to the outbox in the same transition, in that order, ordinals 1 to
  `n`; the rest of the state does not change; the result is `n`. With `n` = 0 it enqueues
  nothing. Sixteen is the profile's bound on one request's effects (Appendix A), and the
  histories ask for no more. It takes effect IDs and no OID.
- **`keepItems: c`** (request, `c` ≥ 0; from version 12): the shop keeps a new list of `c` new
  items, in place of the list an earlier `keepItems:` had it keep. It publishes `c + 1` objects,
  the list and its items, all mutable, under fresh OIDs from the leader's block, and changes the
  home's root, which holds the list. The list is neither in `items` nor in `kept`, and no
  operation of this specification reads it. The result is `c`.
- **`publishHolderOf: x`** (request; slice 5e5c): reads `x`'s contents, a list of shelves, as the
  reads below do, and publishes a shelf labelled `"holder"` whose contents are a new list of the
  same references, in the same order: the holder refers to `x`'s entries and not to `x`. Where `x`
  is an object of another home, its outcomes are the reads', and the entries take their flag from
  what was staged as `publishShelfHolding:`'s `x` does. The result is a live reference to the
  holder; `firstOf:` it answers `x`'s first entry.
- **Reads of a shelf.** `labelOf: x` answers `x`'s label; `sumOfLabelsIn: x` the sum of the
  labels of the entries in `x`'s contents, a list of shelves labelled by Integers; `firstOf: x` a
  live reference to the first entry of `x`'s contents; `sumAlong: x` the sum of the labels along
  the chain from `x`, each shelf's contents the next or none. Each is a request, and a query
  where the history sends it as one; none changes the state. Each sends to `x` and to what it
  reads through `x` (§1.1.4): where they are of another home, the request must declare them for
  reading (a declaration of `x` covers its closure, §1.2 rule 2), and a turn's outcome is that of
  §1.1.4's table and §1.2's rules 5 and 7: the value where they were staged deeply immutable;
  `CrossHomeTransaction` (reason 3) naming the mutable object reached; `UndeclaredRead` (reason 9)
  naming an object not declared for reading; `NotYetPublished` or `ObjectGone` (reasons 10, 11)
  where nothing is published under the OID. A query fails with the same reasons, as §2.3 orders
  a failure; an object of the shop's own home is read as it is.
- **`relabel: x`** (request): reads `x`'s contents and stores `"relabelled"` into its label, both
  sends to `x` (§1.1.4). For `x` of another home: staged mutable, declared for reading or for
  testing alone, the turn is rejected `CrossHomeTransaction` (reason 3) naming `x`; staged deeply
  immutable and declared for reading, `ImmutabilityViolation` (reason 4); deeply immutable and
  declared for testing alone, or not declared, `UndeclaredRead` (reason 9).
- **`isImmutable: x`** (request): `x`'s flag (§1.1.3, 'The flag test reads no state'): `true`
  where it was staged deeply immutable, `false` where staged mutable; for `x` of another home that
  the request declares for neither reading nor testing, `UndeclaredRead` (reason 9); for nothing
  published under the OID, `NotYetPublished` or `ObjectGone`.
- **`republish: x`** (a request, never a query; version 6): sends `publishDeeplyImmutable` to `x`
  and answers what it answers (§1.1.3, 'No in-place conversion', L324 to L325; L342; L365). `x`
  deeply immutable, of the home or staged so: `x` unchanged, and the turn commits, publishing
  nothing. `x` a published mutable object, of the home or of another home declared for reading or
  for testing: `ImmutabilityViolation` (reason 4) naming `x`, in every home (L325: not
  `CrossHomeTransaction`). `x` of another home declared for neither: `UndeclaredRead` (reason 9).
  Nothing published under `x`'s OID: `NotYetPublished` or `ObjectGone` (reasons 10, 11) naming it,
  as for `isImmutable:` (§7.2 L2239): for another home's, at the revision of the observation the
  attempt's request made; for the turn's own home, decided from its state.
- **`countAt: shop of: label`** (request): `shop`'s count of `label`, `shop` another home's root,
  a mutable object: `UndeclaredRead` (reason 9) where undeclared, `CrossHomeTransaction`
  (reason 3) where declared.
- **`publishMarkedShelf`** (request): publishes a shelf labelled `"marked"` with no contents,
  stores it in `kept`, and answers a live reference to it. **`testIfMarked: x`** (request): where
  `kept` is nil, `{"sym": "notMarked"}`, without sending to `x`; otherwise `x`'s flag, as
  `isImmutable:` answers it. Which of the two a turn takes is chosen by the shop's own state, so
  whether its request had to declare `x` depends on where its key was serialized (§1.2 rule 7).
- **The query `isDeeplyImmutable`** sent to a published object of the home, not to its root: the
  object's flag, `true` for what a shelf publication published. Where nothing is published under
  the receiver's OID, the query fails `NotYetPublished` or `ObjectGone` (reasons 10, 11) naming it
  at the home's revision it read.
- **What a shop keeps.** `keep: x` (request) stores the reference `x` in `kept` without sending
  to it (so its request declares nothing it needs), and answers `true`; `keepFirstOf: x` stores
  the first entry of `x`'s contents, reading `x` as the reads above do, and answers `true`;
  `keepNewShelf` stores a new mutable shelf of the home's own, labelled `"kept"` with no contents,
  and answers `true`; it is never deeply immutable, and what its completion publishes for it is
  left open, as for `stock:count:`.
- **Reads of what is kept.** Each is a request, and a query where the history sends it as one;
  each reads what is kept, which the shop's own state chooses (§1.2 rule 7, 'Local state can still
  choose'), with the outcomes of the reads above. `labelOfKept` answers the kept shelf's label;
  `keptLabelsAnd: label` `[sumOfLabelsIn: kept, the count of label]`; `sumOfKept`
  `sumOfLabelsIn:` of the kept shelf's contents (`kept` a holder of `publishShelfHolding:`, whose
  contents are a catalogue); `isKeptImmutable` the kept object's flag; `countOfKept: label` the
  kept object's count of `label`, where `kept` is another home's root, a mutable object: a turn
  is rejected with reason 3 naming it where it was declared, for reading or for testing alone, and
  with reason 9 where it was not, and a query fails with reason 3 wherever it was declared
  (§1.1.4: a query that reaches a declared mutable object of another home fails, `CrossHomeQuery`,
  written as `CrossHomeTransaction`'s record). `relabelKept` stores `"relabelled"` into the kept
  shelf's label: as a request, as `relabel:` does to it; as a query, it stops with
  `mutationRequiresRequest` (R5.6), whether `kept` is of another home or the shop's own.

## Keys

A key runs at most once (§1.4). A retry of a key presenting its binding gets the key's recorded
response, receipt byte for byte; one presenting another binding gets `requestIdConflict`. Once
the key is retired, every delivery of it gets `retiredRequest` (§1.4 rule 2), and it never runs
again (§1.5). Once its session is closed, a key with no completion is never admitted, and answers
`closedSession` until the session is compacted (§1.4 rule 4, §1.5).

## How the histories are made

A group that is restored in a simulated run gets a world of its own, which runs beside the old group's on one
clock and shares the identity authority with it. The case writes both as one history of version 13
(`TesseraRestorationCase historyLines`, `TesseraHistoryWriter linesFor:acts:`): events in the order of the clock,
an old lineage's before a later one's at the same time, then each group's committed log. Two groups run in turns of
five seconds. An entry that no old machine ever knew to be committed, and that the reconciliation proves to be, stands
in the old group's log, whether the new group begins with it or finds it late.

A simulated world's `historyLines` writes version 12 for its run (TM6's slice 6o): version 11's,
with the attempt and the time of sending of each call to the recipient, which the world notes as a
leader's call leaves it (`TesseraWorldDispatch`), with what a resolution of the test as the operator
rests on, and with `shop-2`'s three further requests. From
slice 6m it wrote version 11: version 10's, with the test's `forget` of an effect at the journal
where a case makes the journal fail its assumption, and the home's `unresolvedDelivery` change of
an item it held `registered` or `dispatching` once a `lookup` of it answers `unknown`. From slice
6j it wrote version 10, version 9's records with `stock-1`'s `sellOneFor:andOneFor:` among its
requests. From slice 6h it wrote version 9 for every run: where the run has a test journal and
recipient, the leaders' calls to them as `journal` and `recipient` events and the homes'
`outboxControl` entries, and otherwise `"dispatch": "none"`. From slice 6d it wrote
version 8, each compaction of a run as a `compactRange` entry. From slice 6c it wrote version 7,
each range closure as a `closeRange` entry, whether a delivery's certification or the home's own
request to the authority made it. From slice tessera-checker-gaps it wrote version 6: the world
notes each further range the identity authority reserves (a leader's request for one, which the
world carries to the authority, and a case's own reservation through
`TesseraGroupCase>>reserve:number:for:`) and writes it as a `reservation` event. From slice 5q it
wrote version 5 for every run; until then version 4 for a run whose homes are open in more than one
group (the cases of `TesseraSeveralGroupsTest` and the others built on `TesseraSeveralGroupsCase`;
slice 5j), version 3 for a run of several homes in one group (the cases of
`TesseraSeveralHomesTest`) and version 2 for a run of one. `historyLinesOfVersion:` writes the
version it is told, version 3 and below of a world of several groups its first group alone. In
versions 4 to 12 each group in which a home is open is written with its voters, its homes and its
whole committed log, the entries a compaction dropped among them. The shop of the simulated cases
(`TesseraShopFixture`) is written as `shop-2` from version 2 and as `shop-1` in version 1. Across
processes, a node's caller writes version 5 since slice 5q, for one home as for a deployment of
several (`TesseraNodeCaller writeHistory:configurations:entries:`; TM5's slice 5i3); until then
version 2 for one home and version 3 for several. The retirement case across processes writes
version 10 since TM6's slice 6k, for the closure and compaction of a certified range
(`closeRange`, `compactRange`): the caller, which does not see the authority reserve, writes a
`reservation` event at time 0 for each further range a home's `rangeReservation` entry took
(`noteReservationsIn:`); a range no home took holds nothing the history names. The drain case
across processes (TM6's slice 6k2) writes version 10 too, `"dispatch": "nonProduction"` and
`"recipient": "idempotent"` in its profile: its journal and recipient events are the calls the
non-production journal's process noted (`TesseraNodeCaller noteCallsOfJournal:at:`), each with the
answer the journal gave and at the time it handled the call, on the caller's time line (both
read the clock that counts through sleep, H13). A call that found the journal's process down
reached no journal and is no event, as a delivery that finds no node is none. Where a call's
connection ended before its answer reached the leader, the leader got `lost`, and the history
shows what the journal answered: the checker lets a change follow only an answer that allows it,
so an answer the leader never got permits nothing it then commits. The journal's process does not
learn when a call was sent, so these histories stay in version 10.

`python3 tessera/tools/export_histories.py`, from the repository's root, builds the project's
image, runs its simulated scenarios (`TesseraGroupTest exportHistories`), and writes each history
to `tessera/build/histories/<scenario>.jsonl` (or the directory `--out` names), for the checker's
`TESSERA_HISTORIES`: `TESSERA_HISTORIES=$PWD/tessera/build/histories cargo test -p mt-conformance
--test tessera_oracle -- --nocapture` checks each one ([checker.md](checker.md)). With `--every` it
writes the history of every simulated group case, except a case that runs a broken variant on
purpose (`isCounterexample`, TM6's slice 6d2b): its history is a counterexample for the checker
to reject, not one of the run's. Four more are left out, which send operations that no operation
specification has (`isOutsideTheFormat`): one since 2026-12-26, three since 2026-12-28, which show a
store into a staged `Array` and that no handler of a turn runs past its rejection. The directory is not
emptied first; empty it before a run. `--chance N` adds the first N schedules by chance of a group that is
restored from its backup (`TesseraRestorationByChanceTest`), whose tests run several groups each and so are not among
the cases.

TM3's gate across processes (`crates/manytalk/tests/tessera_nodes.rs`) writes its own: its caller,
`TesseraNodeCaller` in a process of its own, records an `invoke` for each delivery once its
connection is made and a `reply` for each response; a delivery that found no node listening
reached nothing and is not recorded. A delivery it sends without reading the answer, the gate's
lost reply, is an `invoke` followed by a `dropped` (`reply`). It records a `fault` (`crash`) once
it sees a killed node gone, and a `fault` (`restart`) once a restarted node answers again. At
the end it asks a node for the group's committed log (the wire's
`entries`) and writes the history between a line `>>> tessera-history <name>` and a line
`<<< tessera-history`, the entries after its events. `time` is then milliseconds since the
caller started, on its monotonic clock. From version 2 on it asks for the log whole: where the
nodes compact
their log during the run, the caller must fetch it during the run as well, merging by index. The
test hands the history to the checker and fails unless it is accepted.
