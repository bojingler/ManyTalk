# The port's execution profile, MT-P0-1 (version 7)

TESSERA asks an implementation to publish a versioned execution profile before it runs Phase 0
(§1.3). This is the port's: `P0-default-24`'s sizing (Appendix A) with every difference the port
makes, and a reproducibility part of edition 18 with the port's own edition beside it. The values
in force are `TesseraProfile`'s, one method each, named after Appendix A's row. A value changes
only by a new version of this profile, never in place (§0.5). Version 1 was Phase 0a's; version 2
is Phase 0b's; version 3 enables the dependency set of TESSERA v1.6; version 4 adds the copies of
remote objects; version 5 is Phase 0c's; version 6 is Phase 0's trust layer; version 7 takes edition 18's bounds
of the encoding. Each says below what it changes.

| | |
|---|---|
| Profile | MT-P0-1, version 7, of 2026-12-26 (TESSERA v1.6's fourteenth draft); version 6 of 2026-12-25 (milestone TM7, Phase 0's trust layer); version 5 of 2026-12-17 (milestone TM6, Phase 0c); version 4 of 2026-12-08 (the copy of remote objects, T53 to T57); version 3 of 2026-12-06 (TESSERA v1.6's slice 5q); version 2 of 2026-12-05 (milestone TM5) was Phase 0b's, version 1 of 2026-12-03 (milestone TM4) Phase 0a's |
| Sizing part | Appendix A's `P0-default-24`, with the differences below (`P0-default-23` in version 6, `P0-default-22` until version 5) |
| Reproducibility part | edition 18 (Appendix A.1) without `TIS-1`, and the port's edition MT-4 ([edition.md](edition.md)); edition 17 with MT-3 in version 6; edition 16 until version 5, with MT-2, and MT-1 until version 3 |
| Trust suite | TS-1 between processes. The simulated world, whose histories the checker judges, runs under TS-0, the port's open stub suite, which checks structure and identities and signs nothing (difference 34) |
| Fault budget | one voter domain of each group of three voters (one group; two in one gate configuration, below); the identity authority's, for an outage longer than the leases a quorum holds (§6.4.3) |

## What version 7 changes

Version 7 stands on `P0-default-24` with edition 18 and changes no value that version 6 published. Edition
18 bounds the encoding: arrays and maps nest at most 4,096 deep, and a bignum has at most 512 bytes (R1).
The port has kept both since its review of 2026-12-25; what is new is the answer (§1.3, 'The bounds of
the encoding'):

- **A turn whose result, an object that it would write or an instruction would pass them**, by itself or in
  a record of A.1 that holds it, ends `NotAdmitted(LimitExceeded(nesting))` with nothing recorded, and a
  query `Unavailable`. A result too
  deep was an error of the home's before, and an Array that holds itself kept the home busy for ever.
- **The bounds on a result's, the instructions' and a transition's bytes** are as they were, and are kept
  while a value is encoded, no longer afterwards alone: a value may hold the same part many times.
- **A request or a status lookup whose binding passes them** is malformed, as it was.
- **How deep each may nest by itself** (§1.3): a binding and a result 4,095 levels, an instruction 4,093, an
  object version and a query 4,096.
- **A home's entries, its checkpoints and a snapshot hold canonical bytes** where a record in them could pass the
  bounds otherwise: every object version, a logged observation, a completion's outcome (edition MT-4,
  sections 4 and 5). A store that version 6 wrote is read as it is.

The port's edition becomes MT-4, whose contexts of a secure channel name this version, `MT-P0-1-v7`. A
machine under version 6 and one under version 7 open no channel.

## What version 6 changes

Version 6 enables Phase 0's trust layer (§6.5; milestone TM7) and changes no value that version 5
published. It stands on `P0-default-23` with edition 17. Of what the port uses, edition 17 changes
the bytes of the initiator's channel proof alone, which no earlier version used; the port's edition
becomes MT-3, which adds the context of a secure channel, naming this version `MT-P0-1-v6`, and the
value kind of an array literal (T74), and changes no byte of MT-2.

- **The suite TS-1** between processes: X25519MLKEM768 for the exchange of keys, ML-DSA-65 with
  Ed25519 for every signature but the trust root's, SLH-DSA-SHA2-192s for that, AES-256-GCM and
  SHA-384, from crates in pure Rust that every `manytalk` holds (decisions T67 and T68).
- **Every connection between processes is a secure channel** (§6.5.4). A machine without a
  credential that stands opens none and accepts none.
- **Enrollment, renewal, key rotation, revocation and the floor** (§6.5.3). Revocation and key
  rotation are the acts of §6.3's list that are enabled, as under `P0-default-23`, by the decision
  of the specification's owner that §0.5 records.
- **Several machines** (decision T70): difference 6 ends.

Differences 18 and 25, the trust layer's parts of 0a and 0b, give way to what is left of them;
differences 32 to 34 are new.

## What version 5 changes

Version 5 enables what Phase 0c needs (§7.1: certified coverage and retired ranges, the horizon
and pins, and the outbox lifecycle against the test journal and recipient; milestone TM6) and
changes no value that version 4 published. It publishes Appendix A's values that Phase 0c brings
into force and the port's own beside them:

- **Retired-range certification** (L3362): a home asks the identity authority for the
  certification of closed runs at least every 6 hours (`certificationIntervalMicros`), and at
  once past 1,024 sessions closed at the home outside coverage since it last asked
  (`certificationCount`); the authority answers at most 64 runs a request, the port's own
  (`certifiedRunsPerAnswer`), each run a statement that it signs once and gives again until the run
  grows (TM7's slice 7i).
- **Open sessions** (L3361): at most 100,000 open at the identity authority
  (`openSessionsAtTheAuthority`) and 10,000 recorded and open at a home (`openSessionsAtAHome`),
  each refused `LimitExceeded(openSessions)` past its count.
- **The outbox quota's ratio** (L1107): a group's 256 MiB is 8 homes' 32 MiB, `outboxQuotaRatio`
  1/8, the group's leader reserving each effectful transition's charge across its homes.
- **Dispatch** (L3364): NonProduction mode, the test journal and the test recipient (§6.4.5),
  enabled by a home's configuration (`dispatchMode` `#nonProduction`; `#none`, Phase 0a's, the
  default); across processes the journal and recipient are a process of their own, which records
  every call before it answers (`TesseraJournalMain`). Their budgets are the leader's: Appendix
  A's backoff for a request to either (50 ms doubling to 5 s, L3343) and a lookup of an unresolved
  item every 5 s.

Difference 21 ends (sessions across processes: TM6's slice 6k). The counts that no clause of
Appendix A lets a gate run scale, the certification count and the open sessions (L3361, L3362),
are scaled by the suites and run once each at the profile's count (decision T64; 'Gate runs',
below). The dispatcher's form is the port's: a leader's calls to the journal and the recipient go
through its port, one outstanding call an effect, each answered once, `unavailable` and `lost`
included (difference 29). A journal that does not know an item leaves it `UnresolvedDelivery`,
which the test journal reconciles no further (difference 30).

## What version 4 changes

Version 4 adds the copies of remote objects (ADR-T01 D.11, decisions T53 to T57; difference 28):
two operations of the port's own in a strict query, `tesseraSnapshot` and `tesseraClassesOf:`,
the snapshot record SNAP (record 90 of the port's edition, [edition.md](edition.md)), and one
value of the port's, at most 256 OIDs in one query of their classes (`classesPerQuery`). The
port's edition becomes MT-2, which adds the record and changes no byte of MT-1. No value that
version 3 published changes.

## What version 3 changes

Version 3 enables the dependency set (TESSERA v1.6 §1.3 L582, §2.1 L923; slice 5q): a turn's
dependency set is each published object of its own home that it read, tested or stored into,
once, which its entry records with the version it read, and the dependency charge counts it,
where version 2 counted the dependencies its binding declared. The row `Dependency set` (10,000
objects) takes effect, passing it `NotAdmitted(LimitExceeded(dependencySet))`. Difference 4 is
narrowed: the kernel records the reads of an attempt (hood item H14). No other value changes.

## What version 2 changes

Version 2 enables what Phase 0b's staging needs (§7.1) and changes no value that version 1
published. In the sizing part, the row that held Phase 0b's values as not enabled gives way to
Appendix A's: the staged-byte bound and the fact charge, the staging places, the optional staging
cache (off unless a home's configuration sets it), the fetch window and the staging deadline, and
`k`, the OIDs one request for observations of publication or one lookup names, which is the
port's (difference 24). The evidence bound and dependency sets stay not enabled: a supplier signs
one statement a bundle (version 3 enables the dependency set).
Differences 24 to 27 are new, and the gate runs report the scales of
TM5's cases and one configuration of two groups (below).

## The reproducibility part

Version 7's:

| Artifact | File | SHA-384 |
|---|---|---|
| Edition 18: `TCE-1`, the encodings, the vectors (`TIS-1` not used) | `spec/TESSERA-A1-edition-18.md` | `f6a8a23c2c13c1899f5d6466414ae830621fdc6d40518861722205be0ecc49f9a8c0c4d57e2b01cb07b5b37090f4cbca` |
| Edition 18's vectors, for machines | `spec/TESSERA-A1-edition-18-vectors.json` | `292e78dd99a3c7f6b1646c48bb754df9b8ed8a4f436f512120a0e6a2793df9ba9d424eb947c421ba435fdd20d34bfe80` |
| Edition 18's reference program | `spec/tessera_a1_edition18_reference.py` | `10b4186967f034e2a2d361dec7772818b17b6d101b2e149266239d0982f3c8dfcb1306ad26dcd1988505974b7e97d9d3` |
| The port's edition MT-4 | `tessera/docs/edition.md` | named in the conformance report of the run that uses it |

Version 6's, whose files of edition 17 were in `spec/` until the thirteenth draft of TESSERA v1.6
(2026-12-26):

| Artifact | File | SHA-384 |
|---|---|---|
| Edition 17: `TCE-1`, the encodings, the vectors (`TIS-1` not used) | `spec/TESSERA-A1-edition-17.md` | `59afa4d2f6f0b84bd321a06fdf89536ae6ab41ae4d93eb0cf83659d5fcbe7b43eb804e7a0cccd437ad8151e674784cf9` |
| Edition 17's vectors, for machines | `spec/TESSERA-A1-edition-17-vectors.json` | `a17729f5c80456f63ba69ba5f40a3932d617199a7b55ed601f7cbad1578404e8e2414462b058467c6dff2d63f19c28d6` |
| Edition 17's reference program | `spec/tessera_a1_edition17_reference.py` | `49d2940d1e169a77915497943c1ae51cc8a9caa1c6f232cab667f7dd75be93a450a87158c874b7867f987fac1428bd43` |
| The port's edition MT-3 (the file is MT-4 since 2026-12-26) | `tessera/docs/edition.md` | named in the conformance report of the run that uses it |

Version 5's:

| Artifact | File | SHA-384 |
|---|---|---|
| Edition 16: `TCE-1`, the encodings, the vectors (`TIS-1` not used) | `spec/TESSERA-A1-edition-16.md` | `2a6cac3a2f210d2c0d003c254cb9565cfb152ac33865c5997cc4bec8c0ef1ab08f4ea9641275c2a33b593e887f10528b` |
| Edition 16's vectors, for machines | `spec/TESSERA-A1-edition-16-vectors.json` | `69717262a3fb2e3c6aa0f0bc83ede02c49ee6b44dd409da773a5de5e4d3be02b5e4cb7c20a333cec4a41aec02eef52df` |
| Edition 16's reference program | `spec/tessera_a1_edition16_reference.py` | `a771cfcc90aca88e1c2952d84a4af96bbfa2b17f786ab95e4d36a8c260f43492c2e119757444bb89f947954835394d57` |
| The port's edition MT-2 (MT-1 until version 3; the file is MT-3 since 2026-12-24, which adds its section 6 alone) | `tessera/docs/edition.md` | named in the conformance report of the run that uses it |

Edition 16's files were in `spec/` until the tenth draft of TESSERA v1.6 (2026-12-24), whose Appendix
A.1 names edition 17 in their place; the bytes that version 5 uses are the same in both. The port's
edition carries the float type, the code identity of a block, the snapshot of a copy (MT-2) and the port's
own records ([edition.md](edition.md)); its section on a retired request's two dispositions stands
as history only, withdrawn since slice 5o (TESSERA v1.6 names the disposition from the retirement
evidence, and the port writes edition 16's answer 4).

## The sizing part

Each item §1.3 asks a profile to define, with the port's value and where it is held.

**What a turn and a query may do.** ManyTalk bytecode over the kernel's corpus (decision T1), in
a transaction: every effect is refused before it happens — the clock, entropy, files, sockets,
waits, spawned processes, sends to actors —, as R5.7 refuses an instruction outside its set,
`NotAdmitted(LimitExceeded(instructionSet))`, and so a turn's outcome is a function of its home's
state and its inputs. Handlers run as ManyTalk runs them; an exception no handler takes is the
application-signalled failure, recorded as a rejection (R7 reason 1). A query that stores,
enqueues or publishes is `MutationRequiresRequest` (R5.6). Diagnostics and shared mutable state
stay readable (difference 5).

**The bounds**, and what passing each answers. Nothing is recorded for a refused attempt, and the
IDs it took stay burned (§1.1.1).

| Bound | Value | Passing it | `TesseraProfile` |
|---|---|---|---|
| Turn work | 1,000,000 steps (difference 3) | `NotAdmitted(LimitExceeded(turnWork))`; a query `Unavailable` | `turnWork` |
| Private allocation | 10,000 remote objects; 4 MiB as encoded for deeply immutable copies, and 256 MiB of ManyTalk's heap in place of that for the rest (difference 11) | `NotAdmitted(LimitExceeded(privateAllocation))`; a query `Unavailable` | `privateAllocationObjects`, `privateAllocationBytes`, `privateAllocationHeap` |
| Transition | 960 KiB charged to one evaluation; 32 bytes a dependency, 128 an effect | `NotAdmitted(LimitExceeded(transitionBytes))` | `transitionBound`, `dependencyCharge`, `effectCharge` |
| Encoded result | 64 KiB | `NotAdmitted(LimitExceeded(resultBytes))` | `resultBound` |
| Nesting | 4,096 levels of arrays and maps in whatever is read or written, and 512 bytes for a bignum (edition 18, R1); by themselves a binding and a result 4,095, an instruction 4,093, an object version and a query 4,096 (§1.3; version 7) | `NotAdmitted(LimitExceeded(nesting))`; a binding `#malformed`; from a peer, its connection closed | `TesseraTce nestingBound`, `bignumBytes`; `TesseraRecords levelsAroundOutcome`, `levelsAroundInstruction` |
| Effects | 16 a request, 64 KiB in all (difference 12) | `NotAdmitted(LimitExceeded(effectsPerRequest))`, `…(effectBytes)` | `effectsPerRequest`, `effectBytes` |
| Outbox record | 256 KiB a request | charged in full to the outbox quota | `outboxRecordBound` |
| Request key, binding | 1 KiB, 8 KiB | `#malformed` | `keyBound`, `bindingBound` |
| Entry | 1 MiB | `NotAdmitted(LimitExceeded(entryBytes))` | `entryBound` |
| Control record | 64 KiB; one record a control entry | — | `controlRecordBound`, `controlEntryRecords` |
| `maxBatch` | 1 request an entry | — | `maxBatch` |
| Attempt queue | 1,024 positions a home | `NotAdmitted(QueueFull)` | `attemptQueuePositions` |
| Coalescing | 64 members a waiting group (difference 14) | `NotAdmitted(QueueFull)` | `waitingAttemptsPerKey` |
| Staged bytes, fact charge | 1 MiB a binding (the gate staging scale 256 KiB); 256 bytes an object, which a closure bundle's member counts beside its size (TM5's slice 5b2) | `NotAdmitted(LimitExceeded(stagedBytes))` on a supplier's verified size of an object a read covers, not yet staged, that with the fact charge passes what the bound has left (slice 5b3); never for being slow | `stagedBytes`, `gateStagedBytes`, `factCharge` |
| OIDs in one query of their classes | 256, the port's (version 4; a level1 copy, ADR-T01 D.11) | the application failure `[#notOids]` | `classesPerQuery` |
| Staging places | 4 a home, each with room for one staged-byte bound (slice 5b3a) | none: an attempt waits at its position for a place | `stagingPlaces` |
| Staging cache | 12 MiB of a home's 16 MiB of staging memory, beside its 4 MiB of places (Appendix A, Staging memory), MAY hold the leader's cache of verified objects and facts, counted as staging counts them; off unless a configuration sets it (`cacheBytes`, 0 the default; TM5's slice 5f) | none: the entry used least recently is evicted, and one larger than the cache is not kept | `stagingCacheBytes` |
| Fetch window | 16 replies of one attempt's staging unanswered or unverified at once, not scaled by a gate run (TM5's slice 5e5c); a fetch for reading names a share of what the bound has left less the limits of the fetches on their way, so that their limits together stay within it | none: a further fetch waits for a reply; a root too large for its share, not for the bound, is fetched again with the room it needs | `fetchWindow` |
| Staging deadline | 10 seconds from the start of each pass of an attempt's staging, on the leader's timer (slice 5b3b); a fetch without a reply is not made again before it | `NotAdmitted(UnstagedDependency)` for a staging still fetching, its replies discarded unread and its place released; a staging that completed keeps its place until its evaluation ends | `stagingDeadlineMicros` |
| OIDs a request | 478 (`k`; difference 24): what one request for observations of publication, or one lookup, names, within the binding bound less 64 bytes at 17 bytes an OID (TM5's slice 5e5b) | none: whole attempts as many as fit, the rest in the next request; an attempt that alone awaits more is named in part | `observationOids` |
| Dependency set | 10,000 objects, each published object of the turn's own home that it read or stored into, once (version 3; difference 4); the configuration's `dependencySet`, which a run may scale and must report (`withDependencySet:`) | `NotAdmitted(LimitExceeded(dependencySet))` | `dependencySet` |
| Evidence | not enabled yet: a supplier signs one statement a bundle | — | — |
| Code closure | not enabled: no `CodeControl` (difference 19) | — | — |

**Client retry.** Appendix A's: the same key, backoff from 50 ms to 5 s. The port's callers: the
façade in one image (`Tessera`) sends a request again at once while its home does not admit it,
three deliveries at most (difference 23); a caller of nodes (`TesseraNodeCaller`) waits 100 ms
between deliveries. At most 64 attempts coalesce per key (above).

**Sessions.** `T_session` 7 days, on the identity authority's clock (`sessionLifetimeMicros`); a
gate run may scale it to no less than 60 seconds, and reports it. Phase 0c's certified coverage
and retired ranges are built since TM6's slices 6a to 6d: a home asks the identity authority for
certification at least every 6 hours, and at once past 1,024 sessions closed at the home outside
coverage since it last asked (Appendix A L3362; `TesseraProfile`'s values, which a gate run scales
and reports), and the authority answers at most 64 runs a request (`certifiedRunsPerAnswer`, the
port's). Open sessions (Appendix A L3361): at most 100,000 open at the identity authority, which
then issues none (`openSessionsAtTheAuthority`, TM6's slice 6b), and at most 10,000 recorded and
open at a home, which then refuses a first use `LimitExceeded(openSessions)`
(`openSessionsAtAHome`, slice 6e); the suites scale both, and one run holds each at its count.

**Quotas, reserves and intervals** (§1.5, §2.4).

| | Value | `TesseraProfile` |
|---|---|---|
| Group storage `Q` | 8 GiB a voter (a gate run's stores are smaller, reported) | `storageQuota` |
| Normal admission; reserves | 70% of `Q`; reclamation 10%, election and readiness 5%, recovery 15% | `normalAdmission`, `reclamationReserve`, `readinessReserve`, `recoveryReserve` |
| Per-home quota | 1 GiB, scaled with `Q` as its eighth: the home's log and what its next checkpoint copy can take (TM6's slice 6i2) | `homeQuota`, `homeShareOf:` |
| What an entry can add to a copy | an upper bound (the port's): twice its bytes and 512 for what makes a home larger, its bytes and 128 for a control entry, nothing for an observation, a `NoOp` or a tick | `copyGrowthOf:size:`, `completionCharge`, `controlCharge` |
| Outbox quota | 32 MiB a home, 256 MiB a group, a ratio of 1/8 (L1107); an item counts until it is compacted (TM6's slice 6h); the group's leader reserves each effectful transition's charge across the homes (slice 6i) | `outboxQuota`, `groupOutboxQuota`, `outboxQuotaRatio` |
| `T_retire` | 24 hours (a gate run scales it to no less than 60 s, reported) | `retireMicros` |
| Tick interval | 60 seconds, scaled with `T_retire` | `tickIntervalMicros` |
| Inclusion lag bound | 1 hour | `inclusionLagMicros` |
| Session dispositions | 30 days; 65,536 units of 8 bytes | `dispositionPeriodMicros`, `dispositionBound` |
| Checkpoints | full copies; a prefix dropped once verified copies are on two voters | `checkpointCopies` |
| Retirement | at most 1,024 keys a transition (the port's) | `retirementBatch` |

**Dispatch** (§6.4.1, §6.4.5; TM6's slice 6h). Phase 0 runs in NonProduction mode. A home's
configuration says whether its outbox items leave it (`dispatchMode`: `#none`, as in Phase 0a, the
default; `#nonProduction`, the test journal and recipient, which a simulated run gives its world).
A leader retries a request to the journal or the recipient after Appendix A's backoff, from 50 ms
doubling to 5 s (L3343), without the jitter a caller adds, and looks an unresolved item up again
every 5 s. Edition 16's outbox item records no dispatch mode (L1789): the configuration's holds
for every item of the home. Across processes a node gives its home's calls to the
non-production journal's process (`TesseraJournalMain`; TM6's slice 6k2), which records each
before it answers; a call that finds that process down is answered unavailable, and one whose
connection ends before its answer is answered lost, so that the leader backs off as for a lost
reply.

**Identity reservations** (§1.1.1). 2^20 OIDs and 2^16 effect IDs reserved to a home at a time;
blocks of 2^14 OIDs and 2^8 effect IDs; a home asks for more when fewer than four blocks remain,
2^16 OIDs or 2^10 effect IDs (`oidReservation`, `effectIdReservation`, `oidBlock`,
`effectIdBlock`, `furtherRangeBlocks`). A gate run may use smaller ranges and blocks, no smaller
than one turn may allocate, and reports them.

**Coverage of imported references.** Not enabled.

**Timers.** The ledger of elapsed time runs on the leader's monotonic timer, assumed to run at no
more than 1.01 times real time; every span it credits is divided by that bound, so that an
interval that must not end early is lengthened by it (`timerRateBound`). A lease holder measures
its lease on a clock that counts through the machine's sleep (hood item H13), its oscillator
assumed within ε = 0.01 of real time (`leaseEpsilon`).

**Inclusion.** A committed transition is included in a qualifying manifest within the inclusion
lag bound, 1 hour; a manifest qualifies once verified copies of its checkpoint are on two voters.

**Trust** (§6.5; TM7). Appendix A's values:

| | Value | Where |
|---|---|---|
| Rotation period of the credential epoch | 30 days | `credentialRotationMicros` |
| The floor | one period behind the epoch; three epochs stand at most | – |
| Revocations that a floor lists | 1,024; past half of them the epoch comes early | `revocationsBound` |
| Order check interval | 10 minutes; a machine that stays on its channel to the issuer asks after 22.5 to 30 seconds of quiet, by chance, and never later than the interval | `orderCheckIntervalMicros`, `TesseraCredentialKeeper quietMillis` |
| An opening message, a request, an answer | 131,072 bytes | `openingBound` |
| Its elements, at all depths (the port's own bound) | 128 | `openingElements` |
| The elements of a credential or a floor (the port's own bound) | 4,608 | `recordElements` |
| Opening deadline | 10 seconds | `openingDeadlineMicros` |
| Pending connections of a machine | 64 | `pendingConnectionsBound` |
| Channels with callers; with others | 1,024; 32 | `callerChannelsBound`, `otherChannelsBound` |
| Rekey | every hour, and every 2^24 records | `rekeyIntervalMicros`; the carrier |
| Unsent bytes of a channel | 1 MiB, then nothing more is read from it; after 10 seconds without progress it ends | `TesseraChannelLink crowdedBytes`, `stallMicros` |
| Identity and roles of a machine, encoded together | 4,096 bytes, so that every opening fits its bound | `machineBound` |

**Channels with callers** are fewer where a process may open fewer files and connections than 1,184: that number less 160; below 176 a node does not start ([deploying.md](deploying.md),
"Callers at a time"). A node reports the number at its start.

Measured under TS-1 with a full floor and every name at its bound (`TesseraTrustSizesTest`): an
opening has 95,012 bytes, the identity authority's own as many, the answer to an enrollment 104,739.

The port's own values, for what Appendix A leaves open:

| | Value |
|---|---|
| Bytes that wait for one peer | 32 MiB, then the channel ends: a last stop behind the unsent bound |
| Messages between replicas are left out | while 1 MiB waits; their sender repeats them |
| Sessions issued to one caller in any minute | 600, until the deployment states its own (§1.5; `TesseraTrustSetup sessionRate:`) |
| What the machines of an ended recovery lineage retained is kept (§6.4.3) | while a backup that may be restored would need it again, until the deployment states another policy (`TesseraTrustSetup keepOldData:`) |
| Openings judged in one pass of a loop | 4 |
| A channel under a credential that was replaced since | is opened again at once, and after 1 second where that fails |
| Connecting again to a voter | 250 ms after the last attempt; at once where the channel stood for longer |
| The name of a machine | 1 to 100 letters, digits, dots, hyphens and underscores, since files are named after it |
| Certifications that a home remembers to have verified | 4,096, then all are forgotten; each costs one verification more (`verifiedBound`) |
| A machine counts as in reach of the issuer | while it stays on its channel, and for 10 seconds after that ended |
| An act of an operator, or a key rotation, that raises the floor | waits for the machines in reach, for the opening deadline at most (§6.5.3, 'The size of a floor statement') |
| A sign of life, where a message came and its answer is not ready | after 1 to 2 seconds, four bytes, from the side that accepted the channel |
| A channel is given up by the side that made it | 10 seconds after a message to which nothing at all came |
| A channel is closed by the side that accepted it, where its maker says nothing | after 10 minutes, a caller's at a node; after 30 minutes at the identity authority and the journal |

**Leaders and voters** (§2.1; TM7's slices 7m to 7z). The port's own, beside Raft's timing: a leader
without an answer from a majority steps down after 41 heartbeats, about 4 seconds. One without a
live lease pauses, and steps down after the shortest election timeout, 2 seconds. A voter whose
election timeout passes asks first whether a majority would vote for it, and raises its term only
then. A voter that lacks entries gets them in batches of 8, one on its way at a time; an entry goes
again where its peer refuses the heartbeat after it. A checkpoint goes again where it is known not
to have arrived, and otherwise after 328 heartbeats, about 33 seconds, then after twice as long, up
to eight times that.

**Fencing** (§6.4.3). Mechanisms 2 and 3 are recorded for the lineage when it is created; restore
activation is disabled (`restoreActivation`), also while the simulated runs can restore a group. Under mechanism 3: leases of 60 minutes (a run across processes uses 20
seconds, difference 20), one for each of the group's three voters, at most 3 grants in one
transition, a holder asking again when 30 minutes remain, Δ_guard 62 minutes (`leaseDurationMicros`,
`leasesPerGroup`, `grantsPerTransition`, `leaseMarginMicros`, `leaseGuardMicrosFor:`).

## Differences from TESSERA as written

Each is a decision recorded with the administrator, or a reading the port states; the design
record is ADR-T01 (its section G, and the notes of each milestone).

1. **Instruction set.** Turns run ManyTalk bytecode over the kernel's corpus, handlers allowed; an
   unhandled exception is the application-signalled failure; a block's code identity is the
   port's record 67 ([edition.md](edition.md)). `TIS-1` and its vectors are not used (T1, T22).
2. **Data types.** The port's edition adds a float type (T6, T12).
3. **Turn work** counts ManyTalk's interpreter steps, not `TIS-1`'s bytecodes: a primitive is one
   step whatever its length, a wait costs none, the step counts of the two executors differ. The
   home's own work for §1.1.3's primitives and an outbox instruction is charged by edition 16's
   column, through a pause and a charge of the step limit (T47). Reflection on the home's own
   activations can find the turn's key and lift its limit (ADR-019 B.12's known limit).
4. **Dependencies.** Since version 3 a turn's dependency set (§1.3 L582) is the own home's
   published objects whose contents its evaluation read, as the kernel records them
   (`Transaction recordReads`, `readObjects`; hood item H14), or that it stored into
   (`Transaction writtenObjects`, H2), each once, with the version it read; a storage array
   counts as its collection. Two reads are not seen. An object's header — its class, size and
   identity (`class`, `basicSize`, `==`, `identityHash`) — is not a read of its contents; a
   published object's shape never changes in Phase 0, so "tested" is read as a test of its
   contents. And an object of the home made read-only by the kernel (`asReadOnlyCopy`) is not
   recorded, while the object it was copied from is; its contents never change, so only its
   dependency charge is missed. Until version 3 the charge counted the dependencies the binding
   declared, and an entry recorded the expected versions of the objects it changed alone.
5. **Determinism** is bounded, not enforced: every effect is refused inside the turn, while
   diagnostics and shared mutable state stay readable.
6. **Loopback only** until version 5. No longer a difference since version 6 (decision T70): the
   processes of a deployment run on one machine or on several, and each is granted the addresses
   at which it listens and to which it connects when it starts (`--listen`, `--connect`). Beyond
   loopback a connection carries nothing before TLS 1.3 secures it. The entry keeps its number.
7. **One code base an image:** the homes of one image run one manifest.
8. **Hashes per image:** a hashed collection is encoded by its contents and rebuilt on each
   replica; its iteration order is no part of a home's state. A remote object's `identityHash` is its
   OID's everywhere, from the moment a turn makes it; that of a home's collection is the image's own.
9. A request whose block names code its home does not hold is malformed.
10. A store into a frozen temporary, a published deeply immutable object or a staged copy is found
    when the evaluation ends, not refused at the store: a store of an equal value goes unseen, and so
    does one that the turn undoes before it ends; a turn that fails first is recorded with its failure.
11. **Private allocation:** the 10,000 objects are counted for remote objects alone, each of which takes an OID as it is made.
    The 4 MiB, which edition 18 counts by encoded sizes, are counted for the copies that `deeplyImmutableCopy` makes, each at the least size that it can
    have, also where a child transaction that made them is discarded. For the rest a turn may allocate 256 MiB in ManyTalk's heap in their place,
    its stack included, and is ended past that under the bound's own name. A turn within the edition's bounds takes 185.8 MiB there at most, as
    far as we found, so no turn is refused that the edition admits; one that passes the 4 MiB and stays below the 256 is
    admitted. What the home allocates for the turn, to freeze and to copy, is not counted there. Where a copy
    places keys by a `hash` that a class of the application defines, the turn asks each for it once more itself, from its second copy on, and that counts
    toward its work. Before 2027-01-02 the heap's own
    limits stood in for all of it. The bound that the profile names is Appendix A's in every version, and the version stays 7.
12. **Effects:** "64 KiB in total" is the sum of a request's encoded instructions; passing it is
    `LimitExceeded(effectBytes)`, the port's name, as `effectsPerRequest`, `resultBytes` and
    `entryBytes` are.
13. **Raft's timing** is the port's: in simulated ticks on a simulated group (elections after 150
    to 300, heartbeats every 50, messages taking 1 to 10; the lease cases at Raft × 100), and
    across processes elections after 2 to 4 seconds, heartbeats every 100 ms, 8 entries a message.
    Appendix A gives none.
14. **Coalescing:** 64 waiting attempts per key is read as 64 members a waiting group; a delivery
    past it is shed with `QueueFull`.
15. A **query key** is the digest of the query's canonical form: strict queries carry no caller's
    identity yet.
16. On a simulated group a leader receives a delivery between its home's turns.
17. **One recovery lineage:** a stale read names lineage 1. A group is restored from a backup in the simulated runs
   alone; no node takes part in it, and the authority refuses it.
18. **Private keys are files** (version 6; decision T69), unencrypted, in a directory that its owner
   alone may read; no hardware module holds one. Until version 5 this entry was the trust layer's
   part of 0a, which TM7 built. The cryptographic modules are crates in pure Rust without a
   certificate, and their side channels were not examined.
19. **`CodeControl` and resident code are not built** (T38): a home's manifest identity is the
    digest of its deployment's name, every node running one corpus.
20. **Leases across processes** last 20 seconds, with a margin of 10 seconds and Δ_guard of
    20.404 seconds, reported by every run (T39); on a simulated group they last 60 minutes.
21. **Sessions across processes** ended with version 5 (TM6's slice 6k): a caller closes its
    session at the authority's process, and the homes ask it for the certification of closed runs
    over its wire, as on a simulated group. The number stays, so that the others keep theirs.
22. **Further ranges are keyed by their number** at the identity authority, so that a lost answer
    reserves nothing more; the text keys them only at Phase 1's authority home.
23. **Client retry:** the façade in one image retries at once, three deliveries at most, with no
    backoff.
24. **`k`, the OIDs one request names,** is 478, not "about 250" (§2.3): a request names bare OIDs
    of one home in one timeline, 17 bytes each in `TCE-1`, within the binding bound less 64 bytes.
    At 32 bytes, a qualified reference's size, `k` would be 254, fewer than the 370 OIDs a binding
    at the binding bound declares at 22 bytes each, and §2.3's "The OIDs that an attempt declares
    always fit" would fail. A request crosses actors as an object and is never encoded, so `k` is
    the port's accounting (TM5's slice 5e5b).
25. **No change of the suite or of the trust root** is built (version 6): there is one suite, and
   §7.10's case of such a change is not claimed. No lineage is restored, so no manifest is
   activated under the trust layer either. Until version 5 this entry was the trust layer's part
   of 0b, which TM7 built.
26. **Across processes every home of a deployment is in one group** (T52): a node runs a replica
    of each, and a stager is supplied by its node's own replica of the other home, which is a
    replica of the same group. Fetches between groups, and between the replicas of a group on
    different nodes, run in the simulated world only (T50).
27. **A lookup across processes** rides the node's connection to the identity authority's
    process, which holds its lease (TM5's slice 5i2): the authority's answer reaches the stager
    once that connection is up, and is asked again on each new one.

28. **Copies of remote objects** (version 4; ADR-T01 D.11, decisions T53 to T57). TESSERA defines
   no copy of a remote object outside its home; the port's `deepCopy` reads one snapshot by a
   strict query of its own operation, logged as any strict read, and fetches the closures of
   deeply immutable objects of other homes as staging does, unlogged. A mutable object of
   another home is refused, since no read joins homes (§1.1.2 item 3). In one image the fetched
   members are checked against their bundle's digests and immutable flags; the caller holds no
   floor, so no statement is verified. A copy is made in the image that holds the homes alone; a
   caller in another process has no route for one.
29. **The dispatcher** (version 5; TM6's slices 6h and 6k2). TESSERA leaves the form of a
   leader's calls to the journal and the recipient open; the port's leader keeps at most one call
   outstanding an effect, under a token its port answers once, and takes `unavailable`, `lost`
   and an ambiguous answer as a lost reply, backing off and asking again or reporting the outcome
   unknown (§6.4.5). Across processes a node's loop answers a call `unavailable` at once while it
   holds no connection to the journal's process, and `lost` for each call outstanding on a
   connection that ends, so that no effect stays busy at its leader.
30. **A journal that does not know an item** (version 5; TM6's slice 6m; §6.4.1 L1631). The home
   takes the item to `UnresolvedDelivery` and never registers it again, as the text asks, and
   its leader holds no authorization of the lost registration that it has not sent, so it has none
   to report (an authorized attempt is recorded and sent in the turn that receives it); the test
   journal then reconciles nothing for it: L1633 has reconciliation after a loss record its
   decisions in a new registration of the key's whole association, each item resolved,
   quarantined or open to one further attempt, made once it resolves an item, records an earlier
   resolution again, or opens an item (on the recipient's idempotency or the finding of §6.4.2
   L1649), and a `Resolved` item compacted once
   the journal acknowledges it there; the test journal makes none, so the item stays
   `UnresolvedDelivery` (and a `Resolved` one `Resolved`) until a journal of Phase 1 or later
   offers that reconciliation. Where the journal knows the item, reconciliation records its
   decision at the journal and the home learns it by lookup (L1627), as the port's leader does,
   looking an unresolved item up again until it is answered. The test as the operator authorizes
   a further attempt of an item, or resolves it as not ordered, only on that finding, at either
   kind of recipient (L1651; `TesseraWorldDispatch reconcile:as:`). Since it reconciles nothing
   after a loss, it keeps no record of its own findings and resolutions, which L1631 asks for so
   that they stand (v1.6's ninth draft): that comes with the new registration.
31. **A new leader asks for certification at its election** (version 5; TM6's slice 6n,
   2026-12-18; §1.5 L882). No longer a difference since v1.6's fifth draft (2026-12-18), whose
   L882 has a new leader ask once its term begins, ready or not; the entry keeps its number. The
   fourth draft had a new leader ask "once when it is ready". The port's
   leader takes its readiness, its allocation block (§1.1.1), only for work, so under leaders that
   do not stay an idle one was never ready and the home never asked, against L882's "A home MUST
   request this certification at the interval the profile sets". The port's leader asks at its
   election, ready or not, and again at the interval while it leads; it becomes ready only to
   commit a range the answer certifies (`TesseraHome askForCertificationAtElection`).

32. **A supplier always signs its statement** (version 6; §6.5.5). The text lets a supplier's
   assertion about an object that it serves rest on its own channel; the port asks for the
   signature every time, which refuses more, so §7.10's acceptance of an unsigned one is not
   claimed.
33. **A machine keeps every floor statement that it met** (version 6), in its trust journal, where
   the text needs the newest alone. It decides by the newest.
34. **The simulated world runs under TS-0** (version 6), and so do the histories that the checker
   judges: they rest on §7.8's assumption that every message has its true sender. Under TS-1 run
   the cases between processes and between machines, the exchange of two independent peers, and the
   suite's own tests.

## Gate runs

A gate run reports every value it scales. Those the port's tests scale: `T_retire`, `T_session` and
the disposition period (no less than 60 s); the tick interval with `T_retire`; a voter's store
quota; allocation blocks and ranges (`TesseraFurtherRangeTest`: ranges of 24 OIDs and 12 effect IDs,
blocks of 2 and 1); leases across processes (20 s); Raft's timing in the lease cases (× 100); the
staged-byte bound, the staging places and the staging deadline of a home's configuration
(`withStagedBytes:places:deadline:`; `TesseraStagingTest`: 512 bytes, one place, 1 ms and 500 ms;
`TesseraSeveralGroupsTest`: a deadline of 1 s; `TesseraStagingTimeTest`: a deadline of 1 s, the
profile's 10 s scaled by a tenth, with §7.2's reply times of 4 s and 2 s scaled alike to 0.4 s and
0.2 s, a supplier slower than the deadline at 2 s, and an attempt queue of nine positions;
`TesseraProbeTest`: a deadline of 1 s and an attempt queue of nine positions;
`TesseraObservationLoadTest`, §7.2 L2304 and L2305: the loaded home's attempt queue of nine
positions and its tick interval of 128 ms at a rate bound of 101/100, the staging homes' deadline of
100 ms, so that ten deadlines are a second, a restock every four ticks as the load, ten keys in
L2304, and 24 keys from each of two homes in L2305 in place of a thousand;
`TesseraObservationRoundsTest`, §7.2 L2307–L2310: the staging home's attempt queue of 24 positions
in place of 1,024 and `k` of 6 in place of 478 (`withObservationOids:`), so that the large binding
declares six OIDs in place of the 370 the binding bound holds, its deadline 250 ms, the object's
home's followers acknowledging 300 ms late, and 24 new attempts taking freed positions in L2310;
`TesseraFetchWindowTest`, §1.2 rule 6 and §7.2 L2311: a deadline of 1 s, a staged-byte bound of
16 KiB where a blob of 6 or 9 KiB must not fit a share, and in L2311 `k` of 40 with a large binding
of 40 OIDs, more than the fetch window of 16, which is not scaled, and in L2229 a bound that holds
the closure's count and one fact charge but one byte; `TesseraMoreThanARequestTest`,
§7.2 L2317, at the gate staging scale with `k` of 40 in place of 478 (`withObservationOids:`), so
that 60 objects in place of 600 are more than a request holds, an attempt ahead of the key whose
binding declares 30 OIDs, three quarters of a request as 360 are of 478, and the profile's staging
deadline of 10 s in place of the 1 s of the cases beside it, so that the key's one pass outlasts
the holds of B's observations and up to four requests; at the profile's `k` its runs passed in the
live image but not within the reference executor's step budget; `TesseraFurtherWaitTest`, §7.2
L2312, L2314 and L2319, at the gate staging scale with the profile's staging deadline of 10 s;
`TesseraChainBehindALaggingReplicaTest`, §7.2 L2316: a deadline of 1 s, the profile's 10 s scaled
by a tenth, and the followers of the chain's first home acknowledging 2.5 s late, so that its
entries are slower than the deadline; `TesseraCacheTest`, §7.2 L2226, L2227, L2252, L2273 and L2328:
a deadline of 1 s and a cache of 3 MiB, the profile's 12 MiB at the gate staging scale).
One configuration
goes beyond `P0-default-22`'s one group (T50): `TesseraSeveralGroupsTest`'s simulated world hosts
two groups of three voters on the same three machines, so that a supplier's group can be down while
the staging home's is not; its second group's voters hold no leases, since the identity authority's
genesis names one group. The default profile's one group runs those cases too, as v1.6's L2142
makes them: `TesseraFailingHomeTest` holds back the observations of B alone (L2297, L2300), and
`TesseraStagingTimeTest` and `TesseraProbeTest` silence B's suppliers alone (L2263, L2267–L2272).
Across processes, `staging_across_homes` (TM5's slice 5i3) runs two homes of one group at the
profile's staging values, under leases of 20 s.
`TesseraLookedUpRangeTest` scales ranges and blocks as `TesseraFurtherRangeTest` does.

Phase 0c's runs (version 5; milestone TM6) scale these. The **certification interval** of 6 hours
and **count** of 1,024 (L3362): `TesseraCertificationTest` asks every 120 s and at once past 3
sessions closed outside coverage, so that one case passes the count and another the interval;
`TesseraUnresolvedDrainTest` and `TesseraTwoEffectsTest` keep the count of 1,024 and ask every 60 s.
The **open sessions** (L3361): 3 at a home (`TesseraHomeTest`, `reopenWithOpenSessions:`) and 3 at
the identity authority (`TesseraAuthorityTest`, `openSessionsBound:`) in place of 10,000 and
100,000. The **outbox quotas** (L1031, L1107): 1,000 bytes a home in the dispatch cases
(`TesseraDispatchCase`), which a few sales fill, and in `TesseraGroupOutboxQuotaTest` a group's
1,500 bytes over homes of 1,000, a ratio of 2/3 in place of 1/8, so that two homes reach the group's
quota before either reaches its own; across processes the drain case runs under 420 bytes, two
sales' items. The **group storage** `Q` of 8 GiB a voter (§2.4; the quotas and reserves scale with
it): 80,000 bytes in `TesseraStorageClassTest`, 64,000 in `TesseraHomeQuotaTest` (a home's quota
8,000), 32 MiB in `TesseraGeneralExhaustionTest`, whose eight homes have 4 MiB each, room for one
entry of the largest size and what a copy can take of it, and 8 MiB in the node loops of
`TesseraSeveralHomesNodeLoopTest`. **§7.3's drain test repeated** with a delivery unresolved (L2511):
`TesseraUnresolvedDrainTest` runs at Appendix A's least `T_retire` for a gate run, 60 s, the tick
interval 6.4 s, the inclusion lag bound 12.8 s and Raft ten times slower than the port's default;
the suites hold the delivery unresolved for two rounds, 1.58 `T_retire`, and the gate run apart from
them for three `T_retire` and three certification intervals, 190 simulated seconds
(`gateRunAtTheLeastRetireTime`). Decision T64 asks for each scaled count to run once at the
profile's count, apart from the suites, whose step budget it passes:
`openSessionsAtTheProfilesCount` (10,000 sessions open at a home, the next refused) and the runs at
the certification count of 1,024 and at 100,000 sessions open at the authority. Their results are in
the conformance report of Phase 0c ([conformance-0c.md](conformance-0c.md)), as are §7.3's steps 1
to 12 under leaders that do not stay, in both regimes, which TM6 does not run (decision T66) and
slice 6n runs apart from the suites (2026-12-18; `TesseraChurnStepsTest`'s gate runs: `T_retire`
60 s, ticks of 6.4 s, an inclusion lag bound of 12.8 s, a disposition period of 300 s and a bound of
64 units, certification every 120 s and past 3 sessions, `T_session` 4,000 s, an outbox quota of
1,000 bytes, Raft's elections after 0.5 to 1 s and heartbeats every 0.2 s), and L2537's late commit
across a change of leader, which slice 6n runs (2026-12-17).

The trust layer's runs (version 6; milestone TM7) scale these. The **rotation period** of 30 days:
60 seconds, Appendix A's least for a gate run, in `three_rotation_periods_without_an_operator` under
`TESSERA_LONG=1`. A check runs that case at 12 seconds, and `TesseraRisingNodeLoopTest` has 1.5
seconds; both are tests of the mechanism and no gate runs. The **revocations of a floor**, 1,024: 2
in `the_floor_rises_under_load` and 4 in `keys_rotate_under_load`, and 2 or 4 in the cases of one
process that fill the list. The **channels with callers**, 1,024: 2 in `TesseraCallerPoolTest`. The
**leases** of 60 minutes: 20 seconds between processes, and 4 seconds in one process. No run between processes scales
the opening bound, the opening deadline, the pending connections or the order check interval.
