"I hold the values of TESSERA's default execution profile, P0-default-24 (Appendix A, the sizing part), that the port's code uses, class side only: each method answers one value and names its row. The port's own profile, MT-P0-1 (tessera/docs/profile.md; ADR-T01 G), takes these values and states every difference; the page names its reproducibility part, edition 18 and the port's edition (tessera/docs/edition.md). A value changes only by a new profile version, never in place (TESSERA §0.5)."
Class {
	#name : #TesseraProfile,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Encoding'
}

{ #category : #'encoded sizes' }
TesseraProfile class >> bindingBound [
	"Appendix A, Encoded sizes: a binding of at most 8 KiB."
	^ 8192
]

{ #category : #transition }
TesseraProfile class >> dependencyCharge [
	"Appendix A, Transition: 32 bytes for each object in the dependency set."
	^ 32
]

{ #category : #transition }
TesseraProfile class >> effectCharge [
	"Appendix A, Transition: 128 bytes for each effect."
	^ 128
]

{ #category : #effects }
TesseraProfile class >> effectsPerRequest [
	"Appendix A, Effects: at most 16 per request."
	^ 16
]

{ #category : #'encoded sizes' }
TesseraProfile class >> entryBound [
	"Appendix A, Encoded sizes: an entry of at most 1 MiB."
	^ 1048576
]

{ #category : #'encoded sizes' }
TesseraProfile class >> keyBound [
	"Appendix A, Encoded sizes: a request key of at most 1 KiB."
	^ 1024
]

{ #category : #identity }
TesseraProfile class >> profileName [
	"The profile version these values belong to (TESSERA Appendix A)."
	^ 'P0-default-24'
]

{ #category : #'encoded sizes' }
TesseraProfile class >> resultBound [
	"Appendix A, Encoded sizes: a result of at most 64 KiB."
	^ 65536
]

{ #category : #transition }
TesseraProfile class >> transitionBound [
	"Appendix A, Transition: 960 KiB charged to one evaluation."
	^ 983040
]

{ #category : #turns }
TesseraProfile class >> turnWork [
	"Appendix A, Turn work: at most 1,000,000 bytecodes (on ManyTalk: steps, ADR-T01 G item 3), enforced by TesseraHome on a request's preconditions and operation and on a query's evaluation (Transaction stepLimit:key:during:, hood item H3), the home's own work for TESSERA §1.1.3's primitives and enqueue: charged by edition 18's R5.5 column (T47); past it NotAdmitted(LimitExceeded(turnWork))."
	^ 1000000
]

{ #category : #'identity reservations' }
TesseraProfile class >> oidReservation [
	"Appendix A, Identity reservations: OIDs are reserved to a home 2^20 at a time."
	^ 1048576
]

{ #category : #'identity reservations' }
TesseraProfile class >> effectIdReservation [
	"Appendix A, Identity reservations: effect IDs are reserved to a home 2^16 at a time."
	^ 65536
]

{ #category : #effects }
TesseraProfile class >> effectBytes [
	"Appendix A, Effects: at most 64 KiB in total per request, which the port reads as the sum of the requests' encoded instructions (edition 18 R8)."
	^ 65536
]

{ #category : #'identity reservations' }
TesseraProfile class >> oidBlock [
	"Appendix A, Identity reservations: a leader's allocation block holds 2^14 OIDs (§1.1.1, 'Allocation by term'); gate runs may shrink it."
	^ 16384
]

{ #category : #'identity reservations' }
TesseraProfile class >> effectIdBlock [
	"Appendix A, Identity reservations: a leader's allocation block holds 2^8 effect IDs (§1.1.1, §6.4.1); gate runs may shrink it."
	^ 256
]

{ #category : #turns }
TesseraProfile class >> privateAllocationBytes [
	"Appendix A, Private allocation: at most 4 MiB per turn, by the encoded sizes that edition 18's R5.5 counts. The port counts the deeply immutable copies alone, which the home makes (TesseraHome deeplyImmutableCopyOf:in:); for the rest it has privateAllocationHeap."
	^ 4194304
]

{ #category : #turns }
TesseraProfile class >> privateAllocationHeap [
	"Appendix A, Private allocation: at most 4 MiB per turn, by the encoded sizes that edition 18's R5.5 counts. But for a turn's copies the port does not count those (privateAllocationBytes). It bounds what a turn allocates in ManyTalk's heap, 256 MiB, above everything that a turn within the edition's bounds can allocate there: 185.8 MiB, the largest one that was found, with its stack (T88). So what this refuses passes the edition's bound too, NotAdmitted(LimitExceeded(privateAllocation)); what lies between the two is admitted (profile difference 11)."
	^ 268435456
]

{ #category : #turns }
TesseraProfile class >> privateAllocationObjects [
	"Appendix A, Private allocation: at most 10,000 objects per turn, so the most OIDs one turn may take: a leader holds that many before it admits a turn (§1.1.1)."
	^ 10000
]

{ #category : #admission }
TesseraProfile class >> attemptQueuePositions [
	"Appendix A, Attempt queue: at most 1,024 queue positions per home (§6.2, §2.5); overflow answers QueueFull."
	^ 1024
]

{ #category : #admission }
TesseraProfile class >> waitingAttemptsPerKey [
	"Appendix A, Coalescing: at most 64 waiting attempts per key or query key (§6.2); the port bounds each waiting group by it."
	^ 64
]

{ #category : #'elapsed time' }
TesseraProfile class >> tickIntervalMicros [
	"Appendix A, Elapsed-time evidence: the tick interval, 60 seconds, in microseconds. A gate run that scales T_retire scales it with it (L3356)."
	^ 60000000
]

{ #category : #'elapsed time' }
TesseraProfile class >> timerRateBound [
	"Appendix A, Elapsed-time evidence: the leader's monotonic timer is assumed to run at no more than 1.01 times real time; every credited span is divided by it (§1.5). An assumption, stated in the conformance report (§7)."
	^ 101 / 100
]

{ #category : #checkpoints }
TesseraProfile class >> checkpointCopies [
	"Appendix A, Checkpoints: full replicated checkpoints; a manifest qualifies, and a prefix may be dropped, only once verified copies exist on at least two voters (§1.5, §2.4)."
	^ 2
]

{ #category : #retirement }
TesseraProfile class >> retireMicros [
	"Appendix A, T_retire: 24 hours, in microseconds, from a completion's verified inclusion in a qualifying manifest to its earliest retirement (§1.5 condition 3). Gate runs may scale it to no less than 60 seconds and must report the value used (L3355)."
	^ 86400000000
]

{ #category : #retirement }
TesseraProfile class >> inclusionLagMicros [
	"Appendix A, Inclusion lag bound: 1 hour, in microseconds, from the commit of a transition at a home to its verified inclusion in a qualifying manifest (§1.5). A home keeps within it while its group can commit and has the staging space and the voters a qualifying manifest needs; a leader cuts a checkpoint once its oldest transition not yet included has waited half of it."
	^ 3600000000
]

{ #category : #retirement }
TesseraProfile class >> retirementBatch [
	"The most keys one retirement transition names: the port's own value, so that an entry of key digests (48 bytes each) and dispositions stays far below the entry bound (Appendix A gives none)."
	^ 1024
]

{ #category : #sessions }
TesseraProfile class >> sessionLifetimeMicros [
	"Appendix A, Session lifetime T_session: at most 7 days open, in microseconds on the identity authority's own clock, from a session's issuance to its closure there, which the authority certifies to homes (§1.5). Gate runs may scale it to no less than 60 seconds and must report the value used (L3360)."
	^ 604800000000
]

{ #category : #sessions }
TesseraProfile class >> dispositionPeriodMicros [
	"Appendix A, Session dispositions: the disposition period, 30 days in microseconds, measured as T_retire is (§1.5), from the anchor of a compaction's commit; a home keeps the record of a compaction at least so long, within the disposition bound. Gate runs may scale it to no less than 60 seconds and must report the value used (L3359)."
	^ 2592000000000
]

{ #category : #sessions }
TesseraProfile class >> dispositionBound [
	"Appendix A, Session dispositions: the disposition bound, 65,536 units of 8 bytes (about 0.5 MiB of control state), counted as §1.5 counts it — two for each sub-run of a record's run, one for the baseline of its period, one for each session with admissions it names."
	^ 65536
]

{ #category : #outbox }
TesseraProfile class >> outboxQuota [
	"Appendix A, Outbox quota: 32 MiB of pending outbox items per home, each charged at its full self-contained size at admission (§2.4, 'Outbox backlog isolation'). A home at its quota refuses effect-producing mutations with NotAdmitted(OutboxBacklogExceeded); gate runs may scale it and must report the value used."
	^ 33554432
]

{ #category : #outbox }
TesseraProfile class >> groupOutboxQuota [
	"Appendix A, Outbox quota: 256 MiB of outbox items per group, counted until they are compacted (§2.4 L1031). The group's leader keeps the account across its homes and reserves each effectful transition's charge from it before proposing it (TesseraOutboxAccount; TM6's slice 6i); a home's configuration carries it (TesseraHomeConfiguration groupOutboxQuota)."
	^ 268435456
]

{ #category : #outbox }
TesseraProfile class >> outboxRecordBound [
	"Appendix A, Outbox record: the self-contained outbox items of one request (§1.5) come to at most 256 KiB, charged in full to the outbox quota at admission. A request within the key, binding and effect bounds stays under it."
	^ 262144
]

{ #category : #storage }
TesseraProfile class >> homeQuota [
	"Appendix A, Per-home quota: 1 GiB (§1.1.2 'Size', §2.4), an eighth of Q, and scaled with Q where a gate run scales it (homeShareOf:): what a voter's store keeps for one home, whichever other homes its group hosts (TesseraStorageAccount; TM6's slice 6i2)."
	^ 1073741824
]

{ #category : #batching }
TesseraProfile class >> maxBatch [
	"Appendix A, Batching: maxBatch = 1 request per entry for the conformance run; the model and the harness carry it as a parameter (§7.1). Home batches (§1.2, maxBatch above 1) are optional in Phase 0 and not built."
	^ 1
]

{ #category : #storage }
TesseraProfile class >> storageQuota [
	"Appendix A, Group storage quota Q: 8 GiB per voter (§2.4). Gate runs may scale it and must report the value used; a simulated voter's store and a node's are given theirs."
	^ 8589934592
]

{ #category : #storage }
TesseraProfile class >> normalAdmission [
	"Appendix A, Normal admission: up to 70% of Q, the normal high-water mark (§2.4)."
	^ 7 / 10
]

{ #category : #storage }
TesseraProfile class >> reclamationReserve [
	"Appendix A, Reserves: 10% of Q for reclamation control work (§2.4: Retirement, SessionControl, CheckpointControl and the transitions of later phases)."
	^ 1 / 10
]

{ #category : #storage }
TesseraProfile class >> readinessReserve [
	"Appendix A, Reserves: 5% of Q for election and readiness (§2.4): a term's allocation block, the ledger's ticks."
	^ 1 / 20
]

{ #category : #storage }
TesseraProfile class >> recoveryReserve [
	"Appendix A, Reserves: 15% of Q for recovery and checkpoint staging (§2.4): a voter's checkpoint copy and a snapshot it takes, which the store's quota bounds: what the entries' shares leave of it."
	^ 3 / 20
]

{ #category : #storage }
TesseraProfile class >> storageClassOf: aType [
	"The storage class of a log entry of type aType (§2.4: normal admission must not consume what is reserved for control transitions; Appendix A, Normal admission and Reserves): #reclamation for the control transitions that reclaim (L1024: Retirement, SessionControl, CheckpointControl and, since TM6's slice 6i2, OutboxControl, without which a full home could not compact the outbox items it holds), #readiness for a term's allocation block, a further range of the home's reservations (TM4's slice 4f5) and the ledger's ticks (election and readiness), #normal for everything else — requests and their rejections, observations, a query's NoOp, the home's creation (PlacementControl, §2.1's HomeCreate). Recovery and checkpoint staging are the store's checkpoint copies, which are not entries."
	(#(#retirement #sessionControl #checkpointControl #outboxControl) includes: aType) ifTrue: [ ^ #reclamation ].
	(#(#allocationBlock #rangeReservation #tick) includes: aType) ifTrue: [ ^ #readiness ].
	^ #normal
]

{ #category : #'encoded sizes' }
TesseraProfile class >> controlRecordBound [
	"Appendix A, Encoded sizes: a control record of at most 64 KiB. Each control entry of the port is one record: a retirement of at most retirementBatch keys, a session's closure or compaction, a checkpoint, an inclusion record."
	^ 65536
]

{ #category : #batching }
TesseraProfile class >> controlEntryRecords [
	"Appendix A, Batching: up to 256 records per control entry. The port's control entries carry one record each."
	^ 256
]

{ #category : #storage }
TesseraProfile class >> storageShareOf: aClass quota: aQuota [
	"The bytes that storage class aClass (storageClassOf:) may take of a voter's store of quota aQuota (Q) (§2.4: separate reserves, and normal admission never consumes what is reserved for control work; Appendix A). Normal: the normal high-water mark, 70% of Q, for every home of the group together — their normal entries and what their next checkpoint copies can take (TesseraStorageAccount) —, each home within its own quota besides (homeShareOf:). Reclamation control entries 10% of Q; election and readiness entries 5% of Q. The remaining 15% is for recovery and checkpoint staging, a new copy beside the one it replaces. A class never spends another's share. A reserve is finite: control work that its share cannot hold waits."
	aClass = #normal ifTrue: [ ^ (aQuota * self normalAdmission) floor ].
	aClass = #reclamation ifTrue: [ ^ (aQuota * self reclamationReserve) floor ].
	aClass = #readiness ifTrue: [ ^ (aQuota * self readinessReserve) floor ].
	^ (aQuota * self recoveryReserve) floor
]

{ #category : #leases }
TesseraProfile class >> leaseDurationMicros [
	"Appendix A, Leases (mechanism 3): LeaseDuration 60 minutes, which a holder measures on its own clock from the first sending of its request (§6.4.3). A gate run may scale it (T39), reported; the authority's genesis record carries the value it grants."
	^ 3600000000
]

{ #category : #leases }
TesseraProfile class >> leaseMarginMicros [
	"Appendix A, Leases: a holder asks again when 30 minutes remain, the margin M; for a scaled lease, half of it (leaseMarginMicrosFor:)."
	^ 1800000000
]

{ #category : #leases }
TesseraProfile class >> leaseEpsilon [
	"Appendix A, Leases: every node's monotonic oscillator runs within [1 - ε, 1 + ε] of real time, ε = 0.01 (§6.4.3, Timing rules)."
	^ 1 / 100
]

{ #category : #leases }
TesseraProfile class >> leaseGuardMicrosFor: aDuration [
	"Δ_guard for leases of aDuration microseconds: §6.4.3 wants Δ_guard > LeaseDuration × (1 + ε) / (1 - ε), here × 101 / 99; Appendix A fixes 62 minutes for the profile's 60-minute lease, and a scaled lease (T39) waits the least whole microsecond above the bound, reported with it."
	aDuration = self leaseDurationMicros ifTrue: [ ^ 3720000000 ].
	^ aDuration * 101 // 99 + 1
]

{ #category : #leases }
TesseraProfile class >> leaseMarginMicrosFor: aDuration [
	"The margin M for leases of aDuration microseconds: Appendix A's 30 minutes for its 60-minute lease, half of a scaled one (T39)."
	aDuration = self leaseDurationMicros ifTrue: [ ^ self leaseMarginMicros ].
	^ aDuration // 2
]

{ #category : #leases }
TesseraProfile class >> leasesPerGroup [
	"Appendix A, Leases: H = 3, one lease for each voter of the one group (§6.4.3: one lease per scope, holder × group)."
	^ 3
]

{ #category : #leases }
TesseraProfile class >> grantsPerTransition [
	"Appendix A, Leases: at most 3 grants in one transition of the authority (§6.4.3, L1716; §7.6 L2727)."
	^ 3
]

{ #category : #'identity reservations' }
TesseraProfile class >> furtherRangeBlocks [
	"Appendix A, Identity reservations: a home asks for more when fewer than 2^16 OIDs or 2^10 effect IDs remain unused, which is four blocks of each; a gate run's shrunk blocks shrink the threshold with them (TesseraHome askForFurtherRanges)."
	^ 4
]

{ #category : #homes }
TesseraProfile class >> homesBound [
	"Appendix A, Homes: at most 64 homes, created at the image's initialization or by an administrative HomeCreate, under a static directory with fixed placement (TesseraDirectory)."
	^ 64
]

{ #category : #staging }
TesseraProfile class >> factCharge [
	"Appendix A, Fact charge: 256 bytes for each object a binding declares or its declared closure holds, room for a staged fact and its verification record (§1.2 rules 5 and 6). A member of a closure bundle counts toward the fetch's limit at its encoded size plus this (TesseraHome answerFetch:)."
	^ 256
]

{ #category : #staging }
TesseraProfile class >> stagedBytes [
	"Appendix A, Staged bytes per binding: at most 1 MiB for what one binding declares, each member of its declared closure at its encoded size plus the fact charge, one fact charge for an object declared for testing or staged as a fact alone (§1.2 rule 6). The gate staging scale is 256 KiB (gateStagedBytes)."
	^ 1024 * 1024
]

{ #category : #staging }
TesseraProfile class >> gateStagedBytes [
	"Appendix A, Staging scale for gate runs: a staged-byte bound of 256 KiB with four staging places, which the cases of §7.2 that name it and the staging model of §7.8 run under."
	^ 256 * 1024
]

{ #category : #staging }
TesseraProfile class >> stagingPlaces [
	"The staging places of a home (§1.2 rule 8; Appendix A: 4), each with room for one staged-byte bound."
	^ 4
]

{ #category : #staging }
TesseraProfile class >> stagingDeadlineMicros [
	"Appendix A, Staging deadline: 10 seconds from the start of each pass of an attempt's staging, on the leader's monotonic timer, in microseconds (§1.2 rule 6); gate runs may scale it and must report the value used (TesseraHomeConfiguration withStagedBytes:places:deadline:)."
	^ 10 * 1000 * 1000
]

{ #category : #'encoded sizes' }
TesseraProfile class >> observationOids [
	"k, the OIDs one request for observations of publication names at most (§2.3, 'What a request names': no larger than the binding bound): the binding bound less 64 bytes for the requester, its timeline and the framing, at 17 bytes an OID — TCE-1's 16-byte string —, since a request names OIDs of one home in one timeline, each bare: 478. §2.3's 'about 250' counts qualified references of about 32 bytes; at 32 bytes k would be 254, fewer than the 370 OIDs that a binding at the binding bound can declare at 22 bytes a declaration, and §2.3's 'The OIDs that an attempt declares always fit' would not hold (TM5's slice 5e5b; TesseraRequestsTest testTheOidsOfTheLargestBindingFitInOneRequestForObservations). A gate run may scale it and must report the value used (TesseraHomeConfiguration withObservationOids:)."
	^ self bindingBound - 64 // 17
]

{ #category : #staging }
TesseraProfile class >> fetchWindow [
	"Appendix A, Evidence awaiting verification: at most 16 replies of one attempt's staging unanswered or unverified at one time (§1.2 rule 6, 'Evidence awaiting verification': the fetch window). A gate run does not scale it (Appendix A, Staging scale for gate runs). A staging makes up to this many fetches at once, their limits together within what the bound has left (TesseraStaging limitFor:window:; TM5's slice 5e5c)."
	^ 16
]

{ #category : #staging }
TesseraProfile class >> stagingCacheBytes [
	"Appendix A, Staging memory: of a home's 16 MiB, 4 MiB are its staging places and 'The other 12 MiB MAY hold a cache of verified objects and facts, of which nothing is promised (§1.2, rule 8)'. A home keeps no cache unless its configuration gives one room (TesseraHomeConfiguration withCacheBytes:; TM5's slice 5f)."
	^ 12 * 1024 * 1024
]

{ #category : #transition }
TesseraProfile class >> dependencySet [
	"Appendix A, Dependency set: at most 10,000 objects in a turn's dependency set (TESSERA v1.6 §1.3 L582, A L3332); passing it is NotAdmitted(LimitExceeded(dependencySet)), the port's name for the bound (slice 5q)."
	^ 10000
]

{ #category : #copying }
TesseraProfile class >> classesPerQuery [
	"The port's own (MT-P0-1; ADR-T01 D.11, the decision T54): at most 256 OIDs in one query of their classes (TesseraRecords classesSelector), which keeps the QUERY well within the binding bound (bindingBound, 8 KiB; an OID's reference takes 18 bytes); a level1 copy asks again for more."
	^ 256
]

{ #category : #sessions }
TesseraProfile class >> certifiedRunsPerAnswer [
	"The port's own (not Appendix A's; TM6's slice 6b): at most 64 runs closed at the identity authority in one answer to a home that asks which sessions it may close (closedRunsFrom:limit:), each run its own type-3 statement of about 4 KiB under TS-1, so that an answer stays well inside one frame; a home that is told more remain asks again from past the last run."
	^ 64
]

{ #category : #sessions }
TesseraProfile class >> openSessionsAtTheAuthority [
	"Appendix A, Open sessions (L3361): at most 100,000 open at the identity authority (§1.5 L823): while that many are open there it issues no session, refusing the request with LimitExceeded(openSessions) and recording nothing. The figure bounds the retired ranges a home can hold. The suites scale it, and one gate run holds it at this count (decision T64; TM6's slice 6b)."
	^ 100000
]

{ #category : #sessions }
TesseraProfile class >> sessionRate [
	"The port's own, for a deployment that states none (§1.5 L824: the session rate is the deployment's, which states it and reports it; TM7's slice 7o): at most 600 sessions a minute to one caller at the identity authority, ten a second. A session serves many requests and stays open for days, so that a caller needs few; each costs the authority two signatures and two durable records."
	^ 600
]

{ #category : #sessions }
TesseraProfile class >> certificationCount [
	"Appendix A, Retired-range certification (L3362): a home asks at once, before its interval, when more than 1,024 sessions have been closed at the home, outside certified coverage, since it last asked (§1.5 L882; TM6's slice 6c). The count runs from the last request, whatever the answer was; a session inside certified coverage is not counted. The suites scale it (decision T64)."
	^ 1024
]

{ #category : #sessions }
TesseraProfile class >> certificationIntervalMicros [
	"Appendix A, Retired-range certification (L3362): a home asks the identity authority for the certification of the closed runs of session IDs above each pin at least once every 6 hours, in microseconds on its leader's clock (§1.5 L882; TM6's slice 6c). Gate runs may scale it with T_retire and must report the value used."
	^ 21600000000
]

{ #category : #sessions }
TesseraProfile class >> openSessionsAtAHome [
	"Appendix A, Open sessions (L3361): at most 10,000 sessions recorded at a home and open there (§1.4 L627): while a home holds that many, an attempt under a session it has not recorded, other than a request to close it, ends at step 3 with NotAdmitted(LimitExceeded(openSessions)) and records nothing (L1104: never for a recorded session). The suites scale it, and one run holds it at this count (decision T64; TM6's slice 6e)."
	^ 10000
]

{ #category : #outbox }
TesseraProfile class >> outboxQuotaRatio [
	"The ratio of a home's outbox quota to its group's, which a deployment MUST report (§2.4 L1107): 1/8 under Appendix A, so that no single home can consume the group's quota alone, though eight stalled homes can; a run that scales the quotas reports its own (TesseraHomeConfiguration outboxQuota / groupOutboxQuota)."
	^ self outboxQuota / self groupOutboxQuota
]

{ #category : #storage }
TesseraProfile class >> homeShareOf: aQuota [
	"The per-home quota at a voter's store of quota aQuota (Q): homeQuota scaled with Q, an eighth of it (Appendix A; a gate run that scales Q scales it alike and reports both). It is less than the 15% of Q kept for recovery and checkpoint staging, so that a new copy of any home within its quota finds room beside the copy it replaces; the difference, a fortieth of Q, holds the little that no entry's bytes show (TesseraStorageAccount)."
	^ (aQuota * (self homeQuota / self storageQuota)) floor
]

{ #category : #storage }
TesseraProfile class >> completionCharge [
	"The port's own value (Appendix A gives none), 512 bytes: what a completion can add to its home's checkpoint copy beyond twice its entry's bytes and its outbox items' own (copyGrowthOf:size:; §2.4: 'Where exact size is not yet known, reserve a safe upper bound') — the digests of its key, twice, and of its binding, twice, its manifest's identity, and the frames of its receipt and of its rows, at most sixteen outbox items' (effectsPerRequest) among them."
	^ 512
]

{ #category : #storage }
TesseraProfile class >> copyGrowthOf: aType size: aCount [
	"How much an entry of type aType and of aCount bytes can add to its home's next checkpoint copy, its outbox items apart, which the outbox account counts (TesseraOutboxAccount). Nothing for an observation — of a query, a status or a publication — and a query's NoOp, which leave the home as large as it was, nor for a tick, whose reading takes the place of the one before. Twice its bytes and the completion charge for a request's completion, for a recorded rejection, which is one, and for the home's creation and an installation: a copy holds a completion's outcome and its key twice, by themselves and in the receipt, and beside each new object's version a row of its publication, which is shorter than the version. Its own bytes and the control charge for any other control entry. An upper bound (§2.4: 'reserve a safe upper bound'), so it is often more than the copy grows by: a version that replaces an older one is counted whole, until the next copy shows what the home holds."
	(#(#strictObservation #publicationObservation #noOp #tick) includes: aType) ifTrue: [ ^ 0 ].
	(self storageClassOf: aType) = #normal ifTrue: [ ^ aCount * 2 + self completionCharge ].
	^ aCount + self controlCharge
]

{ #category : #storage }
TesseraProfile class >> controlCharge [
	"The port's own value (Appendix A gives none), 128 bytes: what a control entry can add to its home's checkpoint copy beyond its own bytes (copyGrowthOf:size:): the row it makes — a checkpoint's capture, a retirement delay, a session's marker or record —, and the integers of the copy's head, which can grow with any entry. Every copy follows the checkpoint entry that made the one before, so each copy is given it at least once."
	^ 128
]

{ #category : #trust }
TesseraProfile class >> openingBound [
	"Appendix A, Channels and pending connections: an opening message, and an enrollment's or a rotation's request and answer, of at most 131,072 bytes (128 KiB), the four bytes of its length not counted (R9.4)."
	^ 131072
]

{ #category : #trust }
TesseraProfile class >> openingElements [
	"The port's own value, 128: how many elements the arrays of an opening message have in all, or of a request to certify a key, its answer, the context of a connection, a signed object's two parts, an issuer or a proof. None of them needs more than about 40. Whoever sends more has proved nothing and is refused before the rest is read."
	^ 128
]

{ #category : #trust }
TesseraProfile class >> recordElements [
	"The port's own value, 4,608: how many elements a credential or a floor has in all. A credential's roles take at most machineBound bytes, and each element at least one; a floor lists at most revocationsBound identities, and the suites that are retired."
	^ 4608
]

{ #category : #trust }
TesseraProfile class >> machineBound [
	"Appendix A, Credentials: a machine's identity and roles take at most 4 KiB together, as their canonical encodings count them; the port counts the array of the two, whose head is among the 4,096 bytes. The issuer provisions no other (TesseraIssuerRecords provision:roles:), so that whatever it certifies fits an opening and an enrollment's answer beside the largest floor. A side that reads a credential checks the opening bound alone."
	^ 4096
]

{ #category : #trust }
TesseraProfile class >> revocationsBound [
	"Appendix A, Credentials: a floor statement lists at most 1,024 revoked credentials."
	^ 1024
]

{ #category : #identity }
TesseraProfile class >> channelProfile [
	"The profile version a secure channel's context names (R9.4, CHCTX; Appendix A.1: a profile version of its own needs an edition that names it), as ASCII: the port's MT-P0-1 at version 7, of 2026-12-26, with the port's edition MT-4 (tessera/docs/edition.md, section 6). Two sides that name different versions have different bindings and open no channel."
	^ 'MT-P0-1-v7'
]

{ #category : #trust }
TesseraProfile class >> callerChannelsBound [
	"Appendix A, Channels and pending connections: at one machine at one time at most 1,024 secure channels open with callers (§6.5.4, 'Open channels'). Gate runs may scale it and report the value."
	^ 1024
]

{ #category : #trust }
TesseraProfile class >> otherChannelsBound [
	"Appendix A, Channels and pending connections: at one machine at one time at most 32 secure channels open with machines in other roles than a caller's, in a pool of their own. Gate runs may scale it and report the value."
	^ 32
]

{ #category : #trust }
TesseraProfile class >> pendingConnectionsBound [
	"Appendix A, Channels and pending connections: at most 64 accepted carrier connections on which both proofs have not yet verified, an enrollment's among them (§6.5.4). Gate runs may scale it and report the value."
	^ 64
]

{ #category : #trust }
TesseraProfile class >> openingDeadlineMicros [
	"Appendix A, Channels and pending connections: the opening deadline, 10 seconds in microseconds on the machine's monotonic timer, from the acceptance of a connection or this side's own attempt to connect, by which both proofs have verified or the connection is closed (§6.5.4). Gate runs may scale it and report the value."
	^ 10000000
]

{ #category : #trust }
TesseraProfile class >> rekeyIntervalMicros [
	"Appendix A.2, Secure channel: a channel is rekeyed at least every hour, in microseconds, and every 2^24 records, which the carrier counts by itself. A rekey verifies no credential (§6.5.4)."
	^ 3600000000
]

{ #category : #trust }
TesseraProfile class >> credentialRotationMicros [
	"Appendix A, Credentials: the issuer advances the credential epoch every 30 days, and the floor follows one period behind; a gate run may scale the period to no less than 60 seconds, and reports it."
	^ 2592000000000
]

{ #category : #trust }
TesseraProfile class >> orderCheckIntervalMicros [
	"Appendix A, Credentials: a machine asks the issuer for its rotation orders, on a secure channel, when it starts and at least once in each order check interval, 10 minutes in microseconds; the port renews its credential with the same question. Gate runs may scale it to no less than 1 second, and report the value."
	^ 600000000
]

{ #category : #trust }
TesseraProfile class >> deploymentBound [
	"Appendix A, Credentials: a deployment identity takes at most 256 bytes, as its own bytes count them. No machine is provisioned for a deployment of a longer one (TesseraTrustStore), the identity authority's machine among them, with which a deployment begins."
	^ 256
]

{ #category : #restoring }
TesseraProfile class >> restoreActivation [
	"Appendix A, Restore fencing: whether a restoration may be carried out. Disabled; switching it on is a decision of its own and a profile of its own."
	^ false
]

{ #category : #restoring }
TesseraProfile class >> fencedLineagesBound [
	"At most 64 fenced lineages in the life of a deployment (approved for the edition after 18): the authority's statement of the fences lists every one."
	^ 64
]

{ #category : #restoring }
TesseraProfile class >> storageShownForMicros [
	"The port's own value, one minute: a voter's word that it runs on the storage confirmed for it counts for so long, where its lineage's return to service is asked for. A disk lost since the word was given is missed for no longer than that."
	^ 60000000
]
