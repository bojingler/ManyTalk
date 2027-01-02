"I am the behaviour of the actor that is one replica of a TESSERA home (§1.1.2, §1.2, §1.4, §2.2; ADR-T01 A, C), its turn the home's serialized admission slot. I reach my group's log through a port (TesseraLocalLogPort over TM1's one-replica log, TesseraWorldLogPort on a simulated group), and I apply every committed entry in index order, each in a transaction of its own with the index I applied through (applyThrough:; §2.2). open publishes the home's root; recover rebuilds the applied state from the log, applying every committed entry of the home in order. Before any state-dependent admission — open, a request, a lookup, a query — a replica that holds no term begins one (its log's beginTerm) and commits the term's allocation block (BLK, TesseraHomeEntries), its readiness entry (§2.1): it allocates OIDs and effect IDs only from blocks of its own term, taken from the next unused part of the home's reservations (§1.1.1, 'Allocation by term'), and commits a further block before a turn that the blocks it holds could not supply (the configuration's reserves). An evaluation that is refused leaves by TesseraTurnRefused with the leader's counters, so that the IDs it took stay burned; after one that ended without a word, its process with it, the next request takes IDs from a new block alone (burnWhatIsUntold). An OID under which nothing is published is spent — Rejected(ObjectGone) — when it lies in a block of an earlier term than the applied entry's, and Rejected(NotYetPublished) otherwise; spent is a function of the applied prefix. Every delivery — a keyed request, a status lookup, a strict query — is received into the leader's attempt queue (TesseraAttemptQueue, §6.2; receive:): a malformed key or binding is answered at once; a lookup joins its key's group of lookups; a mutating delivery joins its key's attempt in progress, or, where there is none and the applied state records the key, the group of lookups, and otherwise becomes the attempt in progress with a position of its own; a query joins its query key's group. The first ready group is served in the slot (serveNext; a group that stages is ready once its staging is complete, below) and its one entry answers every member, each by the digest of its binding: a completion, or for a group of lookups one logged status observation — so a retry of a recorded key is answered by an observation, one for all the deliveries that wait together —; an attempt in progress that proposes nothing answers the members of its digest as it is answered and the others NotAdmitted(BindingNotRetained); a full queue or group answers NotAdmitted(QueueFull), Unavailable for a query, where no attempt that waits past its deadline gives way (below). submit: and lookUp: are one delivery received and served at once (alone:operation:); a simulated world hands its deliveries between turns (worldServe:). The attempt in progress (evaluateAttempt:): its receiver checked (malformed otherwise), the binding's blocks found from the attempt's locators — each the clean block of a method of this image whose identity is the one the binding carries (TesseraCode, decision T22; malformed otherwise) —, the session's evidence checked (a recorded session, or a statement of issuance that verifies under the authority's credential and floor; NotAdmitted(SessionUnverified) otherwise), then the preconditions and the operation evaluated inside Transaction atomic: — a send of its selector, or its block rebuilt from its code and inputs (hood item H10) and valued with the arguments (edition 18 R6). What the evaluation keeps beside the objects it changes is a TesseraTurn. A precondition that does not answer true is recorded as a rejection (REJ reason 2, its index from 0), an application failure as one of reason 1, a send to an object of another home that its request did not declare for reading as Rejected(UndeclaredRead) (reason 9), one that reads a declared mutable object of another home as Rejected(CrossHomeTransaction) (reason 3), a break of §1.1.3's rules as Rejected(ImmutabilityViolation) (reason 4); a refusal (an effect other than the outbox's, a bound passed, an exhausted block of OIDs or effect IDs) answers NotAdmitted and records nothing. The operation's outbox instructions (TesseraOutbox enqueue:, a TesseraEnqueue the evaluation handles) become the transition's effects, each with an effect ID of the leader's block (§6.4.1). §1.1.3's primitives (TesseraImmutability) are answered in the turn: publishDeeplyImmutable freezes a temporary and what it reaches, deeplyImmutableCopy copies, sharing what is deeply immutable already, and the frozen objects are published with the turn under the immutable flag (R3's flags bit 0, kept in the table); isDeeplyImmutable reads the flag, in a query too. The commit enforces what the kernel cannot at the store (ADR-T01 C.9): a frozen temporary whose children changed, or a published deeply immutable object whose version changed, is Rejected(ImmutabilityViolation). The evaluation publishes the objects that its result, its instructions and the published objects it wrote reach (T16), finds what changed by comparing with the versions applied those of the published objects it wrote (writtenPublished: what Transaction writtenObjects lists, H2, a store into the array that holds a kernel collection's elements counting as a store into the collection) and of what it publishes — what it did not write is neither traced nor encoded —, records its dependency set — each published object of this home that the turn read (Transaction readObjects, recording from before the evaluation, H14), tested or stored into, once, in the order of their OIDs, with the version it read (dependenciesOf:written:; §1.3 L582; TESSERA v1.6, slice 5q) —, refuses a set of more objects than the configuration's dependencySet NotAdmitted(LimitExceeded(dependencySet)), recording nothing (Appendix A L3332: 10,000, TesseraProfile dependencySet, unless a run scales it), charges the transition, 32 bytes a dependency (R5.5), and leaves the transaction by TesseraTurnLeft with the entry, every write rolled back. The entry is proposed to the log; once committed I apply the log through it, as every replica does, and answer the completion's response, naming the class of every live reference of its result (TesseraResponse references); each effect becomes a self-contained outbox item (OBX, edition 18 R8), Pending (§1.5, §6.4.1). The outbox quota (§2.4, 'Outbox backlog isolation'; the configuration's outboxQuota): a transition with effects is admitted only while the bytes of the items not yet compacted (outboxBacklog) and of its own items, each charged at its largest size since its term, index and revision are not known before it commits (outboxChargeOf:key:binding:outcome:), stay within the quota, and within the group's, the configuration's groupOutboxQuota, which the voter, as leader, counts over the group's homes (reserveOutbox:quota:; TM6's slice 6i); otherwise it is NotAdmitted(OutboxBacklogExceeded) and records nothing, while a mutation without effects, a read, a lookup and every control transition go on. Storage classes (§2.4): the voter, as leader, appends an entry only within its storage class's own share of its store's quota (TesseraRaftNode admits:size:); an entry refused so is not appended (TesseraLogExhausted), and a group whose entry it was is answered by exhaustedResponseFor: — a write NotAdmitted(ResourceExhausted), a strict read Unavailable(resourceExhausted), and a group of lookups, a recorded key's mutating retries with them, OutcomeUnknown (§1.4 rule 5) —, the IDs a refused evaluation took staying burned (burnCountersOf:); a readiness block refused leaves the replica unready; a checkpoint, a retirement or a compaction refused waits for the next wake, and no evidence is dropped. A transition, and a recorded rejection as well (L583), records its dependency set as its expected versions, which every replica checks before it installs it, those of the objects the turn only read among them (checkExpected:; L923, L925); a mismatch is a consistency fault that quarantines the replica (§2.1; TesseraConsistencyFault). Lookups and queries are logged observations (§2.3); a query names a selector, and one that stores, enqueues or publishes is refused (R5.6). The ledger of elapsed time (§1.5): every replica applies the ticks (TCK, applyTick:at:) to the home's credited time, the readings of one term divided by the timer's rate bound; a leader where something waits on elapsed time has its voter commit ticks at the doubling offsets from the moment waiting begins, its voter taking the committed position and then its timer's reading (beginWaiting, worldWake:), also while its entry waits, since a tick takes no part in the slot: a wake of the schedule that falls due then comes to the waiting turn, which proposes the tick, and the retirements and compactions it may make due take the slot before its next group (wakeWhileEntryWaits:, takeDueWork; TM5's slice 5e5a); a wake that finds nothing waiting any more ends waiting, and the port is told (endWaiting; TM6's slice 6n). Full checkpoints (§5.1; TM4's slice 4b): a CPT that every replica applies captures the home's state as of the entry before it (checkpointContent), the same everywhere — its allocation cursors the first serial and effect ID no committed block has taken, not a voter's own (TM6's slice 6n) —, which the voter's store keeps once the entry's transaction is over (keepCopy); a leader asks its voter who holds a verified copy of the cut (holders) until two voters do (Appendix A), then commits the inclusion record INC, which carries a tick (qualify:); a replica that has applied nothing starts from its voter's verified copy and applies only the entries after its cut (restoreIfFresh). Once a replica has applied an INC, its voter's store drops its log's prefix through the INC's cut, as far as its own verified copy covers it (compactThrough:, §2.4; TM4's slice 4b2); a replica whose log dropped entries it has not applied — a compacted prefix, or a leader's checkpoint its voter installed in their place — is answered #compacted, sets its applied state aside (resetState) and starts again from its voter's copy (resetFromCopy). Retirement (§1.5; TM4's slice 4c): every replica applying a CPT records the revision its checkpoint captured (captured), and applying an INC that names a later cut, the completions that cut's checkpoint included and no earlier one did (includedRevision) start a retirement delay, its baseline the credited time once the INC's tick is credited — the anchor of their verified inclusion; while a delay runs something waits, and a leader where T_retire has been credited since a delay's baseline commits the retirement transition RET for every completion its checkpoint included, each key with its disposition (retireDue); every replica applying it drops the completion and keeps the key's evidence (retired), so that a delivery of a retired key, whatever its binding, is answered RetiredRequest(id, disposition) by a status observation (§1.4 rule 2, ahead of rule 3; OBS answer 4, the answer alone, the disposition being the key's retirement evidence; TESSERA v1.6 L923, slice 5o), and a retired key never runs as new. A leader that commits a completion cuts a checkpoint within half the inclusion lag bound (scheduleCheckpoint, checkpointWake), as a new leader does that finds completions no qualifying checkpoint included. Closing a session (§1.5; TM4's slice 4d): a request to close (TesseraSessionClose, closeSession:) waits in the attempt queue as its own group and is served in the slot once the leader's inherited proposals are resolved; the leader commits SessionClose — SCL [75, homeId, sessionId, kind, evidence], TesseraHomeEntries — only on evidence: the identity authority's certification that the session is closed at the authority (a statement of type 2 that verifies under the floor), whoever presents it, or a caller's request that the home's session record or a verified statement of the session's issuance shows to be the session's own caller's (another caller's is refused as unauthorized; a request with neither is NotAdmitted(SessionUnverified) and records nothing). Every replica applying it records the session as closed with the revision of its first closure (closed), and a later closure changes nothing; a close on a statement records no session record. A key under a closed session with no completion and no retirement evidence is answered ClosedSession by a status observation (§1.4 rule 4; OBS answer 3), to a lookup and to an attempt alike, and never runs; completions under it keep their answers until they retire. The home runs no timer of its own for this: a session it cannot verify closes there on the authority's certification alone. Certified coverage (§1.5, 'Monotonic IDs, retired ranges, and horizons'; TM6's slice 6a): a certification closes a range, one of type 3 naming [low, high] and one of type 2 the range of its one session, and the leader commits RSC [78, homeId, low, high, evidence] (TesseraHomeEntries rangeCloseHome:low:high:evidence:) unless the certified coverage holds the range already (an SCL of kind 2 in an older log still applies as before); every replica applying it closes the IDs of the range that no closure or marker holds yet as one closure of runs (rangeClosures, { TesseraIdRuns. revision. baseline }), a session closed before keeping its closure and its delay, and adds the range to the certified coverage (coverage, a TesseraIdRuns); sessionClosureOf: finds a session's closure in either form, a range closure's baseline is set by the INC that includes it as a closure's is. Retired ranges (§1.5 L857 to L881, 'Pinned sessions'; §7.3 L2547; TM6's slice 6d): a leader commits SessionRetiredRange for each maximal run of the IDs, within the certified coverage, that are retired already or whose first closure has had T_retire credited since its baseline with no completion left under them, unless the run is retired whole already — SRR [92, homeId, low, high, admitted] (TesseraHomeEntries retiredRangeHome:low:high:admitted:; log type sessionControl, a slot entry; compactDue), admitted the sessions of its run under which a key completed at the home, ascending —; a session open at the home, still inside its delay, with a completion not retired, or not covered pins, and the runs on either side of it are compacted apart. Every replica applying it (applyRetiredRange:at:) retires its run, the IDs of [low, high] that no marker or retired range holds yet (L857), dropping their session records, keys, retirement evidence and closures, a range closure keeping only its runs outside the range; it absorbs the markers inside the range, merges the range into the retired ranges (retiredRanges, a TesseraIdRuns; the horizon is its run from 1001), drops the coverage inside it (L867), and keeps a record of the run's disposition, { revision. index. runs. admitted. baseline }, under the disposition bound as a marker's record is kept, unless the run is empty (L857). A session is retired where a marker or a retired range holds it (isRetired:), for rule 1, a close, the closures and certificationLow. Asking for certification (§1.5 L882; Appendix A L3362; TM6's slice 6c): the leader asks the identity authority for the runs of sessions closed there at or above the first session ID that neither its certified coverage nor its retired ranges hold from the deployment's first, 1001 (askForCertificationIn:, certificationLow; its port's wantCertification:), once at its election, ready or not (askForCertificationAtElection: the port's leader becomes ready only for work, and under leaders that do not stay an idle one would otherwise never ask; TM6's slice 6n), at least once every certificationEvery of its configuration on its clock while it leads (a wake { #certify. term }), and at once when more than certificationCount sessions have been closed at the home outside the coverage since it last asked, the count starting again at every request, whatever its answer, so that sessions closed at the home and open at the authority do not keep it asking; one request at a time, an unanswered one given up at the next interval, an answer that says more remain asked for again from past its last run. This leader memory is the certifier (TesseraCertificationAsker), begun afresh at every term it leads. Each statement of the answer (worldCertified:, certified:) that verifies as type 3 under the floor and names a range the coverage does not hold yet is committed in the slot as a certification a caller presents is (commitCertified, commitRangeClose:; and from takeDueWork when the store had no room), the leader becoming ready first, an observation of publication that is due coming first. Open sessions (§1.4 L627, L1104; Appendix A L3361; TM6's slice 6e): while the sessions the home has recorded and that are open there — a session record from the first outcome under a session until its compaction, not closed alone or by a range — number the configuration's openSessions (openRecordedSessions), a first use of a session, an attempt under a session not recorded whose statement of issuance verifies, is refused at step 3 NotAdmitted(LimitExceeded(openSessions)) and records nothing (refusalOfSession:statement:); a recorded session is never refused for it, and a close is no attempt. Compacting a closed session (§1.5 'Compacting a closed session', 'The disposition of a compacted session'; TM4's slice 4d): every replica keeps the keys that completed under each session (sessionKeys), and a closure, like a completion, is included by the first qualifying checkpoint that captured it — applying the INC sets the closure's baseline, the credited time once its tick is credited, from which T_retire runs (condition 4) —; a leader where T_retire has been credited since a closure's baseline, every completion of the session retired (condition 2) and the table complete (condition 5; no fence in Phase 0a), commits SessionHorizonCompact for the session (SRT, compactDue) — since TM6's slice 6d for a session closed alone outside the certified coverage, a retired range taking a covered one (below) — with its disposition, NoAdmissions where no key of it completed at the home and HadAdmissions otherwise; every replica applying it drops the session's record, its keys' retirement evidence and its closure, keeps a SessionRetired marker (markers), and starts a record of its disposition (records), anchored at the first tick whose committed position covers the compaction (§1.5 'A commit'), dropped once the disposition period has been credited since, and dropped oldest first where keeping it would pass the disposition bound — a record that alone passes it is never kept — (recordStats keeps how many the bound dropped and the shortest time a record was kept, for the report). A key of a retired session is answered SessionRetired with the disposition its record gives, or with none once the record is dropped (§1.4 rule 1, ahead of every other rule; OBS answers 5 to 7). Further ranges (§1.1.1; Appendix A, Identity reservations; TM4's slice 4f5): the home's reservations of each kind are its configuration's range and every range a committed RSV added (furtherRanges, applied state, in a checkpoint too), and a block is taken from the next unused part of them, within one range (nextBlockAbove:). A leader whose unused reservation of a kind is less than four blocks (Appendix A: 2^16 OIDs, 2^10 effect IDs; a gate run's shrunk blocks shrink it) asks its port for that kind's next range by its number (wantRange:, askForFurtherRanges), outside the slot, once ready and before every turn it serves; the identity authority answers each number with one range, recorded (TesseraAuthority range:of:for:incarnation:), and its answer (rangeGranted:) has the leader commit RSV [79, homeId, kind, incarnation, number, low, high] (log type rangeReservation, readiness class): every replica applying it adds the range, and an RSV of a number already held changes nothing. While the authority cannot be reached, work that allocates goes on from the reservations, and is refused AllocationExhausted once they cannot supply a block; work that allocates nothing goes on. A supplier (§1.2 rules 4 and 5; TM5's slice 5b2): any replica, leader or follower, answers a stager's fetch { rootOid. limit. leastRevision } from its applied state at once, outside the queue (answerFetch:, a TesseraBundle; worldServe:) — a closure bundle breadth-first under the limit with what it omits, a mutable root's fact, a root's size, nothing published, or declined —, its items naming the revision that published each object, which every replica records as it installs (TesseraHomeTable notePublished:at:) and a checkpoint carries (publications); its machine signs the statement of type 14 over them. Staging (§1.2 rules 3 to 8; TM5's slice 5b3): an attempt in progress whose binding declares objects of other homes, or a read of an object of this home whose closure reaches one, forms its group with a TesseraStaging (stagingFor:, place:kind:key:digest:), and waits at its position for one of the configuration's staging places, which are given in the order of the positions (stageWaiting); the queue serves the ready group with the earliest position (§2.5 claim 2). Its leader fetches what it declares through its port from a replica of each object's home (fetchNextFor:), up to the profile's fetch window of 16 fetches of a staging on their way at once (TesseraProfile fetchWindow; rule 6; TM5's slice 5e5c) — a read with a share of what the staged-byte bound has left less the limits of the fetches on their way, so that their limits together never pass the bound, all of it when the read is made alone (TesseraStaging limitFor:window:), a test with a limit of zero —, and stages each answer once it verifies (fetched:token:, stage:fetch:limit:in:): the credential that travels with it signed its statement as a replica of the group the static directory places that home in, under the leader's floor, for this replica's lineage and timeline; the items are the statement's, published at or before its position; every member is in its digest and deeply immutable, and leads only to members, staged objects, this home's objects or listed omissions (verifiedBundle:staging:fetch:, rule 4). The members are staged, a mutable object as its fact, an object declared for testing as its size and flag; omissions of other homes are fetched in turn, and those of this home walked in the applied state (foreignReferencesFrom:). A verified size of what a read covers, not yet staged, which with the fact charge passes what the configuration's staged-byte bound has left, ends the attempt NotAdmitted(LimitExceeded(stagedBytes)) (rule 6), and one that passes only the fetch's limit has the root fetched again first, with a limit no smaller, once the replies on their way have freed as much (TesseraStaging need:bytes:kind:, exceedsBound:; 5e5c); a fact's charge that takes what staging counted past the bound ends it the same, whether it comes before the last size or after it (endIfPastBound:, TesseraStaging hasCountedPastBound; v1.6 L470, slice 5n); an answer that fails verification, whose members come to more than its fetch's limit, or that declines other than for lagging the least revision its fetch named (below), ends it NotAdmitted(UnstagedDependency), and one that shows nothing published has it await an observation of publication (below). The staging deadline, the configuration's, from the start of a staging's pass on the leader's timer (wakeAfter:token:, stagingDeadline:; TM5's slice 5b3b), ends a staging still fetching NotAdmitted(UnstagedDependency) — its outstanding fetches abandoned and their replies discarded unread, never refused for being slow — and releases its place, while a staging that completed keeps its place until its evaluation ends. A machine that signs one member to a reply is served the root alone, the rest omitted and fetched in turn (answerFetch:, a fetch whose fourth element is #eachSigned; TM5's slice 5d1). The leader keeps the record of each hold of a place it gave up — queued, taken, ended and released on its timer, with the outcome, the members staged and the count toward the bound — and counts the replies it discarded unread (placeHolds, discardedReplies; TesseraStaging holdReleasedAt:). Probes and early shedding (rule 8; TM5's slice 5d2): a staging that begins probes each home it fetches from, a fetch of limit zero naming an object it declares there, unless a probe of that home is on its way or was answered less than a deadline ago (probeFor:, probe:naming:at:); a probe is answered by a reply that verifies within a deadline of its sending — an answer with no members whose statement verifies, or a statement that nothing is published under the OID, of this replica's lineage and timeline, from the supplier itself (answersProbe:of:, probe:answered:token:) — and fails at the end of that deadline otherwise (probeDeadline:), which sends the next probe of that home while an attempt that declares an object of it is queued, or was shed since. Before the places are given, an attempt waiting for one is shed, NotAdmitted(UnstagedDependency) without a place or an evaluation, where this leader's own last probe of a home it fetches from, for an object whose range it holds (knownFetchHomesOf:; L493; slice 5m), failed, in its current term, no longer than a deadline ago, with none answered since (shedWaiting); a staging that ended at its deadline, or a report of another machine, is no evidence. The record is leader memory (TesseraProbes, kept by the queue; probeReport, shedRecords). Step 3 at the slot checks that every member of another home the declared closure now reaches is staged (refusalOfBinding:staging:, unstagedOf:staging:). A port that carries no fetch (TM1's one-replica log, a node's process) ends such a staging unstaged, and a replica that no longer leads redirects every group, staging or ready (redirectQueue). The turn reads what was staged (TM5's slice 5b4; §1.1.4, §1.2 rule 7): a send to a stand-in, or to a stored reference in a field of the home, is a TesseraStagedRead that the evaluation answers (stagedRead:in:) — the turn's copy of a staged member receives it, the copies made from the staged versions the first time the turn reaches one (copyOf:in:, TesseraStagedCodec); the flag test and publishDeeplyImmutable are answered from what was staged; a read of a declared mutable object is Rejected(CrossHomeTransaction), and a read of anything else Rejected(UndeclaredRead), a deeply immutable object declared for testing alone among them, each recorded in the turn whatever the application catches —; a copy held in a field is encoded as its object's stored reference and never published (TesseraObjectCodec foreign:), a copy answered as the result as its object's live reference, a store into a copy is Rejected(ImmutabilityViolation) at the commit (violationAtCommit:changed:), and a frozen graph takes the flag of an object of another home it holds from what was staged (freezeReferent:oid:in:). Observations of publication at the object's home (TM5's slice 5e1; §2.3, 'Observations of publication'): a request of another home's leader (TesseraObservationRequest, delivered as #observePublication:) takes no position and is never QueueFull; the leader keeps the latest of each requester (TesseraPublicationRequests, held by the queue), and a replica that does not lead, or no longer leads, redirects it. When the leader chooses its next state-dependent entry and holds a request, that entry is an observation unless the preceding one was (serveNext): one OBP (TesseraHomeEntries publicationHome:revision:, log type publicationObservation; v1.6 L918, slice 5o) answers every request held, each OID #published, #unpublished or #spent as the state at its revision shows, read once the entry is applied (observePublication, publicationOf:; TesseraObservationAnswer). The revision such an entry names — an OBP's, a strict query's or a status lookup's OBV, the position of a turn's Rejected(NotYetPublished) for an OID that no home holds, decided at this home — is the one it will be applied at: every applied entry advances the revision, ticks and inclusion records too (T17), and the leader appends those while its slot is held, so their ports answer each one's position { index. term } (proposeTick, qualify:; TesseraAttemptQueue noteAhead:after:) and nextRevision counts those of the leader's term above the applied index (TM5's slice 5e5a). The slot entries, TRN, OBV, NOP, SCL, RSC, RET, SRT, SRR, OBC and OBP — §1.2's state-dependent entries —, are counted as they are applied (slotEntries; lastWasPublication, taken as true after a restore from a copy, which knows nothing of the entry before it); where the last was an observation and a request is held, a ready group or due work goes first, and where nothing else waits an observation follows the observation, with no entry between them (§2.3 L966; serveNext; TESSERA v1.6, slice 5l, which dropped the NoOp the port committed there until then, finding 9). A retirement or a compaction, which takes the slot too, comes after an observation that is due as a group does (observeIfDue; TM5's slice 5e5a). publicationReport and publicationRecords read the leader's record. Awaiting publication (TM5's slice 5e2; §1.2 rule 5, 'An object under whose OID nothing is published'): a supplier's reply that nothing is published under a declared OID decides nothing (isNothingPublished:of:); it has the staging await the OID's home once nothing is left that it knows to fetch from there (TesseraStaging noteUnpublished:home:, awaitedFrom:), and the staging is not complete while it awaits. The leader sends each home that a staging awaits, and to which none is outstanding, a request for observations of publication through its port (requestObservations, requestObservationsOf:, observationOidsFor:: whole attempts in the order of their positions, each OID once, as many as fit in k OIDs, the configuration's observationOids — TesseraProfile observationOids unless a gate run scales it —, an attempt that alone awaits more than k named in part; TM5's slice 5e5b), one at a time to each (TesseraObservationRequester, kept by the queue, which records the attempts each request named and those it left); a port that carries none answers #unsupported, which ends the stagings that await as unstaged dependencies. An answer that verifies (isObservationAnswer:of:: from the home, in this lineage and timeline, with the answering machine's credential, which the floor admits in the role of a replica of the home's group) serves every staging that began before its request was sent (observed:token:, answerStagings:request:): an OID shown published is fetched again, every fetch from that home then naming the answer's revision as its least, and one shown unpublished or spent is staged as a fact; a redirect or a closed channel has the request sent again at once, and a replica that loses the lead abandons its requests (redirectQueue). A supplier whose applied state lags the least revision a fetch names declines it (rule 5, 'After an answer shows an OID published'; TM5's slice 5e2b): such a decline, of the OID's home in this lineage and timeline at a revision below that least (isLagDecline:of:in:), puts the fetch back at the front of the staging's work and counts the decline (TesseraStaging declined:kind:), and the fetch made again goes to the supplier that count places after the first (the port's fetch:home:token:supplier:, with TesseraStaging supplierTurnOf:), never back to awaiting the home for that OID. At the serialization point a send to such an object, or a test of its flag, records Rejected(NotYetPublished) or Rejected(ObjectGone), naming the OID, its home and the observation's revision (stagedRead:in:, unpublishedRead:code:home:position:in:, TesseraUnpublishedRead); one to an OID of this home that the table does not hold, which an argument names as a stand-in (argumentOf:references:), is decided from this home's own state (ownRead:in:). Past the deadline (rule 5, 'Not a fetch, and not bounded by the deadline'; TM5's slice 5e3a): at the staging deadline an attempt that only awaits observations, or whose fetches still out were all made after the last answer that served its pass, gives up its place and what it staged and waits at its position, its answers kept (stagingDeadline:, TesseraStaging mayAwaitPastDeadline, parkAt:); once nothing is awaited it waits for a place again, and the place stages it again under a new deadline. A delivery that finds the queue full ends the attempt that so awaits with the latest position, NotAdmitted(QueueFull), and takes its position (place:kind:key:digest:, giveWay; §6.2, 'A full queue'; 5e3b). A committed SessionClose ends every queued attempt under its session, unevaluated, and turns its group into the key's group of lookups, answered ClosedSession by an observation (closeFor:, endAttemptsUnder:; §6.2, 'When a session closes'; 5e3c). Lookups at the identity authority (rule 5, 'An OID that no home holds'; TM5's slice 5e4a): a leader learns a declared OID's home from a range its home's state holds, a record it cached — the ranges its lookups' answers named, and the deployment's records of each home's first reservation, which its port answers (rangeOf:, TesseraRangeCache; L453; TESSERA v1.6, slice 5m) —, and an OID that none holds, whatever its key says (ADR-T01 finding 10), is looked up at the authority as soon as the attempt knows of it — when its staging begins, and when a bundle names such a member —, before any probe or fetch of the pass (noteLookupsFor:, TesseraStaging takeLookupsWhere:); lookups are sent as requests for observations are, one outstanding at a time, naming whole attempts in the order of their positions (requestLookups, oidsAwaitedBy:), and a port that carries none answers #unsupported, which ends the stagings that await one as unstaged dependencies. An answer counts only from a machine in the role of identity authority under my floor, and anything else has the lookup sent again (isLookupAnswer:, lookedUp:token:); it serves every staging that began before the lookup was sent (answerLookups:request:): a home it names puts the OID back to be fetched from it, and no reserved range is staged as a fact, on which a send or a flag test records Rejected(NotYetPublished) naming the OID, this home and the revision of the state the evaluation read (L456, L2287) (stagedRead:in:). An attempt that awaits a lookup waits past its deadline, gives way on a full queue and ends with its session as one that awaits an observation does. requesterReport and requesterRecords read the leader's record of its requests and lookups; requesterReport counts the requests for observations, and lookupReport the lookups apart ({ sent. answered. closed }). Every answer of an observation or a lookup is kept with the record of what answered (recordOfAnswer:lineage:timeline:position:): in the staging beside the fact, and in the requester's last 256 answers, { token. home or #authority. credential identity. epoch. position } each, which answerRecords reads (L2296; slice 5e4b). What the authority states is verified by the credential that the statement names, one of those that my machine has met and the floor accepts (signers; §6.5.5; TM7's slice 7g); my node's loop tells me of a change of these and of the floor together (trustIs:). A floor that supersedes mine (raiseFloor:, from the world's worldRaiseFloor:) is applied to every attempt in my queue, none of which has been evaluated: one that staged a member or a fact under a supplier's credential the floor refuses ends NotAdmitted(UnstagedDependency), as rule 3 states (L2324); in any other, each kept answer whose credential the floor refuses is dropped and asked for again, the attempt keeping its position and its other answers and giving up a place it held at once, its hold #answerDropped (L2294); a range cached from a lookup's answer whose credential the floor refuses is dropped, and the OIDs routed by it are looked up again (TesseraRangeCache dropRefusedBy:, TesseraStaging dropAnswersRefusedBy:ranges:at:; L465; slice 5m). My leader may keep a cache of the members and flag facts its stagings verified, each with its record, within my configuration's cacheBytes, none by default (§1.2 rule 8, 'An optional cache'; TM5's slice 5f; TesseraStagingCache, which my queue holds): an item of work a staging takes next is staged from it in place of a fetch where rule 4 holds and its bytes fit, counted as a fetch's would be (stagedFromCache:in:), an attempt whose declaration at a home the cache holds is not shed for that home (mayStageFromCache:home:), a rise of the floor drops the entries it refuses, and the cache is forgotten when I find I no longer lead or lead in a new term (cacheReport, evictCache). Dispatch of the outbox (§6.4.1 L1605–L1637, §6.4.2, §6.4.5; TM6's slice 6h): an outbox item is { state. attempt. OBX }, #pending from the completion that enqueued it; where the configuration's dispatchMode is #nonProduction, the leader takes each item through the lifecycle Pending → Registered → Dispatching n → Resolved → compacted with the test journal and the test recipient that its port reaches (wantDispatch: { home. target. operation. arguments. token. attempt }, answered by dispatched: — worldDispatched: on a simulated group): it registers a key's complete association, the JREG built from its OBX items alone (TesseraRecords journalRegistrationOf:; L1607), has each attempt authorized before it dispatches it, commits Dispatching n before it sends the instruction to the recipient with its order [homeId, revision, ordinal] (L1637), reports what the attempt came to, commits Resolved once the journal resolves it and compacts the item with the journal's acknowledgment as evidence; each state change is an OBC [93, homeId, changes] (TesseraHomeEntries outboxControlHome:changes:; log type outboxControl), a slot entry, applied by every replica (applyOutboxControl:), compacted removing the item. An unknown outcome is reported #unknown: for an idempotent recipient the journal allows another attempt under the same effect ID, for one without idempotency the item becomes UnresolvedDelivery n, which only reconciliation leaves and which the leader looks up every 5 s. A request that fails, the journal unavailable or an answer lost, is asked again after Appendix A's backoff (L3343), from 50 ms doubling to 5 s; a new leader, knowing nothing of an earlier term's attempt, reports its outcome unknown. This leader memory is the dispatcher (TesseraDispatcher), begun afresh at every term, at whose readiness, after each completion with effects, after each answer and at the wake of its next due retry ({ #dispatch. term }) the leader takes up what is due (dispatchDue). The outbox backlog, which the outbox quota holds, counts every item until it is compacted (§2.4 L1031). With dispatchMode #none, as in Phase 0a, no item leaves the outbox. Not yet: strict queries with declared dependencies, a fetch abandoned and made again before the deadline, the floors of the lease holders and of a replica that boots later, which a raised floor does not reach (TM7), and dispatch across processes (TM6's slice 6k).

A home restored from a backup holds in its applied state what the restoration left (recovery, TesseraRecovery; §6.4.3, §6.4.4; TM9's slice 9c), and nil otherwise. It answers nothing before the fences of the earlier lineages are installed (installFence:, SFN), and admits nothing before its recovered baseline is declared (declareBaseline:, BAS; answerUnreconciled:). The fences closed every older session, and a key under one that the home has no record of is OutcomeUnknown until a proof is committed for the key or for the session (proveNotAdmitted:issuedIn:evidence:, settle:issuedIn:evidence:, RCN)."
Class {
	#name : #TesseraHome,
	#superclass : #IdentityObject,
	#instVars : [ 'configuration', 'log', 'table', 'codec', 'revision', 'completions', 'sessions', 'versionBytes', 'root', 'suite', 'signers', 'floor', 'nextEffect', 'effectLimit', 'outbox', 'blocks', 'appliedTerm', 'leaderTerm', 'appliedIndex', 'queue', 'answered', 'quarantined', 'creditedTime', 'lastTick', 'delays', 'waiting', 'tickEpoch', 'tickOffset', 'waitProbe', 'pendingCopy', 'storedCut', 'qualified', 'restoreChecked', 'captured', 'retired', 'includedRevision', 'checkpointWaiting', 'closed', 'sessionKeys', 'markers', 'records', 'recordStats', 'furtherRanges', 'slotEntries', 'lastWasPublication', 'rangeClosures', 'coverage', 'certifier', 'retiredRanges', 'dispatcher', 'verified', 'turnKey', 'evaluating', 'underWay', 'recovery', 'fencesWord', 'isSettled', 'readyIn', 'caughtUpIn' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraHome class >> newActorBehaviour: anArray [
	"anArray is { a TesseraHomeConfiguration. the ActorReference of the home's log }. No image carries a home (TesseraImageGuard)."
	^ TesseraImageGuard standIn: (self new setConfiguration: anArray first log: (anArray at: 2))
]

{ #category : #'instance creation' }
TesseraHome class >> spawnWith: aConfiguration log: aLogReference [
	"A replica of the home, not yet open (open) or recovered (recover). Its reporter gives it another turn where one of its turns ends in the middle (TesseraHomeWarden)."
	| warden home |
	warden := (Actor spawn: TesseraHomeWarden) reference.
	home := (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec
			name: 'tessera home ' , aConfiguration home printString;
			reporter: warden;
			arguments: { aConfiguration. aLogReference } asReadOnlyCopy ])) reference.
	warden send: #watch: with: home.
	^ home
]

{ #category : #applying }
TesseraHome >> applyGenesis: anEntry [
	self install: (anEntry at: 4) nextSerial: (anEntry at: 5).
	root := table objectAt: (anEntry at: 3).
	revision := revision + 1
]

{ #category : #admission }
TesseraHome >> bindingFrom: someBytes [
	someBytes class == ByteArray ifFalse: [ ^ nil ].
	^ [ TesseraRecords bindingFromBytes: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ]
]

{ #category : #evaluating }
TesseraHome >> checkNoMutation [
	"A query that stored into a published object stops (R5.6)."
	| changed |
	changed := [ self changedVersionsOf: self writtenPublished ] on: TesseraEncodingError do: [ :e | e return: #(#unencodable) ].
	changed isEmpty ifFalse: [ ^ TesseraNotAdmitted new signal: 'MutationRequiresRequest' ]
]

{ #category : #applying }
TesseraHome >> commit: someBytes type: aType [
	"Propose the entry to the log in the term that I was made ready in (ensureReady), and in no other: what it holds was read from a state that held everything committed by then, and a voter that lost the lead meanwhile and has it back leads another term, in which others may have committed what I do not know. Where I am ready in none any more the voter refuses it, as it refuses every entry that names no term. So a turn is ready first and looks at the state then, and nothing that it looked at before is committed. Then wait in the turn for its commit (§1.2: the next entry waits until its predecessor is committed and applied), and apply the log through its position, { index. term } (applyThrough:). A wake of the ledger's schedule that falls due while the entry waits is handed to the waiting turn, which proposes the tick (wakeWhileEntryWaits:; §1.2: a tick takes no part in the slot and may be proposed while an entry of the home is unresolved; TM5's slice 5e5a). A simulated run may crash the replica between the commit and the apply (crash point #beforeApply)."
	^ self commit: someBytes type: aType term: leaderTerm
]

{ #category : #applying }
TesseraHome >> commit: someBytes type: aType term: aTermOrNil [
	"commit:type: in aTermOrNil. Until the entry is applied isSettled is false: where the turn ends by itself in between, as the kernel ends one that runs out of memory, the log holds an entry that I have not applied, and I am ready no more (ensureReady). A proposal without room is refused before anything was written."
	| position was |
	was := isSettled.
	isSettled := false.
	position := [ log propose: aType home: configuration home payload: someBytes term: aTermOrNil whileWaiting: [ :token | self wakeWhileEntryWaits: token ] ]
		on: TesseraLogExhausted
		do: [ :e |
			isSettled := was.
			e pass ].
	self crashPoint: #beforeApply.
	self applyThrough: position first.
	isSettled := true.
	quarantined ifNotNil: [ ^ TesseraLeadershipLost new signal: 'quarantined: ' , quarantined ].
	^ position
]

{ #category : #evaluating }
TesseraHome >> evaluateLeaving: aBlock [
	"Run aBlock, a turn's evaluation, inside a transaction it leaves by TesseraTurnLeft; answer the entry's bytes, or the NotAdmitted response of a refusal (evaluateLeavingCharged:, without the outbox charge)."
	| left |
	left := self evaluateLeavingCharged: aBlock.
	^ (left isKindOf: TesseraResponse)
		ifTrue: [ left ]
		ifFalse: [ left first ]
]

{ #category : #evaluating }
TesseraHome >> failureOf: anError [
	"The REJ of a failure the turn met: Rejected(UndeclaredRead) for a send to another home's object that nothing declared covers (§1.1.4, §1.2 rule 7; R7 reason 9), Rejected(CrossHomeTransaction) for one that reads a declared mutable object (reason 3), Rejected(ImmutabilityViolation) for a break of §1.1.3's rules (reason 4), otherwise an application-signalled failure (R5.3; the port's details, T17)."
	(codec is: anError kindOf: TesseraUndeclaredRead) ifTrue: [ ^ TesseraRecords undeclaredRead: anError reference ].
	(codec is: anError kindOf: TesseraCrossHomeTransaction) ifTrue: [ ^ TesseraRecords crossHomeTransaction: anError reference ].
	(codec is: anError kindOf: TesseraImmutabilityViolation) ifTrue: [ ^ TesseraRecords immutabilityViolation: anError reference ].
	(codec is: anError kindOf: MessageNotUnderstood) ifTrue: [ ^ TesseraRecords applicationFailure: { #doesNotUnderstand. anError message selector } ].
	^ TesseraRecords applicationFailure: { #signal. TesseraValues classNameOf: anError. self textOf: anError }
]

{ #category : #applying }
TesseraHome >> install: someVersions nextSerial: aSerial [
	"Install the object versions that someVersions hold (TesseraHomeEntries recordOf:; the codec's applyAll:), and fill again what held a reference to one of their objects before it was published (TesseraObjectCodec holdersAwaiting:); keep the canonical bytes of each as the version applied, note each OID published for the first time at the revision the entry brings the home to (TesseraHomeTable notePublished:at:; the publication a supplier's statement names, edition 18 R9.3 type 14 — a restored checkpoint puts its own in place, restoreFrom:), and record anew what holds the elements of each kernel collection among them (TesseraObjectCodec storageOf:, TesseraHomeTable holdStorage:of:), since applying fills a collection into an array of its own."
	| versions oids holders |
	versions := (someVersions collect: [ :each | TesseraHomeEntries recordOf: each ]) asArray.
	codec applyAll: versions.
	oids := (versions collect: [ :each | TesseraObjectVersions oidOf: each ]) asArray.
	oids doWithIndex: [ :oid :i |
		versionBytes at: oid put: (TesseraHomeEntries bytesOf: (someVersions at: i)).
		table notePublished: oid at: revision + 1 ].
	holders := codec holdersAwaiting: oids.
	holders isEmpty ifFalse: [ codec applyAll: (holders collect: [ :oid | TesseraHomeEntries recordOf: (versionBytes at: oid) ]) ].
	oids , holders do: [ :oid | | object |
		object := table objectAt: oid.
		(codec is: object kindOf: TesseraObject) ifFalse: [ table holdStorage: (codec storageOf: object) of: object ] ].
	table advanceSerialTo: aSerial
]

{ #category : #admission }
TesseraHome >> isOwnReference: aStructure [
	"Whether aStructure is a qualified reference [7, timeline, oid] of this home's timeline and OIDs."
	(aStructure isArray and: [ aStructure size = 3 and: [ aStructure first = 7 ] ]) ifFalse: [ ^ false ].
	((aStructure at: 3) class == ByteArray and: [ (aStructure at: 3) size = 16 ]) ifFalse: [ ^ false ].
	^ (aStructure at: 2) = configuration timeline and: [ table isOwnOid: (aStructure at: 3) ]
]

{ #category : #evaluating }
TesseraHome >> textOf: anError [
	"The message text of an application's failure as a String; '' where it has none, or where what it answers has no text or fails: its class may override messageText."
	| text |
	text := [ (anError messageText ifNil: [ '' ]) asString ] on: Error do: [ :e | e return: nil ].
	^ (Behavior classOf: text) == String ifTrue: [ text ] ifFalse: [ '' ]
]

{ #category : #evaluating }
TesseraHome >> isRefusal: anError [
	^ (codec is: anError kindOf: TesseraNotAdmitted) or: [ (codec is: anError kindOf: TesseraAllocationExhausted) or: [ codec is: anError kindOf: TransactionEffectError ] ]
]

{ #category : #admission }
TesseraHome >> keyFrom: someBytes [
	"The KEY (R6) of an attempt, or nil when it is malformed, past the key bound, or of another timeline or home."
	| key |
	(someBytes class == ByteArray and: [ someBytes size <= TesseraProfile keyBound ]) ifFalse: [ ^ nil ].
	key := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(key isArray and: [ key size = 6 and: [ key first = 10 ] ]) ifFalse: [ ^ nil ].
	((key at: 2) = configuration timeline and: [ (key at: 3) = configuration home ]) ifFalse: [ ^ nil ].
	((key at: 4) class == ByteArray and: [ (key at: 5) isInteger and: [ (key at: 6) class == ByteArray ] ]) ifFalse: [ ^ nil ].
	^ key
]

{ #category : #evaluating }
TesseraHome >> leaveRejecting: aRejection key: aKey binding: aBinding [
	"A rejection recorded before an evaluation began: leaveRejecting:key:binding:turn: with no turn."
	^ self leaveRejecting: aRejection key: aKey binding: aBinding turn: nil
]

{ #category : #evaluating }
TesseraHome >> leaveWith: aStructure [
	"Leave the transaction with the entry aStructure, which charges the outbox quota nothing."
	^ self leaveWith: aStructure charge: 0
]

{ #category : #evaluating }
TesseraHome >> leaveWithGenesis [
	"The root and what it reaches, made as a turn makes its objects (newObjectOf:in:); nothing else is asked of a turn here."
	| turn made fresh |
	turn := TesseraTurn new workKey: IdentityObject new firstSerial: table nextSerial; yourself.
	made := TesseraTurn
		answering: [ :question | question class == TesseraNewObject ifTrue: [ self newObjectOf: question instanceClass in: turn ] ifFalse: [ question outsideTurn ] ]
		during: [ (Smalltalk at: configuration rootClass) new ].
	fresh := codec reachableUnpublishedFrom: { made }.
	fresh do: [ :each | table register: each as: ((turn oidOfMade: each) ifNil: [ table allocateOid ]) ].
	^ self leaveWith: (TesseraHomeEntries
		genesisHome: configuration home
		root: (table oidOf: made)
		versions: (fresh collect: [ :each | TesseraTce encode: (codec versionOf: each) ])
		nextSerial: table nextSerial)
]

{ #category : #evaluating }
TesseraHome >> liveOutcomeOf: aRemoteObject [
	"The RES of a remote object as a result: the live reference of a published object of the home, or of the other home's object a staged copy copies (§1.2 rule 7; TesseraObjectCodec oidOfForeign:)."
	| oid |
	oid := (table oidOf: aRemoteObject) ifNil: [ codec oidOfForeign: aRemoteObject ].
	oid ifNil: [ ^ TesseraRecords applicationFailure: { #resultNotPublished. TesseraValues classNameOf: aRemoteObject } ].
	^ TesseraRecords result: (TesseraQualifiedReference timeline: configuration timeline oid: oid)
]

{ #category : #serving }
TesseraHome >> lookUp: anAttempt [
	"A status lookup (§1.4), received and served at once (alone:operation:): the key's durable status, observed in the home's serial history as a logged observation (§2.3; observeFor:), never executed, and it needs no evidence of the session."
	^ self alone: anAttempt operation: #lookUp:
]

{ #category : #serving }
TesseraHome >> open [
	"Publish the home's root object (§1.1.2), after the readiness of a term and its block (ensureReady; only a leader opens its home): the root's creation is evaluated in a transaction the turn abandons and its versions installed from the committed entry, as every turn's (ADR-T01 C). The entry is a PlacementControl transition, §2.1's type of HomeCreate (TM5's slice 5a4; an Installation, a move's transition, before). The root is looked for again after the readiness: a new leader applies every entry before its block, an earlier leader's genesis among them, and must not publish a second root (slice 3c: nodes in processes open their home on whichever node leads). A home whose classes define what the walk over a turn's objects sends to them is refused (refusedClasses; TesseraObjectCodec walkSelectors, T47): that walk runs with the turn's step limit paused, where no method of an application may run."
	self checkClasses.
	root ifNotNil: [ ^ TesseraEncodingError new signal: 'the home is open already' ].
	self ensureReady ifNil: [
		self isBehindItsFence ifFalse: [ ^ TesseraEncodingError new signal: 'only the leader of its group opens a home' ].
		^ TesseraEncodingError new signal: 'the home is of recovery lineage ' , configuration lineage printString , ', whose fences are not installed in it yet' ].
	root ifNotNil: [ ^ TesseraEncodingError new signal: 'the home is open already' ].
	^ self openReady
]

{ #category : #serving }
TesseraHome >> checkClasses [
	"TesseraEncodingError where a class of the home may not be one (refusedClasses)."
	| refused |
	refused := self refusedClasses.
	refused isEmpty ifFalse: [ ^ TesseraEncodingError new signal: 'the home''s class ' , refused first first , ' defines ' , refused first last printString , ', which the home sends to the objects a turn publishes, freezes or copies with its step limit paused: a class of a home may not define it (TesseraObjectCodec walkSelectors)' ].
]

{ #category : #serving }
TesseraHome >> openReady [
	"open where I am ready and the home has no root: nothing makes me ready anew in between, in a term in which another leader opened it."
	| entry |
	self checkClasses.
	entry := [ Transaction atomic: [ self leaveWithGenesis ] ] on: TesseraTurnLeft do: [ :e | e return: e entry ].
	self commit: entry type: #placementControl.
	^ self rootReference
]

{ #category : #evaluating }
TesseraHome >> outcomeOf: anObject [
	"The RES of a result (R7): a published remote object of the home or a stand-in as its live reference, a value as itself; the REJ of an application failure for anything else, which cannot leave the home (ADR-T01 B.3). A value past the bounds of the encoding, or longer than a result may be, ends the attempt (bounding:during:)."
	((codec is: anObject kindOf: TesseraObject) and: [ (codec isStandIn: anObject) not ]) ifTrue: [ ^ self liveOutcomeOf: anObject ].
	^ [ self bounding: 'resultBytes' during: [ TesseraRecords result: anObject ] ] on: TesseraEncodingError do: [ :e | e return: (TesseraRecords applicationFailure: { #resultNotAValue. TesseraValues classNameOf: anObject }) ]
]

{ #category : #serving }
TesseraHome >> query: someBytes [
	^ self query: someBytes references: #()
]

{ #category : #admission }
TesseraHome >> queryFrom: someBytes [
	"The QUERY (R6) of a strict query, or nil when it is malformed or names no object of this home. Its declared dependencies are checked as BIND's are (TesseraRecords checkDeclared:): each [kind, reference], kind 1 or 2, strictly ascending by the references' bytes (§2.3, 'Queries that read across homes'; TM5's slice 5h1)."
	| query operation |
	(someBytes class == ByteArray and: [ someBytes size <= TesseraProfile bindingBound ]) ifFalse: [ ^ nil ].
	query := [ TesseraTce decode: someBytes ] on: TesseraEncodingError do: [ :e | e return: nil ].
	(query isArray and: [ query size = 5 and: [ query first = 12 ] ]) ifFalse: [ ^ nil ].
	(self isOwnReference: (query at: 2)) ifFalse: [ ^ nil ].
	operation := query at: 3.
	(operation isArray and: [ operation size = 2 and: [ operation first = 1 and: [ (operation at: 2) class == ByteArray and: [ TesseraValues isText: (operation at: 2) ] ] ] ]) ifFalse: [ ^ nil ].
	(query at: 4) isArray ifFalse: [ ^ nil ].
	([ TesseraRecords checkDeclared: (query at: 5) ] on: TesseraEncodingError do: [ :e | e return: nil ]) ifNil: [ ^ nil ].
	^ query
]

{ #category : #evaluating }
TesseraHome >> reasonOfRefusal: anError [
	"An effect inside a turn has no instruction in TESSERA's set: as R5.7 says of one outside it, NotAdmitted(LimitExceeded(instructionSet))."
	(codec is: anError kindOf: TesseraNotAdmitted) ifTrue: [ ^ anError messageText asSymbol ].
	(codec is: anError kindOf: TesseraAllocationExhausted) ifTrue: [ ^ #AllocationExhausted ].
	^ #'LimitExceeded(instructionSet)'
]

{ #category : #serving }
TesseraHome >> recover [
	"Rebuild the applied state from the log: every committed entry, in order (§2.2: replicas apply, they do not rerun)."
	root ifNotNil: [ ^ TesseraEncodingError new signal: 'a home recovers before it serves' ].
	self applyThrough: log committedIndex.
	^ revision
]

{ #category : #admission }
TesseraHome >> refusalOfSession: aKey statement: someBytes [
	"nil when the key's session admits it here (§1.4, 'A session at a home'), or the response that refuses it. A recorded session admits its own caller; a first use needs a statement of issuance that verifies and names the caller, and is refused NotAdmitted(LimitExceeded(openSessions)) while the home holds as many sessions recorded and open there as its configuration allows (openRecordedSessions; §1.4 L627, L1104: never for a recorded session; Appendix A L3361; TM6's slice 6e). Each refusal records nothing."
	| session caller statement |
	session := aKey at: 5.
	caller := aKey at: 4.
	(sessions includesKey: session) ifTrue: [
		(sessions at: session) = caller ifTrue: [ ^ nil ].
		^ TesseraResponse unauthorized: 'the session belongs to another caller' ].
	statement := self verifiedIssuance: someBytes.
	(statement isNil or: [ statement body first ~= session ]) ifTrue: [ ^ TesseraResponse notAdmitted: #SessionUnverified ].
	(statement body at: 2) = caller ifFalse: [ ^ TesseraResponse unauthorized: 'the statement of issuance names another caller' ].
	self openRecordedSessions >= configuration openSessions ifTrue: [ ^ TesseraResponse notAdmitted: #'LimitExceeded(openSessions)' ].
	^ nil
]

{ #category : #evaluating }
TesseraHome >> resultRoots: anObject [
	"A remote object a turn answers is published with it, as a strong root of its result (§1.4, 'Exact recorded results')."
	^ (codec is: anObject kindOf: TesseraObject) ifTrue: [ { anObject } ] ifFalse: [ #() ]
]

{ #category : #accessing }
TesseraHome >> revision [
	^ revision
]

{ #category : #accessing }
TesseraHome >> rootReference [
	"The live reference of the home's root object (§1.1.1), or nil before it is published."
	root ifNil: [ ^ nil ].
	^ TesseraQualifiedReference timeline: configuration timeline oid: (table oidOf: root)
]

{ #category : #admission }
TesseraHome >> selectorOf: aRecord [
	^ TesseraValues valueOf: { 3. (aRecord at: 3) at: 2 }
]

{ #category : #initialization }
TesseraHome >> setConfiguration: aConfiguration log: aLogReference [
	"A replica that holds no block yet: it allocates nothing until a block of its own term is applied (§1.1.1). It reaches its log through a port: its own for a TesseraLogAddress (a voter of a simulated group), TesseraLocalLogPort for TM1's one-replica log actor. Its attempt queue is sized by the configuration (§6.2), and so is its leader's cache of verified objects and facts, none unless the configuration gives it room (TesseraHomeConfiguration cacheBytes; §1.2 rule 8, 'An optional cache'; TM5's slice 5f). Its leader's memory of its requests for certification (certifier, TesseraCertificationAsker; TM6's slice 6c) and of its dispatch of the outbox (dispatcher, TesseraDispatcher; TM6's slice 6h) begin afresh at every term it leads. Its applied state is that of a replica that applied nothing (resetState): its ledger of elapsed time starts empty (§1.5), and it knows no checkpoint until it has applied a CPT or restored one (§5.1)."
	configuration := aConfiguration.
	log := (aLogReference isKindOf: TesseraLogAddress) ifTrue: [ aLogReference newPort ] ifFalse: [ TesseraLocalLogPort on: aLogReference ].
	queue := TesseraAttemptQueue positions: aConfiguration queuePositions groupsOf: aConfiguration groupBound.
	queue useCacheOf: aConfiguration cacheBytes.
	certifier := TesseraCertificationAsker new.
	dispatcher := TesseraDispatcher new.
	answered := nil.
	underWay := nil.
	tickEpoch := 0.
	waitProbe := false.
	isSettled := true.
	restoreChecked := false.
	signers := { TesseraCredential fromSigned: configuration credential }.
	floor := TesseraFloor fromSigned: configuration floor.
	self resetState
]

{ #category : #accessing }
TesseraHome >> stateDigest [
	"H over the applied state: the revision, the blocks committed, every object's version, every completion's receipt and every outbox item with its state, each in the order of its key's bytes, the ledger of elapsed time with its delays, the qualifying checkpoint known, the revisions captured and included, every retired key with its disposition, the session records, the sessions closed alone with their closures, each session's completed keys, the SessionRetired markers, the records of dispositions and what the bound did to them, the range closures and the certified coverage (TM6's slice 6a), and the retired ranges (TM6's slice 6d). Replicas that applied the same prefix answer the same digest (§2.2); the leader's counters and its schedule of ticks are its own and not in it."
	| content state |
	content := self checkpointContent.
	state := {
		revision.
		blocks asArray.
		content at: 10.
		content at: 11.
		content at: 13.
		content at: 14.
		qualified ifNil: [ #() ].
		{ content at: 16. includedRevision }.
		content at: 17.
		content at: 12.
		content at: 19.
		content at: 20.
		content at: 21.
		content at: 22.
		content at: 23.
		content at: 26.
		content at: 27.
		content at: 28 }.
	^ TesseraRecords digestOf: (recovery isNil ifTrue: [ state ] ifFalse: [ state , { recovery tce } ])
]

{ #category : #serving }
TesseraHome >> submit: anAttempt [
	"One keyed request, received and served at once (alone:operation:): a key the applied state records is answered by a logged observation of its status (§6.2), any other becomes the attempt in progress (evaluateAttempt:)."
	^ self alone: anAttempt operation: #submit:
]

{ #category : #evaluating }
TesseraHome >> unpublished: aReference [
	"The REJ of a send to an OID of this home under which nothing is published (§1.2, rule 5): ObjectGone where the OID is spent, NotYetPublished where it is not; spent from the applied prefix alone (isSpent:)."
	| oid reference |
	oid := aReference at: 3.
	reference := TesseraQualifiedReference timeline: (aReference at: 2) oid: oid.
	(self isSpent: (TesseraOids serialOf: oid)) ifTrue: [ ^ TesseraRecords objectGone: reference home: configuration home position: revision ].
	^ TesseraRecords notYetPublished: reference home: configuration home position: revision
]

{ #category : #admission }
TesseraHome >> verifiedIssuance: someBytes [
	"The statement of a session's issuance (type 1) that someBytes hold, if it verifies under the authority's credential and the floor (§6.5.5); nil otherwise."
	^ self verifiedStatement: someBytes type: 1
]

{ #category : #answering }
TesseraHome >> withReferences: aResponse [
	"aResponse naming the class of every live reference of its result, from the home's table (a class never changes, P0-default-24), so that the caller makes stand-ins of the right class (ADR-T01 D.4)."
	| record |
	record := aResponse outcomeRecord.
	(record notNil and: [ record first = 20 ]) ifFalse: [ ^ aResponse ].
	^ aResponse withReferences: (self referencesIn: (record at: 4) into: OrderedCollection new) asArray
]

{ #category : #answering }
TesseraHome >> referencesIn: aStructure into: aCollection [
	(aStructure isArray and: [ aStructure notEmpty ]) ifFalse: [ ^ aCollection ].
	aStructure first = 5 ifTrue: [
		(aStructure at: 2) do: [ :each | self referencesIn: each into: aCollection ].
		^ aCollection ].
	(aStructure first = 7 and: [ self isOwnReference: aStructure ]) ifFalse: [ ^ aCollection ].
	(table objectAt: (aStructure at: 3)) ifNotNil: [ :object | aCollection add: { aStructure at: 3. TesseraValues classNameOf: object } ].
	^ aCollection
]

{ #category : #admission }
TesseraHome >> argumentsOf: aRecord references: somePairs [
	"The arguments of a BIND or a QUERY as objects: values as they are, a live reference to a published object of this home as that object (ADR-T01 D.4), one to another home's object or to an OID of this home that the table does not hold as a stand-in of the class somePairs names, in a tuple too (argumentOf:references:); nil when one is no value."
	^ [ ((aRecord at: 4) collect: [ :each | self argumentOf: each references: somePairs ]) asArray ] on: TesseraEncodingError do: [ :e | e return: nil ]
]

{ #category : #admission }
TesseraHome >> argumentOf: aStructure references: somePairs [
	"The object that an argument, or a block's captured value, is in the turn: a value as it is, a live reference, also one in a tuple however deep, as objectOf:references: finds it."
	^ self objectOf: (TesseraValues valueOf: aStructure) references: somePairs
]

{ #category : #admission }
TesseraHome >> objectOf: aValue references: somePairs [
	"A value as it is; a live reference to a published object of this home as that object; one to another home's object, or to an OID of this home under which the table holds nothing (TM5's slice 5e2: a send to it is decided at the slot from this home's state, ownRead:in:, §1.2 rule 5), as a stand-in of the class somePairs names (no route trusts it, ADR-T01 D.4), or of TesseraObject where it names no remote class; a tuple that holds one of these as a tuple of the same length, read-only as every tuple that arrives, and any other as it is."
	| entry class |
	aValue class == Array ifTrue: [ | objects |
		objects := (aValue collect: [ :each | self objectOf: each references: somePairs ]) asArray.
		1 to: objects size do: [ :i | (objects at: i) == (aValue at: i) ifFalse: [ ^ objects asReadOnlyCopy ] ].
		^ aValue ].
	aValue class == TesseraQualifiedReference ifFalse: [ ^ aValue ].
	(aValue timeline = configuration timeline and: [ table isOwnOid: aValue oid ]) ifTrue: [ (table objectAt: aValue oid) ifNotNil: [ :resident | ^ resident ] ].
	entry := somePairs detect: [ :each | each first = aValue oid ] ifNone: [ nil ].
	class := entry ifNil: [ nil ] ifNotNil: [ :pair | Smalltalk at: pair last ifAbsent: [ nil ] ].
	^ RemoteStandIn
		for: (((class isKindOf: Behavior) and: [ class inheritsFrom: TesseraObject ]) ifTrue: [ class ] ifFalse: [ TesseraObject ])
		oid: aValue oid
		timeline: aValue timeline
]

{ #category : #serving }
TesseraHome >> query: someBytes references: somePairs [
	"A strict query served at once, with nothing staged for it (query:references:staging:): one that declares a dependency of another home is answered Unavailable(UnstagedDependency), as on a port that carries no fetch."
	^ self query: someBytes references: somePairs staging: nil
]

{ #category : #evaluating }
TesseraHome >> instructionRoots: someInstructions [
	"The residents an instruction names are published with the turn: an instruction's references stay roots (§1.5, §4.1)."
	^ (someInstructions select: [ :each | (codec is: each kindOf: TesseraObject) and: [ (codec isStandIn: each) not ] ]) asArray
]

{ #category : #evaluating }
TesseraHome >> instructionStructuresOf: someInstructions [
	"The instructions' R2 structures — a value of kinds nil to 5, an array literal (kind 64, the port's), or a live reference (edition 18 R8, 'Instruction'), a resident of the home as its own —, or nil when one is none; one past the bounds of the encoding ends the attempt, and so do instructions that are longer together than a request's may be (bounding:during:)."
	| budget |
	budget := TesseraByteBudget of: TesseraProfile effectBytes.
	^ [ self bounding: 'effectBytes' during: [ (someInstructions collect: [ :each | self instructionStructureOf: each within: budget ]) asArray ] ] on: TesseraEncodingError do: [ :e | e return: nil ]
]

{ #category : #evaluating }
TesseraHome >> instructionStructureOf: anInstruction within: aBudget [
	| structure |
	((codec is: anInstruction kindOf: TesseraObject) and: [ (codec isStandIn: anInstruction) not ]) ifTrue: [
		^ { 7. configuration timeline. (table oidOf: anInstruction) ifNil: [ TesseraEncodingError new signal: 'an unpublished resident' ] } ].
	structure := TesseraValues structureOf: anInstruction within: aBudget.
	(self isInstruction: structure) ifFalse: [ ^ TesseraEncodingError new signal: 'not an instruction' ].
	^ structure
]

{ #category : #evaluating }
TesseraHome >> bounding: aName during: aBlock [
	"What aBlock answers, which encodes what a turn made: its result, the objects it would write or its instructions. Where that would pass the bounds of the canonical encoding (TESSERA §1.3, edition 18 R1), by itself or in the records that hold it, the attempt ends NotAdmitted(LimitExceeded(nesting)), and where it is found too long before it is encoded, NotAdmitted(LimitExceeded(aName)); nothing is recorded (§1.3), and a query is Unavailable."
	^ [ aBlock on: TesseraEncodingBoundError do: [ :e | TesseraNotAdmitted new signal: 'LimitExceeded(nesting)' ] ]
		on: TesseraLengthError
		do: [ :e | TesseraNotAdmitted new signal: 'LimitExceeded(' , aName , ')' ]
]

{ #category : #evaluating }
TesseraHome >> isInstruction: aStructure [
	"Kinds nil to 5 and 7 (edition 18 R8), and the port's 64, an array literal, which holds none but these (edition MT-3, section 7; T74)."
	aStructure isArray ifFalse: [ ^ true ].
	(#(1 2 3 4 7 64) includes: aStructure first) ifTrue: [ ^ true ].
	aStructure first = 5 ifTrue: [ ^ (aStructure at: 2) allSatisfy: [ :each | self isInstruction: each ] ].
	^ false
]

{ #category : #evaluating }
TesseraHome >> allocateEffectId [
	"The next effect ID of the home's reservation (§6.4.1), or TesseraAllocationExhausted; inside the turn's transaction, and carried out of it as nextEffect, so that it is never given out twice."
	| id |
	nextEffect > effectLimit ifTrue: [ ^ TesseraAllocationExhausted new signal: 'home ' , configuration home printString , ' has no effect ID left in its reservation' ].
	id := TesseraOids oidOfHome: configuration home serial: nextEffect.
	nextEffect := nextEffect + 1.
	^ id
]

{ #category : #applying }
TesseraHome >> apply: someBytes at: aPosition [
	"Apply a committed entry of the home at its log position { index. term }, as every replica does; the term of the entry applied last decides which blocks are spent (§1.1.1). A CPT captures the state before it, its term among it, so it is taken first. The entries that take the slot of serialized admission — TRN, OBV, NOP, SCL, RSC, RET, SRT, SRR, OBC and OBP, the state-dependent entries of §1.2 — are counted as they are applied (noteSlotEntry:; §2.3, 'Within two entries'; TM5's slices 5e1 and 5e5a; RSC since TM6's slice 6a, SRR since 6d, OBC since 6h)."
	| entry |
	entry := TesseraTce decode: someBytes.
	entry first = 72 ifTrue: [
		self applyCheckpointControl: entry.
		appliedTerm := aPosition at: 2.
		^ revision ].
	appliedTerm := aPosition at: 2.
	entry first = 64 ifTrue: [
		self noteSlotEntry: false.
		^ self applyTransition: entry at: aPosition ].
	entry first = 65 ifTrue: [
		lastWasPublication := false.
		^ self applyGenesis: entry ].
	entry first = 66 ifTrue: [
		self noteSlotEntry: false.
		^ revision := revision + 1 ].
	entry first = 68 ifTrue: [ ^ self applyBlock: entry ].
	entry first = 69 ifTrue: [
		self noteSlotEntry: false.
		^ revision := revision + 1 ].
	entry first = 70 ifTrue: [ ^ self applyTick: entry at: aPosition ].
	entry first = 73 ifTrue: [ ^ self applyInclusion: entry at: aPosition ].
	entry first = 74 ifTrue: [
		self noteSlotEntry: false.
		^ self applyRetirement: entry ].
	entry first = 75 ifTrue: [
		self noteSlotEntry: false.
		^ self applySessionClose: entry ].
	entry first = 76 ifTrue: [
		self noteSlotEntry: false.
		^ self applySessionCompact: entry at: aPosition ].
	entry first = 77 ifTrue: [
		self noteSlotEntry: true.
		^ revision := revision + 1 ].
	entry first = 78 ifTrue: [
		self noteSlotEntry: false.
		^ self applyRangeClose: entry ].
	entry first = 79 ifTrue: [ ^ self applyRangeReservation: entry ].
	entry first = 92 ifTrue: [
		self noteSlotEntry: false.
		^ self applyRetiredRange: entry at: aPosition ].
	entry first = 93 ifTrue: [
		self noteSlotEntry: false.
		^ self applyOutboxControl: entry ].
	(entry first between: 106 and: 108) ifTrue: [
		self noteSlotEntry: false.
		^ self applyRecovery: entry at: aPosition ].
	^ TesseraEncodingError new signal: 'no home entry of type ' , entry first printString
]

{ #category : #applying }
TesseraHome >> applyTransition: anEntry at: aPosition [
	"Install the versions, advance the counters and the revision, record the completion with its receipt, and put each effect into the outbox as a self-contained item, { #pending. 0. OBX bytes }, Pending with no attempt yet (§1.5, §6.4.1; its later states applyOutboxControl:); the key is one of its session's (sessionKeys), which decides the session's disposition at its compaction and whose evidence goes with it. A simulated run may crash the replica after the versions are installed and before the completion and the outbox are (crash point #afterInstall, §2.2's required case): the transaction this runs in then installs nothing."
	| key binding outcome effects receipt transition |
	key := anEntry at: 2.
	binding := anEntry at: 3.
	outcome := anEntry at: 4.
	effects := anEntry at: 6.
	anEntry size >= 9 ifTrue: [ self checkExpected: (anEntry at: 9) ].
	self install: (anEntry at: 5) nextSerial: (anEntry at: 7).
	self crashPoint: #afterInstall.
	nextEffect := nextEffect max: (anEntry at: 8).
	revision := revision + 1.
	receipt := TesseraRecords receiptKey: key binding: binding revision: revision manifest: configuration manifest outcome: outcome effects: (effects collect: [ :each | { each first. each at: 2 } ]) asArray.
	completions
		at: (TesseraRecords digestOf: key)
		put: (TesseraCompletion binding: (TesseraRecords digestOf: binding) outcome: (TesseraTce encode: outcome) revision: revision receipt: (TesseraTce encode: receipt)).
	transition := TesseraRecords transitionGroup: configuration group term: (aPosition at: 2) index: aPosition first home: configuration home revision: revision.
	effects do: [ :each |
		outbox
			at: (each at: 2)
			put: { #pending. 0. TesseraTce encode: (TesseraRecords outboxItemKey: key binding: binding receipt: receipt transition: transition ordinal: each first count: effects size effectId: (each at: 2) instruction: (each at: 3)) } ].
	(sessions includesKey: (key at: 5)) ifFalse: [ sessions at: (key at: 5) put: (key at: 4) ].
	(sessionKeys at: (key at: 5) ifAbsentPut: [ Set new ]) add: (TesseraRecords digestOf: key)
]

{ #category : #accessing }
TesseraHome >> outboxItems [
	"{ effectId. state. the canonical bytes of its OBX } of every outbox item, in the order of the effect IDs' bytes."
	| effectIds |
	effectIds := outbox keys asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ].
	^ (effectIds collect: [ :each | { each. (outbox at: each) first. (outbox at: each) last } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #admission }
TesseraHome >> blockOf: aBlockStructure attempt: anAttempt [
	"{ compiled method. block index. its captured inputs as objects } of a block value [9, identity, inputs] whose code the attempt's locators find (TesseraCode, decision T22), the inputs decoded as arguments are; nil when the code is not found or an input is no value."
	| code inputs |
	code := TesseraCode blockFor: aBlockStructure locators: anAttempt code.
	code ifNil: [ ^ nil ].
	inputs := [ ((aBlockStructure at: 3) collect: [ :each | self argumentOf: each references: anAttempt references ]) asArray ] on: TesseraEncodingError do: [ :e | e return: nil ].
	inputs ifNil: [ ^ nil ].
	^ { code first. code last. inputs }
]

{ #category : #admission }
TesseraHome >> blocksOf: aBinding attempt: anAttempt [
	"{ the operation's block, or nil for a send. the preconditions' blocks } of a binding (R6), each as blockOf:attempt: answers it; nil when one names code this image cannot find or captures what is no value: the request is then malformed (T22)."
	| operation preconditions |
	operation := (aBinding at: 3) first = 2
		ifTrue: [ self blockOf: ((aBinding at: 3) at: 2) attempt: anAttempt ]
		ifFalse: [ #send ].
	operation ifNil: [ ^ nil ].
	preconditions := ((aBinding at: 5) collect: [ :each | self blockOf: each attempt: anAttempt ]) asArray.
	(preconditions includes: nil) ifTrue: [ ^ nil ].
	^ { operation == #send ifTrue: [ nil ] ifFalse: [ operation ]. preconditions }
]

{ #category : #evaluating }
TesseraHome >> closureOf: aBlock [
	"A request's block rebuilt in this process from its code and its inputs (CompiledMethod >> cleanBlockAt:copying:, hood item H10): a clean closure, with no receiver and no outer context to return to."
	^ aBlock first cleanBlockAt: (aBlock at: 2) copying: (aBlock at: 3)
]

{ #category : #evaluating }
TesseraHome >> operationOf: aBinding block: aBlockOrNil on: aReceiver with: someArguments [
	"The request's operation as a block of no argument (R6): a send of the binding's selector to aReceiver with the arguments, or the request's block, rebuilt from its code and inputs, valued with them."
	aBlockOrNil ifNil: [ ^ [ aReceiver perform: (self selectorOf: aBinding) withArguments: someArguments ] ].
	^ [ (self closureOf: aBlockOrNil) valueWithArguments: someArguments ]
]

{ #category : #immutability }
TesseraHome >> immutability: aQuestion in: aTurn [
	"The answer to one of TESSERA §1.1.3's primitives sent in the turn, its work done with the turn's bounds paused (Transaction uncounted:key: with the turn's workKey; hood item H3, T47) and charged by its row's extra work in edition 18 (R5.4 rows 80–82, R5.5): the objects frozen for publishDeeplyImmutable and for deeplyImmutableCopy (each copy is frozen), whether it then succeeds or fails; none for isDeeplyImmutable. The walk sends the objects it meets nothing a class of the home may define (TesseraObjectCodec walkSelectors), so that no method of the application runs uncounted, but for the hash of a copied key, which has bounds of its own there (hashBounds)."
	| before |
	aQuestion kind == #test ifTrue: [ ^ Transaction uncounted: [ self isDeeplyImmutable: aQuestion object in: aTurn ] key: aTurn workKey ].
	before := aTurn frozenCount.
	^ [ aQuestion kind == #publish
			ifTrue: [ Transaction uncounted: [ self publishDeeplyImmutable: aQuestion object in: aTurn ] key: aTurn workKey ]
			ifFalse: [ self deeplyImmutableCopyOf: aQuestion object in: aTurn ] ]
		ensure: [ Transaction chargeSteps: aTurn frozenCount - before key: aTurn workKey ]
]

{ #category : #immutability }
TesseraHome >> isDeeplyImmutable: anObject in: aTurn [
	"§1.1.3's flag test, answered from the receiver's publication record and from nothing it holds: a value (told by its class, codec isValue:, without a message to it; what a value holds is asked by Object >> isDeeplyImmutable, before the turn is), a temporary frozen in this turn, the turn's copy of a staged object of another home, which was staged deeply immutable (§1.2 rule 5), or an object of the home published with the flag. A published object of the home so tested is a dependency of the turn, though nothing of it is read (TesseraTurn noteTested:; TESSERA v1.6 §1.3 L582: each published object of the turn's own home that it read, tested or stored into; slice 5q)."
	(codec isValue: anObject) ifTrue: [ ^ true ].
	(aTurn isFrozen: anObject) ifTrue: [ ^ true ].
	(aTurn oidOfCopy: anObject) notNil ifTrue: [ ^ true ].
	(table includes: anObject) ifTrue: [ aTurn noteTested: anObject ].
	^ table isImmutable: anObject
]

{ #category : #immutability }
TesseraHome >> publishDeeplyImmutable: anObject in: aTurn [
	"§1.1.3: a deeply immutable receiver answered unchanged; a published mutable one aborts the turn (no in-place conversion); a temporary frozen with the unpublished objects it reaches and published by the turn with the flag."
	(self isDeeplyImmutable: anObject in: aTurn) ifTrue: [ ^ anObject ].
	(table includes: anObject) ifTrue: [ ^ self violate: (self referenceOf: anObject) in: aTurn ].
	(codec isPersistent: anObject) ifFalse: [ ^ TesseraEncodingError new signal: 'a ' , (Behavior nameOf: (Behavior classOf: anObject)) , ' cannot be published' ].
	(codec reachableUnpublishedFrom: { anObject }) do: [ :each | self freeze: each in: aTurn ].
	^ anObject
]

{ #category : #immutability }
TesseraHome >> count: aByteCount of: anObject copiedIn: aTurn after: aNumber [
	"aTurn is about to copy anObject, with which the copy that it makes now takes aByteCount bytes as encoded at the least: a refusal where its copies pass the private allocation with that. The turn has the sum of them all, but for what a child transaction copied that was discarded. The number that is kept under the turn's key knows of that too, by the whole KiB of each copy, aNumber of them before this one (keptUnit). Neither sum is more than the edition counts."
	| kept |
	((aNumber * 1024 + aByteCount) max: (aTurn copied: (codec leastEncodedSizeOf: anObject))) > TesseraProfile privateAllocationBytes
		ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(privateAllocation)' ].
	kept := (Transaction privateKeptKey: aTurn workKey) ifNil: [ 0 ].
	Transaction privateKeep: (1 + aNumber + (aByteCount // 1024)) * self class keptUnit + (kept \\ self class keptUnit) key: aTurn workKey
]

{ #category : #immutability }
TesseraHome class >> keptUnit [
	"What is kept under a turn's key, where no rollback reaches it, is one number: one more than the KiB that the turn's copies take, or 0 where it made none, times this, and the next serial, which is less than this (2^47: a hundred million reservations), or 0 where its code took none. A copy that takes less than a KiB adds none; of these a turn's own work admits fewer than 4,400."
	^ 140737488355328
]

{ #category : #immutability }
TesseraHome >> deeplyImmutableCopyOf: anObject in: aTurn [
	"§1.1.3: a copy of the receiver and of everything it reaches, new objects that share the parts already deeply immutable, frozen and published by the turn with the flag; a deeply immutable receiver is its own copy. All of it is done with the turn's bounds paused. So each object is counted before it is copied, as edition 18's R5.5 counts it toward the private allocation, and a turn whose copies alone pass that is refused (T88). And where keys were placed by a hash that a class of the application defines, the turn asks for each once itself, from its second copy on: else one Set copied again and again would take the home long and the turn nothing."
	| made earlier |
	earlier := ((Transaction privateKeptKey: aTurn workKey) ifNil: [ 0 ]) // self class keptUnit.
	made := Transaction uncounted: [ self copiesFrom: anObject in: aTurn after: (earlier - 1 max: 0) ] key: aTurn workKey.
	made isNil ifTrue: [ ^ anObject ].
	earlier = 0 ifFalse: [ made last do: [ :each | each hash ] ].
	Transaction uncounted: [ (made at: 2) do: [ :each | self freeze: each in: aTurn ] ] key: aTurn workKey.
	^ made first
]

{ #category : #immutability }
TesseraHome >> copiesFrom: anObject in: aTurn after: aNumber [
	"What the codec makes of anObject for deeplyImmutableCopyOf:in: (TesseraObjectCodec copyGraphOf:sharing:counting:), or nil where it is deeply immutable and so its own copy; aNumber is how many KiB the turn's copies took before."
	| var bytes |
	(self isDeeplyImmutable: anObject in: aTurn) ifTrue: [ ^ nil ].
	(codec isPersistent: anObject) ifFalse: [ ^ TesseraEncodingError new signal: 'a ' , (Behavior nameOf: (Behavior classOf: anObject)) , ' cannot be copied' ].
	bytes := 0.
	^ codec
		copyGraphOf: anObject
		sharing: [ :each | self isDeeplyImmutable: each in: aTurn ]
		counting: [ :each |
			bytes := bytes + (codec leastEncodedSizeOf: each).
			self count: bytes of: each copiedIn: aTurn after: aNumber ]
]

{ #category : #immutability }
TesseraHome >> freeze: anObject in: aTurn [
	"Freeze a temporary at the send (§1.1.3): every other object it holds must be deeply immutable — a value, a frozen temporary, a flagged object of the home, the turn's copy of a staged object, or the object a stand-in names, judged by freezeReferent:oid:in: —; a published mutable one of the home is an immutability violation. Told by each child's class, read without a message to it (codec is:kindOf:), since the walk runs with the turn's step limit paused (T47)."
	(codec identitiesIn: anObject) do: [ :child |
		(codec isStandIn: child) ifTrue: [ self freezeReferent: child timeline oid: child oid in: aTurn ].
		((table includes: child) and: [ (table isImmutable: child) not ]) ifTrue: [ ^ self violate: (self referenceOf: child) in: aTurn ] ].
	^ aTurn freeze: anObject snapshot: (self snapshotOf: anObject)
]

{ #category : #immutability }
TesseraHome >> snapshotOf: anObject [
	"What a frozen temporary, or a staged object's copy, holds, to be compared at the commit: its children, or a ByteBuffer's bytes (told by its class, read without a message to it). The children of an Array are the Array itself (TesseraObjectCodec childrenOf:), so a copy is taken: compared with itself it would never have changed."
	| children |
	(codec is: anObject kindOf: ByteBuffer) ifTrue: [ ^ { anObject asByteArray } ].
	children := codec childrenOf: anObject.
	^ children == anObject ifTrue: [ children copy ] ifFalse: [ children ]
]

{ #category : #immutability }
TesseraHome >> isChangedSinceFrozen: anObject in: aTurn [
	"Whether a store changed what a frozen temporary holds since it was frozen (is:changedSince:)."
	^ self is: anObject changedSince: (aTurn snapshotOf: anObject)
]

{ #category : #immutability }
TesseraHome >> violate: aReferenceOrNil in: aTurn [
	"Record Rejected(ImmutabilityViolation) (R7 reason 4: the object's qualified reference, or nil for a temporary) in the turn, which the commit records even if the application swallows the signal, and signal it."
	aTurn violation: (TesseraRecords immutabilityViolation: aReferenceOrNil).
	^ (TesseraImmutabilityViolation reference: aReferenceOrNil) signal: 'Rejected(ImmutabilityViolation) (TESSERA §1.1.3)'
]

{ #category : #immutability }
TesseraHome >> referenceOf: anObject [
	"The qualified reference of a published object of the home."
	^ TesseraQualifiedReference timeline: configuration timeline oid: (table oidOf: anObject)
]

{ #category : #immutability }
TesseraHome >> violationAtCommit: aTurn changed: someChanged [
	"The REJ the commit records for §1.1.3's rules and §1.2 rule 7, or nil: the turn's first violation; a store into a frozen temporary (null); a store into the turn's copy of a staged object of another home, which is deeply immutable (its qualified reference; of several, the one whose OID's encoding sorts first); a change of a published deeply immutable object, whose value never changes (its qualified reference)."
	aTurn violation ifNotNil: [ :rejection | ^ rejection ].
	(aTurn frozen anySatisfy: [ :each | self isChangedSinceFrozen: each in: aTurn ]) ifTrue: [ ^ TesseraRecords immutabilityViolation: nil ].
	aTurn copies ifNotNil: [ :copies | | written |
		written := (copies keys select: [ :oid | self is: (copies at: oid) changedSince: (aTurn originals at: (copies at: oid)) ]) asArray.
		written isEmpty ifFalse: [
			^ TesseraRecords immutabilityViolation: (TesseraQualifiedReference
				timeline: configuration timeline
				oid: (codec sortedByEncoding: written key: [ :each | each ]) first) ] ].
	someChanged do: [ :pair | | oid |
		oid := TesseraObjectVersions oidOf: pair first.
		((versionBytes includesKey: oid) and: [ table isImmutableOid: oid ]) ifTrue: [
			^ TesseraRecords immutabilityViolation: (TesseraQualifiedReference timeline: configuration timeline oid: oid) ] ].
	^ nil
]

{ #category : #evaluating }
TesseraHome >> answerTo: aQuestion in: aTurn [
	"An outbox instruction is added to the turn and answered its ordinal (TesseraEnqueue), charged its encoded bytes / 64, rounded up (edition 18 R5.4 row 83, R5.5), measured with the turn's work bound paused (chargeOfInstruction:); one of §1.1.3's primitives is answered by immutability:in:, a send to an object of another home by stagedRead:in: (TM5's slice 5b4)."
	| ordinal |
	(aQuestion isKindOf: TesseraStagedRead) ifTrue: [ ^ self stagedRead: aQuestion in: aTurn ].
	(aQuestion isKindOf: TesseraNamedObject) ifTrue: [ ^ self objectNamedBy: aQuestion standIn ].
	(aQuestion isKindOf: TesseraEnqueue) ifFalse: [ ^ self immutability: aQuestion in: aTurn ].
	ordinal := aTurn addInstruction: aQuestion instruction.
	Transaction chargeSteps: (Transaction uncounted: [ self chargeOfInstruction: aQuestion instruction ] key: aTurn workKey) key: aTurn workKey.
	^ ordinal
]

{ #category : #evaluating }
TesseraHome >> evaluate: aBlock in: aTurn [
	"A request's evaluation of aBlock, its operation or one of its preconditions: { #answer. its result } or { #failure. its REJ } (R7 reasons 1, 3, 4 and 9; R5.3's details); outbox instructions, §1.1.3's primitives and sends to objects of other homes (TesseraStagedRead, §1.2 rule 7) are answered by answerTo:in:; a refusal is signalled once the evaluation has ended (evaluate:answering:in:)."
	^ self evaluate: aBlock answering: [ :n |
		n class == TesseraNewObject
			ifTrue: [ self newObjectOf: n instanceClass in: aTurn ]
			ifFalse: [ self deciding: [ self answerTo: n in: aTurn ] in: aTurn ] ] in: aTurn
]

{ #category : #evaluating }
TesseraHome >> evaluate: aBlock answering: aServiceBlock in: aTurn [
	"The application's code in aBlock run to its end inside the turn's transaction, aServiceBlock answering what it asks of the turn (TesseraTurn answering:during:): { #answer. its value } or { #failure. its REJ }.
	Whatever no handler of the application takes ends here. A refusal (isRefusal:) is noted in aTurn, the application's blocks end, and only then the refusal is signalled again: an ensure: block of theirs that fails, or that leaves by a ^, no longer takes its place, as it would were the refusal to leave the transaction through them (Foundation §18.4); the attempt ends with it (R5.7). A Warning or a Notification goes on with its default action, which ManyTalk runs where it was signalled; one that a handler has handed on is answered here (TesseraTurnSelector, defaultActionOf:). Any other exception, an Error or not, and one that has left a transaction inside the turn, is the application's failure, whatever default action its class has (R5.3; failureOf:).
	What the service finds wrong ends the turn there and comes back to no code of the application's (deciding:in:). An exception of the default action of a Warning that was handed on is signalled where the application warned (resume:with:).
	The handler stands twice, one around the other: what a default action signals, which runs in the inner one, finds the outer one.
	The outcome is kept in answer and not taken from the handlers' value: a default action that runs in one of them may leave it with a value of its own (return:, retryUsing:). It ends the application's code without a result, which is the application's failure, as a Warning that nobody handed on fails there with CannotReturn."
	| var answer take |
	answer := nil.
	take := [ :e |
		(TesseraTurnSelector goesOn: e) ifTrue: [ self resume: e with: [ self defaultActionOf: e ] ].
		(self isRefusal: e)
			ifTrue: [ aTurn refusedFor: (self reasonOfRefusal: e) ]
			ifFalse: [ answer := { #failure. self failureOf: e } ].
		e return: nil ].
	[ [ answer := { #answer. TesseraTurn answering: aServiceBlock during: aBlock } ]
		on: TesseraTurnSelector
		do: take ]
		on: TesseraTurnSelector
		do: take.
	aTurn refusal ifNotNil: [ :reason | ^ TesseraNotAdmitted new signal: reason asString ].
	^ answer ifNil: [ { #failure. TesseraRecords applicationFailure: { #signal. #CannotReturn. 'a default action left the turn' } } ]
]

{ #category : #evaluating }
TesseraHome >> resume: anException with: aBlock [
	"Sent in a handler of anException: its signal answers aBlock's value; an exception that aBlock signals and does not handle, unless it goes on by itself (TesseraTurnSelector), is signalled in the place of anException, where every handler of that place sees it (resignalAs:)."
	| var failure value |
	failure := nil.
	value := aBlock on: TesseraTurnSelector do: [ :e | failure := e. e return: nil ].
	failure isNil ifTrue: [ anException resume: value ] ifFalse: [ anException resignalAs: failure ]
]

{ #category : #evaluating }
TesseraHome >> defaultActionOf: anException [
	"The value of the default action of anException, a Warning or a Notification with which a turn goes on. Another of these that the action signals goes on here, since both of evaluate:answering:'s handlers may be running then."
	^ [ anException defaultAction ] on: Warning, Notification do: [ :e |
		(TesseraTurnSelector goesOn: e) ifTrue: [ e resume: (self defaultActionOf: e) ] ifFalse: [ e pass ] ]
]

{ #category : #evaluating }
TesseraHome >> failedPreconditionOf: someBlocks in: aTurn [
	"nil when every precondition, evaluated in order against the home's state inside the turn, answers true (R6); otherwise the REJ of the first that does not: reason 2 with its index from 0 (R7), or the failure it met. What a precondition writes or enqueues belongs to the turn (T22)."
	1 to: someBlocks size do: [ :i | | answer |
		answer := self evaluate: [ (self closureOf: (someBlocks at: i)) value ] in: aTurn.
		answer first = #failure ifTrue: [ ^ answer last ].
		answer last == true ifFalse: [ ^ TesseraRecords failedPrecondition: i - 1 ] ].
	^ nil
]

{ #category : #evaluating }
TesseraHome >> leaveCommitting: anObject turn: aTurn key: aKey binding: aBinding [
	"Publish what the turn made reachable — from the published objects it wrote (writtenPublished), its result, its instructions — and what it froze (with the immutable flag, §1.1.3), encode its result, its effects and the versions of what it changed, refuse what breaks §1.1.3's rules (violationAtCommit:changed:) or passes a bound of the profile (the effects' count and bytes, the result, the dependency set — the configuration's dependencySet, the profile's unless a run scales it —, the transition), refuse a transition with effects whose items the outbox quota cannot hold (§2.4, 'Outbox backlog isolation': NotAdmitted(OutboxBacklogExceeded), nothing recorded; a transition without effects is not held back by it), charge the transition (R5.5: the objects' term from the bytes already encoded, the dependency charge for each object of the dependency set), and leave with it, its expected versions the dependency set's (TESSERA v1.6 §1.3 L582, §2.1 L923; dependenciesOf:written:, slice 5q), and with its items' outbox charge, which the leader reserves within the group's quota before it proposes the entry (evaluateAttempt:staging:; TM6's slice 6i). What the turn did not write is neither traced nor encoded."
	| instructions written dependencies fresh outcome structures effects changed violation charge outboxCharge |
	self keepBurnedIn: aTurn.
	aTurn violation ifNotNil: [ :rejection | ^ self leaveRejecting: rejection key: aKey binding: aBinding turn: aTurn ].
	instructions := aTurn instructions.
	instructions size > TesseraProfile effectsPerRequest ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(effectsPerRequest)' ].
	written := self writtenPublished.
	dependencies := self dependenciesOf: aTurn written: written.
	dependencies size > configuration dependencySet ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(dependencySet)' ].
	fresh := codec reachableUnpublishedFrom: written , (self resultRoots: anObject) , (self instructionRoots: instructions) , aTurn frozen.
	fresh do: [ :each | table register: each as: ((aTurn oidOfMade: each) ifNil: [ table allocateOid ]) ].
	aTurn frozen do: [ :each | table markImmutable: (table oidOf: each) ].
	outcome := self outcomeOf: anObject.
	outcome first = 21 ifTrue: [ ^ self leaveRejecting: outcome key: aKey binding: aBinding turn: aTurn ].
	(self bounding: 'resultBytes' during: [ TesseraTce encode: outcome under: TesseraRecords levelsAroundOutcome ]) size > TesseraProfile resultBound ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(resultBytes)' ].
	structures := self instructionStructuresOf: instructions.
	structures ifNil: [ ^ self leaveRejecting: (TesseraRecords applicationFailure: { #instructionNotAValue }) key: aKey binding: aBinding turn: aTurn ].
	(structures inject: 0 into: [ :sum :each | sum + (self bounding: 'effectBytes' during: [ TesseraTce encode: each under: TesseraRecords levelsAroundInstruction ]) size ]) > TesseraProfile effectBytes
		ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(effectBytes)' ].
	effects := (1 to: structures size) collect: [ :i | { i. self allocateEffectId. structures at: i } ].
	changed := [ self bounding: 'transitionBytes' during: [ self changedVersionsOf: written , fresh placed: self placedAnew ] ] on: TesseraEncodingError do: [ :e | e return: e messageText ].
	changed isString ifTrue: [ ^ self leaveRejecting: (TesseraRecords applicationFailure: { #notPersistable. changed }) key: aKey binding: aBinding turn: aTurn ].
	violation := self violationAtCommit: aTurn changed: changed.
	violation ifNotNil: [ ^ self leaveRejecting: violation key: aKey binding: aBinding turn: aTurn ].
	outboxCharge := effects isEmpty
		ifTrue: [ 0 ]
		ifFalse: [ self outboxChargeOf: effects key: aKey binding: aBinding outcome: outcome ].
	(effects notEmpty and: [ self outboxBacklog + outboxCharge > configuration outboxQuota ])
		ifTrue: [ ^ TesseraNotAdmitted new signal: 'OutboxBacklogExceeded' ].
	charge := (TesseraRecords chargeOfBinding: aBinding dependencies: dependencies size objects: #() outcome: outcome effects: (structures collect: [ :each | { aKey. each } ]))
		+ (changed inject: 0 into: [ :sum :pair | sum + pair last size ]).
	charge > TesseraProfile transitionBound ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(transitionBytes)' ].
	^ self
		leaveWith: (TesseraHomeEntries
			transitionKey: aKey
			binding: aBinding
			outcome: outcome
			versions: (changed collect: [ :pair | pair last ])
			effects: effects asArray
			nextSerial: table nextSerial
			nextEffect: nextEffect
			expected: dependencies)
		charge: outboxCharge
]

{ #category : #applying }
TesseraHome >> applyBlock: anEntry [
	"BLK (§1.1.1): every replica records the block, which takes that part of the reservations for good; the leader of the block's term allocates from it. A block follows the earlier ones in the reservations, so a further block of a term extends the one before it."
	| block |
	block := (anEntry copyFrom: 3 to: 7) asArray.
	blocks add: block.
	revision := revision + 1.
	(block first = leaderTerm) ifFalse: [ ^ revision ].
	(block at: 2) <= (block at: 3) ifTrue: [ table grantSerials: (block at: 2) to: (block at: 3) ].
	(block at: 4) <= (block at: 5) ifTrue: [
		nextEffect := nextEffect max: (block at: 4).
		effectLimit := block at: 5 ].
	^ revision
]

{ #category : #allocating }
TesseraHome >> nextBlock [
	"The next block of the reservations above every committed block this replica applied (nextBlockAbove:); within a leader's term, after its first block, that is every block of the home."
	^ self nextBlockAbove: blocks
]

{ #category : #allocating }
TesseraHome >> commitBlock [
	"Commit a further block of the leader's term, above every block this replica applied (commitBlockAbove:); ensureBlocks' block, once the term's first block, and with it every entry before it, is applied."
	^ self commitBlockAbove: blocks
]

{ #category : #allocating }
TesseraHome >> ensureReady [
	"Leader readiness (§2.1) before state-dependent admission: the term this replica leads in, from its port, or nil when it leads none. A term it holds no block of yet gets one, its readiness entry (§1.1.1: a new leader commits a block of its own before it allocates anything), applied — with every entry before it — before it answers anything; where something waits on elapsed time then, waiting begins (§1.5; keepsTicking), where the reservations run low a further range is asked for (askForFurtherRanges, TM4's slice 4f5), the identity authority is asked for the runs of sessions closed there unless the leader asked at its election in this term already, the count of closures starting from that request (§1.5 L882: a new leader asks once at the start of its term; certifier beginTerm:, which keeps what the election began, askForCertificationIfDue; TM6's slices 6c and 6n), and the dispatch of the outbox is taken up afresh, from the applied state and the journal (dispatcher beginTerm, dispatchDue; TM6's slice 6h). The block lies above every block of the home in the voter's log: the replica first applies what its voter knows committed, then asks it for the blocks after that (blocksOf:after:), entries of earlier terms that commit with its own first entry although the new leader does not know it yet, so that the block is disjoint from every earlier one by the committed order of the blocks (§1.1.1; tessera_nodes.rs found two blocks of one range under load, 2026-12-03). A voter whose log dropped those entries meanwhile (#compacted) leaves the replica unready this time. A block the voter's store has no room for in the readiness reserve (TesseraLogExhausted, §2.4) leaves the replica unready, and the refusal goes on. The leader's cache of verified objects and facts is lost when a replica that led finds it leads none, and when it comes to lead in another term (TesseraAttemptQueue forgetCache; §1.2 rule 8, 'A leader change may lose everything staged'; TM5's slice 5f). The port's leader ticks only once it is ready; under the ledger options #ticksAtItsStart and #anchorsAtTheNewLeadersFirstTick it also ticks at its start, before its block, as §1.5 allows ('A commit': a new leader's first tick, whose committed position does not cover a compaction that commits with it; §7.3 L2537; TM6's slice 6n; TesseraHomeConfiguration ledgerVariant) — once the home exists: a tick before the home's creation is no entry of it (§1.1.2, §2.1; the oracle rejects one). A home behind its fence (isBehindItsFence; TM9's slice 9c) is not ready, whoever leads it: it commits its fence (installFence:) and nothing else, no block, closure, tick or checkpoint, since only the fence says which sessions are incomplete, and what is compacted before it would be taken for complete. Where the voter's log holds entries of the home that the leader does not know to be committed, the fence may be among them, as after a restart of the whole group: a NoOp of the leader's own term settles it."
	| term pending |
	quarantined ifNotNil: [ ^ nil ].
	term := log leaderTermFor: leaderTerm.
	term = #notLeader ifTrue: [
		leaderTerm ifNotNil: [ queue forgetCache ].
		leaderTerm := nil.
		waiting := false.
		^ nil ].
	(term = leaderTerm and: [ self isReadyHere ]) ifTrue: [ ^ term ].
	readyIn := nil.
	leaderTerm := nil.
	waiting := false.
	queue forgetCache.
	self applyThrough: log committedIndex.
	quarantined ifNotNil: [ ^ nil ].
	pending := log blocksOf: configuration home after: appliedIndex.
	pending = #compacted ifTrue: [ ^ nil ].
	self isBehindItsFence ifTrue: [
		(log holdsEntryOf: configuration home after: appliedIndex except: #()) ifTrue: [ self commitNoOpIn: term ].
		caughtUpIn := term.
		self isBehindItsFence ifTrue: [ ^ nil ] ].
	leaderTerm := term.
	(root notNil and: [ #(#ticksAtItsStart #anchorsAtTheNewLeadersFirstTick) includes: configuration ledgerVariant ]) ifTrue: [ self proposeTick ].
	[ self commitBlockAbove: blocks asArray , (pending collect: [ :each | ((TesseraTce decode: each) copyFrom: 3 to: 7) asArray ]) asArray ]
		on: TesseraLogExhausted
		do: [ :e |
			leaderTerm := nil.
			e pass ].
	self keepsTicking ifTrue: [ self beginWaiting ].
	self askForFurtherRanges.
	certifier beginTerm: term.
	self askForCertificationIfDue.
	dispatcher beginTerm.
	self dispatchDue.
	^ readyIn := term
]

{ #category : #allocating }
TesseraHome >> ensureBlocks [
	"Before a turn: while the blocks the leader holds cannot supply the most one turn may take (the configuration's reserves) and the reservations hold more, commit a further block (§1.1.1: 'A leader commits a further block before the blocks it holds can no longer supply the largest allocation one turn may make'); then ask for a further range where the reservations run low (askForFurtherRanges, TM4's slice 4f5)."
	self burnWhatIsUntold.
	[ | next wanted |
		next := self nextBlock.
		wanted := (table remainingSerials < configuration reserveSerials and: [ next first first <= next first last ])
			or: [ effectLimit - nextEffect + 1 < configuration reserveEffects and: [ next last first <= next last last ] ].
		wanted ] whileTrue: [ self commitBlock ].
	self askForFurtherRanges
]

{ #category : #allocating }
TesseraHome >> burnWhatIsUntold [
	"After a request's evaluation that ended without telling what it took: the kernel ends a process that runs out of memory (the Foundation's §27.6), and no code of the home's runs in it any more; or an error passed that no answer is made of. Its transaction is rolled back, my counters with it. It took IDs from the blocks that the leader holds, so what is left of them is burned (§1.1.1: 'allocated OIDs are not reused'), and ensureBlocks commits a further one."
	evaluating ifFalse: [ ^ self ].
	table spendBlock.
	nextEffect := nextEffect max: effectLimit + 1.
	evaluating := false
]

{ #category : #evaluating }
TesseraHome >> isSpent: aSerial [
	"Whether an OID of the home under which nothing is published is spent at the applied position (§1.1.1, 'Spent OIDs'): it lies in a block committed in a term earlier than the term of the entry applied last. An OID of the current term's block, taken and burned or not, is not spent until a later term begins; nor is one no block has taken. What the leader alone knows of its allocation plays no part. After a restoration every OID of an earlier allocation incarnation is spent, whatever block it lay in: no leader of this lineage gives it out, and the old lineage may have (TM9's slice 9c)."
	(recovery notNil and: [ aSerial < recovery lowSerial ]) ifTrue: [ ^ true ].
	^ blocks anySatisfy: [ :each | each first < appliedTerm and: [ aSerial between: (each at: 2) and: (each at: 3) ] ]
]

{ #category : #applying }
TesseraHome >> applyThrough: anIndex [
	"Apply every committed entry through anIndex that this replica has not applied, in index order, each with the index it advances to in one transaction, so that the index is never marked applied before its entry is installed (§2.2); an entry of another home of the group advances the index alone. A replica that has applied nothing starts from its voter's verified checkpoint, if any (restoreIfFresh, §5.1); one whose log dropped entries it has not applied — a compacted prefix, or a leader's checkpoint installed in their place (#compacted) — starts again from that checkpoint (resetFromCopy; TM4's slice 4b2). A checkpoint a CPT captured goes to the voter's store once its entry's transaction is over (keepCopy); after an inclusion record (INC) that names a later cut, the voter's store drops its log's prefix through that cut, as far as its own copy covers it (compactThrough:, §2.4), and a leader where something came to wait — a retirement delay the INC started — begins waiting (§1.5). Where the pass changed the outbox — an entry that enqueued items or compacted some, each of which changes their count, a checkpoint that a replica begins with, or a state set aside for a checkpoint's —, the replica reports its backlog to its voter, which keeps the group's outbox account from its replicas' reports (the log's reportOutbox:; TesseraOutboxAccount; §2.4 L1031; TM6's slice 6i). A consistency fault (§2.1) aborts its entry and quarantines this replica, which applies nothing more."
	| before restored |
	quarantined ifNotNil: [ ^ appliedIndex ].
	before := outbox.
	restored := self restoreIfFresh.
	^ [ | var entries var moved |
		moved := restored.
		entries := log entriesFrom: appliedIndex + 1.
		(entries = #compacted and: [ self resetFromCopy ]) ifTrue: [ entries := log entriesFrom: appliedIndex + 1 ].
		entries = #compacted ifTrue: [ entries := #() ].
		entries do: [ :entry |
			entry index <= anIndex ifTrue: [ | known held |
				known := qualified.
				held := outbox size.
				Transaction atomic: [
					entry home = configuration home ifTrue: [ self apply: entry payload at: { entry index. entry term } ].
					appliedIndex := entry index ].
				outbox size = held ifFalse: [ moved := true ].
				pendingCopy ifNotNil: [ self keepCopy ].
				qualified == known ifFalse: [
					log compactThrough: qualified first.
					(leaderTerm notNil and: [ waiting not and: [ self somethingWaits ] ]) ifTrue: [ self beginWaiting ] ] ] ].
		(moved or: [ outbox ~~ before ]) ifTrue: [ log reportOutbox: self outboxBacklog ].
		appliedIndex ]
		on: TesseraConsistencyFault
		do: [ :e |
			quarantined := e messageText.
			e return: appliedIndex ]
]

{ #category : #faults }
TesseraHome >> crashPoint: aName [
	"Crash here when a simulated run armed this point (TesseraCrash; the port decides without leaving the turn's transaction)."
	(log crashPoint: aName) = #crash ifTrue: [ ^ TesseraCrash new signal: aName asString ]
]

{ #category : #world }
TesseraHome >> worldApplyThrough: anIndex [
	"The world's notice that the log committed through anIndex: apply it (§2.2), then give the baton back; a crash point ends the turn, the replica's process gone."
	[ self applyThrough: anIndex.
		log yield ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #world }
TesseraHome >> worldArm: aName [
	"Arm a crash point for a simulated run, then give the baton back."
	log arm: aName.
	log yield
]

{ #category : #world }
TesseraHome >> worldOpen: anId [
	"Open the home on the leader a simulated world chose; the root's reference goes back through the world as the delivery's response."
	[ log reply: self open delivery: anId.
		log yield ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #queue }
TesseraHome >> alone: aRequest operation: aSelector [
	"One delivery received and served at once, its response answered to the caller: the direct request of a home where nothing else waits, as on TM1's one-replica log, on the same path as a world's deliveries (receive:, serveNext)."
	self worldReady.
	answered := Dictionary new.
	^ [ self receive: { aRequest. aSelector. #alone }.
		[ (answered includesKey: #alone) or: [ queue hasReady not ] ] whileFalse: [ self serveNext ].
		answered at: #alone ifAbsent: [ nil ] ] ensure: [ answered := nil ]
]

{ #category : #queue }
TesseraHome >> receive: aDelivery [
	"A delivery { request. operation. delivery } received by the leader (§6.2): a request to close a session is received apart (receiveClose:), and so is a request for an observation of publication, which takes no position (holdPublicationRequest:; §2.3, 'No queue'; TM5's slice 5e1); a key or binding that is malformed is answered at once; a status lookup joins its key's group of lookups; a mutating delivery joins its key's attempt in progress, or, where there is none and the applied state settles the key — a completion, a retired key's evidence, or its session closed or retired at the home — (rules 1 to 4 of §1.4), the group of lookups, and otherwise becomes the attempt in progress; a query joins its query key's group, the query key the digest of its canonical form (one caller per image in TM2). A group formed takes a position."
	| request operation key binding keyDigest kind |
	request := aDelivery first.
	operation := aDelivery at: 2.
	self admitsNothing ifTrue: [
		self worldReady.
		self admitsNothing ifTrue: [ ^ self answerUnreconciled: aDelivery ] ].
	operation = #query: ifTrue: [ ^ self place: aDelivery kind: #query key: (TesseraSha384 digestOf: request) digest: nil ].
	operation = #closeSession: ifTrue: [ ^ self receiveClose: aDelivery ].
	operation = #observePublication: ifTrue: [ ^ self holdPublicationRequest: aDelivery ].
	key := self keyFrom: request key.
	key ifNil: [ ^ self answer: (aDelivery at: 3) with: (TesseraResponse malformed: 'a key that is malformed, past the key bound or not of this home') ].
	binding := self bindingFrom: request binding.
	binding ifNil: [ ^ self answer: (aDelivery at: 3) with: (TesseraResponse malformed: 'a binding that is malformed or past the binding bound') ].
	keyDigest := TesseraRecords digestOf: key.
	kind := (operation = #lookUp: or: [ (queue groupAt: #attempt key: keyDigest) isNil and: [ (self records: keyDigest) or: [ self isClosedOrRetired: (key at: 5) ] ] ])
		ifTrue: [ #lookup ]
		ifFalse: [ #attempt ].
	^ self place: aDelivery kind: kind key: keyDigest digest: (TesseraRecords digestOf: binding)
]

{ #category : #queue }
TesseraHome >> place: aDelivery kind: aKind key: aKeyDigest digest: aDigest [
	"Join or form the delivery's group; where the queue or the group has no room, the delivery is shed: NotAdmitted(QueueFull) for a request (rules 5 and 6 of §1.4, as §6.2 sheds an attempt beyond the group bound), but OutcomeUnknown under a session whose table is incomplete, whether or not its key is familiar (§6.4.4), and Unavailable for a query. An attempt in progress — of a request key, or of a query key (§2.3, 'Queries that read across homes'; TM5's slice 5h1) — that forms its group with declared dependencies that need staging gets its staging (stagingFor:), and waits at its position for a staging place (stageWaiting; §1.2 rule 8). Where the queue is full and an attempt in it awaits publication holding no staging place, the one of those with the latest position gives way (giveWay; §6.2, 'A full queue'; TM5's slice 5e3b): it is ended unevaluated, recording nothing, its group answered NotAdmitted(QueueFull), or Unavailable(QueueFull) for a query, and the delivery takes the freed position. The delivery itself is refused QueueFull only where no attempt so waits; a full group is refused as before."
	| placed |
	placed := queue join: (aDelivery at: 3) digest: aDigest kind: aKind key: aKeyDigest head: aDelivery.
	placed == #joined ifTrue: [ ^ self ].
	placed == #formed ifTrue: [
		(aKind == #attempt or: [ aKind == #query ]) ifTrue: [ (queue groupAt: aKind key: aKeyDigest) staging: (self stagingFor: aDelivery) ].
		^ self stageWaiting ].
	(placed == #queueFull and: [ self giveWay ]) ifTrue: [ ^ self place: aDelivery kind: aKind key: aKeyDigest digest: aDigest ].
	self answer: (aDelivery at: 3) with: ((aKind == #lookup and: [ self isIncomplete: (self keyFrom: aDelivery first key) ])
		ifTrue: [ TesseraResponse outcomeUnknown ]
		ifFalse: [ self refusal: #QueueFull of: aKind ])
]

{ #category : #queue }
TesseraHome >> serveNext [
	"Give the slot to the next state-dependent entry. Where the leader holds a request for an observation of publication, that entry is an observation (observePublication), unless the preceding one was an observation and other work waits for the slot — a ready group, or work a tick may have made due — which then goes first (§2.3 L966, 'Within two entries': 'Where no other work waits, an observation follows an observation, and the leader makes no entry between them to make room for it'; TM5's slice 5e1; TESSERA v1.6 in slice 5l, which drops the NoOp the port committed between two observations at an idle home, finding 9). Where a tick was proposed while the last entry was unresolved, the work it may have made due takes the slot next (TesseraAttemptQueue takeWorkDue, takeDueWork; TM5's slice 5e5a). Otherwise serve the queue's first ready group, which leaves the queue (§6.2; §2.5 claim 2), giving up the staging place it held (§1.2 rule 8): its one entry — or the response of an attempt in progress that proposed none — answers every member, each by its digest; a leadership lost while its entry waits answers each as lostLeadershipResponseFor: says, an entry the voter's store has no room for as exhaustedResponseFor: says (§2.4), and the home asks for room (askForRoom; TM6's slice 6i2). The record of the hold, released at the leader's timer's reading once the turn is over, is kept, naming the group's key (TesseraAttemptQueue noteHold:of:; TM5's slices 5d1 and 5e5b). The places free then go to the groups that wait for one (stageWaiting). A crash point may end the turn before the replies."
	| group answers |
	(queue publications isHolding and: [ lastWasPublication not or: [ queue hasWorkDue not and: [ queue next isNil ] ] ]) ifTrue: [ ^ self observePublication ].
	queue takeWorkDue ifTrue: [ ^ self takeDueWork ].
	group := queue next.
	group ifNil: [ ^ self ].
	queue remove: group.
	underWay := group.
	answers := [ [ self responsesFor: group ]
			on: TesseraLeadershipLost
			do: [ :e |
				leaderTerm := nil.
				e return: (self every: group gets: (self lostLeadershipResponseFor: group)) ] ]
		on: TesseraLogExhausted
		do: [ :e |
			self askForRoom.
			e return: (self every: group gets: (self exhaustedResponseFor: group)) ].
	underWay := nil.
	(group staging notNil and: [ group staging hasPlace ]) ifTrue: [ queue noteHold: (group staging holdReleasedAt: log reading) of: group ].
	self crashPoint: #beforeReply.
	answers do: [ :each | self answer: each first with: each last ].
	self stageWaiting
]

{ #category : #queue }
TesseraHome >> responsesFor: aGroup [
	"{ delivery. response } for every member of aGroup, once its entry (or its attempt that proposed none) is resolved."
	aGroup kind == #attempt ifTrue: [ ^ self submitFor: aGroup ].
	aGroup kind == #lookup ifTrue: [ ^ self observeFor: aGroup ].
	aGroup kind == #close ifTrue: [ ^ self every: aGroup gets: (self closeFor: aGroup head first) ].
	^ self queryFor: aGroup
]

{ #category : #queue }
TesseraHome >> submitFor: aGroup [
	"The key's attempt in progress, evaluated on the binding kept with the group's staging (evaluateAttempt:staging:): its completion answers every member by its digest — the recorded response, or RequestIdConflict for another binding (§1.4) —; an attempt that proposed nothing answers each member of its digest as it is answered and the others NotAdmitted(BindingNotRetained), their bindings not kept (§6.2, 'What remains of a group'); a key the applied state records by then is answered by an observation."
	| result session |
	result := self evaluateAttempt: aGroup head first staging: aGroup staging.
	result == #recorded ifTrue: [ ^ self observeFor: aGroup ].
	(result isKindOf: TesseraResponse) ifTrue: [
		^ aGroup members collect: [ :each |
			{ each first.
			(each last = aGroup headDigest or: [ result kind == #redirect ])
				ifTrue: [ result ]
				ifFalse: [ TesseraResponse notAdmitted: #BindingNotRetained ] } ] ].
	recovery isNil ifTrue: [ ^ aGroup members collect: [ :each | { each first. self withReferences: (result responseFor: each last) } ] ].
	session := (self keyFrom: aGroup head first key) at: 5.
	^ aGroup members collect: [ :each | { each first. self beside: (self withReferences: (result responseFor: each last)) key: aGroup keyDigest session: session } ]
]

{ #category : #queue }
TesseraHome >> observeFor: aGroup [
	"One logged observation of the key's durable status (§2.3), after the leader's readiness (§2.1; a replica that leads no term redirects), at the revision it will be applied at (nextRevision), answers every member by its digest (§6.2), by the first rule of §1.4's outcome decision that holds: SessionRetired where the key's session was compacted at the home — to its own marker, or in a retired range (isRetired:; TM6's slice 6d) —, with the disposition the record of its compaction gives, or none once that record is dropped (rule 1, ahead of every other rule; OBS answers 5 to 7); RetiredRequest with its disposition where the key's completion was retired, whatever a member's binding (rule 2, ahead of rule 3; OBS answer 4, the answer alone: the disposition is the key's retirement evidence, home state at the observation's revision, from which a checker that holds the log finds it — TESSERA v1.6 L923, slice 5o, in place of the port's answers 8 and 9 of decision T40); the recorded response where a completion is established (rule 3); ClosedSession where the key's session is closed at the home, alone or by a range closure (rule 4, OBS answer 3: no completion, and in the slot no unresolved proposal; and the table is complete for the session, or a proof was committed that this key was never admitted; sessionClosureOf:, TM6's slice 6a; where neither holds after a restoration, nothing is committed and the answer is OutcomeUnknown, §6.4.4, TM9's slice 9c); Unrecorded with the observation's revision otherwise — only lookups wait so."
	| key session completion disposition observation isClosed isRetired sessionDisposition |
	key := self keyFrom: aGroup head first key.
	self ensureReady ifNil: [ ^ self every: aGroup gets: (TesseraResponse redirect: log leaderHint) ].
	session := key at: 5.
	isRetired := self isRetired: session.
	sessionDisposition := isRetired ifTrue: [ self dispositionOf: session ] ifFalse: [ nil ].
	completion := completions at: aGroup keyDigest ifAbsent: [ nil ].
	disposition := retired at: aGroup keyDigest ifAbsent: [ nil ].
	isClosed := (self sessionClosureOf: session) notNil.
	(isRetired not and: [ completion isNil and: [ disposition isNil and: [ (self isIncomplete: key) and: [ (recovery hasProofOf: aGroup keyDigest session: session) not ] ] ] ])
		ifTrue: [ ^ self every: aGroup gets: TesseraResponse outcomeUnknown ].
	observation := TesseraRecords statusObservationKey: key revision: self nextRevision answer: (isRetired
		ifTrue: [ sessionDisposition ifNil: [ #sessionRetired ] ifNotNil: [ :found | found = #HadAdmissions ifTrue: [ #sessionRetiredHadAdmissions ] ifFalse: [ #sessionRetiredNoAdmissions ] ] ]
		ifFalse: [ disposition
			ifNil: [ completion ifNil: [ isClosed ifTrue: [ #closedSession ] ifFalse: [ #unrecorded ] ] ifNotNil: [ :found | found status ] ]
			ifNotNil: [ :code | #retiredRequest ] ]).
	self commit: (TesseraTce encode: (TesseraHomeEntries observation: observation)) type: #strictObservation.
	isRetired ifTrue: [ ^ self every: aGroup gets: (TesseraResponse sessionRetired: sessionDisposition revision: revision) ].
	disposition ifNotNil: [ :code | ^ self every: aGroup gets: (self beside: (TesseraResponse retired: (code = 1 ifTrue: [ #WasCommitted ] ifFalse: [ #WasRejected ]) revision: revision) key: aGroup keyDigest session: session) ].
	^ aGroup members collect: [ :each |
		{ each first.
		completion
			ifNil: [ isClosed ifTrue: [ TesseraResponse closedSession: session revision: revision ] ifFalse: [ TesseraResponse unrecorded: revision ] ]
			ifNotNil: [ :found | self beside: (self withReferences: (found responseFor: each last)) key: aGroup keyDigest session: session ] } ]
]

{ #category : #queue }
TesseraHome >> queryFor: aGroup [
	"The query key's attempt in progress, on the query kept and on what its staging staged (query:references:staging:; §2.3, 'Queries that read across homes'; TM5's slice 5h1). Its evaluation serves a member, with its result or its failure, only where every fact of another home it relied on that could have changed since was requested after the member arrived (§6.2, 'What an evaluation of a query serves'; TesseraStaging requestsReliedOnConsulting:, TesseraWaitingGroup split:; TM5's slice 5h2); the others stay, the key's next attempt, staged afresh (requeue:of:). An attempt that ends without an evaluation — Unavailable, a redirect — answers every member alike (§6.2)."
	| response split |
	response := self query: aGroup head first references: #() staging: aGroup staging.
	(aGroup staging isNil or: [ (#(#read #queryFailed #mutationRequiresRequest) includes: response kind) not ])
		ifTrue: [ ^ self every: aGroup gets: response ].
	split := aGroup split: (aGroup staging requestsReliedOnConsulting: (self consultedBy: response)).
	self requeue: split last of: aGroup.
	^ split first collect: [ :each | { each first. response } ]
]

{ #category : #queue }
TesseraHome >> every: aGroup gets: aResponse [
	^ aGroup members collect: [ :each | { each first. aResponse } ]
]

{ #category : #queue }
TesseraHome >> answer: aDelivery with: aResponse [
	"The response to one delivery: kept for the caller of a direct request (alone:operation:), sent through the log port's world otherwise."
	answered ifNotNil: [ ^ answered at: aDelivery put: aResponse ].
	log reply: aResponse delivery: aDelivery
]

{ #category : #serving }
TesseraHome >> evaluateAttempt: anAttempt [
	"An attempt in progress with no staging (evaluateAttempt:staging:): one whose binding declares something that needs staging is NotAdmitted(UnstagedDependency)."
	^ self evaluateAttempt: anAttempt staging: nil
]

{ #category : #world }
TesseraHome >> worldServe: someDeliveries [
	"Deliveries a simulated world hands this replica between its turns, each { request. operation. delivery } (the TESSERA session's TM2 world design). A stale read is answered at once, by a leader or a follower, outside the queue (readStale:minimum:, its request { query. minimum }), and so is a stager's fetch (answerFetch:, its request { rootOid. limit. leastRevision }; TM5's slice 5b2). The others are received in their order, then the slot given to the next entry (serveNext), the baton given back saying whether work is left: a group that waits ready, or a request for an observation of publication held (hasWork; TM5's slice 5e1). A replica that leads no term redirects them and every group and request it holds; a crash point ends the turn without a reply, the replica's process gone."
	[ | strict |
		self answerWhatWasLost.
		(someDeliveries select: [ :each | (each at: 2) = #readStale: ]) do: [ :each |
			self answer: (each at: 3) with: (self readStale: each first first minimum: each first last) ].
		(someDeliveries select: [ :each | (each at: 2) = #fetch: ]) do: [ :each |
			self answer: (each at: 3) with: (self answerFetch: each first) ].
		strict := someDeliveries reject: [ :each | #(#readStale: #fetch:) includes: (each at: 2) ].
		(strict notEmpty or: [ self hasWork ]) ifTrue: [
			self worldReady
				ifTrue: [
					strict do: [ :each | self receive: each ].
					self serveNext ]
				ifFalse: [
					self leadsBehindItsFence
						ifTrue: [ strict do: [ :each | self answerUnreconciled: each ] ]
						ifFalse: [ strict do: [ :each | self answer: (each at: 3) with: (TesseraResponse redirect: log leaderHint) ] ].
					self redirectQueue ] ].
		log yieldServing: self hasWork ]
		on: TesseraCrash
		do: [ :e |
			underWay := nil.
			e return: log crashed ]
]

{ #category : #queue }
TesseraHome >> answerWhatWasLost [
	"Where a turn of mine ended before it had an answer for the group that it served: the kernel ends a process that runs out of memory, and no code of mine runs in it any more; or an error passed that no answer is made of. Whoever waited for that group hears now what is known, as when a leadership is lost: the outcome of an attempt is unknown until the same key is asked again, and a query is Unavailable (lostLeadershipResponseFor:). The turn was a direct request's where its member is #alone, and its caller heard of the failure itself (alone:operation:)."
	| group |
	answered := nil.
	underWay ifNil: [ ^ self ].
	group := underWay.
	underWay := nil.
	(self every: group gets: (self lostLeadershipResponseFor: group)) do: [ :each |
		each first == #alone ifFalse: [ self answer: each first with: each last ] ]
]

{ #category : #queue }
TesseraHome >> goOnAfterALostTurn [
	"A turn of mine ended in the middle (TesseraHomeWarden): whoever waited for it is told, and the next in the queue is served, for which that turn would have asked at its end."
	^ self worldServe: #()
]

{ #category : #world }
TesseraHome >> worldReady [
	"Whether this replica leads a term whose readiness is committed (ensureReady); a leadership lost while its block waits is none, nor a block the voter's store has no room for (§2.4)."
	^ ([ self ensureReady ] on: TesseraLeadershipLost, TesseraLogExhausted do: [ :e |
		leaderTerm := nil.
		e return: nil ]) notNil
]

{ #category : #world }
TesseraHome >> redirectQueue [
	"A replica that no longer leads answers every group it holds with a redirect, ready or staging: none of them proposed an entry, and what was staged for them is leader memory that goes with them (§1.2 rule 8); so is every request for an observation of publication it holds, whose requester sends it again once the home's leadership has changed (§2.3, 'One request at a time'; TM5's slice 5e1); and the requests it sent itself are abandoned, the stagings they served gone (TM5's slice 5e2)."
	queue groupsInOrder do: [ :group |
		queue remove: group.
		group members do: [ :each | self answer: each first with: (TesseraResponse redirect: log leaderHint) ] ].
	queue publications dropAll do: [ :each | self answer: each with: (TesseraResponse redirect: log leaderHint) ].
	queue requester abandonAll
]

{ #category : #serving }
TesseraHome >> readStale: someBytes minimum: aPositionOrNil [
	"A stale read (§2.3, 'Stale reads'; decision T25): the query, in a strict query's canonical form, evaluated against this replica's applied state — committed entries only, at one revision, in one turn — outside the log and outside serialized admission: no readiness, no queue position, no entry, on a leader or a follower alike, each delivery on its own. It declares no dependency of another home and stages nothing (§2.3, 'Only its home'): a query that declares one is malformed here, and one that reaches an object of another home fails as a strict query that did not declare it does. A minimum position { lineage. timeline. revision } of another lineage or timeline, or past the revision applied here, is answered NoCachedValue at once, as is a replica that holds no state of the home yet. The reply names the revision, the timeline and the lineage it read. One code base per image (ADR-T01), so the manifest's code is always resident."
	| query arguments answer outcome |
	query := self queryFrom: someBytes.
	query ifNil: [ ^ TesseraResponse malformed: 'a query that is malformed or not of this home' ].
	(query at: 5) isEmpty ifFalse: [ ^ TesseraResponse malformed: 'a stale read that declares dependencies; it stages nothing (TESSERA §2.3)' ].
	arguments := self argumentsOf: query references: #().
	arguments ifNil: [ ^ TesseraResponse malformed: 'arguments that are not values' ].
	self isBehindItsFence ifTrue: [ ^ TesseraResponse unavailable: #Unreconciled ].
	root ifNil: [ ^ TesseraResponse noCachedValue ].
	(aPositionOrNil isNil or: [ aPositionOrNil first = self lineage and: [ (aPositionOrNil at: 2) = configuration timeline and: [ (aPositionOrNil at: 3) <= revision ] ] ])
		ifFalse: [ ^ TesseraResponse noCachedValue ].
	answer := self evaluateLeaving: [ self leaveFromQuery: query arguments: arguments staging: nil ].
	(answer isKindOf: TesseraResponse) ifTrue: [
		answer text = #MutationRequiresRequest ifTrue: [ ^ TesseraResponse mutationRequiresRequest ].
		^ TesseraResponse unavailable: answer text ].
	outcome := TesseraTce decode: answer.
	outcome first = 21 ifTrue: [ ^ TesseraResponse queryFailed: answer ].
	^ self withReferences: (TesseraResponse stale: answer revision: revision timeline: configuration timeline lineage: self lineage)
]

{ #category : #accessing }
TesseraHome >> lineage [
	"The recovery lineage of this replica's applied state (§6.4.3): the first, until a fence is installed in it (applyFence:; TM9's slice 9c)."
	^ recovery ifNil: [ 1 ] ifNotNil: [ :its | its lineage ]
]

{ #category : #applying }
TesseraHome >> commitNoOp [
	"Commit and apply a NoOp where a failed strict query's observation would stand (§2.3), in the slot, so that no state-dependent entry falls between the prefix the evaluation read and it."
	self commitNoOpIn: leaderTerm
]

{ #category : #turn }
TesseraHome >> commitNoOpIn: aTermOrNil [
	self commit: (TesseraTce encode: TesseraHomeEntries noOp) type: #noOp term: aTermOrNil
]

{ #category : #applying }
TesseraHome >> checksumOfVersionAt: anOid [
	"C(TCE(OBJ)) of the version of anOid this replica applied (R3)."
	^ (TesseraSha384 digestOf: (versionBytes at: anOid)) copyFrom: 1 to: 16
]

{ #category : #applying }
TesseraHome >> checkExpected: somePairs [
	"§2.1, L923–925: before a transition is installed every object of its dependency set — each published object of the home its evaluation read, tested or stored into (§1.3 L582; slice 5q), those it only read too — must be at the version its evaluation read; an unexpected version is a consistency fault, never converted into another result."
	somePairs do: [ :pair |
		((versionBytes includesKey: pair first) and: [ (self checksumOfVersionAt: pair first) = (pair at: 2) ])
			ifFalse: [ ^ TesseraConsistencyFault new signal: 'object ' , (TesseraTce hexOf: pair first) , ' is not at the version its transition expects' ] ]
]

{ #category : #accessing }
TesseraHome >> isQuarantined [
	"Whether a consistency fault quarantined this replica (§2.1)."
	^ quarantined notNil
]

{ #category : #world }
TesseraHome >> worldDiverge: anOid [
	"A simulated fault: this replica's record of the version of anOid no longer matches the object's (a replica whose applied state diverged, which §2.1 finds at the next transition that changes it); then the baton goes back."
	versionBytes at: anOid put: #[0].
	log yield
]

{ #category : #evaluating }
TesseraHome >> writtenPublished [
	"The published objects of the home the running evaluation wrote (Transaction writtenObjects, hood item H2; ADR-T01 C.1), each once: a remote object, an Array or a ByteBuffer by a store into it; an OrderedCollection, a Set or a Dictionary by a store into it or into the array that holds its elements, which the table knows as its storage (TesseraHomeTable ownerOfStorage:). Only these can have changed, and only through these can the evaluation have made an object reachable that is not published yet; what it allocated is not among them."
	| found |
	found := IdentitySet new.
	Transaction writtenObjects do: [ :each |
		(table includes: each)
			ifTrue: [ found add: each ]
			ifFalse: [ (table ownerOfStorage: each) ifNotNil: [ :owner | found add: owner ] ] ].
	^ found asArray
]

{ #category : #evaluating }
TesseraHome >> changedVersionsOf: someObjects [
	"As changedVersionsOf:placed:, no collection placed anew: what a query stored."
	^ self changedVersionsOf: someObjects placed: #()
]

{ #category : #evaluating }
TesseraHome >> changedVersionsOf: someObjects placed: someCollections [
	"{ version. its canonical bytes } of each of someObjects, objects of the home, whose encoding differs from the version applied — every one the turn publishes —, in the order of their OIDs, each encoded once; a field that cannot be persisted signals TesseraEncodingError. And of each of someCollections (placedAnew) that places objects, its encoding the same or not: a key may have changed while it was out, and stands elsewhere now, which no encoding tells. With its version in the entry every replica places its keys anew. Together they take no more than a transition may, or TesseraLengthError ends the encoding (TesseraByteBudget); a version that is left out is not charged, and not counted."
	| changed budget |
	changed := OrderedCollection new.
	budget := TesseraByteBudget of: TesseraProfile transitionBound.
	codec within: budget do: [
		(table inOidOrder: someObjects) do: [ :each | | version bytes before |
			before := budget taken.
			version := codec versionOf: each.
			bytes := TesseraTce encode: version.
			((versionBytes at: (TesseraObjectVersions oidOf: version) ifAbsent: [ nil ]) = bytes
				and: [ ((someCollections includes: each) and: [ codec placesObjects: each in: version ]) not ])
				ifTrue: [ budget taken: before ]
				ifFalse: [ changed add: { version. bytes } ] ] ].
	^ changed asArray
]

{ #category : #evaluating }
TesseraHome >> placedAnew [
	"The Sets and the Dictionaries of the home of which the running evaluation placed a member or a key, or took one out, or which it sent rehash. Each of these writes the collection's own count or table (HashedCollection), so that the collection itself is among what was written; a store of another value under a key that is there writes behind it alone. A deeply immutable one is none of them: nothing that its keys hold can have changed."
	^ IdentitySet withAll: (Transaction writtenObjects select: [ :each | (table includes: each) and: [ (codec isHashed: each) and: [ (table isImmutable: each) not ] ] ])
]

{ #category : #queue }
TesseraHome >> lostLeadershipResponseFor: aGroup [
	"How the members of a group are answered when the leadership is lost while its entry waits, which then never commits: a query Unavailable — a read that cannot give its service (§1.4), never OutcomeUnknown, which stands for an identified mutating request, nor the result or the failure its evaluation found, whose observation or NoOp did not commit (§2.3; §7.2, 'A failure from a deposed leader') —; an attempt or a status lookup OutcomeUnknown (§1.4, §2.5)."
	^ aGroup kind = #query
		ifTrue: [ TesseraResponse unavailable: #LeadershipLost ]
		ifFalse: [ TesseraResponse outcomeUnknown ]
]

{ #category : #serving }
TesseraHome >> openIfLeading [
	"The root's reference once the home is open; opened here (open) when this replica leads and finds no root after its readiness; nil when it leads no term, nothing done. So the nodes of a group, each asking its own replica, open the home once, on whichever leads (slice 3c). A leadership lost while the opening's entry waits answers nil: if the entry committed, the next leader's readiness applies it; so does an entry the voter's store has no room for (§2.4), which is asked for again."
	(root notNil and: [ self isBehindItsFence not ]) ifTrue: [ ^ self rootReference ].
	^ [ self ensureReady isNil
			ifTrue: [ nil ]
			ifFalse: [ root isNil ifTrue: [ self openReady ] ifFalse: [ self rootReference ] ] ]
		on: TesseraLeadershipLost, TesseraLogExhausted
		do: [ :e | e return: nil ]
]

{ #category : #accessing }
TesseraHome >> committedEntriesFrom: anIndex [
	"The group's committed entries from anIndex on, as this replica's log has them, verified as they are read: the checker's evidence for a harness (TESSERA's decision T27), read-only so that they cross to the asker."
	^ (log entriesFrom: anIndex) asArray asReadOnlyCopy
]

{ #category : #'elapsed time' }
TesseraHome >> applyTick: anEntry at: aPosition [
	"A tick of the ledger of elapsed time (§1.5, TCK), credited (credit:term:). It is the anchor of every record of a disposition whose compaction its committed position covers and that has none yet — the first such tick, never one proposed before the compaction committed (§1.5 'A commit') —, and a record whose disposition period has been credited since its anchor is dropped (§1.5 'For how long'). The broken variant #anchorsAtTheNewLeadersFirstTick takes the first tick of a term as the anchor of every record that has none, whatever its committed position, as if the compaction of an earlier term that commits with it were covered by it, which §7.3's late commit across a change of leader must catch (L2537; TM6's slice 6n; TesseraHomeConfiguration ledgerVariant). The leader's record of requests for observations counts it, so that an observation's record gives the ticks apart from the slot entries (TesseraPublicationRequests noteTick; §7.2 L2304; TM5's slice 5e5a)."
	| firstOfTerm |
	firstOfTerm := configuration ledgerVariant = #anchorsAtTheNewLeadersFirstTick and: [ lastTick isNil or: [ lastTick first ~= (aPosition at: 2) ] ].
	self credit: (anEntry at: 4) term: (aPosition at: 2).
	(records select: [ :each | each last isNil and: [ firstOfTerm or: [ (each at: 2) <= (anEntry at: 3) ] ] ]) do: [ :each |
		records at: (records indexOf: each) put: ((each copyFrom: 1 to: 4) , { creditedTime }) asReadOnlyCopy ].
	(records select: [ :each | each last notNil and: [ creditedTime >= (each last + configuration dispositionPeriod) ] ]) do: [ :each |
		self dropRecord: each byBound: false ].
	queue publications noteTick.
	revision := revision + 1
]

{ #category : #'elapsed time' }
TesseraHome >> beginWaiting [
	"Waiting begins (§1.5): commit a tick now (proposeTick), then at offsets from it of a sixty-fourth of the tick interval, a thirty-second, and so on, each double the one before, up to the interval, and from then on once in every interval (worldWake:). A schedule that begins again drops the wakes of the one before (tickEpoch)."
	waiting := true.
	tickEpoch := tickEpoch + 1.
	tickOffset := 0.
	self proposeTick.
	self wakeNext
]

{ #category : #'elapsed time' }
TesseraHome >> ledger [
	"The ledger's applied state (§1.5): { creditedTime. lastTick }, the credited time in microseconds and the last tick applied as { term. reading }, or nil before any; the same on every replica that applied the same prefix."
	^ { creditedTime. lastTick } asReadOnlyCopy
]

{ #category : #'elapsed time' }
TesseraHome >> somethingWaits [
	"Whether anything at the home waits on elapsed time (§1.5, 'Waiting begins'): a delay that runs or awaits its anchor — a retirement delay; a closure whose inclusion is verified, waiting for its sessions' compaction, alone or by a range (TM6's slices 6a and 6d); a record of a disposition, awaiting its anchor or running its period —, a marker within the certified coverage, which the next compaction absorbs into a retired range (§7.3 L2547; TM6's slice 6d), or, in a gate run of the ledger alone, the probe (worldProbe:)."
	^ waitProbe or: [
		delays notEmpty or: [
			records notEmpty or: [
				(closed anySatisfy: [ :each | each last notNil ]) or: [
					(rangeClosures anySatisfy: [ :each | each last notNil ]) or: [
						(self markerRuns intersection: coverage) notEmpty ] ] ] ] ]
]

{ #category : #'elapsed time' }
TesseraHome >> wakeNext [
	"Ask to be woken at the schedule's next offset from the tick at which waiting began: a sixty-fourth of the interval first, then each offset double the one before up to the interval, then one interval more each time. The broken variant #ticksOncePerInterval goes one interval at a time from the first (TesseraHomeConfiguration ledgerVariant; §7.3 L2529)."
	| interval next |
	interval := configuration tickInterval.
	next := configuration ledgerVariant = #ticksOncePerInterval
		ifTrue: [ tickOffset + interval ]
		ifFalse: [
			tickOffset = 0
				ifTrue: [ interval // 64 max: 1 ]
				ifFalse: [
					tickOffset < interval
						ifTrue: [ tickOffset * 2 min: interval ]
						ifFalse: [ tickOffset + interval ] ] ].
	log wakeAfter: next - tickOffset token: { tickEpoch. next } asReadOnlyCopy
]

{ #category : #world }
TesseraHome >> worldLed [
	"The world's notice that this replica's voter was elected (led), then the baton given back; a crash point ends the turn."
	[ self led.
		log yield ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #world }
TesseraHome >> worldProbe: aBoolean [
	"The world's probe (probe:), then the baton given back; a crash point ends the turn."
	[ self probe: aBoolean.
		log yield ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #world }
TesseraHome >> worldWake: aToken [
	"The world's wake (wake:), then the baton given back — after a staging's or a probe's deadline saying whether groups wait ready, since the staging it ended, or the attempts it shed (TM5's slice 5d2), are answered from the slot (stagingDeadline:, probeDeadline:) —; a crash point, or an entry proposed by an incarnation that is gone, ends the turn."
	[ self wake: aToken.
		(#(#staging #probe) includes: aToken first)
			ifTrue: [ log yieldServing: queue hasReady ]
			ifFalse: [ log yield ] ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #'elapsed time' }
TesseraHome >> wake: aToken [
	"A wake this replica asked for (wakeAfter:token:): { #qualify. cut } asks again whether a checkpoint's copies qualify (qualify:); { #checkpoint } cuts a checkpoint where completions or closures wait for inclusion (checkpointWake); { #room }, which any home of the group may have asked for, cuts one because the voter's store was full (roomWake; TM6's slice 6i2); { #staging. pass } is a staging's deadline (stagingDeadline:); { #probe. token } a probe's (probeDeadline:; TM5's slice 5d2); { #certify. term } the leader's interval of requests for certification (certifyWake:; TM6's slice 6c); { #dispatch. term } the leader's next due retry of its outbox's dispatch (dispatchWake:; TM6's slice 6h); { epoch. offset } is the ledger's schedule — at the offset, commit a tick while something waits (keepsTicking) and this replica still leads the term its schedule began in (proposeTick), then take the work it makes due (takeDueWork: retireDue, compactDue); otherwise waiting has ended (endWaiting), and no wake follows. A wake of the schedule that falls due while the turn waits for its entry comes to wakeWhileEntryWaits: instead (TM5's slice 5e5a)."
	aToken first = #qualify ifTrue: [ ^ self qualify: aToken last ].
	aToken first = #checkpoint ifTrue: [ ^ self checkpointWake ].
	aToken first = #room ifTrue: [ ^ self roomWake ].
	aToken first = #staging ifTrue: [ ^ self stagingDeadline: aToken last ].
	aToken first = #probe ifTrue: [ ^ self probeDeadline: aToken last ].
	aToken first = #certify ifTrue: [ ^ self certifyWake: aToken last ].
	aToken first = #fences ifTrue: [ ^ self followFences ].
	aToken first = #dispatch ifTrue: [ ^ self dispatchWake: aToken last ].
	(waiting and: [ aToken first = tickEpoch ]) ifFalse: [ ^ self ].
	(leaderTerm notNil and: [ (log leaderTermFor: leaderTerm) = leaderTerm and: [ self keepsTicking ] ])
		ifTrue: [
			tickOffset := aToken last.
			self proposeTick.
			self wakeNext.
			self takeDueWork ]
		ifFalse: [ self endWaiting ]
]

{ #category : #'elapsed time' }
TesseraHome >> led [
	"This replica's voter was elected. Where something waits, or the home dispatches its outbox and holds items (TM6's slice 6h), or its voter's log holds entries of the home that it cannot know to be committed and after which something may wait (holdsUndecidedWork), the new leader becomes ready at once — its readiness entry, with which the entries before it are committed and applied (§2.1), then waiting begins (§1.5: at the start of a term where something waits then) and the dispatch is taken up —; where it holds a copy of a cut not yet known to qualify it asks after the copies (qualify:); where completions or closures wait for inclusion it cuts a checkpoint within half the inclusion lag bound (scheduleCheckpoint); and it asks the identity authority for the runs closed there, ready or not (askForCertificationAtElection; §1.5 L882; TM6's slice 6n); otherwise nothing changes until a delivery needs readiness. The broken variant #doublesFromTheTermsStart becomes ready, and ticks, at once whatever waits (keepsTicking)."
	quarantined ifNotNil: [ ^ self ].
	self admitsNothing ifTrue: [
		self worldReady.
		self followFences ].
	(self keepsTicking or: [ (configuration dispatchesItems and: [ outbox notEmpty ]) or: [ self holdsUndecidedWork ] ]) ifTrue: [ self worldReady ].
	storedCut > (qualified ifNil: [ 0 ] ifNotNil: [ :known | known first ]) ifTrue: [
		self worldReady ifTrue: [ self qualify: storedCut ] ].
	self awaitsInclusion ifTrue: [ self scheduleCheckpoint ].
	self askForCertificationAtElection
]

{ #category : #'elapsed time' }
TesseraHome >> holdsUndecidedWork [
	"Whether my voter's log holds an entry of this home which I have not applied and after which something may wait: a completion, whose items wait to be dispatched and whose inclusion is awaited, a closure, a checkpoint or its inclusion. A new leader does not know that an entry of an earlier term is committed until one of its own term is (§2.1), and after a restart its voter knows none to be, whatever was answered on the strength of them. So what I applied does not tell what waits, and without an entry of my own nobody would find out: a sale that a leader answered just before it stopped, or that a group had completed before all its machines started again, was not shipped until a caller came. After any other entry nothing waits that did not wait before it (typesAfterWhichNothingWaits); so a home where nothing happened writes nothing at an election."
	^ log holdsEntryOf: configuration home after: appliedIndex except: self class typesAfterWhichNothingWaits
]

{ #category : #'elapsed time' }
TesseraHome class >> typesAfterWhichNothingWaits [
	"The log types of the entries that leave nothing waiting at a home where nothing waited before them: a term's block and a further range, a tick, an observation of any kind, a failed query's NoOp, and the home's creation."
	^ #(#allocationBlock #rangeReservation #tick #strictObservation #publicationObservation #noOp #placementControl)
]

{ #category : #'elapsed time' }
TesseraHome >> probe: aBoolean [
	"A gate run's probe of the ledger alone: schedule ticks as if something waited (aBoolean true), or no longer. A leader begins waiting at once, after its readiness entry where its term has none yet; a follower waits for its election (led)."
	waitProbe := aBoolean.
	(aBoolean and: [ quarantined isNil ]) ifTrue: [
		self worldReady ifTrue: [ waiting ifFalse: [ self beginWaiting ] ] ]
]

{ #category : #checkpoints }
TesseraHome >> canonicalKeysOf: aDictionary [
	"aDictionary's keys in the order of their canonical encodings' bytes, so that every replica lists them alike."
	^ (aDictionary keys asArray collect: [ :each | { TesseraTce encode: each. each } ])
		sorted: [ :a :b | (TesseraRecords isBytes: b first before: a first) not ]
]

{ #category : #checkpoints }
TesseraHome >> checkpointContent [
	"The home's applied state as of the index it applied through, as a full checkpoint's content (§5.1, Appendix A 'Checkpoints'; TM4's slices 4b to 4d, 4f5, TM5's slice 5b2, TM6's slices 6a, 6d, 6h and 6n): CKC [71, homeId, cutIndex, cutTerm, revision, blocks, rootOid, nextSerial, nextEffect, versions, completions, sessions, outbox, ledger, qualified, captured, retired, includedRevision, closed, sessionKeys, markers, records, recordStats, furtherRanges, publications, rangeClosures, coverage, retiredRanges] — the blocks committed; nextSerial and nextEffect the first serial and the first effect ID that no committed block has taken (at least the configuration's first effect ID), from which a restored replica's cursors start: a replica allocates only from a block of its own term, taken above every earlier one (§1.1.1, nextBlockAbove:), so they bound what any leader before the cut gave out, and they are a function of the applied prefix, where a voter's own cursors are not — the leader's take its block's start and its refused turns' burns, the followers' do not (until TM6's slice 6n the content carried those, and once every voter had led a term with no transition after its block no two copies of a cut agreed and none qualified: L2525) —; every object's version as the canonical OBJ bytes applied, in the order of their OIDs; each completion as [keyDigest, bindingDigest, the outcome's bytes, revision, receipt]; each session as [sessionId, caller]; each outbox item as [effectId, state, OBX bytes, attempt] (the attempt since TM6's slice 6h); the ledger as [creditedTime, lastTick, delays], each delay [cut, [capturedRevision, baseline]]; the qualifying checkpoint known, [cut, C, holders] or nil; each checkpoint captured and not yet included as [cut, revision]; each retired key as [keyDigest, disposition]; the revision the qualifying checkpoints have included; each session closed alone at the home as [sessionId, the revision of its first closure, the baseline of its inclusion or nil]; each session's completed keys as [sessionId, keyDigests]; each SessionRetired marker as [sessionId, revision]; each record of a disposition, oldest first, as [revision, index, sessionId, disposition, baseline or nil] for a session compacted alone, or [revision, index, runs, admitted, baseline or nil] for a retired range's run, its runs [[low, high], ...] and admitted its sessions with admissions, ascending (TM6's slice 6d); [dropped by the bound, the shortest time a record was kept or nil, records never kept]; each further range as [kind (1 OIDs, 2 effect IDs), number, low, high], in the order the RSVs added them; each object's publication as [oid, the home revision that published it], in the order of the OIDs (TesseraHomeTable publications); each range closure as [runs, revision, baseline or nil], its runs [[low, high], ...], in the order the RSCs added them; the certified coverage as runs; and the retired ranges as runs, the horizon the first where it starts at 1001 (TM6's slice 6d). Every list in canonical order, so that replicas that applied the same prefix capture the same bytes. The port's own record: edition 18 encodes no checkpoint."
	| oids |
	oids := versionBytes keys asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ].
	^ {
		71.
		configuration home.
		appliedIndex.
		appliedTerm.
		revision.
		(blocks collect: [ :each | each asArray ]) asArray.
		root ifNotNil: [ :object | table oidOf: object ].
		(blocks inject: 0 into: [ :high :each | high max: (each at: 3) ]) + 1.
		(blocks inject: 0 into: [ :high :each | high max: (each at: 5) ]) + 1 max: configuration lowEffect.
		(oids collect: [ :each | versionBytes at: each ]) asArray.
		((self canonicalKeysOf: completions) collect: [ :pair | | completion |
			completion := completions at: pair last.
			{ pair last. completion bindingDigest. completion outcome. completion revision. completion receipt } ]) asArray.
		((self canonicalKeysOf: sessions) collect: [ :pair | { pair last. sessions at: pair last } ]) asArray.
		((self canonicalKeysOf: outbox) collect: [ :pair | | item |
			item := outbox at: pair last.
			{ pair last. item first asString utf8Encoded. item last. item at: 2 } ]) asArray.
		{ creditedTime. lastTick. ((self canonicalKeysOf: delays) collect: [ :pair | { pair last. delays at: pair last } ]) asArray }.
		qualified.
		((self canonicalKeysOf: captured) collect: [ :pair | { pair last. captured at: pair last } ]) asArray.
		((self canonicalKeysOf: retired) collect: [ :pair | { pair last. retired at: pair last } ]) asArray.
		includedRevision.
		((self canonicalKeysOf: closed) collect: [ :pair | { pair last. (closed at: pair last) first. (closed at: pair last) last } ]) asArray.
		((self canonicalKeysOf: sessionKeys) collect: [ :pair | { pair last. ((sessionKeys at: pair last) asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ]) } ]) asArray.
		((self canonicalKeysOf: markers) collect: [ :pair | { pair last. markers at: pair last } ]) asArray.
		records asArray.
		recordStats.
		(furtherRanges collect: [ :each | { #(#oids #effectIds) indexOf: each first. each at: 2. each at: 3. each at: 4 } ]) asArray.
		table publications.
		(rangeClosures collect: [ :each | { (each at: 1) tce. each at: 2. each at: 3 } ]) asArray.
		coverage tce.
		retiredRanges tce } , self checkpointEnd
]

{ #category : #checkpoints }
TesseraHome >> checkpointEnd [
	"What ends a checkpoint's content where there is anything to say: what a restoration left in my control state (TesseraRecovery tce), nil in the first lineage where more follows; and my timeline, unless it is the first one. A fork keeps its parent's home ID (§1.1.2, §5.2), so that its checkpoint would pass for one of the parent otherwise (§6.4.4, finding 52)."
	| left |
	left := recovery ifNotNil: [ :its | its tce ].
	configuration timeline = 1 ifFalse: [ ^ { left. configuration timeline } ].
	^ left isNil ifTrue: [ #() ] ifFalse: [ { left } ]
]

{ #category : #checkpoints }
TesseraHome class >> timelineOfCheckpoint: aContent [
	"The timeline of the home whose checkpoint's content that is (checkpointEnd)."
	^ aContent size >= 30 ifTrue: [ aContent at: 30 ] ifFalse: [ 1 ]
]

{ #category : #checkpoints }
TesseraHome class >> lineageOfCheckpoint: aContent [
	"The recovery lineage in which the home served that made the checkpoint with that content."
	^ (aContent size >= 29 and: [ (aContent at: 29) notNil ]) ifTrue: [ (aContent at: 29) first ] ifFalse: [ 1 ]
]

{ #category : #checkpoints }
TesseraHome >> restoreFrom: aContent [
	"Install a checkpoint's content (CKC, checkpointContent) into this replica, which has applied nothing yet, in one transaction: from then on it holds the home's state as of the cut and applies only the committed entries after it (§5.1: 'Recovery loads a verified checkpoint and replays only committed suffixes'). Answers the cut's index. What is kept of the decoded content that may cross actors (the last tick, the qualifying checkpoint) is made read-only at every level, and so are the delays, the closures, the records (restoredRecord:) and the further ranges. The objects' publications are the content's (position 25); a content written before it had them dates every object to the cut's revision, the latest it can have been published at. The range closures and the certified coverage are the content's (positions 26 and 27; TM6's slice 6a), and so are the retired ranges (position 28; TM6's slice 6d); a content written before them has none. An outbox item's attempt is its row's fourth element (TM6's slice 6h), 0 in a row written before it."
	revision = 0 ifFalse: [ ^ TesseraLogFault new signal: 'a checkpoint is restored only into a replica that applied nothing' ].
	(self class timelineOfCheckpoint: aContent) = configuration timeline ifFalse: [ ^ TesseraLogFault new signal: 'a checkpoint of another timeline' ].
	(aContent first = 71 and: [ (aContent at: 2) = configuration home ]) ifFalse: [ ^ TesseraEncodingError new signal: 'not a checkpoint of this home' ].
	Transaction atomic: [
		appliedIndex := aContent at: 3.
		appliedTerm := aContent at: 4.
		revision := aContent at: 5.
		blocks := ((aContent at: 6) collect: [ :each | each asArray ]) asOrderedCollection.
		self install: (aContent at: 10) nextSerial: (aContent at: 8).
		table restorePublications: (aContent size >= 25
			ifTrue: [ aContent at: 25 ]
			ifFalse: [ versionBytes keys asArray collect: [ :each | { each. revision } ] ]).
		root := (aContent at: 7) ifNotNil: [ :oid | table objectAt: oid ].
		nextEffect := aContent at: 9.
		(aContent at: 11) do: [ :each |
			completions at: each first put: (TesseraCompletion binding: (each at: 2) outcome: (TesseraHomeEntries bytesOf: (each at: 3)) revision: (each at: 4) receipt: (each at: 5)) ].
		(aContent at: 12) do: [ :each | sessions at: each first put: each last ].
		(aContent at: 13) do: [ :each |
			outbox at: each first put: { (each at: 2) utf8Decoded asSymbol. each size >= 4 ifTrue: [ each at: 4 ] ifFalse: [ 0 ]. each at: 3 } ].
		creditedTime := (aContent at: 14) first.
		lastTick := ((aContent at: 14) at: 2) ifNotNil: [ :tick | tick asReadOnlyCopy ].
		((aContent at: 14) at: 3) do: [ :each | delays at: each first put: each last asReadOnlyCopy ].
		qualified := (aContent size >= 15 ifTrue: [ aContent at: 15 ] ifFalse: [ nil ])
			ifNotNil: [ :known | { known first. known at: 2. (known at: 3) asReadOnlyCopy } asReadOnlyCopy ].
		aContent size >= 18 ifTrue: [
			(aContent at: 16) do: [ :each | captured at: each first put: each last ].
			(aContent at: 17) do: [ :each | retired at: each first put: each last ].
			includedRevision := aContent at: 18 ].
		aContent size >= 23 ifTrue: [
			(aContent at: 19) do: [ :each | closed at: each first put: { each at: 2. each at: 3 } asReadOnlyCopy ].
			(aContent at: 20) do: [ :each | sessionKeys at: each first put: (Set withAll: each last) ].
			(aContent at: 21) do: [ :each | markers at: each first put: each last ].
			(aContent at: 22) do: [ :each | records addLast: (self restoredRecord: each) ].
			recordStats := (aContent at: 23) asArray asReadOnlyCopy ].
		aContent size >= 24 ifTrue: [
			(aContent at: 24) do: [ :each |
				furtherRanges add: { #(#oids #effectIds) at: each first. each at: 2. each at: 3. each at: 4 } asReadOnlyCopy ] ].
		aContent size >= 27 ifTrue: [
			(aContent at: 26) do: [ :each | rangeClosures add: { TesseraIdRuns fromRuns: each first. each at: 2. each at: 3 } asReadOnlyCopy ].
			coverage := TesseraIdRuns fromRuns: (aContent at: 27) ].
		aContent size >= 28 ifTrue: [ retiredRanges := TesseraIdRuns fromRuns: (aContent at: 28) ].
		(aContent size >= 29 and: [ (aContent at: 29) notNil ]) ifTrue: [ recovery := TesseraRecovery fromTce: (aContent at: 29) ] ].
	^ appliedIndex
]

{ #category : #checkpoints }
TesseraHome >> recoverFrom: someBytes [
	"Recovery from a checkpoint (§5.1): install the content its canonical bytes hold (restoreFrom:), then apply the committed entries after its cut, and only those. Answers the revision reached."
	self restoreFrom: (TesseraTce decode: someBytes).
	self applyThrough: log committedIndex.
	^ revision
]

{ #category : #checkpoints }
TesseraHome >> checkpointBytes [
	"The canonical bytes of the home's checkpoint content as of the index it applied through (checkpointContent): what a voter stores, verifies and reports."
	^ TesseraTce encode: self checkpointContent
]

{ #category : #checkpoints }
TesseraHome >> applyCheckpointControl: anEntry [
	"CPT: capture the home's state as of the entry before this one — the same on every replica — for the voter's store, which keeps it once this entry's transaction is over (keepCopy: a store is not written from inside one), and note the revision it captured, so that an INC for its cut knows which completions it included (§1.5)."
	pendingCopy := { self checkpointBytes. appliedIndex } asReadOnlyCopy.
	captured at: appliedIndex put: revision.
	revision := revision + 1
]

{ #category : #checkpoints }
TesseraHome >> applyInclusion: anEntry at: aPosition [
	"INC: the checkpoint of its cut qualifies, a verified copy on the voters it names (§1.5 'Which manifests qualify'); it carries a tick, credited (credit:term:), which is the anchor of the verified inclusion of every completion that checkpoint included and no earlier one did: their retirement delay starts here, its baseline the credited time now (§1.5 'Anchors'), keyed by the cut, with the revision that checkpoint captured. It is the anchor too of every closure of a session that checkpoint captured and no earlier one included, a range closure's as one session's (TM6's slice 6a): the closure's baseline is the credited time now, from which T_retire runs before its sessions may be compacted (§1.5 condition 4). One for a cut no later than the one known changes the ledger alone. What is kept is read-only at every level (asReadOnlyCopy is shallow), so that it crosses actors."
	| cut |
	cut := anEntry at: 3.
	self credit: (anEntry at: 7) term: (aPosition at: 2).
	(qualified isNil or: [ cut > qualified first ]) ifTrue: [
		qualified := { cut. anEntry at: 4. (anEntry at: 5) asReadOnlyCopy } asReadOnlyCopy.
		(captured at: cut ifAbsent: [ nil ]) ifNotNil: [ :capturedRevision |
			(capturedRevision > includedRevision and: [ completions anySatisfy: [ :each | each revision > includedRevision and: [ each revision <= capturedRevision ] ] ])
				ifTrue: [ delays at: cut put: { capturedRevision. creditedTime } asReadOnlyCopy ].
			(closed keys select: [ :each | (closed at: each) last isNil and: [ (closed at: each) first <= capturedRevision ] ]) do: [ :each |
				closed at: each put: { (closed at: each) first. creditedTime } asReadOnlyCopy ].
			rangeClosures doWithIndex: [ :each :i |
				((each at: 3) isNil and: [ (each at: 2) <= capturedRevision ]) ifTrue: [
					rangeClosures at: i put: { each at: 1. each at: 2. creditedTime } asReadOnlyCopy ] ].
			includedRevision := includedRevision max: capturedRevision ].
		(captured keys select: [ :each | each <= cut ]) do: [ :each | captured removeKey: each ] ].
	revision := revision + 1
]

{ #category : #checkpoints }
TesseraHome >> checkpoint [
	"A leader commits a checkpoint (CPT), which every replica captures and its voter's store keeps; answers the cut of the copy this replica's store holds then, or nil where it does not lead. A checkpoint the voter's store has no room for in the reclamation reserve (§2.4) is not committed now, and the copy held is answered: the next wake asks again."
	self worldReady ifFalse: [ ^ nil ].
	[ self commit: (TesseraTce encode: (TesseraHomeEntries checkpointHome: configuration home)) type: #checkpointControl ]
		on: TesseraLogExhausted
		do: [ :e | e return: nil ].
	^ storedCut
]

{ #category : #'elapsed time' }
TesseraHome >> credit: aReading term: aTerm [
	"A tick's reading (a TCK's, or the one an INC carries): one that follows a tick of the same term adds the difference of their readings divided by the timer's rate bound, rounded down, so that the credited time stays a lower bound on the real time that passed (L796); the first tick of a term adds nothing, and nothing is added for the time between terms. Then it is the last tick. The broken variant #creditsAcrossLeaders adds the difference across terms too, two leaders' readings compared (TesseraHomeConfiguration ledgerVariant; §7.3 L2529)."
	(lastTick notNil and: [ lastTick first = aTerm or: [ configuration ledgerVariant = #creditsAcrossLeaders ] ]) ifTrue: [
		creditedTime := creditedTime + ((aReading - lastTick last max: 0) / configuration rateBound) floor ].
	lastTick := { aTerm. aReading } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraHome >> inclusion [
	"The qualifying checkpoint this replica knows of, { cut. C. holders }, from the last INC it applied (or restored), or nil."
	^ qualified
]

{ #category : #checkpoints }
TesseraHome >> keepCopy [
	"Have the voter's store keep the checkpoint the CPT just applied captured; a leader then asks, until the copies qualify, which voters hold it (qualify:). A store that refuses it (withheld, the quota) keeps none, and the cut does not qualify through this voter."
	| copy manifest |
	copy := pendingCopy.
	pendingCopy := nil.
	manifest := log storeCheckpoint: copy first home: configuration home cut: copy last.
	(manifest isKindOf: Array) ifFalse: [ ^ self ].
	storedCut := copy last.
	leaderTerm notNil ifTrue: [ log wakeAfter: self qualifyMicros token: { #qualify. copy last } asReadOnlyCopy ]
]

{ #category : #checkpoints }
TesseraHome >> qualify: aCut [
	"Where this replica leads and the cut is not known to qualify: when verified copies of it with one checksum are on as many voters as Appendix A asks (TesseraProfile checkpointCopies), commit the inclusion record (INC), which the voter takes its tick for as it appends it, and keep its position, as a tick's is kept (TesseraAttemptQueue noteAhead:after:; nextRevision); ask again later in any case, until the record is applied (a record lost with a leader is proposed again). A cut older than the copy this replica's store now holds is asked after no more: a store keeps its latest copy alone, so the later cut is the one that can qualify. What goes to the port is read-only at every level, so that it crosses to the log's actor. The broken variant #includesBeforeVerifying records the inclusion on one copy, before it holds the verifications that make the manifest qualify, which §7.3 'A delayed anchor' must catch (L2537; TesseraHomeConfiguration ledgerVariant)."
	| copies needed best |
	(qualified notNil and: [ qualified first >= aCut ]) ifTrue: [ ^ self ].
	aCut < storedCut ifTrue: [ ^ self ].
	(leaderTerm notNil and: [ (log leaderTermFor: leaderTerm) = leaderTerm ]) ifFalse: [ ^ self ].
	copies := log holders select: [ :each | each last notNil and: [ (each last at: 1) = configuration home and: [ (each last at: 2) = aCut ] ] ].
	needed := configuration ledgerVariant = #includesBeforeVerifying
		ifTrue: [ 1 ]
		ifFalse: [ TesseraProfile checkpointCopies ].
	best := (copies collect: [ :each | each last at: 3 ]) detect: [ :sum | (copies count: [ :each | (each last at: 3) = sum ]) >= needed ] ifNone: [ nil ].
	best ifNotNil: [ | holders |
		holders := ((copies select: [ :each | (each last at: 3) = best ]) collect: [ :each | each first ]) asArray asReadOnlyCopy.
		self noteAhead: [ log proposeInclusion: { configuration home. aCut. best. holders } asReadOnlyCopy ] ].
	log wakeAfter: self qualifyMicros token: { #qualify. aCut } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraHome >> qualifyMicros [
	"How long a leader waits before it asks again whether the copies of a cut qualify: a sixteenth of the tick interval."
	^ configuration tickInterval // 16 max: 1
]

{ #category : #checkpoints }
TesseraHome >> restoreIfFresh [
	"A replica that has applied nothing starts from the checkpoint of its home that its voter's store holds, verified, if any (§5.1: 'Recovery loads a verified checkpoint and replays only committed suffixes'); asked once. Answers whether it did."
	| bytes content |
	(restoreChecked or: [ revision > 0 or: [ appliedIndex > 0 ] ]) ifTrue: [ ^ false ].
	restoreChecked := true.
	bytes := log storedCheckpointOf: configuration home.
	bytes ifNil: [ ^ false ].
	content := [ TesseraTce decode: bytes ] on: Error do: [ :e | e return: nil ].
	(content notNil and: [ content first = 71 and: [ (content at: 2) = configuration home ] ]) ifFalse: [ ^ false ].
	self restoreFrom: content.
	storedCut := content at: 3.
	^ true
]

{ #category : #world }
TesseraHome >> worldCheckpoint [
	"The world's request that this replica, where it leads, commit a checkpoint (checkpoint), then the baton given back; a crash point ends the turn."
	[ [ self checkpoint ] on: TesseraLeadershipLost do: [ :e |
			leaderTerm := nil.
			e return: nil ].
		log yield ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #initialization }
TesseraHome >> resetState [
	"The applied state of a replica that has applied nothing: no objects, blocks, further ranges, completions, sessions or outbox items, an empty ledger, no checkpoint known or captured, no key retired, no session closed or retired, no range closed, no certified coverage and no retired range, no record of a disposition, no term led, no slot entry counted — the last taken for an observation of publication until an entry that takes the slot is applied, since a copy knows nothing of the entry before its cut (TM5's slice 5e1). The configuration, the port, the attempt queue with what waits in it, the ledger's schedule epoch and a gate run's probe are not applied state, and stay (resetFromCopy); nor is what the machine trusts, the floor and the authority's credentials: a floor never goes back (§6.5.3), and nobody would tell me of it again (trustIs:; TM7's slice 7g)."
	table := TesseraHomeTable home: configuration home.
	codec := TesseraObjectCodec on: table classes: (configuration classNames collect: [ :each | Smalltalk at: each ]) timeline: configuration timeline.
	revision := 0.
	completions := Dictionary new.
	sessions := Dictionary new.
	versionBytes := Dictionary new.
	root := nil.
	suite := configuration suite.
	verified := Set new.
	nextEffect := configuration lowEffect.
	effectLimit := configuration lowEffect - 1.
	evaluating := false.
	outbox := Dictionary new.
	blocks := OrderedCollection new.
	furtherRanges := OrderedCollection new.
	appliedTerm := 0.
	leaderTerm := nil.
	appliedIndex := 0.
	quarantined := nil.
	creditedTime := 0.
	lastTick := nil.
	delays := Dictionary new.
	waiting := false.
	tickOffset := 0.
	pendingCopy := nil.
	storedCut := 0.
	qualified := nil.
	captured := Dictionary new.
	retired := Dictionary new.
	includedRevision := 0.
	checkpointWaiting := false.
	closed := Dictionary new.
	rangeClosures := OrderedCollection new.
	coverage := TesseraIdRuns empty.
	retiredRanges := TesseraIdRuns empty.
	sessionKeys := Dictionary new.
	markers := Dictionary new.
	records := OrderedCollection new.
	recordStats := #(0 nil 0).
	slotEntries := 0.
	lastWasPublication := true.
	recovery := nil
]

{ #category : #checkpoints }
TesseraHome >> beginAfterBase [
	"Begin after what the log no longer holds, where my home was created later than that: its voter's store holds no copy of it, and none is missing (the log's startOf:). Without this a home added to a group that has compacted its log could never open. Answers whether it did."
	| start |
	(revision = 0 and: [ blocks isEmpty ]) ifFalse: [ ^ false ].
	start := log startOf: configuration home.
	(start notNil and: [ start > appliedIndex ]) ifFalse: [ ^ false ].
	appliedIndex := start.
	^ true
]

{ #category : #checkpoints }
TesseraHome >> resetFromCopy [
	"Start again from the checkpoint of its home that the voter's store holds, verified, when its cut lies past what this replica applied: the log dropped the entries in between (a compacted prefix, or a leader's checkpoint installed in their place; TM4's slice 4b2). The applied state is set aside (resetState) and the copy's installed (restoreFrom:), so that the replica applies only what follows its cut (§5.1). Answers whether it did."
	| bytes content |
	bytes := log storedCheckpointOf: configuration home.
	bytes ifNil: [ ^ self beginAfterBase ].
	content := [ TesseraTce decode: bytes ] on: Error do: [ :e | e return: nil ].
	(content notNil and: [ content first = 71 and: [ (content at: 2) = configuration home and: [ (content at: 3) > appliedIndex ] ] ]) ifFalse: [ ^ false ].
	self resetState.
	self restoreFrom: content.
	storedCut := content at: 3.
	^ true
]

{ #category : #retirement }
TesseraHome >> applyRetirement: anEntry [
	"RET [74, homeId, cuts, keys] (§1.5 condition 4): each key it names loses its completion — its receipt and result are discarded — and keeps its evidence, the disposition (1 WasCommitted, 2 WasRejected), from which a delivery of the key is answered RetiredRequest and the key never runs as new; the retirement delays of the cuts it names end."
	(anEntry at: 4) do: [ :pair |
		completions removeKey: pair first ifAbsent: [ nil ].
		retired at: pair first put: pair last ].
	(anEntry at: 3) do: [ :cut | delays removeKey: cut ifAbsent: [ nil ] ].
	revision := revision + 1
]

{ #category : #retirement }
TesseraHome >> records: aKeyDigest [
	"Whether the applied state records the key: a completion, or a retired key's evidence (§1.5: a retired key is never executed as new)."
	^ (completions includesKey: aKeyDigest) or: [ retired includesKey: aKeyDigest ]
]

{ #category : #retirement }
TesseraHome >> retireDue [
	"Where this replica leads, commit the retirement of the completions whose delay has passed (§1.5): T_retire credited since the baseline of the delay of a qualifying checkpoint that included them (conditions 1 to 3), in entries of at most TesseraProfile retirementBatch keys, each key with its disposition, 1 WasCommitted or 2 WasRejected (condition 4); the last entry ends the delays that passed. Each entry takes the slot of serialized admission, so an observation of publication that is due comes first (observeIfDue; §2.3). A completion that was found late keeps its result until a person has decided about it (awaitsDecision:). An entry the voter's store has no room for in the reclamation reserve (§2.4) stops the round; what is left waits for the next wake, and no evidence is dropped. Answers how many keys it retired."
	| due limit candidates var count |
	(self passedDelays isEmpty or: [ self worldReady not ]) ifTrue: [ ^ 0 ].
	due := self passedDelays.
	due isEmpty ifTrue: [ ^ 0 ].
	limit := (due collect: [ :cut | (delays at: cut) first ]) inject: 0 into: [ :most :each | most max: each ].
	candidates := ((self canonicalKeysOf: completions) collect: [ :pair | pair last ]) select: [ :digest | (completions at: digest) revision <= limit and: [ (self awaitsDecision: digest) not ] ].
	count := 0.
	[ [ | batch last |
		batch := candidates copyFrom: count + 1 to: (count + TesseraProfile retirementBatch min: candidates size).
		last := count + batch size >= candidates size.
		self observeIfDue.
		self commit: (TesseraTce encode: (TesseraHomeEntries
				retirementHome: configuration home
				cuts: (last ifTrue: [ due ] ifFalse: [ #() ])
				keys: (batch collect: [ :digest | { digest. (completions at: digest) isCommitted ifTrue: [ 1 ] ifFalse: [ 2 ] } ]) asArray))
			type: #retirement.
		count := count + batch size.
		last ] whileFalse ]
		on: TesseraLogExhausted
		do: [ :e | e return: nil ].
	^ count
]

{ #category : #retirement }
TesseraHome >> scheduleCheckpoint [
	"A leader that committed a completion asks, unless it has asked already, to be woken in half the inclusion lag bound, and cuts a checkpoint then (checkpointWake), so that no completion waits longer than the bound for its verified inclusion while the group has what inclusion needs (§1.5 'What inclusion needs')."
	checkpointWaiting ifTrue: [ ^ self ].
	checkpointWaiting := true.
	log wakeAfter: configuration inclusionLag // 2 token: { #checkpoint } asReadOnlyCopy
]

{ #category : #retirement }
TesseraHome >> checkpointWake [
	"The wake scheduleCheckpoint asked for: where this replica still leads and a completion or a closure is not yet included in a qualifying checkpoint (awaitsInclusion), cut a checkpoint (checkpoint), whose copies then qualify as 4b has them qualify, and ask again in half the inclusion lag bound, so that a checkpoint that could not qualify (checkpoint storage withheld, a voter away) is followed by another once the group has what inclusion needs (§1.5)."
	checkpointWaiting := false.
	self awaitsInclusion ifFalse: [ ^ self ].
	[ self worldReady ifFalse: [ ^ self ].
		self checkpoint.
		self scheduleCheckpoint ]
		on: TesseraLeadershipLost
		do: [ :e |
			leaderTerm := nil.
			e return: nil ]
]

{ #category : #sessions }
TesseraHome >> applySessionClose: anEntry [
	"SCL [75, homeId, sessionId, kind, evidence] (§1.5 'Closing a session'): the session is closed at the home against new admission from this revision on, { revision. baseline }, the baseline set once a qualifying checkpoint includes the closure (applyInclusion:at:). A session closed already — alone, or by a range closure — keeps its first closure, from which its delay runs (§1.5 L866), a retired one its marker or retired range (isClosedOrRetired:; TM6's slice 6d), and a later closure changes nothing but the revision. A close on a statement records no session record: the home has recorded no outcome under the session."
	| session |
	session := anEntry at: 3.
	revision := revision + 1.
	(self isClosedOrRetired: session) ifFalse: [ closed at: session put: { revision. nil } asReadOnlyCopy ].
	^ revision
]

{ #category : #admission }
TesseraHome >> verifiedStatement: someBytes type: aType [
	"The statement of type aType (R9.3: 1 a session's issuance, 2 a session closed at the authority) that someBytes hold, if it verifies under the floor and the credential that it names, one of the authority's that this machine has met (§6.5.5); nil otherwise. A statement under a credential that it has not met, or that the floor refuses, is stated anew by the authority for whoever asks ('Re-attestation'). A certification of closed sessions comes again and again, with each answer about the runs above a pin and from whoever presents it: its signature is verified once under a floor and the authority's credentials, and its digest remembered (verified, at most verifiedBound of them, which are forgotten together; TM7's slice 7i)."
	| statement signer mark |
	someBytes ifNil: [ ^ nil ].
	statement := [ TesseraStatement fromSigned: someBytes ] on: TesseraTrustRefused, TesseraEncodingError do: [ :e | e return: nil ].
	(statement notNil and: [ statement statementType = aType ]) ifFalse: [ ^ nil ].
	mark := aType = 1 ifTrue: [ nil ] ifFalse: [ TesseraSha384 digestOf: someBytes ].
	(verified includes: mark) ifTrue: [ ^ statement ].
	signer := signers detect: [ :each | each identity = statement signerIdentity ] ifNone: [ ^ nil ].
	[ statement verifiedWith: suite signer: signer floor: floor roleKind: 2 ] on: TesseraTrustRefused, TesseraEncodingError do: [ :e | ^ nil ].
	mark isNil ifTrue: [ ^ statement ].
	verified size >= self class verifiedBound ifTrue: [ verified := Set new ].
	verified add: mark.
	^ statement
]

{ #category : #bounds }
TesseraHome class >> verifiedBound [
	"The port's own: how many certifications of closed sessions a replica remembers to have verified, 48 bytes each: 64 answers of TesseraProfile certifiedRunsPerAnswer runs."
	^ 4096
]

{ #category : #sessions }
TesseraHome >> closeEvidenceOf: aClose [
	"The evidence for a request to close a session at the home (§1.5 'Evidence for closing a session at a home'): { 2. H of the certification's bytes. low. high } on the identity authority's certification that sessions are closed at the authority, which serves whoever presents it — a statement of type 3 naming a range [low, high] that holds the session, or one of type 2 naming the session, the range [session, session] (§1.5: a certification of one session is a range of one; TM6's slice 6a), each verifying under the floor —; { 1. the requester } at a caller's request, where the home's session record or a verified statement of the session's issuance names the requester. Otherwise the response that refuses it: unauthorized where the record or the statement names another caller (§1.4, 'The session's caller, and no other'), NotAdmitted(SessionUnverified) where there is neither, as for an attempt under the session; never on the caller's word."
	| session certification range issuance |
	session := aClose session.
	certification := self verifiedStatement: aClose statement type: 2.
	(certification notNil and: [ certification body first = session ]) ifTrue: [ ^ { 2. TesseraSha384 digestOf: aClose statement. session. session } ].
	range := self verifiedStatement: aClose statement type: 3.
	(range notNil and: [ range body size = 2 and: [ session between: range body first and: range body last ] ])
		ifTrue: [ ^ { 2. TesseraSha384 digestOf: aClose statement. range body first. range body last } ].
	aClose requester ifNil: [ ^ TesseraResponse notAdmitted: #SessionUnverified ].
	(sessions includesKey: session) ifTrue: [
		(sessions at: session) = aClose requester ifTrue: [ ^ { 1. aClose requester } ].
		^ TesseraResponse unauthorized: 'the session belongs to another caller' ].
	issuance := self verifiedIssuance: aClose statement.
	(issuance isNil or: [ issuance body first ~= session ]) ifTrue: [ ^ TesseraResponse notAdmitted: #SessionUnverified ].
	(issuance body at: 2) = aClose requester ifFalse: [ ^ TesseraResponse unauthorized: 'the statement of issuance names another caller' ].
	^ { 1. aClose requester }
]

{ #category : #sessions }
TesseraHome >> closeFor: aClose [
	"A request to close a session, served in the slot (§1.5 'Closing a session') once the leader's readiness has resolved every proposal it inherited (§2.1; a replica that leads no term redirects): what the evidence refuses is answered so and records nothing (closeEvidenceOf:). On the authority's certification the leader commits the range's closure — RSC, unless the certified coverage holds the range already (closeRangeFor:evidence:; TM6's slice 6a). At a caller's request a session closed at the home already stays as it was, its first closure answered, and a retired one its compaction (retiredClosureOf:); otherwise the leader commits SessionClose — SCL kind 1, log type sessionControl —, answers the revision of the closure, and cuts a checkpoint within half the inclusion lag bound, so that the closure's inclusion, from which its session's compaction is measured, follows (§1.5 'What inclusion needs'); the closure counts toward the leader's next request for certification, which more than the configuration's certificationCount of them since the last make at once (askForCertificationIfDue; §1.5 L882; TM6's slice 6c). Once a closure is applied, every attempt of a key under a session it closed that has not proposed ends unevaluated and its group becomes the key's group of lookups, answered ClosedSession by that group's observation (endAttemptsUnder:, endAttemptsIn:; §6.2, 'When a session closes'; TM5's slice 5e3c)."
	| session evidence |
	self ensureReady ifNil: [ ^ TesseraResponse redirect: log leaderHint ].
	session := aClose session.
	evidence := self closeEvidenceOf: aClose.
	(evidence isKindOf: TesseraResponse) ifTrue: [ ^ evidence ].
	evidence first = 2 ifTrue: [ ^ self closeRangeFor: session evidence: evidence ].
	(self isRetired: session) ifTrue: [ ^ TesseraResponse closed: session revision: (self retiredClosureOf: session) ].
	(self sessionClosureOf: session) ifNotNil: [ :closure | ^ TesseraResponse closed: session revision: closure first ].
	self
		commit: (TesseraTce encode: (TesseraHomeEntries sessionCloseHome: configuration home session: session kind: 1 evidence: (evidence at: 2)))
		type: #sessionControl.
	self scheduleCheckpoint.
	self endAttemptsUnder: session.
	certifier noteClosedOutsideCoverage.
	self askForCertificationIfDue.
	^ TesseraResponse closed: session revision: (closed at: session) first
]

{ #category : #serving }
TesseraHome >> closeSession: aClose [
	"A request to close a session (TesseraSessionClose; §1.5), received and served at once (alone:operation:): its answer is #closed with the revision of the session's closure at the home, or the refusal its evidence earns (closeFor:)."
	^ self alone: aClose operation: #closeSession:
]

{ #category : #queue }
TesseraHome >> receiveClose: aDelivery [
	"A request to close a session received by the leader (§1.5, §6.2): malformed unless it is a TesseraSessionClose naming a session by its integer ID, its requester and its statement each by its bytes or none; otherwise it joins the group of the requests to close that carry the same session and evidence (coalescingKey), whose one answer serves them all."
	| request |
	request := aDelivery first.
	((request isKindOf: TesseraSessionClose)
		and: [ request session isInteger
		and: [ (request requester isNil or: [ request requester class == ByteArray ])
		and: [ request statement isNil or: [ request statement class == ByteArray ] ] ] ])
			ifFalse: [ ^ self answer: (aDelivery at: 3) with: (TesseraResponse malformed: 'a request to close that names no session, or evidence that is not bytes') ].
	^ self place: aDelivery kind: #close key: request coalescingKey digest: nil
]

{ #category : #sessions }
TesseraHome >> applySessionCompact: anEntry at: aPosition [
	"SRT [76, homeId, sessionId, disposition] (§1.5 'Compacting a closed session'): every per-key record of the session goes — its keys' retirement evidence (no completion is left, condition 2), its session record and its closure — and a SessionRetired marker stays (markers, with this revision); the compaction records its run, the session alone, with its disposition (1 NoAdmissions, 2 HadAdmissions) in a record of its own, { revision. index. session. disposition. baseline }, whose baseline the first tick covering this index sets (applyTick:at:), kept within the disposition bound (keepRecord:). A session retired already, by its marker or in a retired range (isRetired:; TM6's slice 6d), changes nothing but the revision."
	| session |
	session := anEntry at: 3.
	revision := revision + 1.
	(self isRetired: session) ifTrue: [ ^ revision ].
	(sessionKeys at: session ifAbsent: [ #() ]) do: [ :digest | retired removeKey: digest ifAbsent: [ nil ] ].
	sessionKeys removeKey: session ifAbsent: [ nil ].
	sessions removeKey: session ifAbsent: [ nil ].
	closed removeKey: session ifAbsent: [ nil ].
	markers at: session put: revision.
	self keepRecord: { revision. aPosition first. session. anEntry at: 4. nil } asReadOnlyCopy.
	^ revision
]

{ #category : #sessions }
TesseraHome >> unitsOf: aRecord [
	"What a record of a disposition holds, in units of 8 bytes, as §1.5 counts it ('A bound'): two for each sub-run of its run, one for the baseline of its period, and one for each session with admissions that it names. A session compacted alone (SRT) is a run of one, naming itself where it had admissions; a retired range's run (SRR; TM6's slice 6d) has as many sub-runs as its runs and names its admitted sessions."
	(aRecord at: 3) isArray ifTrue: [ ^ (2 * (aRecord at: 3) size) + 1 + (aRecord at: 4) size ].
	^ 3 + ((aRecord at: 4) = 2 ifTrue: [ 1 ] ifFalse: [ 0 ])
]

{ #category : #sessions }
TesseraHome >> keepRecord: aRecord [
	"Keep a compaction's record of its disposition within the disposition bound (§1.5 'A bound'): a record that alone passes the bound is never kept, and its sessions have no disposition from its commit; otherwise, where keeping it passes the bound, the oldest records are dropped first. recordStats counts both for the report. A record waits for its anchor (applyTick:at:); the broken variant #anchorsAtTheProposal takes the credited time as the compaction is applied — the reading of the last tick before it, taken before the compaction was even proposed — for its baseline, which §7.3's late commit must catch (L2534; TesseraHomeConfiguration ledgerVariant)."
	| kept |
	(self unitsOf: aRecord) > configuration dispositionBound ifTrue: [
		recordStats := { recordStats first. recordStats at: 2. (recordStats at: 3) + 1 } asReadOnlyCopy.
		^ self ].
	kept := configuration ledgerVariant = #anchorsAtTheProposal
		ifTrue: [ ((aRecord copyFrom: 1 to: 4) , { creditedTime }) asReadOnlyCopy ]
		ifFalse: [ aRecord ].
	records addLast: kept.
	[ (records inject: 0 into: [ :sum :each | sum + (self unitsOf: each) ]) > configuration dispositionBound ] whileTrue: [
		self dropRecord: records first byBound: true ]
]

{ #category : #sessions }
TesseraHome >> dropRecord: aRecord byBound: aBoolean [
	"Drop a record of a disposition whole — never rewritten (§1.5 'Never changed') —, its session left with no disposition; recordStats { dropped by the bound. the shortest credited time a record was kept, from its anchor (0 for one dropped before it had one). records never kept }."
	| kept |
	records remove: aRecord.
	kept := aRecord last ifNil: [ 0 ] ifNotNil: [ :baseline | creditedTime - baseline ].
	recordStats := {
		recordStats first + (aBoolean ifTrue: [ 1 ] ifFalse: [ 0 ]).
		(recordStats at: 2) ifNil: [ kept ] ifNotNil: [ :least | least min: kept ].
		recordStats at: 3 } asReadOnlyCopy
]

{ #category : #sessions }
TesseraHome >> dispositionOf: aSession [
	"A retired session's disposition, read only from the record of the compaction that retired it, the one record whose run holds it (§1.5 L857): #NoAdmissions, #HadAdmissions, or nil once that record is dropped. A session compacted alone has the record naming it; a session a retired range retired has the record whose runs hold it (TM6's slice 6d), HadAdmissions where the record names it among its admitted sessions."
	records do: [ :each |
		(each at: 3) isArray
			ifTrue: [
				((each at: 3) anySatisfy: [ :run | aSession between: run first and: run last ]) ifTrue: [
					^ ((each at: 4) includes: aSession) ifTrue: [ #HadAdmissions ] ifFalse: [ #NoAdmissions ] ] ]
			ifFalse: [
				(each at: 3) = aSession ifTrue: [ ^ (each at: 4) = 2 ifTrue: [ #HadAdmissions ] ifFalse: [ #NoAdmissions ] ] ] ].
	^ nil
]

{ #category : #sessions }
TesseraHome >> isClosedOrRetired: aSession [
	"Whether the session is closed at the home — alone, or by a range closure (sessionClosureOf:; TM6's slice 6a) —, or retired there, by its marker or in a retired range (isRetired:; TM6's slice 6d): either settles every key of it that has no completion (§1.4 rules 1 and 4)."
	^ (self sessionClosureOf: aSession) notNil or: [ self isRetired: aSession ]
]

{ #category : #sessions }
TesseraHome >> compactDue [
	"Where this replica leads, compact the closed sessions whose conditions hold (§1.5 'Compacting a closed session'): T_retire credited since the baseline of the verified inclusion of the closure that first closed it (4, a session with no completions not exempt; hasPassedDelay:), every completion committed under it retired (2), no merge dependency (3: none in Phase 0a), the table complete (5: isIncompleteSession:, TM9's slice 9c). A session closed alone outside the certified coverage is compacted to its own marker, SessionHorizonCompact (SRT), with its disposition, HadAdmissions where a key of it completed at the home, NoAdmissions otherwise, in canonical order. Within the coverage the sessions are compacted by runs (TM6's slice 6d): each maximal run of IDs whose conditions hold, or that are retired already, that is not retired whole already, by one SessionRetiredRange (SRR; retirableRuns, admittedIn:), ascending — a run that only absorbs markers among them (§7.3 L2547: no marker may remain once the range that absorbs it is eligible). A session still open, inside its delay, with a completion not retired, or not covered pins: no range holds it (§1.5 'Pinned sessions'). Each entry takes the slot of serialized admission, so an observation of publication that is due comes first (observeIfDue; §2.3). An entry the voter's store has no room for in the reclamation reserve (§2.4) stops the round, and the rest waits for the next wake. Then, where it committed any, its voter ticks (proposeTick), so that the records' anchor — the first tick whose committed position covers the compaction — follows at once. Answers how many entries it committed."
	| found alone runs var count |
	(self compactableNow isNil or: [ self worldReady not ]) ifTrue: [ ^ 0 ].
	found := self compactableNow.
	found isNil ifTrue: [ ^ 0 ].
	alone := found first.
	runs := found last.
	count := 0.
	[ alone do: [ :each |
		self observeIfDue.
		self
			commit: (TesseraTce encode: (TesseraHomeEntries
				sessionCompactHome: configuration home
				session: each
				disposition: ((sessionKeys at: each ifAbsent: [ #() ]) isEmpty ifTrue: [ 1 ] ifFalse: [ 2 ])))
			type: #sessionControl.
		count := count + 1 ].
	runs do: [ :each |
		self observeIfDue.
		self
			commit: (TesseraTce encode: (TesseraHomeEntries
				retiredRangeHome: configuration home
				low: each first
				high: each last
				admitted: (self admittedIn: each)))
			type: #sessionControl.
		count := count + 1 ] ]
		on: TesseraLogExhausted
		do: [ :e | e return: nil ].
	count > 0 ifTrue: [ self proposeTick ].
	^ count
]

{ #category : #'elapsed time' }
TesseraHome >> compactableNow [
	"{ the sessions to compact alone. the runs } whose conditions hold at the applied state, or nil where there are none (compactDue)."
	| alone runs |
	alone := ((self canonicalKeysOf: closed) collect: [ :pair | pair last ]) asArray select: [ :each |
		(coverage includes: each) not and: [ (self isIncompleteSession: each) not and: [ (self hasPassedDelay: (closed at: each)) and: [ (self hasLiveCompletion: each) not ] ] ] ].
	runs := self retirableRuns.
	^ (alone isEmpty and: [ runs isEmpty ]) ifTrue: [ nil ] ifFalse: [ { alone. runs } ]
]

{ #category : #'elapsed time' }
TesseraHome >> passedDelays [
	"The cuts of the checkpoints whose delay has passed at the applied state (retireDue)."
	^ (delays keys select: [ :cut | creditedTime >= (((delays at: cut) at: 2) + configuration retireAfter) ]) asArray
]

{ #category : #turn }
TesseraHome >> isReadyStill [
	"Whether I lead in the term that I was made ready in, with everything applied that I proposed: what I know now is the state (ensureReady). A turn that begins with work of an earlier one asks it first."
	^ leaderTerm notNil and: [ self isReadyHere and: [ (log leaderTermFor: leaderTerm) = leaderTerm ] ]
]

{ #category : #turn }
TesseraHome >> isReadyHere [
	"Whether the last readiness came to its end, and no turn ended by itself since with something of mine in the log that I have not applied or noted. The ledger's schedule, the certifier and the dispatcher begin their term after the block: a turn that ended between left them in an earlier one."
	^ isSettled and: [ readyIn = leaderTerm ]
]

{ #category : #turn }
TesseraHome >> noteAhead: aBlock [
	"aBlock has my voter append an entry that does not go through commit:type:, a tick or an inclusion, and answers where: the next entry names a revision that counts it (nextRevision). Where the turn ends before that is noted, I am ready no more."
	| was |
	was := isSettled.
	isSettled := false.
	queue noteAhead: aBlock value after: appliedIndex.
	isSettled := was
]

{ #category : #retirement }
TesseraHome >> awaitsInclusion [
	"Whether a transition waits for its verified inclusion in a qualifying checkpoint (§1.5 'What inclusion needs'): a completion the qualifying checkpoints have not included, or a closure — of one session, or a range's (TM6's slice 6a) — whose inclusion has no baseline yet."
	^ (completions anySatisfy: [ :each | each revision > includedRevision ])
		or: [ (closed anySatisfy: [ :each | each last isNil ]) or: [ rangeClosures anySatisfy: [ :each | each last isNil ] ] ]
]

{ #category : #accessing }
TesseraHome >> outboxBacklog [
	"The bytes of the outbox items not yet compacted, each at its full self-contained size (§1.5; §2.4 L1031, 'Outbox backlog isolation': pending items and UnresolvedDelivery records cannot be compacted until registered and reconciled): what the outbox quota holds. An item counts until its compaction removes it (applyOutboxControl:; TM6's slice 6h); with no dispatch, as in Phase 0a, the backlog only grows. It is summed when asked, a function of the applied state."
	^ outbox inject: 0 into: [ :sum :each | sum + each last size ]
]

{ #category : #evaluating }
TesseraHome >> outboxChargeOf: someEffects key: aKey binding: aBinding outcome: anOutcome [
	"What a transition's effects charge the outbox quota at admission (§2.4: each item at its full self-contained size; Appendix A, Outbox record): each item (OBX, R8) as applyTransition:at: will build it, encoded with the largest term, index and revision an item can carry (2^64 - 1, nine bytes each), which the leader does not know before the entry commits — a safe upper bound, no smaller than the item applied (§2.4: 'reserve a safe upper bound')."
	| largest receipt transition |
	largest := (2 raisedTo: 64) - 1.
	receipt := TesseraRecords receiptKey: aKey binding: aBinding revision: largest manifest: configuration manifest outcome: anOutcome effects: (someEffects collect: [ :each | { each first. each at: 2 } ]) asArray.
	transition := TesseraRecords transitionGroup: configuration group term: largest index: largest home: configuration home revision: largest.
	^ someEffects inject: 0 into: [ :sum :each |
		sum + (TesseraTce encode: (TesseraRecords outboxItemKey: aKey binding: aBinding receipt: receipt transition: transition ordinal: each first count: someEffects size effectId: (each at: 2) instruction: (each at: 3))) size ]
]

{ #category : #queue }
TesseraHome >> exhaustedResponseFor: aGroup [
	"How the members of a group are answered when the voter's store has no room left for its entry's storage class, so that nothing was appended (§2.4, 'When general compaction is blocked and the general normal budget is full', L1036 to L1040; TesseraLogExhausted): a query, a logged read, Unavailable(ResourceExhausted) (L1040, spelled as L1002 spells it; TESSERA v1.6, slice 5o); a group of lookups — a retry of a recorded key waiting with the lookups too — OutcomeUnknown, since a status lookup belongs to an identified request and §1.4 governs it: the home could not give an authoritative response to this lookup (rule 5, and L1039: Unavailable is no answer to an identified mutating request); an attempt or a close, a write, NotAdmitted(ResourceExhausted) (L1038), which rule 6 of §1.4 allows here, since the attempt was refused before anything of it was appended and no earlier attempt of its key waits in the slot. None records anything; the caller sends again under the same key, and is admitted once a checkpoint has let the store drop its log's prefix. (The checker written apart found the lookup answered Unavailable, TM4's slice 4g.)"
	aGroup kind = #query ifTrue: [ ^ TesseraResponse unavailable: #ResourceExhausted ].
	aGroup kind = #lookup ifTrue: [ ^ TesseraResponse outcomeUnknown ].
	^ TesseraResponse notAdmitted: #ResourceExhausted
]

{ #category : #evaluating }
TesseraHome >> burnCountersOf: someBytes [
	"Keep burned the IDs an evaluation took when its entry, someBytes, is not appended (§1.1.1), as a refusal inside the evaluation does (evaluateLeaving:): the leader's counters go to the entry's own next serial and next effect ID, its fields 7 and 8 (TesseraHomeEntries transitionKey:binding:outcome:versions:effects:nextSerial:nextEffect:)."
	| entry |
	entry := TesseraTce decode: someBytes.
	table advanceSerialTo: (entry at: 7).
	nextEffect := nextEffect max: (entry at: 8)
]

{ #category : #allocating }
TesseraHome >> nextBlockAbove: someBlocks [
	"The next block of the reservations above someBlocks, each { term. lowSerial. highSerial. lowEffect. highEffect } as blocks holds them: { serials. effects }, each { low. high } and empty when low > high, from the first serial and effect ID that none of them has taken (§1.1.1: 'the next unused part of the home's reservation'), within one range of the home's reservations of its kind (rangesOf:): when one is spent, the next range the home holds supplies it (TM4's slice 4f5)."
	^ {
		self next: configuration blockSerials of: #oids above: (someBlocks inject: 0 into: [ :high :each | high max: (each at: 3) ]).
		self next: configuration blockEffects of: #effectIds above: (someBlocks inject: 0 into: [ :high :each | high max: (each at: 5) ]) }
]

{ #category : #allocating }
TesseraHome >> commitBlockAbove: someBlocks [
	"Commit the next block of the reservations above someBlocks (nextBlockAbove:) in the leader's term; it may be empty, when the reservations are spent: a readiness entry all the same, after which work that allocates is refused (AllocationExhausted) and all other work goes on (§1.1.1, step 3)."
	| next |
	next := self nextBlockAbove: someBlocks.
	^ self commit: (TesseraTce encode: (TesseraHomeEntries blockHome: configuration home term: leaderTerm serials: next first effects: next last)) type: #allocationBlock
]

{ #category : #evaluating }
TesseraHome >> evaluateRequest: somePreconditions operation: aBlock in: aTurn [
	"A request's evaluation proper, the part of its turn that the work bound counts (leaveFromRequest:arguments:blocks:key:): the preconditions in order (failedPreconditionOf:in:), then, when every one holds, the operation (evaluate:in:); { #answer. its result } or { #failure. the REJ }."
	| failure |
	failure := self failedPreconditionOf: somePreconditions in: aTurn.
	failure ifNotNil: [ ^ { #failure. failure } ].
	^ self evaluate: aBlock in: aTurn
]

{ #category : #serving }
TesseraHome >> refusedClasses [
	"{ className. selectors } of each class of the home's configuration that defines what the walk over a turn's objects sends to its objects (TesseraObjectCodec overridesOf:); such a home does not open (open)."
	^ ((configuration classNames collect: [ :each | { each. TesseraObjectCodec overridesOf: (Smalltalk at: each) } ]) select: [ :each | each last notEmpty ]) asArray
]

{ #category : #evaluating }
TesseraHome >> chargeOfInstruction: anInstruction [
	"Edition 18 R5.4 row 83's extra work for an outbox instruction: its encoded bytes / 64, rounded up; for one that does not encode as an instruction, which the commit rejects or refuses (instructionStructureOf:within:), the same of what was counted until that was found, so that a turn pays for every instruction it has the home look at."
	| budget |
	budget := TesseraByteBudget of: TesseraProfile effectBytes.
	^ [ ((TesseraTce encode: (self instructionStructureOf: anInstruction within: budget) under: TesseraRecords levelsAroundInstruction) size + 63) // 64 ] on: Error do: [ :e | e return: (budget taken + 63) // 64 ]
]

{ #category : #allocating }
TesseraHome >> applyRangeReservation: anEntry [
	"RSV [79, homeId, kind (1 OIDs, 2 effect IDs), incarnation, number, low, high] (§1.1.1; TM4's slice 4f5): every replica adds the range to the home's reservations of its kind when its number is the next; an RSV of a number already held — two leaders committing the one range the authority answered both — changes nothing but the revision."
	| kind |
	kind := #(#oids #effectIds) at: (anEntry at: 3).
	(anEntry at: 5) = ((self rangesOf: kind) size + 1) ifTrue: [
		furtherRanges add: { kind. anEntry at: 5. anEntry at: 6. anEntry at: 7 } asReadOnlyCopy ].
	^ revision := revision + 1
]

{ #category : #allocating }
TesseraHome >> rangesOf: aKind [
	"The home's reservations of aKind (#oids or #effectIds), each { low. high }, in the order of their numbers: the configuration's, then every range a committed RSV added (§1.1.1; TM4's slice 4f5)."
	| first |
	first := aKind = #oids
		ifTrue: [ { configuration lowSerial. configuration highSerial } ]
		ifFalse: [ { configuration lowEffect. configuration highEffect } ].
	^ ({ first asReadOnlyCopy } , ((furtherRanges select: [ :each | each first = aKind ]) collect: [ :each | { each at: 3. each at: 4 } asReadOnlyCopy ]) asArray) asArray
]

{ #category : #allocating }
TesseraHome >> next: aCount of: aKind above: aHigh [
	"{ low. high }: at most aCount serials of aKind from the first one above aHigh that a range of the home's reservations holds, within that range; empty ({ aHigh + 1. aHigh }) when no range holds one."
	(self rangesOf: aKind) do: [ :each | | low |
		low := aHigh + 1 max: each first.
		low <= each last ifTrue: [ ^ { low. low + aCount - 1 min: each last } ] ].
	^ { aHigh + 1. aHigh }
]

{ #category : #allocating }
TesseraHome >> unusedOf: aKind above: aHigh [
	"How many serials of aKind the home's reservations hold above aHigh, the highest any block has taken."
	^ (self rangesOf: aKind) inject: 0 into: [ :sum :each | sum + (each last - (aHigh + 1 max: each first) + 1 max: 0) ]
]

{ #category : #allocating }
TesseraHome >> askForFurtherRanges [
	"As leader, outside the slot (§1.1.1: 'A home asks the authority for a further range outside the slot, and SHOULD ask before its reservation is spent, at the profile's threshold'): for each kind the home holds a reservation of, when fewer serials than four of its blocks remain unused above every block (Appendix A: 2^16 OIDs and 2^10 effect IDs, four blocks of each), ask the port for the kind's next range by its number (wantRange:), which the identity authority answers the same to every leader; the answer comes back as rangeGranted:. Asking again while an answer is on its way does no harm: the port asks the authority once."
	{ { #oids. 3. configuration blockSerials. configuration lowSerial <= configuration highSerial }.
	  { #effectIds. 5. configuration blockEffects. configuration lowEffect <= configuration highEffect } } do: [ :each | | high |
		high := blocks inject: 0 into: [ :max :block | max max: (block at: (each at: 2)) ].
		((each at: 4) and: [ (self unusedOf: each first above: high) < ((each at: 3) * TesseraProfile furtherRangeBlocks) ])
			ifTrue: [ log wantRange: { configuration home. each first. (self rangesOf: each first) size + 1. configuration incarnation } asReadOnlyCopy ] ]
]

{ #category : #allocating }
TesseraHome >> rangeGranted: aGrant [
	"The identity authority's answer to a request for a further range, as a node's loop sends it (commitRange:); nothing when the node's loop is gone (TesseraCrash), as for an answer that comes after the process stopped serving."
	^ [ self commitRange: aGrant ]
		on: TesseraCrash
		do: [ :e | e return: nil ]
]

{ #category : #world }
TesseraHome >> worldRangeGranted: aGrant [
	"The identity authority's answer to a request for a further range, as a simulated world delivers it (commitRange:), then the baton given back; a crash point, or an entry proposed by an incarnation that is gone, ends the turn."
	[ self commitRange: aGrant.
		log yield ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #allocating }
TesseraHome >> commitRange: aGrant [
	"The identity authority's answer to a request for a further range (askForFurtherRanges), { kind. number. { low. high } }: committed as RSV in the leader's term when this replica leads and the number is still its kind's next (TM4's slice 4f5); otherwise dropped — a replica that does not lead needs nothing, a range already held needs nothing, and the next leader asks for it again by its number, the authority answering the same range. Answers the RSV's position, or nil; TesseraCrash when the replica's incarnation is gone."
	| kind number |
	kind := aGrant first.
	number := aGrant at: 2.
	number = ((self rangesOf: kind) size + 1) ifFalse: [ ^ nil ].
	^ [ self ensureReady isNil
			ifTrue: [ nil ]
			ifFalse: [
				number = ((self rangesOf: kind) size + 1)
					ifTrue: [ self commit: (TesseraTce encode: (TesseraHomeEntries rangeHome: configuration home kind: kind incarnation: configuration incarnation number: number range: (aGrant at: 3))) type: #rangeReservation ]
					ifFalse: [ nil ] ] ]
		on: TesseraLeadershipLost, TesseraLogExhausted
		do: [ :e | e return: nil ]
]

{ #category : #staging }
TesseraHome >> isSuppliable: anOid [
	"Whether a closure bundle of this replica may carry anOid: an object of this home published with the immutable flag."
	^ (table isOwnOid: anOid) and: [ (versionBytes includesKey: anOid) and: [ table isImmutableOid: anOid ] ]
]

{ #category : #staging }
TesseraHome >> bundleOf: someItems members: someBytes omitted: someOids completed: aBoolean [
	"A supplier's answer with objects, at this replica's revision, of its lineage, timeline and home (answerFetch:)."
	^ TesseraBundle items: someItems members: someBytes omitted: someOids completed: aBoolean revision: revision lineage: self lineage timeline: configuration timeline home: configuration home
]

{ #category : #staging }
TesseraHome >> answerFetch: aFetch [
	"A supplier's answer to a fetch { rootOid. limit. leastRevision } (§1.2 rule 5, 'Closure bundles'; TM5's slice 5b2), a TesseraBundle made from this replica's applied committed prefix, leader or follower, at its revision. Declined where the OID is not of this home, the applied state is older than leastRevision, or the home was restored and its baseline is not declared (admitsNothing); nothing published where no object is published under it (no signed form, R9.3); a mutable root is a fact alone, [2, oid, publishedAt], no byte of it sent (§1.2 'A mutable object'); an immutable root that does not fit the limit, or a fetch of limit zero, its size alone, [3, oid, publishedAt, size] ('An object that does not fit a fetch'). Otherwise the closure bundle: the root, then what it reaches in breadth-first order (TesseraObjectVersions referencesOf:), each counted at its encoded size plus the profile's fact charge, until the closure is complete or the next object would pass the limit; every referenced OID not sent is listed as omitted — another home's object always, and from the first that does not fit on, the rest. A fetch that carries #eachSigned as a fourth element is answered for a machine that signs each member separately, one statement to a reply (rule 6, 'Evidence awaiting verification'; TM5's slice 5d1): the root alone, the rest omitted, so that a chain is fetched one reply after another. By §1.1.3 every member is deeply immutable; a reference to an object of this home that is not, which §1.1.3 rules out, is omitted too, so that no byte of a mutable object is ever sent."
	| rootOid limit eachSigned rootBytes rootVersion charge var used members items omitted waiting seen |
	rootOid := aFetch first.
	limit := aFetch at: 2.
	eachSigned := aFetch size > 3 and: [ (aFetch at: 4) = #eachSigned ].
	(self admitsNothing not and: [ (table isOwnOid: rootOid) and: [ revision >= (aFetch at: 3) ] ]) ifFalse: [
		^ TesseraBundle declinedAt: revision lineage: self lineage timeline: configuration timeline home: configuration home ].
	rootBytes := versionBytes at: rootOid ifAbsent: [
		^ TesseraBundle nothingPublishedAt: revision lineage: self lineage timeline: configuration timeline home: configuration home ].
	rootVersion := TesseraTce decode: rootBytes.
	(TesseraObjectVersions isImmutable: rootVersion) ifFalse: [
		^ self bundleOf: { { 2. rootOid. table publishedAt: rootOid } } members: #() omitted: #() completed: false ].
	charge := TesseraProfile factCharge.
	(limit = 0 or: [ rootBytes size + charge > limit ]) ifTrue: [
		^ self bundleOf: { { 3. rootOid. table publishedAt: rootOid. rootBytes size } } members: #() omitted: #() completed: false ].
	used := 0.
	members := OrderedCollection new.
	items := OrderedCollection new.
	omitted := OrderedCollection new.
	waiting := OrderedCollection with: rootOid.
	seen := Set with: rootOid.
	[ waiting isEmpty ] whileFalse: [ | oid bytes |
		oid := waiting removeFirst.
		bytes := versionBytes at: oid.
		(used + bytes size + charge > limit or: [ eachSigned and: [ members notEmpty ] ])
			ifTrue: [
				omitted add: oid; addAll: waiting.
				waiting removeAll: waiting copy ]
			ifFalse: [
				used := used + bytes size + charge.
				members add: bytes.
				items add: { 1. oid. table publishedAt: oid. TesseraSha384 digestOf: bytes }.
				(TesseraObjectVersions referencesOf: (TesseraTce decode: bytes)) do: [ :each |
					(seen includes: each) ifFalse: [
						seen add: each.
						(self isSuppliable: each)
							ifTrue: [ waiting add: each ]
							ifFalse: [ omitted add: each ] ] ] ] ].
	^ self
		bundleOf: (items asArray sorted: [ :a :b | (TesseraRecords isBytes: (b at: 2) before: (a at: 2)) not ])
		members: members asArray
		omitted: (omitted asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ])
		completed: omitted isEmpty
]

{ #category : #staging }
TesseraHome >> stagingFor: aDelivery [
	"The staging an attempt in progress needs (§1.2 rules 2, 3 and 5; TM5's slice 5b3), or nil where its request declares nothing that needs staging: a TesseraStaging of every object it declares whose OID this home's state holds no range for (holdsRangeOf:; L453, L456; TESSERA v1.6, slice 5m: of another home, or of no home yet, looked up first) (declaredOf:) — #read for reading, #test for testing alone — and of every member of another home that a read declaration of a deeply immutable object of this home reaches through this home's applied state (foreignReferencesFrom:), under the configuration's staged-byte bound (rule 6). A strict query's attempt stages as a keyed request's does (§2.3, 'Queries that read across homes': 'they are staged in the same way'; TM5's slice 5h1). Its attempt comes to wait for a place now, on the leader's timer (rule 8, 'The wait for a place'; TesseraStaging queuedAt:)."
	| declared work |
	declared := self declaredOf: aDelivery.
	declared ifNil: [ ^ nil ].
	work := OrderedCollection new.
	declared do: [ :each |
		((self isOwnReference: (each at: 2)) and: [ self holdsRangeOf: ((each at: 2) at: 3) ])
			ifTrue: [ each first = 1 ifTrue: [ (self foreignReferencesFrom: ((each at: 2) at: 3)) do: [ :oid | work add: { oid. #read } ] ] ]
			ifFalse: [ work add: { (each at: 2) at: 3. each first = 1 ifTrue: [ #read ] ifFalse: [ #test ] } ] ].
	work isEmpty ifTrue: [ ^ nil ].
	^ (TesseraStaging work: work bound: configuration stagedBytes)
		queuedAt: log reading;
		yourself
]

{ #category : #staging }
TesseraHome >> foreignReferencesFrom: anOid [
	"The OIDs of other homes that the closure of anOid, an object of this home, reaches in the applied state, through deeply immutable objects of this home, in the order a breadth-first walk meets them (§1.2 rule 5: a member of the staging home is read from the home's applied state, not staged, and the stager goes on through it to what it references in other homes). A mutable object covers nothing beyond itself."
	| found waiting seen |
	found := OrderedCollection new.
	waiting := OrderedCollection with: anOid.
	seen := Dictionary new.
	seen at: anOid put: true.
	[ waiting isEmpty ] whileFalse: [ | oid bytes |
		oid := waiting removeFirst.
		bytes := versionBytes at: oid ifAbsent: [ nil ].
		(bytes notNil and: [ table isImmutableOid: oid ]) ifTrue: [
			(TesseraObjectVersions referencesOf: (TesseraTce decode: bytes)) do: [ :each |
				(seen includesKey: each) ifFalse: [
					seen at: each put: true.
					(table isOwnOid: each)
						ifTrue: [ waiting add: each ]
						ifFalse: [ found add: each ] ] ] ] ].
	^ found asArray
]

{ #category : #staging }
TesseraHome >> stageWaiting [
	"Shed early what the leader's own recent failed probes say cannot be staged (shedWaiting; §1.2 rule 8, 'Early shedding'; TM5's slice 5d2), then give the free staging places — the configuration's number of them — to the groups that wait for one, in the order of their positions (TesseraAttemptQueue placesFor:), and begin their staging, each pass numbered by a token of the queue and its place taken at the leader's timer's reading (TesseraStaging takePlace:at:; TM5's slice 5d1): the lookups at the identity authority of what no home my port places holds, sent at once (noteLookupsFor:; TM5's slice 5e4a), so that no such OID is probed; a probe of each home it fetches from where one is wanted (probeFor:), asked for before the staging's own wake so that, due at the same time, the probe's failure comes first; then its first fetch; and a staging that is still fetching has the wake of its deadline asked for, the configuration's staging deadline from the start of its pass, on the leader's timer (rule 6; stagingDeadline:)."
	self shedWaiting.
	(queue placesFor: configuration stagingPlaces) do: [ :each | | pass |
		pass := queue nextToken.
		each staging takePlace: pass at: log reading.
		self noteLookupsFor: each staging.
		self probeFor: each staging.
		self fetchNextFor: each staging.
		each staging isComplete ifFalse: [ log wakeAfter: configuration stagingDeadline token: { #staging. pass } asReadOnlyCopy ] ]
]

{ #category : #staging }
TesseraHome >> fetched: anAnswer token: aToken [
	"The answer to the fetch named aToken (§1.2 rules 4 to 6): an answer to a probe on its way goes to it (probe:answered:token:; rule 8; TM5's slice 5d2); discarded unread where no staging or probe waits for it — its group gone, its staging ended at its deadline or otherwise, its probe failed —, neither verified nor held, and counted (TesseraAttemptQueue noteDiscarded; TM5's slice 5d1); otherwise staged within the limit its fetch named (stage:fetch:limit:in:; TM5's slice 5e5c) and the staging's next fetches made, or the staging ended with the refusal the answer leads to. A staging that comes to await a home has a request for observations of publication sent to it at once where none is outstanding (requestObservations; §2.3; TM5's slice 5e2)."
	| staging limit work refusal |
	staging := queue stagingOf: aToken.
	staging ifNil: [
		(queue probes probeOfToken: aToken) ifNotNil: [ :probe | ^ self probe: probe answered: anAnswer token: aToken ].
		^ queue noteDiscarded ].
	limit := staging limitOf: aToken.
	work := staging received: aToken.
	refusal := self stage: anAnswer fetch: work limit: limit in: staging.
	refusal ifNotNil: [ ^ staging endWith: refusal at: log reading ].
	self fetchNextFor: staging.
	self requestObservations
]

{ #category : #staging }
TesseraHome >> verifiedBundle: aBundle staging: aStaging fetch: aWork [
	"The verification record of a supplier's answer with objects to the fetch aWork (§1.2 rules 4 and 5; edition 18 R9.3, type 14), or nil where it fails. The credential that travels with the answer, verified on arrival (suppliersCredential:), signed its statement, under the leader's floor, as a replica of the group the static directory places the fetched OID's home in (role [1, group]; the port's groupOf:); the statement names this replica's recovery lineage and timeline, that home and group, the answer's revision as its position, and covers the items (isStatement:of:home:group:record:); and the items and members agree (areMembersOf:staging:root:position:)."
	| home group |
	home := TesseraOids homeOf: aWork first.
	(aBundle home = home and: [ aBundle statement notNil and: [ aBundle credential notNil ] ]) ifFalse: [ ^ nil ].
	group := log groupOf: home.
	group ifNil: [ ^ nil ].
	^ [ | signed record |
		signed := TesseraStatement fromSigned: aBundle statement.
		record := signed verifiedWith: suite signer: (self suppliersCredential: aBundle credential) floor: floor roleKind: 1.
		((self isStatement: signed of: aBundle home: home group: group record: record)
			and: [ self areMembersOf: aBundle staging: aStaging root: aWork first position: record position ])
			ifTrue: [ record ]
			ifFalse: [ nil ] ]
		on: TesseraTrustRefused, TesseraEncodingError
		do: [ :e | e return: nil ]
]

{ #category : #staging }
TesseraHome >> isStatement: aStatement of: aBundle home: aHome group: aGroup record: aRecord [
	"Whether a verified statement is one of staged objects and facts (type 14) about aBundle as rule 4 needs: subject [timeline, home, group] of this replica's timeline, aHome and aGroup; body [count, H(TCE(items))] over the bundle's items; this replica's recovery lineage, and the bundle's revision as its position."
	^ aStatement statementType = 14
		and: [ aStatement subject = { configuration timeline. aHome. aGroup }
		and: [ aStatement body = { aBundle items size. TesseraSha384 digestOf: (TesseraTce encode: aBundle items) }
		and: [ aRecord lineage = self lineage
		and: [ aRecord timeline = configuration timeline
		and: [ aRecord position = aBundle revision ] ] ] ] ]
]

{ #category : #staging }
TesseraHome >> areMembersOf: aBundle staging: aStaging root: anOid position: aPosition [
	"Whether aBundle's items and members agree (§1.2 rule 5): every item published at or before aPosition (rule 4: at the position where the object was published, the supplier's prefix is the statement's); the root fetched among the items; the members exactly the objects of the items sent ([1, oid, publishedAt, digest]), each in its item's digest and deeply immutable; and every reference out of a member leading to another member, an object staged already, an object of this home, or a listed omission."
	| sent received |
	(aBundle items allSatisfy: [ :each | (each at: 3) <= aPosition ]) ifFalse: [ ^ false ].
	(aBundle items anySatisfy: [ :each | (each at: 2) = anOid ]) ifFalse: [ ^ false ].
	sent := Dictionary new.
	(aBundle items select: [ :each | each first = 1 ]) do: [ :each | sent at: (each at: 2) put: (each at: 4) ].
	received := Dictionary new.
	(aBundle members allSatisfy: [ :each | | version oid |
		version := TesseraObjectVersions checkForeign: (TesseraTce decode: each).
		oid := TesseraObjectVersions oidOf: version.
		received at: oid put: true.
		(sent at: oid ifAbsent: [ nil ]) = (TesseraSha384 digestOf: each)
			and: [ (TesseraObjectVersions isImmutable: version)
			and: [ (TesseraObjectVersions referencesOf: version) allSatisfy: [ :ref |
				(sent includesKey: ref) or: [ (aStaging isStagedOid: ref) or: [ (table isOwnOid: ref) or: [ aBundle omitted includes: ref ] ] ] ] ] ] ]) ifFalse: [ ^ false ].
	^ received size = sent size and: [ received size = aBundle members size ]
]

{ #category : #world }
TesseraHome >> worldFetched: anAnswer token: aToken [
	"A supplier's answer to a fetch of this replica's staging, as a simulated world delivers it (fetched:token:; TM5's slice 5b3), then the baton given back, saying whether groups wait ready; a crash point ends the turn."
	[ self fetched: anAnswer token: aToken.
		log yieldServing: queue hasReady ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #staging }
TesseraHome >> fetchNextFor: aStaging [
	"Make the staging's next fetches, up to the profile's fetch window of them on their way at once (TesseraStaging hasRoomIn:; §1.2 rule 6, 'Evidence awaiting verification': 'An attempt's staging has at most the fetch window of replies unanswered or unverified at one time'; TM5's slice 5e5c), or end it #staged once nothing is left to fetch, no fetch is outstanding and it awaits no answer of an observation of publication or of a lookup (§1.2 rules 3 and 5). First, what a bundle has named since whose range this leader does not hold goes to a lookup at once, never behind a fetch (noteLookupsFor:; TM5's slice 5e4a; TESSERA v1.6, slice 5m). A staging that has counted past the bound, a fact's charge included, ends NotAdmitted(LimitExceeded(stagedBytes)) before anything more is fetched (endIfPastBound:; L470; slice 5n). An item the leader's cache can stage is staged from it in place of a fetch (stagedFromCache:in:; rule 8, 'An optional cache'; TM5's slice 5f). A fetch { rootOid. limit. leastRevision } of an object declared for reading names as its limit a share of what the bound has left less the limits of the fetches on their way, so that the limits of an attempt's fetches together never exceed the bound (TesseraStaging limitFor:window:; rule 6, 'The bound'); where a statement showed its root to need more than that, it waits, first of the staging's work, for the replies on their way to free it (TesseraStaging putBack:), and where it needs more than the bound has left the attempt ends NotAdmitted(LimitExceeded(stagedBytes)) (TesseraStaging exceedsBound:). One of an object declared for testing alone names a limit of zero (rule 5). Its least revision is the highest at which an answer showed an object of the OID's home published, 0 where none did (TesseraStaging leastRevisionFor:; rule 5, 'After an answer shows an OID published'; TM5's slice 5e2); it goes through the port to a replica of the OID's home, the one after each that declined the OID for lagging that revision (fetch:home:token:supplier:, TesseraStaging supplierTurnOf:; TM5's slice 5e2b), its answer coming back as fetched:token:. What is staged already is not fetched again. A port that carries no fetch — TM1's one-replica log, a node's process — answers #unsupported, which ends the staging as an unstaged dependency. Each ending notes the leader's timer's reading (TesseraStaging endWith:at:; TM5's slice 5d1)."
	self noteLookupsFor: aStaging.
	(self endIfPastBound: aStaging) ifTrue: [ ^ self ].
	[ aStaging isComplete or: [ (aStaging hasRoomIn: TesseraProfile fetchWindow) not ] ] whileFalse: [ | next |
		next := aStaging nextWork.
		next ifNil: [
			(aStaging hasOutstanding or: [ aStaging isAwaiting ]) ifTrue: [ ^ self ].
			^ aStaging endWith: #staged at: log reading ].
		((aStaging covers: next first kind: next last) or: [ self stagedFromCache: next in: aStaging ])
			ifTrue: [ (self endIfPastBound: aStaging) ifTrue: [ ^ self ] ]
			ifFalse: [ | limit token home |
				(aStaging exceedsBound: next first) ifTrue: [
					^ aStaging endWith: (TesseraResponse notAdmitted: #'LimitExceeded(stagedBytes)') at: log reading ].
				limit := next last = #read
					ifTrue: [ aStaging limitFor: next first window: TesseraProfile fetchWindow ]
					ifFalse: [ 0 ].
				limit ifNil: [
					aStaging putBack: next.
					^ self ].
				token := queue nextToken.
				home := TesseraOids homeOf: next first.
				aStaging sent: next token: token limit: limit.
				(log
					fetch: { next first. limit. aStaging leastRevisionFor: home } asReadOnlyCopy
					home: home
					token: token
					supplier: (aStaging supplierTurnOf: next first)) == #unsupported
					ifTrue: [ aStaging endWith: (TesseraResponse notAdmitted: #UnstagedDependency) at: log reading ] ] ]
]

{ #category : #admission }
TesseraHome >> refusalOfBinding: aBinding staging: aStaging [
	"Step 3 of serialized admission for the dependencies aBinding declares (refusalOfDeclared:staging:)."
	^ self refusalOfDeclared: (aBinding at: 6) staging: aStaging
]

{ #category : #serving }
TesseraHome >> evaluateAttempt: anAttempt staging: aStaging [
	"A key's attempt in progress on its own binding (§1.2 serialized admission, steps 3 and 4; §1.4's outcome decision), after the leader's readiness (ensureReady, §2.1; a replica that leads no term answers a redirect, §2.3) and, before its evaluation, a further block when the blocks held cannot supply a turn (ensureBlocks, §1.1.1): its completion once committed and applied; #recorded where the applied state settles the key by then — a completion, a retired key, or its session closed or retired at the home (§1.4 rules 1 to 4; a key under a closed session never runs) —, which only an observation answers (§6.2); or the response of an attempt that proposed nothing. aStaging is the staging of its declared dependencies, or nil (TesseraWaitingGroup staging); step 3 checks it at the serialization point (refusalOfBinding:staging:; §1.2 rule 3; TM5's slice 5b3), and the turn reads what it staged (§1.2 rule 7; TM5's slice 5b4). A block whose code this image does not hold makes the request malformed (T22). A transition with effects reserves its items' outbox charge within the group's outbox quota at the voter, as leader, before it is proposed, so that the homes of a group together never pass it (§2.4 L1031 to L1033; TM6's slice 6i; the log's reserveOutbox:quota:, TesseraOutboxAccount): where the group's quota cannot hold it the attempt is NotAdmitted(OutboxBacklogExceeded) and records nothing, the IDs its evaluation took staying burned, while the home's other work goes on; the reservation is released once the transition is resolved, applied or not appended (releaseOutbox). A completion committed makes a leader cut a checkpoint within half the inclusion lag bound (scheduleCheckpoint, §1.5), and take up the dispatch of the items it enqueued (dispatchDue; TM6's slice 6h). An entry the voter's store has no room for (TesseraLogExhausted, §2.4) is not appended: the IDs its evaluation took stay burned (burnCountersOf:), and the refusal goes on to serveNext, which answers it."
	| key binding arguments blocks refusal left entry outboxCharge |
	key := self keyFrom: anAttempt key.
	binding := self bindingFrom: anAttempt binding.
	(self isOwnReference: (binding at: 2)) ifFalse: [ ^ TesseraResponse malformed: 'a receiver that is not an object of this home' ].
	arguments := self argumentsOf: binding references: anAttempt references.
	arguments ifNil: [ ^ TesseraResponse malformed: 'arguments that are not values' ].
	self ensureReady ifNil: [ ^ TesseraResponse redirect: log leaderHint ].
	(self records: (TesseraRecords digestOf: key)) ifTrue: [ ^ #recorded ].
	(self isClosedOrRetired: (key at: 5)) ifTrue: [ ^ #recorded ].
	blocks := self blocksOf: binding attempt: anAttempt.
	blocks ifNil: [ ^ TesseraResponse malformed: 'a block whose code this image does not hold, or whose inputs are not values' ].
	refusal := (self refusalOfSession: key statement: anAttempt statement) ifNil: [ self refusalOfBinding: binding staging: aStaging ].
	refusal ifNotNil: [ ^ refusal ].
	self ensureBlocks.
	evaluating := true.
	left := self evaluateLeavingCharged: [ self leaveFromRequest: binding arguments: arguments blocks: blocks key: key staging: aStaging ].
	evaluating := false.
	(left isKindOf: TesseraResponse) ifTrue: [ ^ left ].
	entry := left first.
	outboxCharge := left last.
	(outboxCharge > 0 and: [ (log reserveOutbox: outboxCharge quota: configuration groupOutboxQuota) = #full ]) ifTrue: [
		self burnCountersOf: entry.
		^ TesseraResponse notAdmitted: #OutboxBacklogExceeded ].
	[ [ self commit: entry type: #mutationCompletion ]
		on: TesseraLogExhausted
		do: [ :e |
			self burnCountersOf: entry.
			e pass ] ]
		ensure: [ outboxCharge > 0 ifTrue: [ log releaseOutbox ] ].
	self scheduleCheckpoint.
	self dispatchDue.
	^ completions at: (TesseraRecords digestOf: key)
]

{ #category : #staging }
TesseraHome >> stagingDeadline: aPass [
	"The staging deadline of the pass numbered aPass has passed (§1.2 rule 6, 'The staging deadline'): a staging that is still fetching ends, every fetch still unanswered abandoned and no more made, and its attempt ends as an unstaged dependency, NotAdmitted(UnstagedDependency), never LimitExceeded(stagedBytes) for being slow; a reply to an abandoned fetch finds no staging that awaits it and is discarded unread (fetched:token:). The deadline releases the place, served once its group is (serveNext), and decides nothing else: a staging that completed keeps its place until its evaluation ends, and a pass that has gone — its group served or redirected — is not looked at. A staging that may await publication past its deadline (TesseraStaging mayAwaitPastDeadline: every fetch answered and only observations outstanding, or every fetch unanswered made after an answer of this pass) is not refused: it gives up its place now, the hold recorded, keeps its position and its answers, and awaits publication; once nothing is awaited, at once where nothing is, it waits for a place again (TesseraStaging parkAt:, queuedAt:; §1.2 rule 5, 'Not a fetch, and not bounded by the deadline'; TM5's slice 5e3a). The freed place goes to the next that waits (stageWaiting)."
	| group staging |
	group := queue groupOfPass: aPass.
	group ifNil: [ ^ self ].
	staging := group staging.
	staging isComplete ifTrue: [ ^ self ].
	staging mayAwaitPastDeadline ifFalse: [ ^ staging endWith: (TesseraResponse notAdmitted: #UnstagedDependency) at: log reading ].
	queue noteHold: (staging parkAt: log reading) of: group.
	staging isAwaiting ifFalse: [ staging queuedAt: log reading ].
	self requestObservations.
	self stageWaiting
]

{ #category : #'staged reads' }
TesseraHome >> stagedRead: aQuestion in: aTurn [
	"A send inside the turn to an object named by a stand-in (TesseraStagedRead; TESSERA §1.1.4, §1.2 rule 7; TM5's slice 5b4), decided from what was staged for the turn's attempt, what staging found coming before the kind of declaration: an object whose OID a range of this home's applied state holds joins the turn (ownRead:in:) — the home's own state decides it, before anything staged (§1.2 rule 5, 'The decision', L456: 'Where the home's applied state there holds a range that contains the OID, the OID is of the turn's own home and is decided as one, and the staged fact is not used'; holdsRangeOf:; TESSERA v1.6, slice 5m) —; an object for which an observation of publication answered that nothing is published under its OID rejects the turn, whatever the send, a flag test too (unpublishedRead:code:home:position:in:; §1.2 rule 5, 'The decision'; TM5's slice 5e2), and so does one that a lookup at the identity authority found in no reserved range, Rejected(NotYetPublished) naming the OID, this home and the revision of its applied state at the serialization point, as for an object of this home (L456, L2287: below the revision at which the turn is recorded where a tick is appended while it is evaluated; TESSERA v1.6, slice 5m; until then the port named the revision the turn is recorded at); the flag test is answered from what was staged (§1.1.3: true for a staged member or an immutable fact, false for a mutable one), and so is publishDeeplyImmutable (the receiver unchanged, or Rejected(ImmutabilityViolation) for a mutable object, which comes before §1.1.4's table); any other send goes to the turn's copy of a staged member of the declared closure (copyOf:in:); otherwise the turn is rejected, the reason recorded in the turn whether or not the application catches the signal: Rejected(CrossHomeTransaction) for a declared mutable object, Rejected(UndeclaredRead) for a deeply immutable one declared for testing alone and for anything that nothing declared covers. Answers what the notification is resumed with: { #send. receiver }, { #answer. result } or { #unchanged }."
	| oid answer member fact |
	oid := aQuestion oid.
	aQuestion timeline = configuration timeline ifFalse: [ ^ self undeclaredRead: aQuestion in: aTurn ].
	(self holdsRangeOf: oid) ifTrue: [ ^ self ownRead: aQuestion in: aTurn ].
	answer := aTurn staging isNil ifTrue: [ nil ] ifFalse: [ aTurn staging answerOf: oid ].
	answer ifNotNil: [
		(answer at: 2) = #noRange ifTrue: [ ^ self unpublishedRead: aQuestion code: #unpublished home: configuration home position: revision in: aTurn ].
		^ self unpublishedRead: aQuestion code: (answer at: 2) home: (answer at: 3) position: (answer at: 4) in: aTurn ].
	member := aTurn staging notNil and: [ aTurn staging hasMember: oid ].
	fact := aTurn staging isNil ifTrue: [ nil ] ifFalse: [ aTurn staging factOf: oid ].
	aQuestion selector == #isDeeplyImmutable ifTrue: [
		(member or: [ fact notNil ]) ifFalse: [ ^ self undeclaredRead: aQuestion in: aTurn ].
		^ { #answer. fact ~= #mutable } ].
	aQuestion selector == #publishDeeplyImmutable ifTrue: [
		fact = #mutable ifTrue: [ ^ self violate: (self referenceOfRead: aQuestion) in: aTurn ].
		(member or: [ fact notNil ]) ifFalse: [ ^ self undeclaredRead: aQuestion in: aTurn ].
		^ { #unchanged } ].
	member ifTrue: [ ^ { #send. self copyOf: oid in: aTurn } ].
	fact = #mutable ifTrue: [ ^ self crossHomeRead: aQuestion in: aTurn ].
	^ self undeclaredRead: aQuestion in: aTurn
]

{ #category : #evaluating }
TesseraHome >> deciding: aBlock in: aTurn [
	"aBlock, which answers what the turn's code asked. Where it finds a violation, which it has recorded in the turn, or signals a refusal, the turn ends there (TESSERA §1.1.2: 'no handler in a turn catches the rejection'): the record of the outcome is made and kept, and the kernel ends the transaction as at the work bound (Transaction privateKeep:key:, chargeSteps:key:), so that no handler and no cleanup block of the application's code runs, inside a child transaction (atomicNested:) or out of one."
	^ aBlock on: Error do: [ :e |
		((codec is: e kindOf: TesseraNotAdmitted) or: [ codec is: e kindOf: TesseraAllocationExhausted ]) ifTrue: [ aTurn refusedFor: (self reasonOfRefusal: e) ].
		(aTurn refusal notNil or: [ aTurn violation notNil ]) ifTrue: [
			Transaction privateKeep: (Transaction uncounted: [ self outcomeOfEnding: aTurn ] key: aTurn workKey) key: aTurn workKey.
			Transaction chargeSteps: SmallInteger maxVal key: aTurn workKey ].
		e pass ]
]

{ #category : #evaluating }
TesseraHome >> outcomeOfEnding: aTurn [
	"What aTurn, which ends (deciding:in:), leaves for endedKeeping:: { 2. the reason. the next serial. the next effect ID } of its refusal, or { 1. the entry's bytes } with the record of its rejection, unless that is refused itself."
	| refused |
	self keepBurnedIn: aTurn.
	refused := [ :reason | TesseraTce encode: { 2. reason asString utf8Encoded. table nextSerial. nextEffect } ].
	aTurn refusal ifNotNil: [ :reason | ^ refused value: reason ].
	^ [ [ aTurn leaveRejected ] on: TesseraTurnLeft do: [ :e | e return: (TesseraTce encode: { 1. e entry }) ] ]
		on: TesseraNotAdmitted
		do: [ :e | e return: (refused value: (self reasonOfRefusal: e)) ]
]

{ #category : #evaluating }
TesseraHome >> endedKeeping: aValueOrNil at: aReason [
	"What an evaluation that the kernel ended has left (evaluateLeavingCharged:), from what it kept: outcomeOfEnding:'s bytes; or, at the bound that aReason names, the block's next serial, nil where its code took none, up to which the serials stay burned (§1.1.1)."
	| left |
	(aValueOrNil isKindOf: ByteArray) ifFalse: [
		aValueOrNil ifNotNil: [ self advancePastKept: aValueOrNil ].
		^ TesseraResponse notAdmitted: aReason ].
	left := TesseraTce decode: aValueOrNil.
	left first = 1 ifTrue: [ ^ { left at: 2. 0 } ].
	table advanceSerialTo: (left at: 3).
	nextEffect := nextEffect max: (left at: 4).
	^ TesseraResponse notAdmitted: (left at: 2) utf8Decoded asSymbol
]

{ #category : #evaluating }
TesseraHome >> advancePastKept: aNumber [
	"Move the block's counter to the next serial that aNumber, which a turn kept, holds (keptUnit)."
	table advanceSerialTo: aNumber \\ self class keptUnit
]

{ #category : #evaluating }
TesseraHome >> keepBurnedIn: aTurn [
	"Move the block's counter past every serial that the turn's code has taken (keepBurnedUnder:)."
	self keepBurnedUnder: aTurn workKey
]

{ #category : #evaluating }
TesseraHome >> keepBurnedUnder: aWorkKey [
	"Inside an evaluation's transaction, before its counters are told, however it ends: move the block's counter past every serial that the turn's code has taken, one that it took in a child transaction which was discarded among them (§1.1.1); newObjectOf:in: keeps the number under the turn's key, where no rollback reaches it."
	(Transaction privateKeptKey: aWorkKey) ifNotNil: [ :kept | self advancePastKept: kept ]
]

{ #category : #evaluating }
TesseraHome >> newObjectOf: aClass in: aTurn [
	"A new instance of aClass with the next OID of the leader's block, which the turn publishes it under (leaveCommitting:turn:key:binding:), so that its identity hash is the OID's from the start (RemoteObject class >> privateNewWithOid:; ADR-T01 B.4). What the turn drops stays burned, however it ends (§1.1.1; keepBurnedIn:, endedKeeping:). A turn makes at most the configuration's bound of remote objects (privateObjects; Appendix A, 'Private allocation'). The home's own steps are not the turn's, whose code pays for its question alone."
	^ Transaction uncounted: [ | oid |
		self keepBurnedIn: aTurn.
		((aTurn serialsTakenAt: table nextSerial) >= configuration privateObjects or: [ table isSpent ]) ifTrue: [
			self deciding: [ table isSpent ifTrue: [ table allocateOid ]. TesseraNotAdmitted new signal: 'LimitExceeded(privateAllocation)' ] in: aTurn ].
		oid := table allocateOid.
		Transaction privateKeep: ((Transaction privateKeptKey: aTurn workKey) ifNil: [ 0 ]) // self class keptUnit * self class keptUnit + table nextSerial key: aTurn workKey.
		aTurn made: (aClass privateNewWithOid: oid) oid: oid ] key: aTurn workKey
]

{ #category : #evaluating }
TesseraHome >> objectNamedBy: aStandIn [
	"The object of this home that aStandIn names, or aStandIn: for an object of another home or timeline, and for an OID under which the table holds nothing, a send to which decides ownRead:in: (TesseraNamedObject)."
	(aStandIn timeline = configuration timeline and: [ table isOwnOid: aStandIn oid ]) ifFalse: [ ^ aStandIn ].
	^ (table objectAt: aStandIn oid) ifNil: [ aStandIn ]
]

{ #category : #'staged reads' }
TesseraHome >> ownRead: aQuestion in: aTurn [
	"A send inside the turn to a stand-in of an object of this home: its resident receives it (§1.1.4, 'Object in the turn's home'); for one that the table does not hold the home's own state at the serialization point decides (§1.2 rule 5, 'An object of the turn's own home'; TM5's slice 5e2): Rejected(ObjectGone) where the OID is spent (isSpent:), Rejected(NotYetPublished) where it is not, naming this home and its revision (unpublishedRead:code:home:position:in:)."
	(table objectAt: aQuestion oid) ifNotNil: [ :resident | ^ { #send. resident } ].
	^ self
		unpublishedRead: aQuestion
		code: ((self isSpent: (TesseraOids serialOf: aQuestion oid)) ifTrue: [ #spent ] ifFalse: [ #unpublished ])
		home: configuration home
		position: revision
		in: aTurn
]

{ #category : #'staged reads' }
TesseraHome >> referenceOfRead: aQuestion [
	"The qualified reference of the object a TesseraStagedRead names."
	^ TesseraQualifiedReference timeline: aQuestion timeline oid: aQuestion oid
]

{ #category : #'staged reads' }
TesseraHome >> undeclaredRead: aQuestion in: aTurn [
	"Record Rejected(UndeclaredRead) (R7 reason 9, the object's qualified reference) in the turn, which the commit records even if the application catches the signal (§1.2 rule 7: the turn aborts), and signal it."
	| reference |
	reference := self referenceOfRead: aQuestion.
	aTurn violation: (TesseraRecords undeclaredRead: reference).
	^ (TesseraUndeclaredRead timeline: reference timeline oid: reference oid) signal: 'a send inside a turn to an object of another home that its request did not declare for reading (TESSERA §1.2 rule 7)'
]

{ #category : #'staged reads' }
TesseraHome >> crossHomeRead: aQuestion in: aTurn [
	"Record Rejected(CrossHomeTransaction) (R7 reason 3, the object's qualified reference) in the turn, which the commit records even if the application catches the signal (§1.1.4, §1.2 rule 7: a send that reads a declared mutable object of another home aborts the turn), and signal it."
	| reference |
	reference := self referenceOfRead: aQuestion.
	aTurn violation: (TesseraRecords crossHomeTransaction: reference).
	^ (TesseraCrossHomeTransaction timeline: reference timeline oid: reference oid) signal: 'a send inside a turn that reads a mutable object of another home (TESSERA §1.1.4)'
]

{ #category : #'staged reads' }
TesseraHome >> copyOf: anOid in: aTurn [
	"The turn's copy of the staged object of OID anOid. The copies of every staged member are made the first time the turn reaches one, from their staged versions, with the turn's work bound paused (TesseraStagedCodec; §1.2 rule 7), each with what it holds then, which the commit compares (violationAtCommit:changed:)."
	aTurn copies ifNil: [ Transaction uncounted: [ self makeCopiesIn: aTurn ] key: aTurn workKey ].
	^ aTurn copies at: anOid
]

{ #category : #'staged reads' }
TesseraHome >> makeCopiesIn: aTurn [
	"Make the turn's copies of what was staged for its attempt, by the classes of this home's configuration, and keep each copy's OID and snapshot in the turn."
	| maker made originals |
	maker := TesseraStagedCodec on: table classes: (configuration classNames collect: [ :each | Smalltalk at: each ]) timeline: configuration timeline.
	maker hashBounds: self hashBounds.
	made := maker copiesOf: aTurn staging memberVersions.
	originals := IdentityDictionary new.
	made do: [ :each | originals at: each put: (self snapshotOf: each) ].
	aTurn copies: made foreign: maker foreignMap originals: originals.
	^ made
]

{ #category : #immutability }
TesseraHome >> is: anObject changedSince: aSnapshot [
	"Whether a store changed what anObject holds since aSnapshot of it was taken (snapshotOf:): a child that is not the same object, or other bytes."
	| now |
	now := self snapshotOf: anObject.
	(codec is: anObject kindOf: ByteBuffer) ifTrue: [ ^ aSnapshot ~= now ].
	aSnapshot size = now size ifFalse: [ ^ true ].
	1 to: now size do: [ :i | (aSnapshot at: i) == (now at: i) ifFalse: [ ^ true ] ].
	^ false
]

{ #category : #evaluating }
TesseraHome >> bounded: aBlock in: aTurn [
	"Inside the transaction: aBlock's value, evaluated under the two bounds that the kernel ends a turn at (edition 18 §1.3): its work (TesseraProfile turnWork) and what it allocates in the heap (TesseraHomeConfiguration privateHeap; T88). Both are paused while the home works for the turn, under the turn's workKey. What passes one ends the attempt, no handler and no ensure: block inside it running (evaluateLeavingCharged:). The bound on the heap is the outer one, so that setting it is no work of the turn's. What my codec asks of the application's classes in that pause has bounds of its own (hashBounds), until the turn's transaction is abandoned."
	codec hashBounds: self hashBounds.
	^ Transaction
		allocationLimit: configuration privateHeap
		key: aTurn workKey
		during: [ Transaction stepLimit: TesseraProfile turnWork key: aTurn workKey during: aBlock ]
]

{ #category : #evaluating }
TesseraHome >> hashBounds [
	"What a turn's work and heap are bounded by where its keys are placed in a copy (TesseraObjectCodec hashBounds:): the home does that with the turn's own bounds paused, and a class of the application may define the hash that it asks for (T47: no method of the application runs without a bound). Each round of it, two at the least and eighteen at the most, has the two bounds of a turn, and 5,000 steps beside them for each key and each thing that the hash of one reads, of which the home's own work takes some 1,000. To pass them ends the turn as its own bounds do. A turn that put the keys there itself has asked for each hash before, within its work."
	| heap work |
	heap := configuration privateHeap.
	work := TesseraProfile turnWork.
	^ [ :aBlock :aCount | Transaction allocationLimit: heap during: [ Transaction stepLimit: work + (aCount * 5000) during: aBlock ] ]
]

{ #category : #evaluating }
TesseraHome >> leaveFromRequest: aBinding arguments: someArguments blocks: someBlocks key: aKey staging: aStaging [
	"Inside the transaction: evaluate the preconditions in order, then the operation, under the turn's bounds (bounded:in:; evaluateRequest:operation:in:), and leave with the transition (R6); someBlocks are blocksOf:attempt:'s. The home's own work for the turn's primitives runs with the bounds paused and is charged by edition 18's R5.5 column (answerTo:in:); what the home does after the evaluation — publishing, encoding, charging — is not counted. The kernel records the objects of the home's actor whose contents the evaluation reads (Transaction recordReads, from just before it; hood item H14), and the turn keeps them as it ended (Transaction readObjects, before the home's own work after it), the reads of its dependency set (TESSERA v1.6 §1.3 L582; dependenciesOf:written:, slice 5q). A violation the turn met is the rejection, whatever came after it (§1.1.3, §1.2 rule 7: it aborts the turn). aStaging is what was staged for the attempt, or nil: the turn reads its declared objects of other homes from it (stagedRead:in:; TM5's slice 5b4), and while the turn runs the home's codec encodes a staged copy held in a field as its object's stored reference (TesseraObjectCodec foreign:), which the transaction's abandonment undoes with the rest."
	| receiver turn answer |
	receiver := table objectAt: ((aBinding at: 2) at: 3).
	receiver ifNil: [ ^ self leaveRejecting: (self unpublished: (aBinding at: 2)) key: aKey binding: aBinding ].
	turn := TesseraTurn new workKey: turnKey firstSerial: table nextSerial; yourself.
	turn endingWith: [ :rejection |
		turn reads: Transaction readObjects.
		self leaveRejecting: rejection key: aKey binding: aBinding turn: turn ].
	turn staging: aStaging.
	codec foreign: turn foreign.
	Transaction recordReads.
	answer := self bounded: [ self evaluateRequest: someBlocks last operation: (self operationOf: aBinding block: someBlocks first on: receiver with: someArguments) in: turn ] in: turn.
	turn reads: Transaction readObjects.
	answer first = #failure ifTrue: [ ^ self leaveRejecting: (turn violation ifNil: [ answer last ]) key: aKey binding: aBinding turn: turn ].
	^ self leaveCommitting: answer last turn: turn key: aKey binding: aBinding
]

{ #category : #immutability }
TesseraHome >> freezeReferent: aTimeline oid: anOid in: aTurn [
	"A frozen graph's reference to the object a stand-in names, which must be deeply immutable (§1.1.3, 'The frozen graph must be closed over immutable objects'): an object of another home judged by what was staged for the attempt, as publishDeeplyImmutable sent to it is (stagedRead:in:; TM5's slice 5b4) — Rejected(UndeclaredRead) where nothing declared covers it, Rejected(ImmutabilityViolation) naming it where it was staged as mutable —, an object of this home by its resident's flag."
	| outcome |
	outcome := self stagedRead: (TesseraStagedRead timeline: aTimeline oid: anOid selector: #publishDeeplyImmutable) in: aTurn.
	outcome first = #send ifFalse: [ ^ self ].
	(self isDeeplyImmutable: outcome last in: aTurn) ifFalse: [ ^ self violate: (self referenceOf: outcome last) in: aTurn ]
]

{ #category : #staging }
TesseraHome >> placeHolds [
	"What this replica's staging places did while it led, leader memory (TesseraAttemptQueue holds; §1.2 rule 8; TM5's slice 5d1): the records of the last 256 holds given up, oldest first, each { pass. queued. taken. ended. released. outcome. members. key. bytes } on the leader's monotonic timer, in microseconds, key the digest of the attempt's key (TM5's slice 5e5b), bytes what the bound counted of what it staged, its count toward the bound (§7.2 L2328; TM5's slice 5f)."
	^ queue holds
]

{ #category : #staging }
TesseraHome >> discardedReplies [
	"How many replies to this replica's fetches were discarded unread, finding no staging that awaited them (TesseraAttemptQueue discarded; §1.2 rule 6; TM5's slice 5d1)."
	^ queue discarded
]

{ #category : #staging }
TesseraHome >> shedWaiting [
	"Early shedding (§1.2 rule 8; TM5's slice 5d2): every attempt that waits for a staging place and would stage by a fetch from a home B an object whose range this leader holds (knownFetchHomesOf:; L493: an object whose range it does not hold is of no home it knows until a lookup names one, and the attempt is not shed on its account; TESSERA v1.6, slice 5m) ends NotAdmitted(UnstagedDependency) before it takes a place, staging nothing, where this leader's last probe of B failed, sent in its current term, no longer than one staging deadline ago, with none answered since (TesseraProbes sheds:at:within:term:), and the leader's cache cannot stage what the attempt declares at B (mayStageFromCache:home:; rule 8's third condition, 'Not from a cache'; TM5's slice 5f) — and only then: a staging that ended at its deadline, or what another machine reports, is no evidence. It holds no place and has no evaluation, and is answered from the slot as any attempt whose staging ended (refusalOfBinding:staging:); its record names the object it declares of B, which the probe after the one on its way may name (probeDeadline:). Phase 0 has no forks, so no declared OID lies in a fork's range (the exemption of rule 5; L498)."
	| now |
	leaderTerm ifNil: [ ^ self ].
	now := log reading.
	(queue stagingGroups select: [ :each | each needsPlace ]) do: [ :each |
		((self knownFetchHomesOf: each staging) detect: [ :pair |
			(queue probes sheds: pair first at: now within: configuration stagingDeadline term: leaderTerm)
				and: [ (self mayStageFromCache: each staging home: pair first) not ] ] ifNone: [ nil ]) ifNotNil: [ :pair |
			queue probes noteShed: pair first oid: pair last at: now.
			each staging endWith: (TesseraResponse notAdmitted: #UnstagedDependency) at: now ] ]
]

{ #category : #staging }
TesseraHome >> probeFor: aStaging [
	"A staging begins that fetches from the homes of the objects it declares whose range this leader holds (knownFetchHomesOf:; L493; TESSERA v1.6, slice 5m): probe each of them, naming the object the staging declares of it, unless a probe of it is on its way or was answered less than one staging deadline ago (§1.2 rule 8, 'When'; TesseraProbes wantsProbe:at:within:; TM5's slice 5d2). A home a lookup is yet to name is not probed for it."
	| now |
	leaderTerm ifNil: [ ^ self ].
	now := log reading.
	(self knownFetchHomesOf: aStaging) do: [ :pair |
		(queue probes wantsProbe: pair first at: now within: configuration stagingDeadline) ifTrue: [ self probe: pair first naming: pair last at: now ] ]
]

{ #category : #staging }
TesseraHome >> probe: aHome naming: anOid at: aReading [
	"Send a probe of aHome (§1.2 rule 8, 'Probes'; TM5's slice 5d2): a fetch of limit zero for anOid, an object of aHome an attempt declares, to its suppliers through the port (fetch:home:token:), named by a token of the queue; it asks only whether aHome answers, takes no place, stages nothing and counts toward no bound. Its answer comes back as fetched:token:, and the wake of its deadline, one staging deadline after its sending, fails it if none verified by then (probeDeadline:). A port that carries no fetch sends none."
	| token |
	token := queue nextToken.
	(log fetch: { anOid. 0. 0 } asReadOnlyCopy home: aHome token: token) == #unsupported ifTrue: [ ^ self ].
	queue probes send: aHome oid: anOid token: token at: aReading term: leaderTerm.
	log wakeAfter: configuration stagingDeadline token: { #probe. token } asReadOnlyCopy
]

{ #category : #staging }
TesseraHome >> probe: aProbe answered: anAnswer token: aToken [
	"A reply to the probe aProbe { home. oid. sentAt. term } on its way, named aToken, which has not failed (§1.2 rule 8, 'Answered or failed'; TM5's slice 5d2): it answers the probe where it verifies under rule 4 (answersProbe:of:), which ends early shedding for the probe's home; otherwise it is discarded unread, and the probe fails at its deadline if nothing else answers it."
	(self answersProbe: anAnswer of: (aProbe at: 2)) ifFalse: [ ^ queue noteDiscarded ].
	queue probes answer: aToken at: log reading
]

{ #category : #staging }
TesseraHome >> answersProbe: anAnswer of: anOid [
	"Whether anAnswer, a reply to a probe naming anOid, answers it (§1.2 rule 8, 'Answered or failed': either reply rule 5 gives a fetch of limit zero; rule 4; TM5's slice 5d2): an answer with no members whose signed statement verifies as a stager verifies one (verifiedBundle:staging:fetch:) — the object's size and flag, or the fact of a mutable one —, or a statement that nothing is published under anOid, which has no signed form and verifies by lineage and timeline alone, as received from the supplier itself: of anOid's home, this replica's timeline and its recovery lineage. A statement of another lineage or timeline answers no probe."
	(anAnswer isKindOf: TesseraBundle) ifFalse: [ ^ false ].
	anAnswer hasObjects ifTrue: [ ^ anAnswer members isEmpty and: [ (self verifiedBundle: anAnswer staging: nil fetch: { anOid. #test }) notNil ] ].
	^ anAnswer kind = #nothingPublished
		and: [ anAnswer home = (TesseraOids homeOf: anOid)
		and: [ anAnswer timeline = configuration timeline
		and: [ anAnswer lineage = self lineage ] ] ]
]

{ #category : #staging }
TesseraHome >> probeDeadline: aToken [
	"The deadline of the probe named aToken, one staging deadline after its sending (§1.2 rule 8, 'Answered or failed'; TM5's slice 5d2): a probe still on its way fails now, whatever object it named. While this replica leads, another probe of its home is sent at once where an attempt for that home asks for one: an attempt queued that declares an object of it whose range the leader holds (knownFetchHomesOf:; TESSERA v1.6, slice 5m) — waiting for a place or staging —, as rule 8's 'When' requires, or one shed for it while the probe was on its way, which rule 8 allows ('It MAY send probes at other times'), each naming that attempt's object. So the evidence stays recent while the home cannot be reached, and once it can answer, the probe on its way then ends within a deadline of its sending and the probe after it is answered: shedding for it ends no later than one deadline after it can answer, and the time of that probe ('What follows'). Then the attempts waiting for a place that the failure is evidence against are shed (stageWaiting). A probe that has ended — answered — is not looked at."
	| probe home var found named |
	probe := queue probes probeOfToken: aToken.
	home := queue probes fail: aToken at: log reading.
	(home isNil or: [ leaderTerm isNil ]) ifTrue: [ ^ self ].
	found := nil.
	queue stagingGroups do: [ :each |
		(found isNil and: [ each staging isComplete not ]) ifTrue: [
			found := (self knownFetchHomesOf: each staging) detect: [ :pair | pair first = home ] ifNone: [ nil ] ] ].
	named := found
		ifNil: [ queue probes shedOidOf: home since: (probe at: 3) ]
		ifNotNil: [ found last ].
	named ifNotNil: [ self probe: home naming: named at: log reading ].
	self stageWaiting
]

{ #category : #staging }
TesseraHome >> probeReport [
	"What this replica's probes did while it led, leader memory (TesseraProbes report; §1.2 rule 8; TM5's slice 5d2): { probes sent. answered. failed. attempts shed }."
	^ queue probes report
]

{ #category : #staging }
TesseraHome >> shedRecords [
	"The last 256 attempts this replica shed early, oldest first (TesseraProbes shedRecords; §1.2 rule 8; TM5's slice 5d2): each { at. home. failedAt } on its timer, in microseconds."
	^ queue probes shedRecords
]

{ #category : #applying }
TesseraHome >> noteSlotEntry: isPublication [
	"An entry that took the slot of serialized admission was applied: one more of the home's state-dependent entries, and whether it was an observation of publication (§2.3, 'Within two entries': the next entry is an observation unless the preceding one was; TM5's slice 5e1)."
	slotEntries := slotEntries + 1.
	lastWasPublication := isPublication
]

{ #category : #publication }
TesseraHome >> holdPublicationRequest: aDelivery [
	"A request of another home's leader for an observation of publication (TesseraObservationRequest; §2.3, 'Observations of publication'): it takes no position and is never QueueFull; the latest request of each requester is kept, an earlier one dropped unanswered, since its requester sends another only once the channel of the first has closed (§2.3, 'No queue', 'One request at a time'). One of another timeline, or that is no such request, is answered malformed (TM5's slice 5e1). The positions the attempt queue holds at its receipt are kept with it, for a run under load (§7.2 L2304; TM5's slice 5e5a)."
	| request |
	request := aDelivery first.
	((request isKindOf: TesseraObservationRequest) and: [ request timeline = configuration timeline ]) ifFalse: [
		^ self answer: (aDelivery at: 3) with: (TesseraResponse malformed: 'not a request for an observation of publication in this timeline') ].
	queue publications hold: request delivery: (aDelivery at: 3) entries: slotEntries positions: queue size at: log reading
]

{ #category : #publication }
TesseraHome >> observePublication [
	"An observation of publication takes the slot (§2.3): one OBP at the revision it will be applied at (TesseraHomeEntries publicationHome:revision:, log type publicationObservation — §2.1's PublicationObservation, which records its revision alone, TESSERA v1.6 L918 and L923, slice 5o; nextRevision, past the ticks appended ahead of it) answers every request held, from every home (§2.3, 'Coalesced'), each OID's answer read from the state at that revision once the entry is applied — whether an OID is spent depends on the term of the entry applied last (§1.1.1) — (publicationAnswerTo:). A leadership lost while the entry waits, or an entry the voter's store has no room for, answers each with a redirect, its channel closed, and its requester sends it again (§2.3, 'One request at a time'); for want of room the home also asks for some (askForRoom; TM6's slice 6i2). A crash point may end the turn before the replies (TM5's slice 5e1)."
	| held answers |
	held := queue publications takeAll.
	answers := [ [ self commit: (TesseraTce encode: (TesseraHomeEntries publicationHome: configuration home revision: self nextRevision)) type: #publicationObservation.
			queue publications noteObservation: revision of: held entries: slotEntries.
			held collect: [ :each | { each at: 2. self publicationAnswerTo: each first } ] ]
			on: TesseraLeadershipLost
			do: [ :e |
				leaderTerm := nil.
				e return: (held collect: [ :each | { each at: 2. TesseraResponse redirect: log leaderHint } ]) ] ]
		on: TesseraLogExhausted
		do: [ :e |
			self askForRoom.
			e return: (held collect: [ :each | { each at: 2. TesseraResponse redirect: log leaderHint } ]) ].
	self crashPoint: #beforeReply.
	answers do: [ :each | self answer: each first with: each last ]
]

{ #category : #publication }
TesseraHome >> publicationAnswerTo: aRequest [
	"The answer of the observation just applied to aRequest: for each OID it names, in its order, what the state at this revision shows (publicationOf:), with this home, its lineage, timeline and revision (TesseraObservationAnswer); the answering machine's credential is attached on the way (TesseraWorld reply:delivery:replica:incarnation:; TM5's slice 5e1)."
	^ TesseraObservationAnswer
		home: configuration home
		lineage: self lineage
		timeline: configuration timeline
		revision: revision
		answers: (aRequest oids collect: [ :each | { each. self publicationOf: each } ])
		credential: nil
]

{ #category : #publication }
TesseraHome >> publicationOf: anOid [
	"#published where an object is published under anOid in the applied state, #spent where none is and the OID is spent at the applied position (isSpent:; §1.1.1, 'Spent OIDs'), #unpublished otherwise — an OID outside the home's reservations among them, which it never publishes (§1.2 rule 5; §2.3; TM5's slice 5e1)."
	(versionBytes includesKey: anOid) ifTrue: [ ^ #published ].
	((table isOwnOid: anOid) and: [ self isSpent: (TesseraOids serialOf: anOid) ]) ifTrue: [ ^ #spent ].
	^ #unpublished
]

{ #category : #world }
TesseraHome >> hasWork [
	"Whether the slot has work left: a group that waits ready, or a request for an observation of publication held (TM5's slice 5e1)."
	^ queue hasReady or: [ queue publications isHolding ]
]

{ #category : #publication }
TesseraHome >> publicationReport [
	"The leader's record of the requests for observations of publication it received: { received. observations made. requests replaced } (TesseraPublicationRequests report; TM5's slice 5e1)."
	^ queue publications report
]

{ #category : #publication }
TesseraHome >> publicationRecords [
	"The records of the last 256 observations of publication, each { revision. requests answered. the most slot entries between a request's receipt and the observation. the most ticks between them. the fewest positions the attempt queue held at a receipt } (TesseraPublicationRequests observationRecords; §2.3, 'Within two entries', which counts no tick; §7.2 L2304; TM5's slices 5e1 and 5e5a)."
	^ queue publications observationRecords
]

{ #category : #publication }
TesseraHome >> slotEntries [
	"How many entries that take the slot of serialized admission this replica has applied since it last applied nothing (noteSlotEntry:; TM5's slice 5e1)."
	^ slotEntries
]

{ #category : #'awaiting publication' }
TesseraHome >> isNothingPublished: anAnswer of: anOid [
	"Whether anAnswer, a supplier's reply to a fetch of anOid, states that nothing is published under it in this replica's lineage and timeline at the supplier's revision (TesseraBundle #nothingPublished; §1.2 rule 5): no evidence for a decision, but how an attempt learns that it must await the OID's home."
	^ (anAnswer isKindOf: TesseraBundle)
		and: [ anAnswer kind = #nothingPublished
		and: [ anAnswer home = (TesseraOids homeOf: anOid)
		and: [ anAnswer timeline = configuration timeline
		and: [ anAnswer lineage = self lineage ] ] ] ]
]

{ #category : #'awaiting publication' }
TesseraHome >> observationOidsFor: aHome [
	"What the next request to aHome names, { oids. named. left } (§2.3, 'What a request names'): the OIDs that the stagings await from aHome (TesseraStaging awaitedFrom:), whole attempts in the order of their positions, each OID once, as many attempts as fit in k (oidsAwaitedBy:)."
	^ self oidsAwaitedBy: [ :staging | staging awaitedFrom: aHome ]
]

{ #category : #'awaiting publication' }
TesseraHome >> requestObservations [
	"Send a request for observations of publication to each home that a staging awaits and to which none is outstanding (§2.3, 'The first request, and the next at once'): the first at once when an attempt comes to await a home, the next at once when an answer arrives or the channel of the last closes, if any attempt still awaits from that home an answer the last did not give. No request is sent on a timer."
	| homes |
	homes := OrderedCollection new.
	queue groupsInOrder do: [ :each |
		each staging ifNotNil: [ :staging |
			staging awaitedHomes do: [ :home | (homes includes: home) ifFalse: [ homes add: home ] ] ] ].
	homes do: [ :home | (queue requester isOutstanding: home) ifFalse: [ self requestObservationsOf: home ] ]
]

{ #category : #'awaiting publication' }
TesseraHome >> requestObservationsOf: aHome [
	"Build the next request to aHome (observationOidsFor:) and send it through the port to aHome's leader (observe:home:token:), named by a token of the queue, which orders it among the stagings' passes, so that its answer serves only the stagings that began before it (TesseraStaging beganBefore:; §1.2 rule 5); the requester records it with the attempts it names and those it leaves, at the leader's timer's reading (TM5's slice 5e5b). A port that carries no observation — TM1's one-replica log, a node's process — answers #unsupported, which ends every staging that awaits aHome as an unstaged dependency."
	| built token request |
	built := self observationOidsFor: aHome.
	built first isEmpty ifTrue: [ ^ self ].
	token := queue nextToken.
	request := TesseraObservationRequest requester: configuration home timeline: configuration timeline oids: built first.
	queue requester send: built first to: aHome token: token named: (built at: 2) left: built last at: log reading.
	(log observe: request home: aHome token: token) == #unsupported ifFalse: [ ^ self ].
	queue requester close: token.
	queue groupsInOrder do: [ :each |
		(each staging notNil and: [ (each staging awaitedFrom: aHome) notEmpty ]) ifTrue: [
			each staging endWith: (TesseraResponse notAdmitted: #UnstagedDependency) at: log reading ] ]
]

{ #category : #'awaiting publication' }
TesseraHome >> isObservationAnswer: anAnswer of: aHome [
	"Whether anAnswer answers a request for observations of publication sent to aHome as rule 5 of §1.2 needs: from aHome's leader in this replica's lineage and timeline, on a channel whose peer's credential the floor admits in the role of a replica of aHome's group (role kind 1, the scope the static directory names; §2.3: 'It has no signed form'). One the floor refuses is one the request did not give."
	| group |
	(anAnswer isKindOf: TesseraObservationAnswer) ifFalse: [ ^ false ].
	(anAnswer home = aHome
		and: [ anAnswer lineage = self lineage
		and: [ anAnswer timeline = configuration timeline
		and: [ anAnswer credential notNil ] ] ]) ifFalse: [ ^ false ].
	group := log groupOf: aHome.
	group ifNil: [ ^ false ].
	^ [ | credential |
		credential := TesseraCredential fromSigned: anAnswer credential.
		(floor refuses: credential) not and: [ credential hasRoleKind: 1 scope: group ] ]
		on: TesseraTrustRefused, TesseraEncodingError
		do: [ :e | e return: false ]
]

{ #category : #'awaiting publication' }
TesseraHome >> observed: anAnswer token: aToken [
	"The reply to the request for observations of publication named aToken (§2.3; §1.2 rule 5): discarded where no request is outstanding under it — this replica no longer leads, or the request was ended —, or where the token is a lookup's (lookedUp:token:; TM5's slice 5e4a); an answer that verifies (isObservationAnswer:of:) serves every staging that began before the request was sent (answerStagings:request:) and ends the request, its arrival recorded at the leader's timer's reading with the OIDs the stagings still await from the home after it (TesseraObservationRequester end:at:awaiting:; TM5's slice 5e5b); anything else — a redirect, the channel closed, an answer the floor refuses — closes it. Then the next request to each awaited home goes at once (requestObservations), and a staging that came back from awaiting publication may take a free place (stageWaiting; TM5's slice 5e3a)."
	| request |
	request := queue requester requestOfToken: aToken.
	(request isNil or: [ request first = #authority ]) ifTrue: [ ^ queue noteDiscarded ].
	(self isObservationAnswer: anAnswer of: request first)
		ifTrue: [
			self answerStagings: anAnswer request: aToken.
			queue requester end: aToken at: log reading awaiting: (self observationOidsFor: request first) first size ]
		ifFalse: [ queue requester close: aToken ].
	self requestObservations.
	self stageWaiting
]

{ #category : #'awaiting publication' }
TesseraHome >> answerStagings: anAnswer request: aToken [
	"Give anAnswer, verified, to every staging still in progress that began before its request was sent (TesseraStaging beganBefore:; §1.2 rule 5: 'it serves no attempt that began after'), for each OID it awaits: published, the OID is fetched again at the answer's revision (TesseraStaging published:home:revision:record:); unpublished or spent, the answer is staged as a fact with aToken, its request's token, so that an evaluation of a query serves only the members that arrived before the request was sent (answered:code:home:revision:record:token:; §6.2, 'What an evaluation of a query serves'; TM5's slice 5h2). Each keeps the record of what answered, the credential identity and epoch of the home's leader's machine and the lineage, timeline and revision the answer gave, as the leader's record of its answers does (recordOfAnswer:lineage:timeline:position:; rule 5, 'Records of answers'; TM5's slice 5e4b). Then each staging that holds a place makes its next fetch, or ends #staged once it awaits nothing (fetchNextFor:), the answer's arrival noted for its deadline (answeredIn:); a parked staging that awaits nothing more comes to wait for a place again (queuedAt:; rule 8, 'The wait for a place'; TM5's slice 5e3a)."
	| arrived record |
	arrived := queue nextToken.
	record := self recordOfAnswer: (TesseraCredential fromSigned: anAnswer credential) lineage: anAnswer lineage timeline: anAnswer timeline position: anAnswer revision.
	queue requester noteAnswerFrom: anAnswer home token: aToken record: record.
	queue groupsInOrder do: [ :each | | staging |
		staging := each staging.
		(staging notNil and: [ staging isComplete not and: [ staging beganBefore: aToken ] ]) ifTrue: [
			anAnswer answers do: [ :pair |
				(staging isAwaitingOid: pair first) ifTrue: [
					pair last = #published
						ifTrue: [ staging published: pair first home: anAnswer home revision: anAnswer revision record: record ]
						ifFalse: [ staging answered: pair first code: pair last home: anAnswer home revision: anAnswer revision record: record token: aToken ] ] ].
			staging hasPlace
				ifTrue: [
					staging answeredIn: arrived.
					self fetchNextFor: staging ]
				ifFalse: [ (staging isParked and: [ staging isAwaiting not ]) ifTrue: [ staging queuedAt: log reading ] ] ] ]
]

{ #category : #world }
TesseraHome >> worldObserved: anAnswer token: aToken [
	"The reply to a request for observations of publication this replica sent, as a simulated world delivers it (observed:token:; TM5's slice 5e2), then the baton given back, saying whether it has work; a crash point ends the turn."
	[ self observed: anAnswer token: aToken.
		log yieldServing: self hasWork ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #'staged reads' }
TesseraHome >> unpublishedRead: aQuestion code: aCode home: aHome position: aRevision in: aTurn [
	"Record the decision for a send to, or a test of, an object under whose OID nothing is published in the turn's timeline (§1.2 rule 5, 'The decision'; §1.1.3; TM5's slice 5e2) in the turn, which the commit records even if the application catches the signal, and signal it: Rejected(ObjectGone) where aCode is #spent, Rejected(NotYetPublished) otherwise (R7 reasons 11 and 10), naming the object, aHome and aRevision, the position of the read. No turn is answered false for a flag test of such an object (§7.2 L2239)."
	| reference |
	reference := self referenceOfRead: aQuestion.
	aTurn violation: (aCode = #spent
		ifTrue: [ TesseraRecords objectGone: reference home: aHome position: aRevision ]
		ifFalse: [ TesseraRecords notYetPublished: reference home: aHome position: aRevision ]).
	^ (TesseraUnpublishedRead timeline: reference timeline oid: reference oid) signal: 'a send inside a turn to an object under whose OID nothing is published (TESSERA §1.2 rule 5)'
]

{ #category : #'awaiting publication' }
TesseraHome >> requesterReport [
	"The leader's record of the requests for observations of publication it sent: { sent. answered. closed } (TesseraObservationRequester report; TM5's slice 5e2), its lookups at the identity authority counted apart (lookupReport; TM5's slice 5e4b)."
	^ queue requester report
]

{ #category : #'awaiting publication' }
TesseraHome >> requesterRecords [
	"The last 256 requests for observations of publication and lookups the leader sent, each { token. home or #authority. OIDs named. named. left. sent. answered. awaiting } (TesseraObservationRequester requestRecords; TM5's slices 5e2 and 5e5b): named the attempts it named, each { key digest. OIDs it awaits. of them named. token of its first pass }, left those that awaited and that it did not name, each { key digest. OIDs it awaits }, sent and answered the leader's timer's readings, awaiting the OIDs the stagings still awaited from its destination once its answer had served them, answered and awaiting nil until an answer that verified came."
	^ queue requester requestRecords
]

{ #category : #staging }
TesseraHome >> isLagDecline: anAnswer of: anOid in: aStaging [
	"Whether anAnswer, a supplier's reply to aStaging's fetch of anOid, declines it because the supplier's applied state lags the least revision the fetch named (§1.2 rule 5, 'After an answer shows an OID published': 'A supplier of the home answers it only from an applied state at or above r_obs, and declines it otherwise, and the stager then fetches it from another supplier of the home'; TM5's slice 5e2b): a decline from anOid's home, in this replica's lineage and timeline, at a revision below the highest at which an answer showed an object of that home published (TesseraStaging leastRevisionFor:). Like the statement that nothing is published, it has no signed form and verifies by lineage and timeline alone. Any other decline ends the attempt as an unstaged dependency."
	| home |
	home := TesseraOids homeOf: anOid.
	^ (anAnswer isKindOf: TesseraBundle)
		and: [ anAnswer isDeclined
		and: [ anAnswer home = home
		and: [ anAnswer timeline = configuration timeline
		and: [ anAnswer lineage = self lineage
		and: [ anAnswer revision < (aStaging leastRevisionFor: home) ] ] ] ] ]
]

{ #category : #queue }
TesseraHome >> giveWay [
	"The queue is full: end, unevaluated, the attempt with the latest position that awaits publication holding no staging place (TesseraAttemptQueue latestAwaiting; §6.2, 'A full queue'; TM5's slice 5e3b), and answer whether one did. It records nothing; its group leaves the queue and every member is answered NotAdmitted(QueueFull), a query's Unavailable(QueueFull) (refusal:of:) — the attempt never proposed, so no entry of it may resolve later (§1.4 rule 6 does not forbid NotAdmitted) —, and the stagings that await its OIDs keep theirs."
	| victim refusal |
	victim := queue latestAwaiting.
	victim ifNil: [ ^ false ].
	queue remove: victim.
	refusal := self refusal: #QueueFull of: victim kind.
	victim staging endWith: refusal at: log reading.
	(self every: victim gets: refusal) do: [ :each | self answer: each first with: each last ].
	^ true
]

{ #category : #sessions }
TesseraHome >> endAttemptsUnder: aSession [
	"The leader applied a SessionClose of aSession (§6.2, 'When a session closes'; TM5's slice 5e3c): every attempt in the queue of a key under it — none has proposed, since an attempt leaves the queue for the slot — ends there, unevaluated, recording nothing: its staging gives up its place, the hold recorded, and what it staged, and awaits nothing more (TesseraStaging closedAt:); its group, with every delivery joined to it, joins or becomes the key's group of lookups (TesseraAttemptQueue convertToLookup:), which an observation answers ClosedSession (§1.4 rule 4). A freed place goes to the next that waits (stageWaiting)."
	(queue groupsInOrder select: [ :each | each kind == #attempt and: [ (self sessionOfGroup: each) = aSession ] ]) do: [ :each |
		each staging ifNotNil: [ :staging |
			(staging closedAt: log reading) ifNotNil: [ :record | queue noteHold: record of: each ] ].
		queue convertToLookup: each ].
	self stageWaiting
]

{ #category : #sessions }
TesseraHome >> sessionOfGroup: aGroup [
	"The session of the key of aGroup, an attempt or a group of lookups, read from its head delivery's request (keyFrom:), or nil."
	| key |
	key := self keyFrom: aGroup head first key.
	^ key ifNil: [ nil ] ifNotNil: [ :found | found at: 5 ]
]

{ #category : #'awaiting publication' }
TesseraHome >> oidsAwaitedBy: aBlock [
	"What the next request for observations or the next lookup names, { oids. named. left } (§2.3, 'What a request names'; §1.2 rule 5, 'The lookup': lookups are sent as requests for observations are): the OIDs that aBlock answers for each staging, whole attempts in the order of their positions, each OID once, as many attempts as fit in k (the configuration's observationOids: TesseraProfile observationOids, unless a gate run scales it). Where the next attempt's OIDs do not fit in what is left, the request ends there, unless they are more than k: then it names as many of them as fit, and the requests after it name the rest. named are the attempts the request names, each { key digest. OIDs it awaits. of them named. token of its first pass }, and left those that await and that it does not name, each { key digest. OIDs it awaits }, both in the order of their positions, which the requester's record keeps, so that a run reports what each request named and in which round each attempt was named (TesseraObservationRequester send:to:token:named:left:at:; §2.3, 'Rounds are bounded'; TM5's slice 5e5b)."
	| limit oids named left var ended |
	limit := configuration observationOids.
	oids := OrderedCollection new.
	named := OrderedCollection new.
	left := OrderedCollection new.
	ended := false.
	queue groupsInOrder do: [ :each | | awaited fresh |
		awaited := each staging isNil ifTrue: [ #() ] ifFalse: [ aBlock value: each staging ].
		fresh := awaited reject: [ :oid | oids includes: oid ].
		awaited notEmpty ifTrue: [
			(ended not and: [ oids size + fresh size <= limit ])
				ifTrue: [
					oids addAll: fresh.
					named add: { each keyDigest. awaited size. awaited size. each staging began } asReadOnlyCopy ]
				ifFalse: [
					(ended not and: [ fresh size > limit ])
						ifTrue: [ | room |
							room := limit - oids size.
							oids addAll: (fresh copyFrom: 1 to: room).
							named add: { each keyDigest. awaited size. awaited size - fresh size + room. each staging began } asReadOnlyCopy ]
						ifFalse: [ left add: { each keyDigest. awaited size } asReadOnlyCopy ].
					ended := true ] ] ].
	^ { oids asArray asReadOnlyCopy. named asArray asReadOnlyCopy. left asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #lookups }
TesseraHome >> noteLookupsFor: aStaging [
	"The staging awaits a lookup at the identity authority of each OID of its work whose range neither the leader's records nor this home's state holds (§1.2 rule 5, 'An OID that no home holds', L453: 'Where neither holds a range for the OID, it looks the OID up at the authority'; TM5's slice 5e4a; TESSERA v1.6, slice 5m: routed by rangeOf:, never by the OID's key, ADR-T01 finding 10), and of each OID a record names as this home's that its state does not hold yet (a range reserved to it after it began): moved at once, before any probe or fetch of the pass (TesseraStaging takeLookupsWhere:), and a lookup is sent where none is outstanding (requestLookups)."
	(aStaging takeLookupsWhere: [ :oid | | range |
		range := self rangeOf: oid.
		range isNil or: [ range first = configuration home ] ]) ifTrue: [ self requestLookups ]
]

{ #category : #lookups }
TesseraHome >> requestLookups [
	"Send the identity authority the next lookup, where none is outstanding (§1.2 rule 5, 'The lookup': one outstanding from a staging home at a time, naming whole attempts in the order of their positions, the first at once when an attempt comes to await one and the next at once when an answer arrives; TM5's slice 5e4a): the OIDs the stagings await a lookup of (TesseraStaging awaitedLookups; oidsAwaitedBy:), recorded by the requester under the destination #authority, with the attempts it names and those it leaves (TM5's slice 5e5b). A port that carries no lookup answers #unsupported, which ends every staging that awaits one as an unstaged dependency."
	| built token |
	(queue requester isOutstanding: #authority) ifTrue: [ ^ self ].
	built := self oidsAwaitedBy: [ :staging | staging awaitedLookups ].
	built first isEmpty ifTrue: [ ^ self ].
	token := queue nextToken.
	queue requester send: built first to: #authority token: token named: (built at: 2) left: built last at: log reading.
	(log lookUp: built first token: token) == #unsupported ifFalse: [ ^ self ].
	queue requester close: token.
	queue groupsInOrder do: [ :each |
		(each staging notNil and: [ each staging awaitedLookups notEmpty ]) ifTrue: [
			each staging endWith: (TesseraResponse notAdmitted: #UnstagedDependency) at: log reading ] ]
]

{ #category : #'awaiting publication' }
TesseraHome >> isLookupAnswer: anAnswer [
	"Whether anAnswer may answer a lookup (§1.2 rule 5, 'The lookup': 'received on a secure channel from a machine in the role of identity authority, and from no other'; 'A lookup that finds an OID in no reserved range': an answer from any other machine is refused, and no fact is staged from it; TM5's slice 5e4a): a TesseraLookupAnswer from a machine whose credential holds the role of identity authority (role 2, edition 18 R9.3) and is not refused by my floor."
	(anAnswer isKindOf: TesseraLookupAnswer) ifFalse: [ ^ false ].
	^ (floor refusesCredentialRecord: anAnswer peer) not and: [ anAnswer peer hasRole: TesseraTrustRecords identityAuthority ]
]

{ #category : #lookups }
TesseraHome >> lookedUp: anAnswer token: aToken [
	"The reply to a lookup this replica sent (TM5's slice 5e4a): an answer that verifies (isLookupAnswer:) serves the stagings (answerLookups:request:) and ends the lookup, its arrival recorded with the OIDs still awaiting a lookup after it (TesseraObservationRequester end:at:awaiting:; TM5's slice 5e5b); anything else — a closed channel, an answer of a machine not in the role of identity authority — closes it, and the lookup is sent again at once. The next lookup and the places follow."
	| request |
	request := queue requester requestOfToken: aToken.
	(request isNil or: [ request first ~= #authority ]) ifTrue: [ ^ queue noteDiscarded ].
	(self isLookupAnswer: anAnswer)
		ifTrue: [
			self answerLookups: anAnswer request: aToken.
			queue requester end: aToken at: log reading awaiting: (self oidsAwaitedBy: [ :staging | staging awaitedLookups ]) first size ]
		ifFalse: [ queue requester close: aToken ].
	self requestLookups.
	self stageWaiting
]

{ #category : #lookups }
TesseraHome >> answerLookups: anAnswer request: aToken [
	"Give anAnswer, verified, to every staging in progress that began before its lookup was sent (§1.2 rule 5, 'The lookup': it is made after the attempt's staging began; TesseraStaging beganBefore:; TM5's slice 5e4a): each OID it names that the staging awaits is answered (TesseraStaging lookedUp:home:ownHome:record:token:), a range of another home putting it back to be fetched from that home, none staging the fact with aToken, the lookup's token (§6.2, 'What an evaluation of a query serves'; TM5's slice 5h2), with the record of what answered — the credential identity and epoch of the authority's machine, and no lineage, timeline or position, which a lookup in Phase 0 does not give —, which the leader's record of its answers keeps too (rule 5, 'Records of answers'; TM5's slice 5e4b). A range of another home is cached with that record (TesseraRangeCache; L453: 'An answer that names a home is cached and used as any other'; TESSERA v1.6, slice 5m). A range reserved to this home is nothing to fetch: its OID is staged as one in no range, for which the decision at the serialization point reads this home's state first (L456), and which this home gives out only from ranges its state holds. A staging in a place takes the answer as one of its pass (answeredIn:, so that a fetch it leads to and its deadline do not refuse it, §1.2 rule 5, 'Not a fetch, and not bounded by the deadline') and goes on fetching; a parked one that awaits nothing more waits for a place again."
	| arrived record |
	arrived := queue nextToken.
	record := self recordOfAnswer: anAnswer peer lineage: nil timeline: nil position: nil.
	queue requester noteAnswerFrom: #authority token: aToken record: record.
	anAnswer answers do: [ :pair |
		(pair last notNil and: [ pair last first ~= configuration home ]) ifTrue: [ queue ranges add: pair last record: record ] ].
	queue groupsInOrder do: [ :each | | staging |
		staging := each staging.
		(staging notNil and: [ staging isComplete not and: [ staging beganBefore: aToken ] ]) ifTrue: [
			anAnswer answers do: [ :pair | | home |
				home := (pair last isNil or: [ pair last first = configuration home ]) ifTrue: [ nil ] ifFalse: [ pair last first ].
				(staging isAwaitingLookup: pair first) ifTrue: [ staging lookedUp: pair first home: home ownHome: configuration home record: record token: aToken ] ].
			staging hasPlace
				ifTrue: [
					staging answeredIn: arrived.
					self fetchNextFor: staging ]
				ifFalse: [ (staging isParked and: [ staging isAwaiting not ]) ifTrue: [ staging queuedAt: log reading ] ] ] ]
]

{ #category : #world }
TesseraHome >> worldLookedUp: anAnswer token: aToken [
	"The reply to a lookup at the identity authority this replica sent, as a simulated world delivers it (lookedUp:token:; TM5's slice 5e4a), then the baton given back, saying whether it has work; a crash point ends the turn."
	[ self lookedUp: anAnswer token: aToken.
		log yieldServing: self hasWork ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #'awaiting publication' }
TesseraHome >> recordOfAnswer: aCredential lineage: aLineage timeline: aTimeline position: aPosition [
	"The record of an answer of an observation or of a lookup that verified (§1.2 rule 5, 'Records of answers'; TM5's slice 5e4b): the credential identity, suite and epoch of the machine that answered, whose credential, or the record of it, aCredential is, and the lineage, timeline and position the answer gave, nil where it gives none."
	^ TesseraVerificationRecord credential: aCredential identity suite: aCredential suiteNumber epoch: aCredential epoch lineage: aLineage timeline: aTimeline position: aPosition
]

{ #category : #lookups }
TesseraHome >> lookupReport [
	"The leader's record of its lookups at the identity authority: { sent. answered. closed }, apart from its requests for observations (requesterReport; TesseraObservationRequester lookupReport; TM5's slice 5e4b)."
	^ queue requester lookupReport
]

{ #category : #'awaiting publication' }
TesseraHome >> answerRecords [
	"The leader's records of the answers to its requests for observations and its lookups that verified, the last 256 in the order they arrived, each { token. home or #authority. credential identity. epoch. position }: the credential and epoch that answered, and the position where there is one (§7.2 L2296; §1.2 rule 5, 'Records of answers'; TesseraObservationRequester answerRecords; TM5's slice 5e4b). Leader memory, encoded nowhere."
	^ queue requester answerRecords
]

{ #category : #staging }
TesseraHome >> raiseFloor: aFloor [
	"A floor statement reaches this replica (§6.5.3; §1.2 rule 5, 'Verification records', 'When the floor refuses one'; §7.2 L2294, L2324; TM5's slice 5e4b): of a higher sequence than mine, and withdrawing nothing that mine refuses, it becomes the floor everything is verified under from now on; one of no higher sequence is ignored, and one of a higher sequence that lowers the epoch or withdraws a revocation is refused, my floor staying as it is (TesseraFloor replacing:; TM7's slice 7b). The leader's cache drops every entry whose record names a credential aFloor refuses (TesseraStagingCache dropRefusedBy:; T51; TM5's slice 5f), and its cache of ranges every range a lookup's answer under such a credential named (TesseraRangeCache dropRefusedBy:; L465: 'A lookup's answer that named a home takes with it the range that the leader cached from it'; TESSERA v1.6, slice 5m). Of the attempts in the queue that have not been evaluated — the slot takes a group out of the queue before it evaluates it (serveNext), so that no recorded outcome rests on what is staged —, one that staged a member or a fact under a supplier's credential aFloor refuses ends NotAdmitted(UnstagedDependency), though it had completed (TesseraStaging refusesSupplierUnder:, unstageAt:); otherwise every answer of an observation or a lookup whose credential aFloor refuses is dropped and asked for again, and every OID the attempt knew the home of from a range dropped is looked up again, the attempt keeping its position and holding no place for the wait (TesseraStaging dropAnswersRefusedBy:ranges:at:). The new requests and lookups go at once. Under the open suite (TS-0) the floor's signature is not checked, as the configuration's is not (TM7)."
	| next dropped |
	next := [ aFloor replacing: floor ] on: TesseraTrustRefused do: [ :e | e return: floor ].
	next == floor ifTrue: [ ^ self ].
	floor := next.
	verified := Set new.
	queue cache dropRefusedBy: floor.
	dropped := queue ranges dropRefusedBy: floor.
	queue groupsInOrder do: [ :each | | staging |
		staging := each staging.
		(staging notNil and: [ staging isComplete not or: [ staging isStaged ] ]) ifTrue: [
			(staging refusesSupplierUnder: floor)
				ifTrue: [ staging unstageAt: log reading ]
				ifFalse: [ (staging dropAnswersRefusedBy: floor ranges: dropped at: log reading) ifNotNil: [ :hold | queue noteHold: hold of: each ] ] ] ].
	self requestObservations.
	self requestLookups.
	self stageWaiting
]

{ #category : #world }
TesseraHome >> worldRaiseFloor: someFloorBytes [
	"A simulated world hands this replica a floor statement that the issuer signed (TesseraWorld raiseFloor:; TM5's slice 5e4b): installed where it may replace mine (raiseFloor:); a statement that is not a floor changes nothing."
	[ | next |
		next := [ TesseraFloor fromSigned: someFloorBytes ] on: TesseraTrustRefused, TesseraEncodingError do: [ :e | e return: nil ].
		next ifNotNil: [ self raiseFloor: next ].
		log yieldServing: self hasWork ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #'elapsed time' }
TesseraHome >> wakeWhileEntryWaits: aToken [
	"A wake of the ledger's schedule, { epoch. offset }, that fell due while this replica's turn waits for its entry's commit (commit:type:): as wake: does, commit a tick at the offset while something waits (keepsTicking) — the voter appends it only as leader — and ask for the next wake, since a tick takes no part in the slot and may be proposed while an entry of the home is unresolved (§1.2, §1.5; §7.2 L2304's repeat with commits slowed; TM5's slice 5e5a). The tick stands in the log after the entry and before the next one, whose revision counts it (proposeTick, nextRevision). What takes the slot — the retirements and compactions the tick may make due — waits for the entry, and is taken before the slot's next group (TesseraAttemptQueue noteWorkDue, serveNext). Otherwise waiting has ended (endWaiting), and no wake follows."
	(waiting and: [ aToken first = tickEpoch ]) ifFalse: [ ^ self ].
	(leaderTerm notNil and: [ self keepsTicking ]) ifFalse: [ ^ self endWaiting ].
	tickOffset := aToken last.
	self proposeTick.
	self wakeNext.
	queue noteWorkDue
]

{ #category : #'elapsed time' }
TesseraHome >> takeDueWork [
	"Commit the certifications received that wait for room in the store (commitCertified; TM6's slice 6c), retire what a passed delay covers (retireDue), then compact the closed sessions whose conditions hold (compactDue), after a tick (wake:, or serveNext after wakeWhileEntryWaits:), an observation of publication that is due taking the slot before each of their entries (observeIfDue); a leadership lost on the way ends the term's waiting."
	[ self commitCertified.
		self retireDue.
		self compactDue ] on: TesseraLeadershipLost do: [ :e |
		leaderTerm := nil.
		waiting := false.
		e return: 0 ]
]

{ #category : #publication }
TesseraHome >> observeIfDue [
	"Where the leader holds a request for an observation of publication and its preceding state-dependent entry was none, the entry it chooses next is an observation (§2.3, 'Within two entries'): before a retirement or a compaction takes the slot (retireDue, compactDue), as before a group does (serveNext). Retirement and session closure are state-dependent entries (§1.2), counted as the others are (apply:at:); TM5's slice 5e5a."
	(queue publications isHolding and: [ lastWasPublication not ]) ifTrue: [ self observePublication ]
]

{ #category : #'elapsed time' }
TesseraHome >> proposeTick [
	"Have the voter, as leader, append a tick of the home's ledger (§1.5), nobody waiting for its commit, and keep its position, so that the entry this leader proposes next names the revision it will be applied at (TesseraAttemptQueue noteAhead:after:, nextRevision; TM5's slice 5e5a)."
	self noteAhead: [ log proposeTickFor: configuration home ]
]

{ #category : #applying }
TesseraHome >> nextRevision [
	"The revision at which the entry this leader proposes now will be applied (decision T17: every applied entry of the home advances it): one past the applied revision and past each entry of the home that its voter appended ahead of the slot in this term and that is not applied yet — ticks and inclusion records, which nobody waits for (proposeTick, qualify:; TesseraAttemptQueue aheadAfter:term:). An entry that records its revision — an observation of publication, a status observation, a strict query's, a turn's rejection naming the revision it is recorded at — names this one (TM5's slice 5e5a: with ticks proposed while an entry waits, one may stand between that entry and the next)."
	^ revision + 1 + (queue aheadAfter: appliedIndex term: leaderTerm)
]

{ #category : #staging }
TesseraHome >> stage: anAnswer fetch: aWork limit: aLimit in: aStaging [
	"Stage a supplier's answer to the fetch aWork { oid. kind }, made with the byte limit aLimit, verified first (verifiedBundle:staging:fetch:; §1.2 rule 4), and answer nil, or the refusal that ends the attempt: every member as a staged object, a mutable root's fact, an immutable root's size for a declaration for testing (rule 5, 'Staged facts'), with the statement's verification record, each kept in the leader's cache too where the configuration gives it room (TesseraStagingCache keepMember:bytes:record:, keepFact:fact:record:; rule 8, 'An optional cache'; TM5's slice 5f); then each omission — another home's object fetched in turn, one of this home walked in its applied state for what it reaches in other homes (rule 5). Members that come to more than aLimit, each at its encoded size and the fact charge, fail the answer (rule 5, 'Closure bundles'). A verified size of an object a read declaration covers, not yet staged, which with the fact charge passes what the bound has left, ends the attempt with NotAdmitted(LimitExceeded(stagedBytes)) (rule 6: only such a statement establishes it); one that passes aLimit only, a share of what the bound had left (TesseraStaging limitFor:window:; TM5's slice 5e5c), has the root fetched again first with a limit no smaller (TesseraStaging need:bytes:kind:); one that fitted aLimit answers a read with no bytes, and ends it as an unstaged dependency. A reply that nothing is published under the OID (isNothingPublished:of:) has the staging await the OID's home for it (TesseraStaging noteUnpublished:home:; rule 5, 'When an attempt comes to wait'; TM5's slice 5e2). A supplier that declines because it lags the least revision the fetch named (isLagDecline:of:in:) has the fetch made again of the home's next supplier (TesseraStaging declined:kind:; rule 5, 'After an answer shows an OID published'; TM5's slice 5e2b). Neither reply is kept in the cache, which decides nothing. An answer that fails verification, or another decline, ends it with NotAdmitted(UnstagedDependency) (rule 3)."
	| record cache |
	(self isNothingPublished: anAnswer of: aWork first) ifTrue: [
		aStaging noteUnpublished: aWork first home: (TesseraOids homeOf: aWork first).
		^ nil ].
	(self isLagDecline: anAnswer of: aWork first in: aStaging) ifTrue: [
		aStaging declined: aWork first kind: aWork last.
		^ nil ].
	((anAnswer isKindOf: TesseraBundle) and: [ anAnswer hasObjects ]) ifFalse: [ ^ TesseraResponse notAdmitted: #UnstagedDependency ].
	record := self verifiedBundle: anAnswer staging: aStaging fetch: aWork.
	record ifNil: [ ^ TesseraResponse notAdmitted: #UnstagedDependency ].
	(anAnswer members inject: 0 into: [ :sum :each | sum + each size + TesseraProfile factCharge ]) > aLimit ifTrue: [
		^ TesseraResponse notAdmitted: #UnstagedDependency ].
	aWork last = #read ifTrue: [
		(anAnswer items detect: [ :each | each first = 3 ] ifNone: [ nil ]) ifNotNil: [ :size | | needed |
			needed := (size at: 4) + TesseraProfile factCharge.
			(aStaging isStagedOid: (size at: 2)) ifTrue: [ ^ TesseraResponse notAdmitted: #UnstagedDependency ].
			needed > aStaging remaining ifTrue: [ ^ TesseraResponse notAdmitted: #'LimitExceeded(stagedBytes)' ].
			needed <= aLimit ifTrue: [ ^ TesseraResponse notAdmitted: #UnstagedDependency ].
			aStaging need: (size at: 2) bytes: needed kind: aWork last.
			^ nil ] ].
	cache := queue cache.
	anAnswer items do: [ :each |
		each first = 2 ifTrue: [
			aStaging stageFact: (each at: 2) fact: #mutable record: record.
			cache keepFact: (each at: 2) fact: #mutable record: record ].
		each first = 3 ifTrue: [ | fact |
			fact := { #immutable. each at: 4 } asReadOnlyCopy.
			aStaging stageFact: (each at: 2) fact: fact record: record.
			cache keepFact: (each at: 2) fact: fact record: record ] ].
	anAnswer members do: [ :each | | oid |
		oid := TesseraObjectVersions oidOf: (TesseraTce decode: each).
		aStaging stageMember: oid bytes: each record: record.
		cache keepMember: oid bytes: each record: record ].
	anAnswer omitted do: [ :each |
		(table isOwnOid: each)
			ifTrue: [ (self foreignReferencesFrom: each) do: [ :oid | aStaging want: oid kind: #read ] ]
			ifFalse: [ aStaging want: each kind: #read ] ].
	^ nil
]

{ #category : #'awaiting publication' }
TesseraHome >> parkedMemory [
	"What the stagings that await publication keep, their places given up, leader memory: { key digest. homes with a revision. OIDs awaited. answers kept } each (TesseraAttemptQueue parkedMemory; TM5's slice 5e6, §7.2 L2316: one revision for the home a chain's members are fetched from, and nothing for each member)."
	^ queue parkedMemory
]

{ #category : #staging }
TesseraHome >> stagedFromCache: aWork in: aStaging [
	"Whether the item of work aWork { oid. kind } was staged from the leader's cache in place of a fetch (§1.2 rule 8, 'An optional cache': 'MAY stage a later attempt from them in place of a fetch'; TesseraStagingCache; TM5's slice 5f): where the cache keeps it under a record that names this replica's recovery lineage and timeline, rule 4 for the turn (Phase 0 has one timeline and no fork), and, for reading, where its member fits what the bound has left less the limits of the fetches on their way (TesseraStaging unreserved), as a fetch's members must. For testing, a fact, or a member as the fact of its size, at one fact charge; for reading, a mutable object's fact, or a member at its encoded size and the fact charge, whose references are then wanted as a bundle's omissions are — another home's object, found or fetched in turn, one of this home walked in its applied state (stage:fetch:limit:in:) — and looked up where no home holds them (noteLookupsFor:). What it stages is what a fetch would have staged, with the record of the statement that once covered it, so that the bytes the bound counts and every decision are the same ('A cache changes no outcome and no count'). Otherwise the fetch is made as without a cache, so that a refusal LimitExceeded(stagedBytes) always rests on a supplier's report, and a silent supplier ends the attempt as an unstaged dependency (§7.2 L2226)."
	| cache fact member |
	cache := queue cache.
	cache isEnabled ifFalse: [ ^ false ].
	fact := cache factOf: aWork first kind: aWork last lineage: self lineage timeline: configuration timeline.
	fact ifNotNil: [
		aStaging stageFact: aWork first fact: fact first record: fact last.
		cache noteHit.
		^ true ].
	aWork last = #read ifFalse: [ ^ false ].
	member := cache memberOf: aWork first lineage: self lineage timeline: configuration timeline.
	(member notNil and: [ member first size + TesseraProfile factCharge <= aStaging unreserved ]) ifFalse: [ ^ false ].
	aStaging stageMember: aWork first bytes: member first record: member last.
	cache noteHit.
	(TesseraObjectVersions referencesOf: (TesseraTce decode: member first)) do: [ :each |
		(table isOwnOid: each)
			ifTrue: [ (self foreignReferencesFrom: each) do: [ :oid | aStaging want: oid kind: #read ] ]
			ifFalse: [ aStaging want: each kind: #read ] ].
	self noteLookupsFor: aStaging.
	^ true
]

{ #category : #staging }
TesseraHome >> mayStageFromCache: aStaging home: aHome [
	"Whether the leader's cache could stage all that aStaging, which waits for a place, declares at aHome, without a fetch from it (§1.2 rule 8, 'Early shedding': 'Not from a cache. The leader cannot stage what the attempt declares at B from verified entries that it already holds'; TM5's slice 5f): every item of its work of aHome kept as stagedFromCache:in: would stage it — for testing a fact or a member, for reading a mutable object's fact or a member —, every object of aHome that those members reach, directly or through this home's applied state, kept as well, and the members together fitting what the bound has left. Objects of other homes are fetched from them, whose own probes decide for them."
	| cache waiting seen var bytes |
	cache := queue cache.
	cache isEnabled ifFalse: [ ^ false ].
	waiting := OrderedCollection new.
	waiting addAll: (aStaging workOf: aHome).
	seen := Dictionary new.
	bytes := 0.
	[ waiting isEmpty ] whileFalse: [ | item known |
		item := waiting removeFirst.
		known := seen at: item first ifAbsent: [ nil ].
		(known = #read or: [ known = item last ]) ifFalse: [ | entry |
			seen at: item first put: item last.
			entry := cache peek: item first lineage: self lineage timeline: configuration timeline.
			entry ifNil: [ ^ false ].
			entry first = #member
				ifTrue: [
					item last = #read ifTrue: [
						bytes := bytes + (entry at: 2) size + TesseraProfile factCharge.
						(TesseraObjectVersions referencesOf: (TesseraTce decode: (entry at: 2))) do: [ :each |
							(table isOwnOid: each)
								ifTrue: [ (self foreignReferencesFrom: each) do: [ :oid | (TesseraOids homeOf: oid) = aHome ifTrue: [ waiting add: { oid. #read } ] ] ]
								ifFalse: [ (TesseraOids homeOf: each) = aHome ifTrue: [ waiting add: { each. #read } ] ] ] ] ]
				ifFalse: [ (item last = #test or: [ (entry at: 2) = #mutable ]) ifFalse: [ ^ false ] ] ] ].
	^ bytes <= aStaging remaining
]

{ #category : #staging }
TesseraHome >> cacheReport [
	"What the leader's cache holds and did, { entries. bytes. hits. kept. evicted. dropped } (TesseraStagingCache report; §7.2 L2252: a run reports whether a retry was staged from a cache; TM5's slice 5f). Leader memory, encoded nowhere."
	^ queue cache report
]

{ #category : #staging }
TesseraHome >> evictCache [
	"Evict every entry of the leader's cache, as the leader may at any time (§1.2 rule 8: 'The leader MAY evict any entry that no attempt holds, at any time'; §7.2 L2328: 'Evict every entry that no attempt holds, at arbitrary points'; TM5's slice 5f): no attempt holds one, since a staging keeps its own bytes and record of what it staged. Answers how many were evicted."
	^ queue cache evictAll
]

{ #category : #staging }
TesseraHome >> unstagedOfDeclared: someDeclared staging: aStaging [
	"Whether a dependency of someDeclared, a binding's or a query's declared dependencies, needs staging that aStaging does not hold, at the serialization point (§1.2 rule 3; step 3 of serialized admission): an object of another home declared for testing without a staged fact or object, or a member of another home that a declared closure reaches — through this home's applied state, read now, and through the members staged — neither staged as an object nor answered for by the fact that it is mutable. A declared root of this home published after the staging began, whose closure reaches another home, is such a case: the retry stages that member."
	| waiting seen |
	waiting := OrderedCollection new.
	seen := Dictionary new.
	someDeclared do: [ :each | | oid |
		oid := (each at: 2) at: 3.
		(self isOwnReference: (each at: 2))
			ifTrue: [ each first = 1 ifTrue: [ waiting addAll: (self foreignReferencesFrom: oid) ] ]
			ifFalse: [
				each first = 1
					ifTrue: [ waiting add: oid ]
					ifFalse: [ (aStaging notNil and: [ aStaging covers: oid kind: #test ]) ifFalse: [ ^ true ] ] ] ].
	[ waiting isEmpty ] whileFalse: [ | oid |
		oid := waiting removeFirst.
		(seen includesKey: oid) ifFalse: [ | bytes |
			seen at: oid put: true.
			(aStaging notNil and: [ aStaging covers: oid kind: #read ]) ifFalse: [ ^ true ].
			bytes := aStaging memberBytesOf: oid.
			bytes ifNotNil: [
				(TesseraObjectVersions referencesOf: (TesseraTce decode: bytes)) do: [ :ref |
					(table isOwnOid: ref)
						ifTrue: [ waiting addAll: (self foreignReferencesFrom: ref) ]
						ifFalse: [ waiting add: ref ] ] ] ] ].
	^ false
]

{ #category : #queue }
TesseraHome >> refusal: aReason of: aKind [
	"How an attempt of aKind that ends unevaluated for aReason is answered: a query Unavailable(aReason), since a query that cannot be served is given no answer and consumes no key (§2.3, 'Queries that read across homes': 'Neither is an answer'; TM5's slice 5h1); a keyed request NotAdmitted(aReason) (§1.4)."
	aKind == #query ifTrue: [ ^ TesseraResponse unavailable: aReason ].
	^ TesseraResponse notAdmitted: aReason
]

{ #category : #staging }
TesseraHome >> declaredOf: aDelivery [
	"The declared dependencies of a delivery { request. operation. delivery } (§1.2 rule 2; edition 18 R6), or nil where it is malformed: a strict query's, the fifth element of its QUERY (§2.3, 'Queries that read across homes'; TM5's slice 5h1), or a keyed request's, the sixth of its BIND."
	| record |
	record := (aDelivery at: 2) = #query:
		ifTrue: [ self queryFrom: aDelivery first ]
		ifFalse: [ self bindingFrom: aDelivery first binding ].
	record ifNil: [ ^ nil ].
	^ (aDelivery at: 2) = #query:
		ifTrue: [ record at: 5 ]
		ifFalse: [ record at: 6 ]
]

{ #category : #admission }
TesseraHome >> refusalOfDeclared: someDeclared staging: aStaging [
	"Step 3 of serialized admission for the declared dependencies someDeclared, a binding's or a query's, at the serialization point (§1.2 rules 3 and 6): the response that ended the attempt's staging — NotAdmitted(LimitExceeded(stagedBytes)) or NotAdmitted(UnstagedDependency) —; NotAdmitted(UnstagedDependency) where a dependency that needs staging is not staged (unstagedOfDeclared:staging:), as on a port that carries no fetch; otherwise nil. A declared object of the turn's own home needs nothing, unless its closure reaches another home. A query answers the reason as Unavailable (query:references:staging:)."
	(aStaging notNil and: [ aStaging isComplete and: [ aStaging isStaged not ] ]) ifTrue: [ ^ aStaging outcome ].
	(self unstagedOfDeclared: someDeclared staging: aStaging) ifTrue: [ ^ TesseraResponse notAdmitted: #UnstagedDependency ].
	^ nil
]

{ #category : #evaluating }
TesseraHome >> checkNoMutationIn: aTurn [
	"A query that stored into a published object, or into its copy of a staged object of another home, which is deeply immutable, stops (R5.6; §1.1.4: a send from outside any turn 'is never a mutation')."
	| changed |
	changed := [ self changedVersionsOf: self writtenPublished ] on: TesseraEncodingError do: [ :e | e return: #(#unencodable) ].
	changed isEmpty ifFalse: [ ^ TesseraNotAdmitted new signal: 'MutationRequiresRequest' ].
	aTurn copies ifNil: [ ^ self ].
	(aTurn copies keys anySatisfy: [ :oid | self is: (aTurn copies at: oid) changedSince: (aTurn originals at: (aTurn copies at: oid)) ])
		ifTrue: [ ^ TesseraNotAdmitted new signal: 'MutationRequiresRequest' ]
]

{ #category : #evaluating }
TesseraHome >> queryAnswerTo: aQuestion in: aTurn [
	"In a strict query (R5.6; §1.1.3, 'Context'): a send to an object of another home, or to one named by a reference, is decided from what was staged for the query's attempt (stagedRead:in:; §2.3, 'Queries that read across homes'; TM5's slice 5h1) — except a publishing primitive, since a query never publishes —; the flag test is answered, a staged copy's too; an outbox instruction or a publishing primitive is MutationRequiresRequest."
	(aQuestion isKindOf: TesseraStagedRead) ifTrue: [
		aQuestion selector == #publishDeeplyImmutable ifTrue: [ ^ TesseraNotAdmitted new signal: 'MutationRequiresRequest' ].
		^ self stagedRead: aQuestion in: aTurn ].
	(aQuestion isKindOf: TesseraNamedObject) ifTrue: [ ^ self objectNamedBy: aQuestion standIn ].
	(aQuestion isKindOf: TesseraNewObject) ifTrue: [ ^ aQuestion outsideTurn ].
	((aQuestion isKindOf: TesseraImmutability) and: [ aQuestion kind == #test ]) ifTrue: [ ^ self isDeeplyImmutable: aQuestion object in: aTurn ].
	^ TesseraNotAdmitted new signal: 'MutationRequiresRequest'
]

{ #category : #evaluating }
TesseraHome >> perform: aSelector on: aReceiver with: someArguments in: aTurn [
	"A strict query's evaluation in aTurn: { #answer. the result } or { #failure. its REJ }; sends to objects of other homes, the flag test, outbox instructions and publishing primitives are answered by queryAnswerTo:in:, a refusal is signalled once the evaluation has ended (evaluate:answering:in:)."
	^ self evaluate: [ aReceiver perform: aSelector withArguments: someArguments ] answering: [ :n | self deciding: [ self queryAnswerTo: n in: aTurn ] in: aTurn ] in: aTurn
]

{ #category : #evaluating }
TesseraHome >> leaveFromQuery: aQuery arguments: someArguments staging: aStaging [
	"Inside the transaction: evaluate the query in a turn of its own (TesseraTurn) on what aStaging staged for its attempt, or on nothing (nil), under the turn's bounds (bounded:in:, as a request's evaluation; perform:on:with:in:), refuse it where it stored into a published object or into its copy of a staged object (checkNoMutationIn:; R5.6), and leave with its RES, or with its REJ: the first violation of its declarations the turn met (§1.2 rule 7: UndeclaredRead, CrossHomeQuery — R7 reason 3, as a turn's CrossHomeTransaction —, NotYetPublished, ObjectGone), even where the application caught its signal, as a turn's is recorded, or else the failure it ended with (§1.1.4; §2.3, 'Queries that read across homes'; TM5's slice 5h1). The port's own operations of a copy (ADR-T01 D.11, the decisions T53 and T54; portOutcomeOf:arguments:) run no application code: their answers are read from the applied versions and the table."
	| receiver turn answer |
	receiver := table objectAt: ((aQuery at: 2) at: 3).
	(self portOutcomeOf: aQuery arguments: someArguments) ifNotNil: [ :outcome | ^ self leaveWith: outcome ].
	receiver ifNil: [ ^ self leaveWith: (self unpublished: (aQuery at: 2)) ].
	turn := TesseraTurn new workKey: turnKey firstSerial: table nextSerial; yourself.
	turn endingWith: [ :rejection | self leaveWith: rejection ].
	turn staging: aStaging.
	codec foreign: turn foreign.
	answer := self bounded: [ self perform: (self selectorOf: aQuery) on: receiver with: someArguments in: turn ] in: turn.
	turn violation ifNotNil: [ :rejection | ^ self leaveWith: rejection ].
	answer first = #failure ifTrue: [ ^ self leaveWith: answer last ].
	self checkNoMutationIn: turn.
	^ self leaveWith: (self outcomeOf: answer last)
]

{ #category : #serving }
TesseraHome >> query: someBytes references: somePairs staging: aStaging [
	"A strict query (§1.1.4: a send from outside any turn; §2.3), after the leader's readiness (§2.1; a replica that leads no term answers a redirect) and step 3 for its declared dependencies (refusalOfDeclared:staging:; §2.3, 'Queries that read across homes'; TM5's slice 5h1): a query whose staging ended, or that declares a dependency aStaging does not hold, is answered Unavailable(UnstagedDependency) or Unavailable(LimitExceeded(stagedBytes)) at once and logs nothing, since neither is an answer. Otherwise it is evaluated in a transaction that is always abandoned, on what aStaging staged (leaveFromQuery:arguments:staging:), refused when it stored into a published object or a staged copy (R5.6, MutationRequiresRequest), and logged as a strict read whose observation embeds its result (OBS of kind 2) at the revision it will be applied at (nextRevision); a failure, or MutationRequiresRequest, is answered once a NoOp has committed in the observation's place (§2.3, 'A failure is ordered as a result is'), and logs no observation; an Unavailable at once, since it is no answer. somePairs name the classes of the stand-ins among its arguments, as an attempt's references do."
	| query arguments refusal answer outcome |
	self admitsNothing ifTrue: [ ^ TesseraResponse unavailable: #Unreconciled ].
	query := self queryFrom: someBytes.
	query ifNil: [ ^ TesseraResponse malformed: 'a query that is malformed or not of this home' ].
	arguments := self argumentsOf: query references: somePairs.
	arguments ifNil: [ ^ TesseraResponse malformed: 'arguments that are not values' ].
	self ensureReady ifNil: [ ^ TesseraResponse redirect: log leaderHint ].
	refusal := self refusalOfDeclared: (query at: 5) staging: aStaging.
	refusal ifNotNil: [ ^ TesseraResponse unavailable: refusal text ].
	answer := self evaluateLeaving: [ self leaveFromQuery: query arguments: arguments staging: aStaging ].
	(answer isKindOf: TesseraResponse) ifTrue: [
		answer text = #MutationRequiresRequest ifTrue: [
			self commitNoOp.
			^ TesseraResponse mutationRequiresRequest ].
		^ TesseraResponse unavailable: answer text ].
	outcome := TesseraTce decode: answer.
	outcome first = 21 ifTrue: [
		self commitNoOp.
		^ TesseraResponse queryFailed: answer ].
	self commit: (TesseraTce encode: (TesseraHomeEntries observation: (TesseraRecords readObservationQuery: query revision: self nextRevision result: outcome))) type: #strictObservation.
	^ self besideRead: (self withReferences: (TesseraResponse read: answer revision: revision))
]

{ #category : #queue }
TesseraHome >> consultedBy: aResponse [
	"The OIDs whose staged facts that could change an evaluation answered aResponse may have used (§6.2, 'What an evaluation of a query serves': 'Its evaluation uses it'; TM5's slice 5h2). A send to, or a test of, an object that such a fact answers records the turn's first violation, NotYetPublished, REJ [21, 10, [reference, home, position]] with the live reference [7, timeline, oid] (unpublishedRead:code:home:position:in:), and the first violation is the evaluation's outcome: so a result used none, a failure the object a NotYetPublished names, and MutationRequiresRequest, which can stop an evaluation after the application caught such a violation, is taken to have used them all (#all)."
	aResponse kind == #mutationRequiresRequest ifTrue: [ ^ #all ].
	(aResponse kind == #queryFailed and: [ aResponse reason = 10 ]) ifFalse: [ ^ #() ].
	^ { ((aResponse outcomeRecord at: 3) first) at: 3 }
]

{ #category : #queue }
TesseraHome >> requeue: someMembers of: aGroup [
	"someMembers, { delivery. digest } of deliveries of aGroup's query key that its evaluation could not serve, in the order received, stay (§6.2, 'What remains of a group'; TM5's slice 5h2): the earliest becomes the key's next attempt in progress, on the query kept, which is every member's query, since the query key names its digest; it takes a queue position then and is staged afresh (place:kind:key:digest:; §1.2 rule 3), and the others join it. aGroup gave up its position when it was taken for the slot, so one is free; where none were, they would be answered Unavailable(QueueFull), as a shed query is."
	someMembers do: [ :each | self place: { aGroup head first. aGroup head at: 2. each first } kind: #query key: aGroup keyDigest digest: each last ]
]

{ #category : #lookups }
TesseraHome >> rangeOf: anOid [
	"The record { home. low. high } of the reservation whose range holds anOid, as this leader knows it (§1.2 rule 5, 'An OID that no home holds', L453; §1.1.2; TESSERA v1.6, slice 5m): its own home's ranges from its state (ownRangeOf:), then the records it cached (TesseraAttemptQueue ranges) — the ranges its lookups' answers named, and those its port answered before —, then the records the deployment distributes, which its port answers (the static directory's first reservations) and it caches with no answer's record, so that the port is asked once for each range, not for every OID; nil where none holds it, and the OID is looked up. Never the OID's key alone (ADR-T01 finding 10)."
	(self ownRangeOf: anOid) ifNotNil: [ :range | ^ range ].
	(queue ranges rangeOf: anOid) ifNotNil: [ :range | ^ range ].
	^ (log rangeOf: anOid) ifNotNil: [ :range |
		queue ranges add: range record: nil.
		range ]
]

{ #category : #lookups }
TesseraHome >> ownRangeOf: anOid [
	"{ this home. low. high } of the range of this home's reservations, as its applied state holds them (rangesOf:; §1.1.1: the first and every range a committed RSV added), that holds anOid, or nil (§1.2 rule 5, L453, L456: 'the ranges of its own home from the home's state'; TESSERA v1.6, slice 5m). The port reserves a home's OIDs under its key (ADR-T01 B.4). After a restoration every OID below the present allocation incarnation is this home's too, spent (isSpent:) or published under before the backup: one range, whatever reservations it was."
	| serial |
	(TesseraOids homeOf: anOid) = configuration home ifFalse: [ ^ nil ].
	serial := TesseraOids serialOf: anOid.
	(recovery notNil and: [ serial between: 1 and: recovery lowSerial - 1 ]) ifTrue: [ ^ { configuration home. 1. recovery lowSerial - 1 } asReadOnlyCopy ].
	(self rangesOf: #oids) do: [ :each | (serial between: each first and: each last) ifTrue: [ ^ { configuration home. each first. each last } asReadOnlyCopy ] ].
	^ nil
]

{ #category : #lookups }
TesseraHome >> holdsRangeOf: anOid [
	"Whether this home's applied state holds a range that contains anOid (ownRangeOf:): at the serialization point, the OID is then of the turn's own home and decided as one (§1.2 rule 5, 'The decision', L456; TESSERA v1.6, slice 5m)."
	^ (self ownRangeOf: anOid) notNil
]

{ #category : #lookups }
TesseraHome >> knowsRangeOf: anOid [
	"Whether this leader holds the range of anOid: in its home's state, or a record it cached or its port answers (rangeOf:; §1.2 rule 5, L453; TESSERA v1.6, slice 5m)."
	^ (self rangeOf: anOid) notNil
]

{ #category : #staging }
TesseraHome >> knownFetchHomesOf: aStaging [
	"aStaging's fetch homes, each { home. oid } (TesseraStaging fetchHomesWhere:), of the objects whose range this leader holds (knowsRangeOf:): early shedding and probes consider no other (§1.2 rule 8, 'A failed probe', L493: 'An object whose range neither holds is of no home that the leader knows until a lookup names one, and the lookup is made once the attempt's staging has begun, so the attempt is not shed on that object's account'; TESSERA v1.6, slice 5m). An OID of a range the leader holds is of the home whose key it carries (ADR-T01 B.4)."
	^ aStaging fetchHomesWhere: [ :oid | self knowsRangeOf: oid ]
]

{ #category : #lookups }
TesseraHome >> cachedRanges [
	"{ home. low. high } of every range this leader's cache of range reservation records holds, in the order cached, read-only (TesseraRangeCache ranges; TESSERA v1.6, slice 5m). Leader memory, encoded nowhere."
	^ queue ranges ranges
]

{ #category : #staging }
TesseraHome >> endIfPastBound: aStaging [
	"End aStaging NotAdmitted(LimitExceeded(stagedBytes)) where what it has counted, facts included, has passed the bound, and answer whether it did (TesseraStaging hasCountedPastBound; §1.2 rule 6, 'The bound', L470: 'the fact charge of a fact that is to be staged … establishes it as a size does', so that the order in which sizes and facts arrive does not decide it; §7.2 L2229; TESSERA v1.6, slice 5n). Staging stops there, as for a size that does not fit (TesseraStaging exceedsBound:)."
	(aStaging outcome isNil and: [ aStaging hasCountedPastBound ]) ifFalse: [ ^ false ].
	aStaging endWith: (TesseraResponse notAdmitted: #'LimitExceeded(stagedBytes)') at: log reading.
	^ true
]

{ #category : #evaluating }
TesseraHome >> dependenciesOf: aTurnOrNil written: someWritten [
	"The dependency set of an evaluation (TESSERA v1.6 §1.3 L582, §2.1 L923; slice 5q): each published object of the home that it read (aTurnOrNil reads; nil for an evaluation that never began), tested (aTurnOrNil tested: a flag test, isDeeplyImmutable:in:) or stored into (someWritten, writtenPublished's), counted once — an object of the home's table, or the kernel collection whose storage was reached (TesseraHomeTable ownerOfStorage:), published before the turn (a version applied) —, with the version it read: { oid. C(TCE(OBJ)) } of the applied version (§2.1), in the order of the OIDs (TesseraHomeTable oidsInOrder:, which picks a large set from the table's own order). An object staged from another home is not in it, nor a fact about one, nor an object the turn publishes. A transition records them as its expected versions, which every replica checks before it applies the entry (checkExpected:)."
	| oids |
	oids := Set new.
	((aTurnOrNil isNil ifTrue: [ #() ] ifFalse: [ aTurnOrNil reads , aTurnOrNil tested ]) , someWritten) do: [ :each |
		| var oid |
		oid := table oidOf: each.
		oid isNil ifTrue: [ (table ownerOfStorage: each) ifNotNil: [ :owner | oid := table oidOf: owner ] ].
		(oid notNil and: [ versionBytes includesKey: oid ]) ifTrue: [ oids add: oid ] ].
	^ (table oidsInOrder: oids) collect: [ :each | { each. self checksumOfVersionAt: each } ]
]

{ #category : #evaluating }
TesseraHome >> leaveRejecting: aRejection key: aKey binding: aBinding turn: aTurnOrNil [
	"A recorded rejection writes no object and has no effect; it is charged the binding, its dependencies and the REJ (R5.5), and records its dependency set with the versions it read, as a commit does (TESSERA v1.6 §1.3 L582–583: the binding and the dependencies are borne by every outcome; dependenciesOf:written:, from what aTurnOrNil read and what the evaluation stored into before it failed; slice 5q), within the configuration's bound (dependencySet). The counters keep what was burned."
	| dependencies |
	aTurnOrNil ifNotNil: [ self keepBurnedIn: aTurnOrNil ].
	dependencies := self dependenciesOf: aTurnOrNil written: self writtenPublished.
	dependencies size > configuration dependencySet ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(dependencySet)' ].
	(TesseraRecords chargeOfBinding: aBinding dependencies: dependencies size objects: #() outcome: aRejection effects: #()) > TesseraProfile transitionBound
		ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(transitionBytes)' ].
	^ self leaveWith: (TesseraHomeEntries transitionKey: aKey binding: aBinding outcome: aRejection versions: #() effects: #() nextSerial: table nextSerial nextEffect: nextEffect expected: dependencies)
]

{ #category : #copying }
TesseraHome >> snapshotRecordOf: anOid [
	"The SNAP of the graph of anOid, an object of this home (TesseraRecords snapshotRevision:root:classes:versions:outside:; ADR-T01 D.11, the decision T53), read from the versions this replica applied at its revision: every object of this home the root reaches through stored references, breadth-first, each once; the OIDs of other homes those versions refer to, listed and not followed; per class of the versions its name and instance-variable names (T55)."
	| waiting seen outside classOids byOid |
	waiting := OrderedCollection with: anOid.
	seen := Set with: anOid.
	outside := Set new.
	classOids := Set new.
	[ waiting isEmpty ] whileFalse: [ | oid version |
		oid := waiting removeFirst.
		version := TesseraTce decode: (versionBytes at: oid).
		classOids add: (TesseraObjectVersions classOidOf: version).
		(TesseraObjectVersions referencesOf: version) do: [ :each |
			((table isOwnOid: each) and: [ versionBytes includesKey: each ])
				ifTrue: [
					(seen includes: each) ifFalse: [
						seen add: each.
						waiting add: each ] ]
				ifFalse: [ outside add: each ] ] ].
	byOid := [ :a :b | (TesseraRecords isBytes: b before: a) not ].
	^ TesseraRecords
		snapshotRevision: revision
		root: anOid
		classes: ((classOids asArray sorted: byOid) collect: [ :each | self snapshotClassEntryOf: each ])
		versions: ((seen asArray sorted: byOid) collect: [ :each | versionBytes at: each ])
		outside: (outside asArray sorted: byOid)
]

{ #category : #copying }
TesseraHome >> snapshotClassEntryOf: aClassOid [
	"[classOid, name, [instance-variable name, ...]] of a class of this home's versions, names as UTF-8 bytes (T55): a remote object's class with its instance variables in order, read without a message to the class (Behavior allInstanceVariableNamesOf:, as the codec reads slots), a kernel collection's with none, since it is encoded by its contents."
	| class names |
	class := codec classForOid: aClassOid.
	names := (TesseraObjectCodec kernelCollectionClasses includes: class)
		ifTrue: [ #() ]
		ifFalse: [ ((Behavior allInstanceVariableNamesOf: class) collect: [ :each | each asString utf8Encoded ]) asArray ].
	^ { aClassOid. class name asString utf8Encoded. names }
]

{ #category : #copying }
TesseraHome >> snapshotOutcomeOf: anOid [
	"The answer of the port's snapshot query of anOid (TesseraRecords snapshotSelector; ADR-T01 D.11, the decision T53): the RES of its SNAP's canonical bytes, a value, logged as any strict read; the REJ of the application failure [#snapshotTooLarge, size] where that RES would pass the result bound (TesseraProfile resultBound), size the RES's length. Nothing is published, keyed or stored."
	| bytes outcome size |
	bytes := TesseraTce encode: (self snapshotRecordOf: anOid).
	outcome := TesseraRecords result: bytes within: (TesseraByteBudget of: bytes size + 3).
	size := (TesseraRecords encode: outcome) size.
	size > TesseraProfile resultBound ifTrue: [ ^ TesseraRecords applicationFailure: { #snapshotTooLarge. size } ].
	^ outcome
]

{ #category : #copying }
TesseraHome >> portOutcomeOf: aQuery arguments: someArguments [
	"The outcome of a strict query of the port's own operations of a copy (ADR-T01 D.11), or nil for any other send: tesseraSnapshot (TesseraRecords snapshotSelector, no argument; the decision T53), the SNAP of the receiver's graph (snapshotOutcomeOf:); tesseraClassesOf: (TesseraRecords classesSelector, an Array of OIDs; T54), the names of their objects' classes (classesOutcomeOf:). Neither runs a method of an application class, whatever the receiver's class defines. A snapshot needs a published receiver; the classes are answered whatever is published under the OID that the query is sent to."
	| selector |
	selector := self selectorOf: aQuery.
	(selector == TesseraRecords snapshotSelector and: [ someArguments isEmpty and: [ (table objectAt: ((aQuery at: 2) at: 3)) notNil ] ]) ifTrue: [ ^ self snapshotOutcomeOf: ((aQuery at: 2) at: 3) ].
	(selector == TesseraRecords classesSelector and: [ someArguments size = 1 ]) ifTrue: [ ^ self classesOutcomeOf: someArguments first ].
	^ nil
]

{ #category : #copying }
TesseraHome >> classesOutcomeOf: someOids [
	"The RES of the class names of the objects someOids name, in their order (TesseraRecords classesSelector; ADR-T01 D.11, the decision T54): a Symbol for an object this replica's table holds, nil for any other OID; the REJ of the application failure [#notOids] where someOids is not an Array of OIDs, or more than TesseraProfile classesPerQuery of them. A class is not secret: a stand-in shows it."
	(someOids isArray and: [ someOids size <= TesseraProfile classesPerQuery and: [ someOids allSatisfy: [ :each | each class == ByteArray and: [ each size = 16 ] ] ] ])
		ifFalse: [ ^ TesseraRecords applicationFailure: { #notOids } ].
	^ TesseraRecords result: (someOids collect: [ :each |
		(table objectAt: each)
			ifNil: [ nil ]
			ifNotNil: [ :object | TesseraValues classNameOf: object ] ]) asArray
]

{ #category : #sessions }
TesseraHome >> sessionClosureOf: aSession [
	"The closure that closed aSession at the home, { revision. baseline or nil }: its own (closed: a caller's close, or a certification of one session in a log written before TM6's slice 6a) or the range closure whose runs hold it (rangeClosures; §1.5, 'Certified coverage'); nil while the session is open at the home."
	(closed at: aSession ifAbsent: [ nil ]) ifNotNil: [ :entry | ^ entry ].
	rangeClosures do: [ :each | ((each at: 1) includes: aSession) ifTrue: [ ^ { each at: 2. each at: 3 } asReadOnlyCopy ] ].
	^ nil
]

{ #category : #sessions }
TesseraHome >> closedOrRetiredRuns [
	"Every session closed at the home or retired there, as runs (TesseraIdRuns): the sessions closed alone (closed), the retired ones (markers), the runs of every range closure (TM6's slice 6a) and the retired ranges (TM6's slice 6d)."
	^ rangeClosures
		inject: ((TesseraIdRuns fromRuns: ((closed keys asArray , markers keys asArray) collect: [ :each | { each. each } ])) union: retiredRanges)
		into: [ :runs :each | runs union: (each at: 1) ]
]

{ #category : #sessions }
TesseraHome >> applyRangeClose: anEntry [
	"RSC [78, homeId, low, high, evidence] (§1.5, 'Monotonic IDs, retired ranges, and horizons', 'Certified coverage'; TM6's slice 6a): the sessions of [low, high] that no closure, marker or retired range holds yet are closed at the home from this revision on, as one closure { runs. revision. baseline } whose baseline the INC that includes it sets (applyInclusion:at:), and [low, high], less the retired ranges, joins the certified coverage (a retired range absorbs the coverage inside it, L867; TM6's slice 6d). A session closed before keeps its closure and its delay; a range that closes nothing new adds no closure, and coverage it already holds changes nothing."
	| range fresh |
	range := TesseraIdRuns from: (anEntry at: 3) to: (anEntry at: 4).
	fresh := range difference: self closedOrRetiredRuns.
	revision := revision + 1.
	fresh isEmpty ifFalse: [ rangeClosures add: { fresh. revision. nil } asReadOnlyCopy ].
	coverage := coverage union: (range difference: retiredRanges).
	^ revision
]

{ #category : #sessions }
TesseraHome >> endAttemptsIn: someRuns [
	"The leader applied a range's closure (RSC; TM6's slice 6a): every queued attempt of a key under a session someRuns holds ends there, unevaluated, and its group becomes the key's group of lookups, as endAttemptsUnder: ends those of one session (§1.5: the attempts under every session it closes end, unevaluated; §6.2, 'When a session closes')."
	someRuns isEmpty ifTrue: [ ^ self ].
	(queue groupsInOrder select: [ :each |
		each kind == #attempt and: [ (self sessionOfGroup: each) ifNil: [ false ] ifNotNil: [ :session | someRuns includes: session ] ] ]) do: [ :each |
			each staging ifNotNil: [ :staging |
				(staging closedAt: log reading) ifNotNil: [ :record | queue noteHold: record of: each ] ].
			queue convertToLookup: each ].
	self stageWaiting
]

{ #category : #sessions }
TesseraHome >> closeRangeFor: aSession evidence: anEvidence [
	"The closure a certification a caller presents makes (anEvidence { 2. H of its bytes. low. high }, closeEvidenceOf:; TM6's slice 6a): committed unless the coverage and the retired ranges hold it already (commitRangeClose:), answered with the revision of aSession's closure, or of its compaction where it is retired (retiredClosureOf:; TM6's slice 6d)."
	self commitRangeClose: anEvidence.
	(self isRetired: aSession) ifTrue: [ ^ TesseraResponse closed: aSession revision: (self retiredClosureOf: aSession) ].
	^ TesseraResponse closed: aSession revision: (self sessionClosureOf: aSession) first
]

{ #category : #accessing }
TesseraHome >> coverageReport [
	"The certified coverage and the range closures as applied (§1.5; TM6's slice 6a): { coverage runs. { { runs. revision. baseline or nil } ... } }, read-only, the runs as [[low, high], ...] — for the tests and the report."
	^ { coverage tce. (rangeClosures collect: [ :each | { (each at: 1) tce. each at: 2. each at: 3 } asReadOnlyCopy ]) asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #sessions }
TesseraHome >> commitRangeClose: anEvidence [
	"Commit the closure of a certified range (anEvidence { 2. H of the certification's bytes. low. high }; TM6's slices 6a and 6c): RSC — log type sessionControl — unless the certified coverage and the retired ranges hold [low, high] already (TM6's slice 6d), since the same certification again changes nothing (§1.5; §7.3, 'Present the same certification again'); then a checkpoint cut within half the inclusion lag bound, so that the closure's inclusion follows, and every queued attempt under a session it newly closed ended (endAttemptsIn:). Answers whether it committed."
	| range before |
	range := TesseraIdRuns from: (anEvidence at: 3) to: (anEvidence at: 4).
	((coverage union: retiredRanges) includesAll: range) ifTrue: [ ^ false ].
	before := self closedOrRetiredRuns.
	self
		commit: (TesseraTce encode: (TesseraHomeEntries rangeCloseHome: configuration home low: (anEvidence at: 3) high: (anEvidence at: 4) evidence: (anEvidence at: 2)))
		type: #sessionControl.
	self scheduleCheckpoint.
	self endAttemptsIn: (range difference: before).
	^ true
]

{ #category : #certification }
TesseraHome >> certificationLow [
	"The first session ID to ask the identity authority about (TM6's slices 6c and 6d): the first that neither the certified coverage nor the retired ranges hold, from the deployment's first session ID, 1001 (TesseraAuthority's first) — past the horizon, the retired range that starts at 1001 (§1.5 L871), and the coverage that continues it."
	| held |
	held := coverage union: retiredRanges.
	^ (held includes: 1001)
		ifTrue: [ held runs first last + 1 ]
		ifFalse: [ 1001 ]
]

{ #category : #certification }
TesseraHome >> askForCertificationIfDue [
	"As the ready leader, outside the slot: ask for the runs closed at the identity authority when a request is due (askForCertificationIn:; §1.5 L882; TM6's slice 6c), from readiness and after each closure at the home; a replica that is not ready asks only at its election and at its interval's wake (askForCertificationAtElection, certifyWake:)."
	leaderTerm isNil ifTrue: [ ^ self ].
	self askForCertificationIn: leaderTerm
]

{ #category : #certification }
TesseraHome >> certifyWake: aTerm [
	"The interval's wake of the term aTerm (askForCertificationIn:): where this replica still leads that term, ready or not, and its certifier was begun for it, ask if a request is due; a wake of another term, or of a replica that leads no more, does nothing (TM6's slice 6n: an idle leader is not ready and must still ask at the interval, §1.5 L882)."
	(certifier term = aTerm and: [ (log leaderTermFor: leaderTerm) = aTerm ]) ifFalse: [ ^ self ].
	self askForCertificationIn: aTerm
]

{ #category : #certification }
TesseraHome >> certified: anAnswer [
	"The identity authority's answer to my request for the runs closed there, { token. statements. more } (a node's loop sends it; worldCertified: on a simulated group; TM6's slice 6c): taken only where I lead the term my certifier was begun for, ready or not (TM6's slice 6n: a leader asks at its election, askForCertificationAtElection), and it answers the request I await (TesseraCertificationAsker answered:). Each statement that verifies as type 3 under my floor and names a range my coverage and my retired ranges do not hold yet (TM6's slice 6d) waits to be committed; one that does not verify is dropped. Where more runs remain, the next page is asked for from past the last range verified. Then what waits is committed in the slot (commitCertified), which makes a leader that is not ready yet ready first."
	| statements var last held |
	statements := anAnswer at: 2.
	((certifier term notNil and: [ (log leaderTermFor: leaderTerm) = certifier term ]) and: [ certifier answered: anAnswer first ]) ifFalse: [ ^ self ].
	held := coverage union: retiredRanges.
	last := nil.
	statements do: [ :each |
		(self verifiedStatement: each type: 3) ifNotNil: [ :statement | | low high |
			low := statement body first.
			high := statement body last.
			last := high.
			(held includesAll: (TesseraIdRuns from: low to: high)) ifFalse: [ certifier addPending: { each. low. high } asReadOnlyCopy ] ] ].
	((anAnswer at: 3) and: [ last notNil ]) ifTrue: [
		log wantCertification: { configuration home. last + 1. TesseraProfile certifiedRunsPerAnswer. certifier continueAt: log reading } asReadOnlyCopy ].
	self commitCertified
]

{ #category : #certification }
TesseraHome >> commitCertified [
	"Where this replica leads, commit the closure of every certified range that waits (TesseraCertificationAsker takePending; TM6's slice 6c), oldest first, each as a certification a caller presents is (commitRangeClose:), an observation of publication that is due taking the slot first (observeIfDue; §2.3). A leader that is not ready yet, having asked at its election, becomes ready first (worldReady; TM6's slice 6n). A closure the voter's store has no room for (TesseraLogExhausted, §2.4) stops the round, and it and the rest wait for the next due work (takeDueWork); a leadership lost on the way leaves them to the next leader, which asks again. Answers how many it committed."
	| taken var done |
	certifier hasPending ifFalse: [ ^ 0 ].
	self worldReady ifFalse: [ ^ 0 ].
	taken := certifier takePending.
	done := 0.
	[ taken do: [ :each |
		self observeIfDue.
		self commitRangeClose: { 2. TesseraSha384 digestOf: (each at: 1). each at: 2. each at: 3 }.
		done := done + 1 ] ]
		on: TesseraLogExhausted
		do: [ :e |
			certifier putBack: (taken copyFrom: done + 1 to: taken size).
			e return: nil ].
	^ done
]

{ #category : #world }
TesseraHome >> worldCertified: anAnswer [
	"The identity authority's answer to a request for certification, as a simulated world delivers it (certified:), then the baton given back; a crash point, or an entry proposed by an incarnation that is gone, ends the turn as a crash (TM6's slice 6c), as worldRangeGranted: does."
	[ [ self certified: anAnswer ] on: TesseraLeadershipLost do: [ :e |
			leaderTerm := nil.
			waiting := false.
			e return: nil ].
		log yield ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #certification }
TesseraHome >> certificationReport [
	"The leader's record of its requests for certification (TM6's slice 6c): { requests and pages asked. count since the last. reading of the last or nil. token awaited or nil }, read-only."
	^ { certifier asks. certifier count. certifier askedAt. certifier outstanding } asReadOnlyCopy
]

{ #category : #certification }
TesseraHome >> keepCertificationCount: aBoolean [
	"The broken variant of §7.3 L2554 (L2979) for the tests, aBoolean true: a request does not reset the count of sessions closed outside coverage, so that a leader whose closed sessions stay open at the authority asks again at every closure (TesseraCertificationAsker keepsCount:; TM6's slice 6c). It stays across this replica's terms."
	certifier keepsCount: aBoolean
]

{ #category : #checkpoints }
TesseraHome >> restoredRecord: aRecord [
	"A record of a disposition as a checkpoint's content holds it (checkpointContent), read-only at every level: [revision, index, sessionId, disposition, baseline] of a session compacted alone, or [revision, index, runs, admitted, baseline] of a retired range's run (TM6's slice 6d), its runs rebuilt as TesseraIdRuns keeps them."
	(aRecord at: 3) isArray ifFalse: [ ^ aRecord asArray asReadOnlyCopy ].
	^ { aRecord at: 1. aRecord at: 2. (TesseraIdRuns fromRuns: (aRecord at: 3)) tce. (aRecord at: 4) asArray asReadOnlyCopy. aRecord at: 5 } asReadOnlyCopy
]

{ #category : #sessions }
TesseraHome >> applyRetiredRange: anEntry at: aPosition [
	"SRR [92, homeId, low, high, admitted] (§1.5 'The disposition of a compacted session' L857, 'Monotonic IDs, retired ranges, and horizons' L867 to L870; TM6's slice 6d): its run, the IDs of [low, high] that no marker or retired range holds yet, is retired — each recorded session of it loses its session record, its keys and their retirement evidence (no completion is left, condition 2) and its closure, and a range closure keeps only its runs outside the range —; the markers inside the range are absorbed, the range is merged into the retired ranges, the certified coverage inside it is dropped, and the run's disposition is kept in a record of its own, { revision. index. runs. admitted. baseline }, whose baseline the first tick covering this index sets (applyTick:at:), within the disposition bound (keepRecord:). A run that retires no session keeps no record (L857). Only the sessions the home recorded are visited, never the IDs of the range."
	| range run recorded |
	range := TesseraIdRuns from: (anEntry at: 3) to: (anEntry at: 4).
	run := (range difference: retiredRanges) difference: self markerRuns.
	revision := revision + 1.
	recorded := (sessions keys asArray , sessionKeys keys asArray , closed keys asArray) asSet select: [ :each | run includes: each ].
	recorded do: [ :each |
		(sessionKeys at: each ifAbsent: [ #() ]) do: [ :digest | retired removeKey: digest ifAbsent: [ nil ] ].
		sessionKeys removeKey: each ifAbsent: [ nil ].
		sessions removeKey: each ifAbsent: [ nil ].
		closed removeKey: each ifAbsent: [ nil ] ].
	(markers keys asArray select: [ :each | range includes: each ]) do: [ :each | markers removeKey: each ].
	rangeClosures := (rangeClosures
		collect: [ :each | { (each at: 1) difference: range. each at: 2. each at: 3 } asReadOnlyCopy ])
		reject: [ :each | each first isEmpty ].
	retiredRanges := retiredRanges union: range.
	coverage := coverage difference: range.
	run isEmpty ifFalse: [ self keepRecord: { revision. aPosition first. run tce. (anEntry at: 5) asArray asReadOnlyCopy. nil } asReadOnlyCopy ].
	^ revision
]

{ #category : #sessions }
TesseraHome >> isRetired: aSession [
	"Whether aSession is retired at the home: a SessionRetired marker holds it, or a retired range (§1.5 'Monotonic IDs, retired ranges, and horizons': a session in a retired range that the home never saw is thereby retired there; TM6's slice 6d)."
	^ (markers includesKey: aSession) or: [ retiredRanges includes: aSession ]
]

{ #category : #sessions }
TesseraHome >> retiredRuns [
	"Every session retired at the home, as runs (isRetired:)."
	^ self markerRuns union: retiredRanges
]

{ #category : #sessions }
TesseraHome >> markerRuns [
	"The sessions SessionRetired markers hold, as runs (TesseraIdRuns; TM6's slice 6d)."
	^ TesseraIdRuns fromRuns: (markers keys asArray collect: [ :each | { each. each } ])
]

{ #category : #sessions }
TesseraHome >> retiredClosureOf: aSession [
	"The revision a close of a retired session is answered with: its marker's, the revision of its compaction; for a session a retired range holds, which keeps no revision of its own, the current revision, at which it is closed and retired (TM6's slice 6d)."
	^ markers at: aSession ifAbsent: [ revision ]
]

{ #category : #sessions }
TesseraHome >> hasPassedDelay: aClosure [
	"Whether a closure, { revision. baseline or nil }, has had T_retire credited since the baseline of its verified inclusion (§1.5 condition 4): never before a qualifying checkpoint included it."
	^ aClosure last notNil and: [ creditedTime >= (aClosure last + configuration retireAfter) ]
]

{ #category : #sessions }
TesseraHome >> hasLiveCompletion: aSession [
	"Whether a completion committed under aSession is not retired yet (§1.5 condition 2), which keeps it from compaction."
	^ (sessionKeys at: aSession ifAbsent: [ #() ]) anySatisfy: [ :digest | completions includesKey: digest ]
]

{ #category : #sessions }
TesseraHome >> retirableRuns [
	"The runs a leader compacts to retired ranges, each { low. high }, ascending (§1.5 'Monotonic IDs, retired ranges, and horizons', 'Pinned sessions'; §7.3 L2547; TM6's slice 6d): the maximal runs of the IDs that are retired already (the retired ranges), or lie within the certified coverage and are either a marker's or closed with their conditions met — the closure that first closed them past its delay (hasPassedDelay:), alone or by a range, no completion left under them (hasLiveCompletion:) and their table complete (TM9's slice 9c) —, each holding an ID no retired range holds yet. Within coverage alone, so that every retired range lies within certified coverage and the ranges retired before (the port's decision, ADR-T01 6d). A session open, inside its delay, with a completion not retired, or not covered is in none and splits them; a run that holds a retired range and markers only is one, so that the markers are absorbed."
	| passed live var eligible held |
	passed := rangeClosures
		inject: (TesseraIdRuns fromRuns: ((closed keys asArray select: [ :each | self hasPassedDelay: (closed at: each) ]) collect: [ :each | { each. each } ]))
		into: [ :runs :each | (self hasPassedDelay: { each at: 2. each at: 3 }) ifTrue: [ runs union: (each at: 1) ] ifFalse: [ runs ] ].
	live := TesseraIdRuns fromRuns: ((sessionKeys keys asArray select: [ :each | self hasLiveCompletion: each ]) collect: [ :each | { each. each } ]).
	eligible := (passed intersection: coverage) difference: live.
	recovery notNil ifTrue: [ eligible := eligible difference: recovery incompleteRuns ].
	held := retiredRanges union: ((eligible union: self markerRuns) intersection: coverage).
	^ (held runs select: [ :run | ((TesseraIdRuns from: run first to: run last) difference: retiredRanges) notEmpty ]) asArray
]

{ #category : #sessions }
TesseraHome >> admittedIn: aRun [
	"The sessions of a run to retire, { low. high } — its IDs that no retired range or marker holds yet (§1.5 L857) — under which a key completed at the home, ascending: the admitted of its SRR (TM6's slice 6d)."
	| run |
	run := ((TesseraIdRuns from: aRun first to: aRun last) difference: retiredRanges) difference: self markerRuns.
	^ (sessionKeys keys asArray select: [ :each | (run includes: each) and: [ (sessionKeys at: each) notEmpty ] ]) asArray sorted: [ :a :b | a <= b ]
]

{ #category : #accessing }
TesseraHome >> retirementReport [
	"The sessions retired at the home as applied (§1.5; TM6's slice 6d): { retired ranges. markers. records }, read-only — the retired ranges as runs [[low, high], ...], the horizon first where one starts at 1001; the SessionRetired markers' sessions, ascending; and the records of dispositions as the checkpoint holds them, oldest first (checkpointContent) — for the tests and the report."
	^ {
		retiredRanges tce.
		(markers keys asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy.
		records asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #admission }
TesseraHome >> openRecordedSessions [
	"How many sessions the home has recorded — a session record, kept from the first outcome under the session until its compaction — and holds open: not closed at the home, alone or by a range (§1.4 L627 'Open sessions'; TM6's slice 6e). A retired session has no record left (applySessionCompact:at:, applyRetiredRange:at:), so only the closures are asked: the sessions closed alone, and the union of the range closures' runs, taken once. Counted from the applied state when a first use asks, the bound's only reader: one pass over the session records."
	| rangeClosed |
	rangeClosed := rangeClosures inject: TesseraIdRuns empty into: [ :runs :each | runs union: (each at: 1) ].
	^ sessions keys inject: 0 into: [ :count :each |
		((closed includesKey: each) or: [ rangeClosed includes: each ])
			ifTrue: [ count ]
			ifFalse: [ count + 1 ] ]
]

{ #category : #dispatch }
TesseraHome >> applyOutboxControl: anEntry [
	"OBC [93, homeId, changes] (§6.4.1 L1618, L1627; TM6's slice 6h), as every replica applies it: each change [effectId, code, attempt, evidence] sets its item's state — 1 #registered, 2 #dispatching under attempt, 3 #resolved, 4 #unresolvedDelivery under attempt — or, 5, removes the item: compacted, it leaves the outbox and the backlog (§2.4 L1031). A change for an item no longer held changes nothing. It takes the slot, as a retirement does, and advances the revision."
	(anEntry at: 3) do: [ :change | | item |
		item := outbox at: change first ifAbsent: [ nil ].
		item ifNotNil: [ :held |
			(change at: 2) = 5
				ifTrue: [ outbox removeKey: change first ]
				ifFalse: [ outbox at: change first put: { #(#registered #dispatching #resolved #unresolvedDelivery) at: (change at: 2). change at: 3. held last } ] ] ].
	^ revision := revision + 1
]

{ #category : #accessing }
TesseraHome >> outboxStates [
	"{ effectId. state. attempt } of every outbox item not yet compacted, in the order of the effect IDs' bytes (TM6's slice 6h): what a run reads of the lifecycle at a replica."
	^ ((self canonicalKeysOf: outbox) collect: [ :pair | | item |
		item := outbox at: pair last.
		{ pair last. item first. item at: 2 } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #dispatch }
TesseraHome >> dispatchDue [
	"As leader, where the configuration dispatches the outbox (dispatchMode #nonProduction; §6.4.5; TM6's slice 6h): take up every item whose next step is due and none is outstanding (TesseraDispatcher) — a key whose pending items are all there registered (registrationsDue:), then each item by its state (itemDue:state:at:) — and ask for the wake of the next retry that falls due (scheduleDispatchWake). Taken up at readiness, after a completion with effects, after each answer and at that wake. Nothing is committed here: the answers commit. A restored home dispatches nothing: the identifier that orders its dispatches is not defined across a restoration (§6.4.1; TM9's slice 9c)."
	| reading |
	(configuration dispatchesItems and: [ leaderTerm notNil and: [ recovery isNil ] ]) ifFalse: [ ^ self ].
	outbox isEmpty ifTrue: [ ^ self ].
	reading := log reading.
	self registrationsDue: reading.
	(self canonicalKeysOf: outbox) do: [ :pair | | item |
		item := outbox at: pair last.
		item first = #pending ifFalse: [ self itemDue: pair last state: item first at: reading ] ].
	self scheduleDispatchWake
]

{ #category : #dispatch }
TesseraHome >> registrationsDue: aReading [
	"Register each key whose pending items are all in the outbox, count of them as their OBX says, and none outstanding or held back: one request to the journal with the key's complete association, its JREG built from the items alone (§6.4.1 L1605–L1609; TesseraRecords journalRegistrationOf:). The items of a key are registered together and held back together, so a key's pending items are always all of its items, and only the items that are due are decoded: a pass while the journal is unavailable, every item held back, costs no decoding (TM6's slice 6h2: decoding every pending item at each answer and wake took some 2 million steps a simulated second)."
	| ready groups |
	ready := ((self canonicalKeysOf: outbox) collect: [ :pair | pair last ]) select: [ :each |
		(outbox at: each) first = #pending and: [ (dispatcher isBusy: each) not and: [ dispatcher isDue: each at: aReading ] ] ].
	ready isEmpty ifTrue: [ ^ self ].
	groups := Dictionary new.
	ready do: [ :each | | obx |
		obx := TesseraTce decode: (outbox at: each) last.
		(groups at: (TesseraRecords digestOf: (obx at: 2)) ifAbsentPut: [ OrderedCollection new ]) add: { each. obx } ].
	(self canonicalKeysOf: groups) do: [ :pair | | members |
		members := groups at: pair last.
		members size = ((members first last at: 6) at: 2) ifTrue: [
			self
				ask: #register:
				of: #journal
				with: { TesseraTce encode: (TesseraRecords journalRegistrationOf: (members collect: [ :each | each last ]) asArray) }
				ids: (members collect: [ :each | each first ]) asArray
				attempt: 0 ] ]
]

{ #category : #dispatch }
TesseraHome >> itemDue: anEffectId state: aState at: aReading [
	"The next request for an item past registration, unless one is outstanding or the item is held back: a report the journal has not taken yet is sent first; then a registered item is authorized (§6.4.1 L1614), a resolved one acknowledged (L1791), one the journal allows another attempt of authorized again, and an unresolved one looked up again every 5 s (§6.4.2; reconciliation leaves it). A dispatching item this term did not dispatch had its attempt made by an earlier leader, whose outcome is unknown here: it is reported #unknown (§6.4.2 L1649); one this term dispatched and lost track of is looked up."
	| attempt |
	(dispatcher isBusy: anEffectId) ifTrue: [ ^ self ].
	(dispatcher isDue: anEffectId at: aReading) ifFalse: [ ^ self ].
	(dispatcher reportOf: anEffectId) ifNotNil: [ :report |
		^ self ask: #report:attempt:outcome:evidence: of: #journal with: { anEffectId } , report ids: { anEffectId } attempt: report first ].
	aState = #registered ifTrue: [ ^ self ask: #authorize: of: #journal with: { anEffectId } ids: { anEffectId } attempt: 0 ].
	aState = #resolved ifTrue: [ ^ self ask: #acknowledge: of: #journal with: { anEffectId } ids: { anEffectId } attempt: 0 ].
	(dispatcher isRetryable: anEffectId) ifTrue: [ ^ self ask: #authorize: of: #journal with: { anEffectId } ids: { anEffectId } attempt: 0 ].
	aState = #unresolvedDelivery ifTrue: [
		dispatcher pollLater: anEffectId at: aReading.
		^ self ask: #lookup: of: #journal with: { anEffectId } ids: { anEffectId } attempt: 0 ].
	(dispatcher wasDispatched: anEffectId) ifTrue: [ ^ self ask: #lookup: of: #journal with: { anEffectId } ids: { anEffectId } attempt: 0 ].
	attempt := (outbox at: anEffectId) at: 2.
	^ self ask: #report:attempt:outcome:evidence: of: #journal with: { anEffectId. attempt. #unknown. #[] } ids: { anEffectId } attempt: attempt
]

{ #category : #dispatch }
TesseraHome >> ask: anOperation of: aTarget with: someArguments ids: someEffectIds attempt: anInteger [
	"Send a request to the journal or the recipient (aTarget #journal or #recipient) through the port, { home. target. operation. arguments. token. attempt }, read-only at every level, its token the dispatcher's, under which its answer comes back (dispatched:), and attempt the one a delivery or a report is of, 0 otherwise: it goes beside the request for a simulated run's history (tessera/docs/history-format.md, version 12; TM6's slice 6o), and neither the recipient (§6.4.2 L1641: the effect ID and the instruction) nor the journal's wire takes it."
	| token |
	token := dispatcher call: anOperation ids: someEffectIds attempt: anInteger.
	log wantDispatch: { configuration home. aTarget. anOperation. someArguments asArray asReadOnlyCopy. token. anInteger } asReadOnlyCopy
]

{ #category : #dispatch }
TesseraHome >> deliver: anEffectId attempt: anInteger [
	"Dispatch the item's instruction to the recipient under its effect ID, with its order [homeId, revision, ordinal] (§6.4.1 L1637), the revision that of the transition that enqueued it, once Dispatching anInteger is committed."
	| obx transition |
	obx := TesseraTce decode: (outbox at: anEffectId) last.
	transition := obx at: 5.
	self
		ask: #deliver:
		of: #recipient
		with: { anEffectId. TesseraTce encode: (obx at: 7). { transition at: 4. transition at: 5. (obx at: 6) first } asReadOnlyCopy }
		ids: { anEffectId }
		attempt: anInteger
]

{ #category : #dispatch }
TesseraHome >> dispatched: anAnswer [
	"The journal's or the recipient's answer to a request of this leader's, { token. reply } (a node's loop sends it; worldDispatched: on a simulated group; TM6's slice 6h): taken only where I lead and it answers a request of my term (TesseraDispatcher answered:). A fault of the journal — unavailable, a lost or an ambiguous answer — holds the items back for their backoff (Appendix A L3343); the recipient's is an unknown outcome, reported as such. Then whatever is due is taken up (dispatchDue)."
	| call reply operation ids |
	call := dispatcher answered: anAnswer first.
	(call isNil or: [ leaderTerm isNil ]) ifTrue: [ ^ self ].
	self isReadyStill ifFalse: [
		"What was asked in another term, or before a turn of mine ended by itself, is asked anew as I am ready again."
		self worldReady.
		^ self ].
	reply := anAnswer last.
	operation := call first.
	ids := call at: 2.
	operation = #deliver:
		ifTrue: [ self recipientAnswered: ids first attempt: (call at: 3) reply: reply ]
		ifFalse: [
			(#(#unavailable #lost #ambiguous) includes: reply first)
				ifTrue: [ self backOff: ids ]
				ifFalse: [
					operation = #register: ifTrue: [ self journalRegistered: ids reply: reply ].
					operation = #authorize: ifTrue: [ self journalAuthorized: ids first reply: reply ].
					operation = #report:attempt:outcome:evidence: ifTrue: [ self journalReported: ids first attempt: (call at: 3) reply: reply ].
					operation = #acknowledge: ifTrue: [ self journalAcknowledged: ids first reply: reply ].
					operation = #lookup: ifTrue: [ self journalLookedUp: ids first reply: reply ] ] ].
	self dispatchDue
]

{ #category : #dispatch }
TesseraHome >> journalRegistered: someEffectIds reply: aReply [
	"The journal registered the key's complete association: its items still pending become Registered (OBC code 1), an entry of these changes alone, and an item is authorized only once it is applied (itemDue:state:at:), so that no attempt is authorized before its home has committed Registered and the change is batched with none that follows an authorization: an item this home holds Pending has had no attempt (§6.4.1 L1627, v1.6's fourth draft). A quarantine — another association under the key, which no correct home sends — or anything else holds the items back, to be registered again after their backoff."
	| changes |
	aReply first = #registered ifFalse: [ ^ self backOff: someEffectIds ].
	changes := (someEffectIds select: [ :each | (self outboxStateOf: each) = #pending ]) collect: [ :each | { each. 1. 0. #[] } ].
	(self commitOutbox: changes asArray) ifTrue: [ someEffectIds do: [ :each | dispatcher settle: each ] ]
]

{ #category : #dispatch }
TesseraHome >> journalAuthorized: anEffectId reply: aReply [
	"The journal authorized attempt n: Dispatching n is committed (OBC code 2) before the instruction goes to the recipient (deliver:attempt:), so that a later leader knows an attempt may be out. A simulated run may crash the leader between the two (crash point #afterDispatching): the attempt is authorized and recorded, and never made. A refusal — none allowed in the effect's state at the journal — has the item looked up, the journal's record deciding what comes next (journalLookedUp:reply:)."
	| attempt |
	aReply first = #authorized ifFalse: [ ^ self ask: #lookup: of: #journal with: { anEffectId } ids: { anEffectId } attempt: 0 ].
	attempt := aReply last.
	(#(#registered #dispatching #unresolvedDelivery) includes: (self outboxStateOf: anEffectId)) ifFalse: [ ^ self ].
	(self commitOutbox: { { anEffectId. 2. attempt. #[] } }) ifFalse: [ ^ self ].
	self crashPoint: #afterDispatching.
	dispatcher noteDispatched: anEffectId.
	self deliver: anEffectId attempt: attempt
]

{ #category : #dispatch }
TesseraHome >> recipientAnswered: anEffectId attempt: anInteger reply: aReply [
	"What attempt anInteger came to, held until the journal takes the report (TesseraDispatcher noteReport:...): #created, #exists or #rejected, the recipient's definite answers, with their evidence; anything else — unavailable, a lost or an ambiguous answer, a crash — is #unknown (§6.4.2 L1649: a timeout or an ambiguous response does not show that the order was not made)."
	| outcome |
	outcome := (#(#created #exists #rejected) includes: aReply first) ifTrue: [ aReply first ] ifFalse: [ #unknown ].
	dispatcher
		noteReport: anEffectId
		attempt: anInteger
		outcome: outcome
		evidence: ((outcome ~= #unknown and: [ aReply size > 1 ]) ifTrue: [ aReply last ] ifFalse: [ #[] ])
]

{ #category : #dispatch }
TesseraHome >> journalReported: anEffectId attempt: anInteger reply: aReply [
	"The journal took the report of attempt anInteger: #resolved commits Resolved (OBC code 3); #retryable — an unknown outcome, the recipient idempotent — has the item authorized again after its backoff, under the same effect ID; #unresolved commits UnresolvedDelivery n (OBC code 4; §6.4.2 L1649), which only reconciliation leaves; #stale has the item looked up. An item the journal records further than this home's entries do — Registered here, an earlier leader's attempt there — passes through Dispatching n in the same entry (outboxChanges:of:attempt:)."
	dispatcher forgetReport: anEffectId.
	aReply first = #resolved ifTrue: [
		(#(#registered #dispatching #unresolvedDelivery) includes: (self outboxStateOf: anEffectId)) ifTrue: [
			self commitOutbox: (self outboxChanges: 3 of: anEffectId attempt: anInteger) ].
		^ dispatcher settle: anEffectId ].
	aReply first = #retryable ifTrue: [
		dispatcher beRetryable: anEffectId.
		^ self backOff: { anEffectId } ].
	aReply first = #unresolved ifTrue: [
		(#(#registered #dispatching) includes: (self outboxStateOf: anEffectId)) ifTrue: [
			self commitOutbox: (self outboxChanges: 4 of: anEffectId attempt: anInteger) ].
		^ dispatcher pollLater: anEffectId at: log reading ].
	self ask: #lookup: of: #journal with: { anEffectId } ids: { anEffectId } attempt: 0
]

{ #category : #dispatch }
TesseraHome >> journalAcknowledged: anEffectId reply: aReply [
	"The journal acknowledged the resolution: the item is compacted (OBC code 5), the acknowledgment's evidence recorded with it (§1.5; §6.4.5 L1791), and it leaves the outbox and the backlog. Anything else holds it back for its backoff: there is no discard (L1800)."
	aReply first = #acknowledged ifFalse: [ ^ self backOff: { anEffectId } ].
	(self outboxStateOf: anEffectId) = #resolved ifFalse: [ ^ self ].
	(self commitOutbox: { { anEffectId. 5. (outbox at: anEffectId) at: 2. aReply last } }) ifTrue: [ dispatcher settle: anEffectId ]
]

{ #category : #dispatch }
TesseraHome >> journalLookedUp: anEffectId reply: aReply [
	"The journal's record of the effect, { state. attempts. resolution }, decides: resolved (or acknowledged) commits Resolved under its last attempt; #retryable — the operator authorized one further attempt, or an idempotent recipient's unknown outcome — has it authorized again; #unresolved commits UnresolvedDelivery where this home's entries do not record it yet, and is looked up again in 5 s; an attempt #dispatching at the journal that no answer of this term covers is reported #unknown (a new leader's case, §6.4.2); #unknown — the journal has no record of an item this home holds Registered or Dispatching n: it failed its assumption (§6.3; §6.4.1 L1631; TM6's slice 6m) — commits UnresolvedDelivery under the item's own last attempt, from Registered directly (L1627: 'An item enters it from Registered as well'), never registering it again (only pending items are registered), and is looked up again as an unresolved one is: only reconciliation takes it further; a Resolved item the journal does not know stays Resolved, compacted only once the journal acknowledges it in reconciliation's new registration (L1633); anything else holds the item back for its backoff. A leader whose item enters UnresolvedDelivery, here or in journalReported:attempt:reply:, holds no attempt of it unsent, to give up and report to reconciliation (§6.4.2 L1651, §6.4.1 L1631, v1.6's eighth draft): its calls for one item go one at a time (TesseraDispatcher isBusy:), and an attempt the journal authorizes is recorded Dispatching and sent in the turn that receives the authorization (journalAuthorized:reply:). A record that shows the item can move on — resolved, or retryable — releases it from the poll's hold at once (TesseraDispatcher settle:)."
	| state held attempt |
	state := aReply first.
	held := self outboxStateOf: anEffectId.
	attempt := aReply size >= 2 ifTrue: [ aReply at: 2 ] ifFalse: [ 0 ].
	(#(#resolved #acknowledged) includes: state) ifTrue: [
		dispatcher settle: anEffectId.
		(#(#registered #dispatching #unresolvedDelivery) includes: held) ifTrue: [
			self commitOutbox: (self outboxChanges: 3 of: anEffectId attempt: attempt) ].
		^ self ].
	state = #retryable ifTrue: [
		dispatcher settle: anEffectId.
		^ dispatcher beRetryable: anEffectId ].
	state = #unresolved ifTrue: [
		(#(#registered #dispatching) includes: held) ifTrue: [ self commitOutbox: (self outboxChanges: 4 of: anEffectId attempt: attempt) ].
		^ dispatcher pollLater: anEffectId at: log reading ].
	state = #dispatching ifTrue: [ ^ dispatcher noteReport: anEffectId attempt: attempt outcome: #unknown evidence: #[] ].
	state = #unknown ifTrue: [
		(#(#registered #dispatching) includes: held) ifTrue: [
			self commitOutbox: { { anEffectId. 4. (outbox at: anEffectId) at: 2. #[] } } ].
		(#(#registered #dispatching #unresolvedDelivery) includes: held) ifTrue: [
			^ dispatcher pollLater: anEffectId at: log reading ] ].
	self backOff: { anEffectId }
]

{ #category : #dispatch }
TesseraHome >> outboxChanges: aCode of: anEffectId attempt: anInteger [
	"The OBC changes that bring a registered or dispatching item to Resolved (3) or UnresolvedDelivery (4) under attempt anInteger: through Dispatching anInteger first where this home's entries hold it Registered — an attempt an earlier leader had authorized at the journal and not yet recorded here —, so that each change follows the lifecycle (§6.4.1 L1618)."
	(self outboxStateOf: anEffectId) = #registered ifTrue: [
		^ { { anEffectId. 2. anInteger. #[] }. { anEffectId. aCode. anInteger. #[] } } ].
	^ { { anEffectId. aCode. anInteger. #[] } }
]

{ #category : #dispatch }
TesseraHome >> commitOutbox: someChanges [
	"Commit an OBC with someChanges, each [effectId, code, attempt, evidence], in the slot (§6.4.1 L1627: each home-side state change is an OutboxControl transition), an observation of publication that is due taking it first (observeIfDue; §2.3); answers whether it committed. A store with no room for it (§2.4) holds the items back for their backoff, to be taken up again."
	someChanges isEmpty ifTrue: [ ^ false ].
	^ [ self observeIfDue.
		self commit: (TesseraTce encode: (TesseraHomeEntries outboxControlHome: configuration home changes: someChanges)) type: #outboxControl.
		true ]
		on: TesseraLogExhausted
		do: [ :e |
			self backOff: (someChanges collect: [ :each | each first ]).
			e return: false ]
]

{ #category : #dispatch }
TesseraHome >> backOff: someEffectIds [
	"Hold these items back for their backoff on the leader's clock (TesseraDispatcher backOff:at:; Appendix A L3343)."
	dispatcher backOff: someEffectIds at: log reading
]

{ #category : #dispatch }
TesseraHome >> outboxStateOf: anEffectId [
	"The state of the outbox item anEffectId, or nil once it is compacted."
	^ (outbox at: anEffectId ifAbsent: [ ^ nil ]) first
]

{ #category : #dispatch }
TesseraHome >> scheduleDispatchWake [
	"Ask to be woken when the next held-back item falls due ({ #dispatch. term }), unless a wake no later than that is asked for already."
	| reading due |
	reading := log reading.
	due := dispatcher nextDueAfter: reading.
	due isNil ifTrue: [ ^ self ].
	(dispatcher wakeAt notNil and: [ dispatcher wakeAt > reading and: [ dispatcher wakeAt <= due ] ]) ifTrue: [ ^ self ].
	dispatcher wakeAt: due.
	log wakeAfter: due - reading token: { #dispatch. leaderTerm } asReadOnlyCopy
]

{ #category : #dispatch }
TesseraHome >> dispatchWake: aTerm [
	"The wake of the term aTerm's next due retry (scheduleDispatchWake): where this replica still leads that term, take up what is due; a wake of another term, or of a replica that leads no more, does nothing."
	(leaderTerm notNil and: [ leaderTerm = aTerm and: [ (log leaderTermFor: leaderTerm) = leaderTerm ] ]) ifFalse: [ ^ self ].
	dispatcher wakeAt: nil.
	self dispatchDue
]

{ #category : #world }
TesseraHome >> worldDispatched: anAnswer [
	"The journal's or the recipient's answer to a request of this replica's, as a simulated world delivers it (dispatched:), then the baton given back; a crash point, or an entry proposed by an incarnation that is gone, ends the turn as a crash (TM6's slice 6h), as worldCertified: does."
	[ [ self dispatched: anAnswer ] on: TesseraLeadershipLost do: [ :e |
			leaderTerm := nil.
			waiting := false.
			e return: nil ].
		log yield ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #dispatch }
TesseraHome >> dispatchReport [
	"The leader's dispatch, for a run's report: { requests made. requests outstanding }."
	^ { dispatcher asks. dispatcher outstanding } asReadOnlyCopy
]

{ #category : #'elapsed time' }
TesseraHome >> keepsTicking [
	"Whether the leader's ledger keeps its schedule of ticks: while something waits (§1.5), and always for the broken variant #doublesFromTheTermsStart, which ticks from its term's start while nothing waits and so starts no offsets when waiting begins later (TesseraHomeConfiguration ledgerVariant; §7.3 L2529)."
	^ self somethingWaits or: [ configuration ledgerVariant = #doublesFromTheTermsStart ]
]

{ #category : #evaluating }
TesseraHome >> evaluateLeavingCharged: aBlock [
	"Run aBlock, a turn's evaluation, inside a transaction it leaves by TesseraTurnLeft; answer { the entry's bytes. its outbox charge } — what its effects charge the outbox quota, 0 for an entry without effects (TesseraTurnLeft charge; TM6's slice 6i) —, or the NotAdmitted response of a refusal. A refusal leaves by TesseraTurnRefused with the leader's counters, which outlive the abandoned transaction, so that the IDs the evaluation took stay burned (§1.1.1). The evaluation proper runs under the turn's two bounds (bounded:in:): at either the kernel ends the whole attempt, no handler or ensure: block inside it running, and delivers its TransactionFailure here, at the atomic: send (isStepLimit, hood item H3; isAllocationLimit, T88), which answers NotAdmitted(LimitExceeded(turnWork)) or NotAdmitted(LimitExceeded(privateAllocation)) (edition 18 §1.3; ADR-T01 G items 3 and 11); what the turn had kept outlives the rollback: how far it had taken OIDs, or the outcome with which the home itself ended it (endedKeeping:, deciding:in:). Any other failure is a fault of the port and goes on to the caller."
	| key |
	key := IdentityObject new.
	turnKey := key.
	^ [ [ [ Transaction atomic: [
			[ aBlock value ] on: Error do: [ :e |
				(self isRefusal: e)
					ifTrue: [
						self keepBurnedUnder: key.
						(TesseraTurnRefused reason: (self reasonOfRefusal: e) serials: table nextSerial effects: nextEffect) signal ]
					ifFalse: [ e pass ] ] ] ]
			on: TesseraTurnLeft do: [ :e | e return: { e entry. e charge } ] ]
		on: TesseraTurnRefused
		do: [ :e |
			table advanceSerialTo: e nextSerial.
			nextEffect := nextEffect max: e nextEffect.
			e return: (TesseraResponse notAdmitted: e messageText asSymbol) ] ]
		on: TransactionFailure
		do: [ :e |
			e isStepLimit ifTrue: [ e return: (self endedKeeping: (Transaction privateKeptKey: key) at: #'LimitExceeded(turnWork)') ].
			e isAllocationLimit ifTrue: [ e return: (self endedKeeping: (Transaction privateKeptKey: key) at: #'LimitExceeded(privateAllocation)') ].
			e pass ]
]

{ #category : #evaluating }
TesseraHome >> leaveWith: aStructure charge: anInteger [
	"Leave the transaction with the entry aStructure, encoded, and what its effects charge the outbox quota, anInteger bytes (TesseraTurnLeft; TM6's slice 6i); an entry past the profile's entry bound is refused."
	| bytes |
	bytes := TesseraTce encode: aStructure.
	bytes size > TesseraProfile entryBound ifTrue: [ ^ TesseraNotAdmitted new signal: 'LimitExceeded(entryBytes)' ].
	^ (TesseraTurnLeft entry: bytes charge: anInteger) signal: 'the turn leaves its transaction'
]

{ #category : #certification }
TesseraHome >> askForCertificationIn: aTerm [
	"As the leader of aTerm, ready or not, outside the slot (§1.5 L882; Appendix A L3362; TM6's slices 6c and 6n): when the certifier says a request is due — the first of the term, the configuration's certificationEvery passed on my clock since the last, or more than its certificationCount sessions closed at the home outside coverage since then with no request outstanding — ask the identity authority through my port for the runs closed there at or above certificationLow, at most TesseraProfile certifiedRunsPerAnswer of them (wantCertification: { home. low. limit. token }), and have a wake come at the interval ({ #certify. aTerm }, certifyWake:), which asks again if nothing else has by then."
	| reading token |
	reading := log reading.
	(certifier isDueAt: reading every: configuration certificationEvery count: configuration certificationCount) ifFalse: [ ^ self ].
	token := certifier askedAt: reading.
	log wantCertification: { configuration home. self certificationLow. TesseraProfile certifiedRunsPerAnswer. token } asReadOnlyCopy.
	log wakeAfter: configuration certificationEvery token: { #certify. aTerm } asReadOnlyCopy
]

{ #category : #certification }
TesseraHome >> askForCertificationAtElection [
	"A new leader asks the identity authority for the runs closed there once its term begins, ready or not (§1.5 L882, v1.6's fifth draft: 'It asks once its term begins, whether or not it is ready, and counts from that request. The request changes nothing at the home, so it needs no readiness'; §7.3 L2525 asserts it). The port's leader takes its readiness only for work (ensureReady, led); until the fifth draft the text had a new leader ask once it was ready, and under leaders that do not stay an idle one never was: no leader asked, a session whose T_session ended at the authority was never closed at the home, and the horizon did not advance (§7.3 step 11 under churn; TM6's slice 6n). The certifier is begun for the term here (TesseraCertificationAsker beginTerm:), and the readiness that may come later in the same term keeps what it holds; an answer that names a range not yet held makes the leader ready to commit it (certified:, commitCertified; L882: 'becoming ready for it where it is not'), and the interval's wake asks again while it leads the term, ready or not (certifyWake:). A replica whose voter leads no term asks nothing."
	| term |
	term := log leaderTermFor: leaderTerm.
	term = #notLeader ifTrue: [ ^ self ].
	certifier beginTerm: term.
	self askForCertificationIn: term
]

{ #category : #'elapsed time' }
TesseraHome >> endWaiting [
	"A wake of the ledger's schedule finds nothing waiting on elapsed time any more, or this replica leading no more: waiting ends, and no tick is proposed until it begins again (§1.5: 'Waiting begins … when something comes to wait after a time in which nothing did'). The port is told (noteWaitingEndedFor:; a simulated world's line #waitingEnded, TM6's slice 6n), so that a run measures a waiting tail only where something waited throughout to the term's end (§1.5 'What a term credits')."
	waiting := false.
	log noteWaitingEndedFor: configuration home
]

{ #category : #checkpoints }
TesseraHome >> askForRoom [
	"The voter's store refused an entry of mine for want of room (§2.4; TesseraLogExhausted). Room comes from checkpoints, and a home cuts one by itself only while a completion or a closure waits for its inclusion (checkpointWake), so that a home its observations fill, one that has just retired what it held, or one beside a quiet home, whose old copy holds the group's log back, would stay full for good. So ask, with the wake { #room }, that every home of the group whose copy is behind cut a checkpoint in a tick interval (roomWake), at most one round in that time (TesseraStorageAccount homesBehindAt:after:): the caller, who sends again under the same key, is then admitted (§7.3 'General resource exhaustion test', item 4; TM6's slice 6i2)."
	log wakeAfter: configuration tickInterval token: { #room } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraHome >> roomWake [
	"The wake a home of my group asked for because the voter's store was full (askForRoom), mine or another: where this replica still leads, cut a checkpoint (checkpoint), whose copies then qualify as every cut's do, and let the voters drop their logs' prefix."
	[ self checkpoint ] on: TesseraLeadershipLost do: [ :e |
		leaderTerm := nil.
		e return: nil ]
]

{ #category : #staging }
TesseraHome >> suppliersCredential: someBytes [
	"The credential that travelled with a supplier's answer, verified under the issuer's key before the statement it signed (§1.2 rule 5; §6.5.5; TesseraStatement verifiedWith:signer:floor:roleKind: leaves this to its caller). Under the open suite nothing is signed, and there is no key."
	| its |
	its := TesseraCredential fromSigned: someBytes.
	configuration issuerKey isNil ifTrue: [ ^ its ].
	^ its verifiedBy: suite issuerKey: configuration issuerKey
]

{ #category : #trust }
TesseraHome >> trustIs: someNews [
	"What the machine trusts now, from its node's loop, which verified and recorded it: { the signed floor. the signed credentials of the identity authority that stand } (TM7's slice 7g). The floor is met first (raiseFloor:), whose staged evidence and answers go with the credentials it refuses; then statements of the authority are verified under these credentials alone. A machine that a floor reached before the authority's next credential knows none: then those that I have go on where the floor accepts them."
	[ self raiseFloor: (TesseraFloor fromSigned: someNews first).
		(someNews at: 2) isEmpty
			ifTrue: [ signers := (signers reject: [ :each | floor refuses: each ]) asArray ]
			ifFalse: [ signers := ((someNews at: 2) collect: [ :each | TesseraCredential fromSigned: each ]) asArray ].
		verified := Set new.
		log yieldServing: self hasWork ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #restoration }
TesseraHome >> isBehindItsFence [
	"Whether this replica's applied state is of an earlier recovery lineage than the one that its group serves: it was restored from a backup, or begins, and its fences are not installed yet (installFence:). It answers nothing out of that state, a stale read among it, since it does not know which sessions were fenced (§6.4.3, step 3)."
	^ self lineage ~= configuration lineage
]

{ #category : #restoration }
TesseraHome >> leadsBehindItsFence [
	"Whether this replica leads its group and is not ready for want of the fence alone (ensureReady, told before): it may commit the fence, and it answers that it knows nothing yet (answerUnreconciled:). Not where the home's checkpoint cannot be read."
	self isBehindItsFence ifFalse: [ ^ false ].
	(quarantined notNil or: [ (log leaderTermFor: leaderTerm) = #notLeader ]) ifTrue: [ ^ false ].
	^ (log blocksOf: configuration home after: appliedIndex) ~= #compacted
]

{ #category : #restoration }
TesseraHome >> admitsNothing [
	"Whether the home waits for its fence or for its recovered baseline (§6.4.3, steps 3 to 6)."
	^ self isBehindItsFence or: [ recovery notNil and: [ recovery isDeclared not ] ]
]

{ #category : #restoration }
TesseraHome >> answerUnreconciled: aDelivery [
	"What a home answers before its recovered baseline, committing nothing and looking at nothing that it holds (the decision T94): a strict read Unavailable(Unreconciled); a request that changes something, and a request to close a session, NotAdmitted(Unreconciled) under a session above the fence, which no earlier lineage can have admitted; the same under an older session, and every status lookup, also of a key whose answer the restored state holds, OutcomeUnknown. Before the fence is installed the home cannot tell the two apart, and all of these are OutcomeUnknown. A request for an observation of publication is sent again (a redirect); a key or a close that is malformed is answered so. After the fence the leader alone answers, once it is ready: another replica may not have applied the baseline yet, and what its leader admitted since."
	| request operation delivery session |
	request := aDelivery first.
	operation := aDelivery at: 2.
	delivery := aDelivery at: 3.
	operation = #query: ifTrue: [ ^ self answer: delivery with: (TesseraResponse unavailable: #Unreconciled) ].
	operation = #observePublication: ifTrue: [ ^ self answer: delivery with: (TesseraResponse redirect: log leaderHint) ].
	(self isBehindItsFence or: [ operation = #lookUp: ]) ifTrue: [ ^ self answer: delivery with: TesseraResponse outcomeUnknown ].
	session := operation = #closeSession:
		ifTrue: [ request session ]
		ifFalse: [ (self keyFrom: request key) ifNotNil: [ :key | key at: 5 ] ].
	session isInteger ifFalse: [ ^ self answer: delivery with: (TesseraResponse malformed: 'a key that is malformed, past the key bound or not of this home, or a close that names no session') ].
	leaderTerm isNil ifTrue: [ ^ self answer: delivery with: (TesseraResponse redirect: log leaderHint) ].
	self answer: delivery with: (session <= recovery lastFence ifTrue: [ TesseraResponse outcomeUnknown ] ifFalse: [ TesseraResponse notAdmitted: #Unreconciled ])
]

{ #category : #restoration }
TesseraHome >> isIncompleteSession: aSession [
	"Whether the home's request table may lack what was admitted under aSession: a fence closed it, and reconciliation has not settled it (§6.4.4). A session retired at the home was closed and complete before the backup was cut."
	^ recovery notNil and: [ (recovery isIncomplete: aSession) and: [ (self isRetired: aSession) not ] ]
]

{ #category : #restoration }
TesseraHome >> isIncomplete: aKey [
	^ self isIncompleteSession: (aKey at: 5)
]

{ #category : #restoration }
TesseraHome >> fencesStated: someBytes [
	"The machine of this replica has the identity authority's statement of the fences, someBytes (type 4), which it asks for from its start until the lineage is in service (the approved formats, 7), and hands it to each home that it runs. Kept in memory while this home still needs it, by a follower too, which may lead later; then followed (followFences)."
	self admitsNothing ifFalse: [ ^ self ].
	fencesWord := someBytes.
	self followFences
]

{ #category : #restoration }
TesseraHome >> followFences [
	"Where this replica leads a home that waits for its fence or its baseline, commit what the authority's last statement allows: the fence first (installFence:), and the baseline once it says that the lineage is in service (declareBaseline:); §6.4.3, steps 3 and 6. Tried again after a second where the entry found no room or the leadership was in doubt, since the statement is not sent again. A statement that is none of my lineage's is dropped: the machine asks for the next one."
	fencesWord isNil ifTrue: [ ^ self ].
	[ (self ensureReady isNil and: [ self leadsBehindItsFence ]) ifTrue: [ self installFence: fencesWord ].
	(leaderTerm notNil and: [ self admitsNothing and: [ ((self fenceStatement: fencesWord) body at: 2) = 1 ] ]) ifTrue: [ self declareBaseline: fencesWord ] ]
		on: TesseraTrustRefused, TesseraLeadershipLost, TesseraLogExhausted
		do: [ :e |
			(e isKindOf: TesseraTrustRefused)
				ifTrue: [ fencesWord := nil ]
				ifFalse: [
					leaderTerm := nil.
					waiting := false.
					log wakeAfter: 1000000 token: { #fences } asReadOnlyCopy ].
			e return: nil ].
	self admitsNothing ifFalse: [ fencesWord := nil ]
]

{ #category : #world }
TesseraHome >> worldFences: someBytes [
	"The authority's statement of the fences, as a simulated world delivers it (fencesStated:), then the baton given back; a crash point ends the turn."
	[ self fencesStated: someBytes.
		log yieldServing: self hasWork ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #restoration }
TesseraHome >> fenceStatement: someBytes [
	"The authority's statement of the fences (type 4) that someBytes hold, verified, of the lineage that my group serves; TesseraTrustRefused otherwise."
	| statement |
	statement := self verifiedStatement: someBytes type: 4.
	(statement notNil and: [ statement lineage = configuration lineage and: [ statement body size = 2 and: [ statement body first notEmpty ] ] ]) ifFalse: [
		^ TesseraTrustRefused new signal: 'no statement of the fences before lineage ' , configuration lineage printString ].
	^ statement
]

{ #category : #restoration }
TesseraHome >> installFence: someBytes [
	"Install the fences that the authority's statement someBytes lists into this home, before it answers anything (§6.4.3, step 3; SFN, TM9's slice 9c), and then make this leader ready, whose first block lies in the new allocation incarnation. They must hold the lineage of the applied state, unless the home begins here, and extend those that a restoration before installed. Refused with TesseraTrustRefused otherwise; nothing to do where the state is of my group's lineage. Answers the revision, or a redirect where this replica leads nothing."
	| statement fences held isNew |
	self ensureReady ifNotNil: [ ^ revision ].
	self leadsBehindItsFence ifFalse: [ ^ TesseraResponse redirect: log leaderHint ].
	statement := self fenceStatement: someBytes.
	fences := statement body first.
	isNew := configuration lowSerial = 1.
	held := recovery ifNil: [ #() ] ifNotNil: [ :its | its fences ].
	((isNew or: [ fences anySatisfy: [ :each | each first = self lineage ] ])
		and: [ fences size > held size and: [ (fences copyFrom: 1 to: held size) asArray = held asArray ] ])
			ifFalse: [ ^ TesseraTrustRefused new signal: 'the fences do not follow from the state that this home was restored to' ].
	self
		commit: (TesseraTce encode: (TesseraHomeEntries
			fenceHome: configuration home
			lineage: configuration lineage
			fences: fences
			serials: { configuration lowSerial. configuration highSerial }
			effects: { configuration lowEffect. configuration highEffect }
			evidence: (TesseraSha384 digestOf: someBytes)
			isNew: isNew))
		type: #sessionControl
		term: caughtUpIn.
	self scheduleCheckpoint.
	self ensureReady ifNil: [ ^ TesseraResponse redirect: log leaderHint ].
	^ revision
]

{ #category : #restoration }
TesseraHome >> declareBaseline: someBytes [
	"The authority's statement someBytes says that my lineage is in service: the recovered baseline is declared at this home, and it admits requests from now on (§6.4.3, step 6; BAS). Refused with TesseraTrustRefused where the statement does not say so, or lists other fences than the ones installed here. Answers the revision of the baseline, the first one where it is declared already."
	| statement |
	self ensureReady ifNil: [
		self isBehindItsFence ifTrue: [ ^ TesseraTrustRefused new signal: 'the fences are not installed yet' ].
		^ TesseraResponse redirect: log leaderHint ].
	recovery ifNil: [ ^ TesseraTrustRefused new signal: 'this home was not restored' ].
	recovery isDeclared ifTrue: [ ^ recovery baseline ].
	statement := self fenceStatement: someBytes.
	((statement body at: 2) = 1 and: [ (TesseraRecovery fencesFrom: statement body first) = recovery fences ]) ifFalse: [
		^ TesseraTrustRefused new signal: 'the statement does not say that this lineage is in service after these fences' ].
	self
		commit: (TesseraTce encode: (TesseraHomeEntries baselineHome: configuration home lineage: self lineage evidence: (TesseraSha384 digestOf: someBytes)))
		type: #sessionControl.
	^ recovery baseline
]

{ #category : #restoration }
TesseraHome >> settle: someRuns issuedIn: aLineage evidence: aDigest [
	"Commit the proof that the home holds all that was admitted under the sessions of someRuns, { low. high } each (§6.4.4; RCN): their table is complete from now on. It must reach the lineage that issued them, through that one's fence, which aLineage names: what a later lineage shows proves nothing about them, and such a proof is refused (TesseraTrustRefused), as is one about a session above the fence. Answers the revision."
	| runs |
	self checkReconciling ifNotNil: [ :response | ^ response ].
	runs := TesseraIdRuns fromRuns: someRuns.
	runs do: [ :run | self checkIssuer: aLineage of: run first; checkIssuer: aLineage of: run last ].
	self commit: (TesseraTce encode: (TesseraHomeEntries reconciledHome: configuration home lineage: self lineage kind: 2 issuer: aLineage content: runs tce evidence: aDigest)) type: #sessionControl.
	^ revision
]

{ #category : #restoration }
TesseraHome >> proveNotAdmitted: someKeyBytes issuedIn: aLineage evidence: aDigest [
	"Commit the proof that the key someKeyBytes hold was never admitted in aLineage, which issued its session (§6.4.4, a proof of non-admission for one key; RCN). A lookup of that key is answered ClosedSession from now on; the session's table stays incomplete, and every other key under it unknown. Refused for a key that the home holds a completion of. Answers the revision."
	| key digest |
	self checkReconciling ifNotNil: [ :response | ^ response ].
	key := self keyFrom: someKeyBytes.
	key ifNil: [ ^ TesseraTrustRefused new signal: 'a key that is malformed or not of this home' ].
	self checkIssuer: aLineage of: (key at: 5).
	digest := TesseraRecords digestOf: key.
	(self records: digest) ifTrue: [ ^ TesseraTrustRefused new signal: 'that key was admitted: the home holds its outcome' ].
	self commit: (TesseraTce encode: (TesseraHomeEntries reconciledHome: configuration home lineage: self lineage kind: 1 issuer: aLineage content: { key at: 5. digest } evidence: aDigest)) type: #sessionControl.
	^ revision
]

{ #category : #restoration }
TesseraHome >> reconcileBy: aReport [
	"Commit what a reconciliation settles about this home (TesseraReconciliation), aReport { the lineage that issued the sessions. the settled runs. the KEYs proved never admitted. the digest of the evidence. the completions found that the state lacks. the keys of the settled sessions, { session. tableDigestOf: them } each }: nothing for what the home holds already. The completions first, since only with them the table is complete for their sessions. A session is settled only where this home holds the keys that the report calls complete, no fewer and no others: the report may be about another state than the one that the group began with. What is refused of it holds up nothing else.

	Answers { the runs that it leaves open for that reason. why something of it was refused, in words, as bytes }, both of which the deployment has to be told; or nil where this replica does not lead."
	| fresh doubtful refusals |
	self checkReconciling ifNotNil: [ :response | ^ nil ].
	refusals := OrderedCollection new.
	(aReport at: 5) do: [ :each | self noting: refusals do: [ self recordLate: each issuedIn: aReport first evidence: (aReport at: 4) ] ].
	fresh := (TesseraIdRuns fromRuns: (aReport at: 2)) intersection: recovery incompleteRuns.
	doubtful := self sessionsIn: fresh thatDifferFrom: (aReport at: 6).
	(fresh difference: doubtful) isEmpty ifFalse: [ self noting: refusals do: [ self settle: (fresh difference: doubtful) runs issuedIn: aReport first evidence: (aReport at: 4) ] ].
	(aReport at: 3) do: [ :each | | key |
		key := self keyFrom: each.
		(key notNil and: [ recovery hasProofOf: (TesseraRecords digestOf: key) session: (key at: 5) ]) ifFalse: [
			self noting: refusals do: [ self proveNotAdmitted: each issuedIn: aReport first evidence: (aReport at: 4) ] ] ].
	^ { doubtful tce. refusals asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #restoration }
TesseraHome >> noting: someRefusals do: aBlock [
	"Carry out one part of a report; why it was refused goes into someRefusals, each reason once."
	aBlock on: TesseraTrustRefused do: [ :e | | why |
		why := (e messageText ifNil: [ 'refused' ]) utf8Encoded.
		(someRefusals includes: why) ifFalse: [ someRefusals add: why ].
		e return: nil ]
]

{ #category : #restoration }
TesseraHome >> sessionsIn: someRuns thatDifferFrom: someTables [
	"The sessions of someRuns under which this home holds other keys than someTables say (reconcileBy:), as runs."
	| told own |
	told := Dictionary new.
	someTables do: [ :each | told at: each first put: each last ].
	own := (sessionKeys keys asArray select: [ :each | someRuns includes: each ]) asSet.
	own addAll: (told keys select: [ :each | someRuns includes: each ]).
	^ TesseraIdRuns fromRuns: ((own asArray reject: [ :each |
		(told at: each ifAbsent: [ nil ]) = ((sessionKeys at: each ifAbsent: [ nil ]) ifNotNil: [ :keys | self class tableDigestOf: keys asArray ]) ])
		collect: [ :each | { each. each } ])
]

{ #category : #restoration }
TesseraHome class >> tableDigestOf: someKeyDigests [
	"What stands for the keys of one session, in whatever order they come."
	^ TesseraSha384 digestOf: (TesseraTce encode: (someKeyDigests asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ]))
]

{ #category : #world }
TesseraHome >> worldOrdered: someBytes [
	"An operator's order about what a restoration left open, as my node's loop brings it from the identity authority, which saw to the right (carryOut:; TM9's slice 9g5); my result goes back the same way. A replica that does not lead, or stops leading meanwhile, says nothing: the next leader is given the order again, and what stands is not committed twice."
	[ | result |
		result := [ self carryOut: someBytes ] on: TesseraLeadershipLost, TesseraLogExhausted do: [ :e |
			leaderTerm := nil.
			waiting := false.
			e return: ((e isKindOf: TesseraLogExhausted) ifTrue: [ TesseraTce encode: { 2. 'the storage of its group has no room for another entry' utf8Encoded } ] ifFalse: [ nil ]) ].
		result isNil ifFalse: [ log settled: { configuration home. TesseraSha384 digestOf: someBytes. result } asReadOnlyCopy ].
		log yieldServing: self hasWork ]
		on: TesseraCrash
		do: [ :e | e return: log crashed ]
]

{ #category : #restoration }
TesseraHome >> carryOut: someBytes [
	"Carry out an order, a TCE-1 item: { 0. any bytes. n }, tell the late findings from the n-th on; { 1. a report }, commit what it settles (reconcileBy:); { 2. a KEY's bytes. a digest }, a person has decided about that finding (decideLate:evidence:). Answers the bytes of { 1. the runs that a report leaves open because this home holds other keys. why findings of it were refused, in words. findings. the runs of sessions of before of which this home does not know everything now (openRuns). how many findings nobody has decided about. how many there are in all. the index through which I had applied my group's log as I said so: a backup that ends there or later holds all of it }, or of { 2. why the order is refused }; nil where I do not lead, or stopped leading before it was done.

	The findings are told on demand alone, and a page at a time (lateFrom:): a result has to fit a frame, or the node that brings it could not go on."
	| order term |
	term := self ensureReady.
	term isNil ifTrue: [ ^ nil ].
	order := TesseraTce decode: someBytes.
	^ [ | var outcome var page |
		outcome := { #(). #() }.
		page := #().
		order first = 0 ifTrue: [ page := self lateFrom: order last ].
		order first = 1 ifTrue: [
			(TesseraRecords isReport: (order at: 2)) ifFalse: [ ^ TesseraTce encode: { 2. 'no report about a home' utf8Encoded } ].
			outcome := (self reconcileBy: (order at: 2)) ifNil: [ ^ nil ] ].
		order first = 2 ifTrue: [
			(self decisionAbout: (order at: 2)) ifNotNil: [ :its | its last = (order at: 3) ifFalse: [
				^ TesseraTce encode: { 2. ('a person decided about that finding already, at revision ' , its first printString , ', for another reason: this decision is recorded nowhere here') utf8Encoded } ] ].
			self decideLate: (order at: 2) evidence: (order at: 3) ].
		self ensureReady = term ifFalse: [ ^ nil ].
		TesseraTce encode: { 1. outcome first. outcome last. page. self openRuns. self lateReport size. self lateList size. appliedIndex } ]
		on: TesseraTrustRefused
		do: [ :e | e return: (TesseraTce encode: { 2. (e messageText ifNil: [ 'refused' ]) utf8Encoded }) ]
]

{ #category : #restoration }
TesseraHome >> openRuns [
	"The sessions issued before my lineage under which an unfamiliar key is OutcomeUnknown still (isIncompleteSession:), as runs. Where they are more than a hundred thousand, which a frame would hardly hold, the last one covers all that follow: whoever asks whether nothing is open is never told so falsely."
	| runs |
	recovery isNil ifTrue: [ ^ #() ].
	runs := (recovery incompleteRuns difference: self retiredRuns) tce.
	^ self class first: 100000 of: runs
]

{ #category : #restoration }
TesseraHome class >> first: aCount of: someRuns [
	"someRuns, ascending, as aCount runs at most that cover them all."
	someRuns size <= aCount ifTrue: [ ^ someRuns ].
	^ (someRuns copyFrom: 1 to: aCount - 1) copyWith: { (someRuns at: aCount) first. someRuns last last }
]

{ #category : #restoration }
TesseraHome >> decisionAbout: someKeyBytes [
	"{ the revision at which a person's decision about the finding of that key was recorded. the digest of its reason }, or nil."
	| key |
	recovery isNil ifTrue: [ ^ nil ].
	key := self keyFrom: someKeyBytes.
	^ key ifNotNil: [ (recovery lateOf: (TesseraRecords digestOf: key)) ifNotNil: [ :found | (found at: 5) ifNotNil: [ :at | { at. found at: 7 } ] ] ]
]

{ #category : #restoration }
TesseraHome >> lateFrom: aNumber [
	"The findings of lateList from the aNumber-th on, as many as together stay below 4 MiB, and one at least. One alone is no larger than the entry that recorded it."
	| all found var size |
	all := self lateList.
	found := OrderedCollection new.
	size := 0.
	aNumber to: all size do: [ :i |
		size := size + (TesseraTce encode: (all at: i)) size.
		(found notEmpty and: [ size > 4194304 ]) ifTrue: [ ^ found asArray ].
		found add: (all at: i) ].
	^ found asArray
]

{ #category : #restoration }
TesseraHome >> recordLate: aFinding issuedIn: aLineage evidence: aDigest [
	"Commit that a request completed in aLineage whose change the restored state lacks (the decisions T93 and T96; RCN, kind 3), aFinding { KEY as bytes. the binding's digest. the outcome. the receipt. its effects, { effect ID. outbox item } each. the binding's bytes or nil }. It is evidence for that key alone: no object changes, and the effects are held here and never reach the outbox, until a person has decided about them (lateReport, decideLate:evidence:). Nothing to do for a key that the home holds already. Refused with TesseraTrustRefused where the home committed proof that the key was never admitted, since then one of the two is wrong and the deployment has to be told; and for a finding that fits no entry. Answers the revision."
	| key digest content |
	self checkReconciling ifNotNil: [ :response | ^ response ].
	key := self keyFrom: aFinding first.
	key ifNil: [ ^ TesseraTrustRefused new signal: 'a key that is malformed or not of this home' ].
	self checkIssuer: aLineage of: (key at: 5).
	digest := TesseraRecords digestOf: key.
	((self records: digest) or: [ (recovery lateOf: digest) notNil ]) ifTrue: [ ^ revision ].
	((recovery isIncomplete: (key at: 5)) and: [ (recovery hasProofOf: digest session: (key at: 5)) not ]) ifFalse: [
		^ TesseraTrustRefused new signal: 'the home holds proof that this key was never admitted, and it is shown completed' ].
	content := TesseraTce encode: (TesseraHomeEntries reconciledHome: configuration home lineage: self lineage kind: 3 issuer: aLineage content: { key. aFinding at: 2. aFinding at: 3. aFinding at: 4. aFinding at: 5. aFinding at: 6 } evidence: aDigest).
	content size <= TesseraProfile entryBound ifFalse: [ ^ TesseraTrustRefused new signal: 'the finding fits no entry: ' , content size printString , ' bytes' ].
	self commit: content type: #sessionControl.
	self scheduleCheckpoint.
	^ revision
]

{ #category : #restoration }
TesseraHome >> applyLate: anEntry [
	"RCN of kind 3 (recordLate:issuedIn:evidence:): what the home's recovery becomes. The key completes here at this revision, with the outcome and the receipt that it had, whose revision counts in the old lineage; LATE says so beside them."
	| content key digest completion |
	content := anEntry at: 6.
	key := content first.
	digest := TesseraRecords digestOf: key.
	completion := TesseraCompletion binding: (content at: 2) outcome: (content at: 3) revision: revision receipt: (content at: 4).
	completions at: digest put: completion.
	(sessions includesKey: (key at: 5)) ifFalse: [ sessions at: (key at: 5) put: (key at: 4) ].
	(sessionKeys at: (key at: 5) ifAbsentPut: [ Set new ]) add: digest.
	^ recovery
		finding: digest
		session: (key at: 5)
		late: (TesseraTce encode: (TesseraRecords
			lateKey: key
			lineage: (anEntry at: 5)
			record: (completion isCommitted ifTrue: [ content at: 4 ] ifFalse: [ content at: 3 ])
			serving: self lineage
			revision: revision))
		items: (content at: 5)
		binding: (content at: 6)
]

{ #category : #restoration }
TesseraHome >> awaitsDecision: aKeyDigest [
	"Whether the key's completion was found late and nobody has decided about it yet: until then its result is not discarded, since the deployment's list shows it (lateReport), and so its session is not compacted either (§1.5 condition 2)."
	| found |
	recovery isNil ifTrue: [ ^ false ].
	found := recovery lateOf: aKeyDigest.
	^ found notNil and: [ (found at: 5) isNil ]
]

{ #category : #restoration }
TesseraHome >> applyDecision: anEntry at: aPosition [
	"RCN of kind 4 (decideLate:evidence:): what the home's recovery becomes. The delay with which the completion would have been retired may have ended without it (awaitsDecision:), so a completion that a qualifying checkpoint includes gets another one from here on; one that none includes yet gets its delay with the inclusion."
	| completion |
	completion := completions at: (anEntry at: 6).
	completion revision <= includedRevision ifTrue: [ delays at: aPosition first put: { completion revision. creditedTime } asReadOnlyCopy ].
	^ recovery deciding: (anEntry at: 6) at: revision because: (anEntry at: 7)
]

{ #category : #restoration }
TesseraHome >> lateReport [
	"The deployment's list (T93): of every finding that nobody has decided about yet { the bytes of LATE. the outcome. the receipt. the effects held, { effect ID. item } each. the bytes of the binding, or nil where no log of the old voters has the request's entry any more }, so that a person can decide whether to do the work again as a new request, and what becomes of the effects once they are checked against the journal and the recipient (§6.4.4): work done again before that could send an effect twice."
	recovery isNil ifTrue: [ ^ #() asReadOnlyCopy ].
	^ ((recovery late select: [ :each | (each at: 5) isNil ]) collect: [ :each | | completion |
		completion := completions at: each first.
		{ each at: 3. completion outcome. completion receipt. each at: 4. each at: 6 } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #restoration }
TesseraHome >> lateList [
	"What I know of the deployment's list (finding 54, T107), in the order of the keys' digests, so that a list told page by page leaves none out where one is decided about meanwhile: what nobody has decided about, as lateReport has it, with nil behind it; and what was decided, marked so and never taken away, also when its session is compacted: { the bytes of LATE. nil. nil. #(). nil. { the revision of the decision. the digest of its reason } }. The identity authority knows the decisions that were made after the state I began from (TesseraRestorer late:home:)."
	| open |
	recovery isNil ifTrue: [ ^ #() asReadOnlyCopy ].
	open := ReadStream on: self lateReport.
	^ ((recovery late collect: [ :each |
		(each at: 5) isNil
			ifTrue: [ (open next asArray copyWith: nil) asReadOnlyCopy ]
			ifFalse: [ { each at: 3. nil. nil. #() asReadOnlyCopy. nil. { each at: 5. each at: 7 } asReadOnlyCopy } asReadOnlyCopy ] ]) asArray) asReadOnlyCopy
]

{ #category : #restoration }
TesseraHome >> decideLate: someKeyBytes evidence: aDigest [
	"A person has decided about the finding of the key: it stays on the list (lateList), marked as decided, without its binding and the effects held, which this home never sends; its answer stays as it is (RCN, kind 4). aDigest is that of what was decided, which the deployment keeps with the list's item. Refused where there is no such finding; nothing to do where it was decided. Answers the revision."
	| key found |
	self checkReconciling ifNotNil: [ :response | ^ response ].
	key := self keyFrom: someKeyBytes.
	found := key ifNotNil: [ recovery lateOf: (TesseraRecords digestOf: key) ].
	found isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'no finding about that key' ].
	(found at: 5) notNil ifTrue: [ ^ revision ].
	self commit: (TesseraTce encode: (TesseraHomeEntries reconciledHome: configuration home lineage: self lineage kind: 4 issuer: (recovery issuerOf: (key at: 5)) content: found first evidence: aDigest)) type: #sessionControl.
	^ revision
]

{ #category : #restoration }
TesseraHome >> beside: aResponse key: aKeyDigest session: aSession [
	"aResponse with what a restored home says beside an answer about a key (the approved formats, 5 and 6): the lineage that completed it, in which the receipt's revision counts, with the one that serves now; and LATE, where the state lacks its change. A home that was never restored says nothing more."
	| found |
	(recovery isNil or: [ (#(#committed #rejected #retiredRequest) includes: aResponse kind) not ]) ifTrue: [ ^ aResponse ].
	found := recovery lateOf: aKeyDigest.
	^ aResponse from: (recovery issuerOf: aSession) serving: self lineage late: (found ifNotNil: [ found at: 3 ])
]

{ #category : #restoration }
TesseraHome >> besideRead: aResponse [
	"A strict read's answer from a restored home names the lineage that serves (finding 48), so that a caller which held a position of an earlier one learns that it means nothing any more (§2.3, 'Across a restoration')."
	^ recovery isNil ifTrue: [ aResponse ] ifFalse: [ aResponse from: nil serving: self lineage late: nil ]
]

{ #category : #restoration }
TesseraHome >> checkReconciling [
	"nil where this replica leads a restored home whose fences are installed; the redirect to answer, or TesseraTrustRefused, otherwise. Where I am ready already I do not make myself ready anew: a reconciliation compares its report with what I hold and settles sessions then, all of it in one term (carryOut:)."
	(leaderTerm isNil and: [ self ensureReady isNil ]) ifTrue: [
		self isBehindItsFence ifTrue: [ ^ TesseraTrustRefused new signal: 'this home has no fence installed' ].
		^ TesseraResponse redirect: log leaderHint ].
	recovery isNil ifTrue: [ ^ TesseraTrustRefused new signal: 'this home was not restored' ].
	^ nil
]

{ #category : #restoration }
TesseraHome >> checkIssuer: aLineage of: aSession [
	((aSession between: 1 and: recovery lastFence) and: [ (recovery issuerOf: aSession) = aLineage ]) ifFalse: [
		^ TesseraTrustRefused new signal: 'session ' , aSession printString , ' was not issued in lineage ' , aLineage printString , ', so that its log proves nothing about it' ]
]

{ #category : #restoration }
TesseraHome >> applyRecovery: anEntry at: aPosition [
	"SFN, RCN and BAS (TesseraHomeEntries): what a restoration changes in the home's control state. A leader that does not know its predecessor's SFN or BAS to be committed proposes one of its own, and requests may stand between the two in the log: the second changes nothing, or it would take the return to service back."
	anEntry first = 106 ifTrue: [ ^ self applyFence: anEntry ].
	(anEntry first = 108 and: [ recovery isDeclared ]) ifTrue: [ ^ revision ].
	revision := revision + 1.
	anEntry first = 108
		ifTrue: [ recovery := recovery declaredAt: revision ]
		ifFalse: [ recovery := (anEntry at: 4) = 1
			ifTrue: [ recovery proving: ((anEntry at: 6) at: 2) session: (anEntry at: 6) first ]
			ifFalse: [ (anEntry at: 4) = 2
				ifTrue: [ recovery settling: (TesseraIdRuns fromRuns: (anEntry at: 6)) ]
				ifFalse: [ (anEntry at: 4) = 3
					ifTrue: [ self applyLate: anEntry ]
					ifFalse: [ self applyDecision: anEntry at: aPosition ] ] ] ].
	^ revision
]

{ #category : #restoration }
TesseraHome >> applyFence: anEntry [
	"SFN: the home is of the entry's lineage from this revision on. Every session at or below the last fence is closed against new admission, those not closed yet by one range closure, which is no certified coverage: that comes from the authority as ever. Their table is incomplete but for what an earlier restoration settled (TesseraRecovery), or complete for every one of them where the home begins here: nothing can have been admitted at it before (§6.4.3, 'The session fence'). The reservations of the old allocation incarnation are abandoned."
	| fences fresh |
	(recovery notNil and: [ recovery lineage >= (anEntry at: 3) ]) ifTrue: [ ^ revision ].
	fences := anEntry at: 4.
	revision := revision + 1.
	fresh := (TesseraIdRuns from: 1 to: fences last last) difference: self closedOrRetiredRuns.
	fresh isEmpty ifFalse: [ rangeClosures add: { fresh. revision. nil } asReadOnlyCopy ].
	furtherRanges := OrderedCollection new.
	recovery := TesseraRecovery
		lineage: (anEntry at: 3)
		fences: fences
		from: (anEntry at: 5) first
		settled: ((anEntry at: 8)
			ifTrue: [ TesseraIdRuns from: 1 to: fences last last ]
			ifFalse: [ recovery ifNil: [ TesseraIdRuns empty ] ifNotNil: [ :its | its settledRuns ] ])
		proofs: (recovery ifNil: [ #() ] ifNotNil: [ :its | its proofs ])
		late: (recovery ifNil: [ #() ] ifNotNil: [ :its | its late ]).
	^ revision
]

{ #category : #restoration }
TesseraHome >> recovery [
	"What a restoration left in the applied state (TesseraRecovery), or nil."
	^ recovery
]
