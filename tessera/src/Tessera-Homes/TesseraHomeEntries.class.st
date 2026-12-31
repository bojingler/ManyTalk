"I build the port's own records of a home's log entries, class side only (decision T17; edition 18 leaves an entry's framing to the implementation, R5.5, R8): type codes from 64 up, which edition 18 does not use. TRN [64, KEY, BIND, outcome, versions, effects, nextSerial, nextEffect, expected] is a keyed request's transition — outcome its RES or REJ (R7), versions the canonical bytes of the OBJ records (R3) of every object it changed or published in the order of their OIDs, none for a rejection, effects its outbox instructions as [ordinal, effectId, instruction] (§6.4.1: ""requestKey → [(ordinal, effectId, canonicalInstruction), ...]""), none for a rejection, nextSerial and nextEffect the leader's counters after the turn, recorded and never applied: a replica allocates only from a block of its own term (§1.1.1), expected the expected versions (§2.1), [oid, C(TCE(OBJ))] of the version each object of the turn's dependency set had when the evaluation read it — each published object of the home it read, tested or stored into, once, in the order of their OIDs, a rejection's too (TESSERA v1.6 §1.3 L582–583, §2.1 L923; slice 5q; until then the changed objects only) —, which every replica checks before it installs; log type mutationCompletion. GEN [65, homeId, rootOid, versions, nextSerial] publishes the home's root object (§1.1.2); log type installation. OBV [66, the bytes of OBS] is a logged observation (§2.3; R8's OBS), a status lookup or a strict read; log type strictObservation. NOP [69] stands where a failed strict query's observation would (§2.3); log type noOp. Until TESSERA v1.6 (slice 5l) it also took the slot before an observation of publication that the fourteenth draft forbade to follow another; v1.6's L966 lets it follow where no other work waits. BLK [68, homeId, term, lowSerial, highSerial, lowEffect, highEffect] is the allocation block a leader commits in its own term before it allocates, taken from the next unused part of the home's reservations (§1.1.1, 'Allocation by term'); a new leader's first is its readiness entry (§2.1); log type allocationBlock, the port's. TCK [70, homeId, committedPosition, reading] is a tick of the ledger of elapsed time (§1.5; log type tick). CPT [72, homeId] has every replica capture the home's checkpoint (§5.1) and INC [73, homeId, cut, C, holders, committedPosition, reading] records that one qualifies, carrying a tick (log type checkpointControl; TM4's slice 4b; CKC 71 is the checkpoint's content, TesseraHome checkpointContent). RET [74, homeId, cuts, keys] retires completions, each key with its disposition, and ends the retirement delays of the cuts it names (§1.5 condition 4; log type retirement; TM4's slice 4c). SCL [75, homeId, sessionId, kind, evidence] closes a session at the home against new admission (§1.5 'Closing a session'; log type sessionControl; TM4's slice 4d): kind 1 at its caller's request, evidence the requester's callerIdentity, kind 2 on the identity authority's certification, evidence H of its bytes. SRT [76, homeId, sessionId, disposition] compacts a closed session to a SessionRetired marker and records its run, the session alone, with its disposition, 1 NoAdmissions or 2 HadAdmissions (§1.5 'Compacting a closed session'; log type sessionControl; TM4's slice 4d). OBP [77, homeId, revision] is an observation of publication, which records its revision alone (§2.1, §2.3; log type strictObservation; TM5's slice 5e1). RSC [78, homeId, low, high, evidence] closes the sessions of a certified range that no closure or marker holds yet and records the range as certified coverage, evidence H of the certification's bytes (§1.5 'Monotonic IDs, retired ranges, and horizons'; log type sessionControl; TM6's slice 6a). RSV [79, homeId, kind, incarnation, number, low, high] adds a further range to the home's reservations of its kind (1 OIDs, 2 effect IDs), the one the identity authority answered for that number (§1.1.1; log type rangeReservation, the port's; TM4's slice 4f5). SRR [92, homeId, low, high, admitted] compacts a run of closed sessions to a retired range: it retires the IDs of [low, high] that no marker or retired range holds yet and absorbs the markers inside it, admitted the sessions of that run under which a key completed at the home (§1.5 L857, L868 to L870; log type sessionControl; TM6's slice 6d). OBC [93, homeId, changes] changes the state of outbox items, each change [effectId, code, attempt, evidence] — code 1 Registered, 2 Dispatching under attempt, 3 Resolved, 4 UnresolvedDelivery under attempt, 5 compacted, the item leaving the outbox, evidence the journal's compaction evidence for 5 and empty bytes otherwise (§6.4.1 L1618, L1627: 'Each home-side state change is an OutboxControl transition and may be batched'; log type outboxControl; TM6's slice 6h). TRN, OBV, NOP, SCL, RSC, RET, SRT, SRR, OBC and OBP take the home's slot of serialized admission. Every applied entry advances the home revision (§0.3)."
Class {
	#name : #TesseraHomeEntries,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Homes'
}

{ #category : #records }
TesseraHomeEntries class >> genesisHome: aHome root: anOid versions: someVersions nextSerial: aSerial [
	"GEN; someVersions are canonical bytes (recordOf:)."
	^ { 65. aHome. anOid. someVersions asArray. aSerial }
]

{ #category : #reading }
TesseraHomeEntries class >> recordOf: aField [
	"The record that aField of an entry or of a checkpoint holds: its canonical bytes, decoded (TESSERA §1.3: 'Where an implementation's own log entries or messages hold such a record, they hold its canonical bytes'), or its structure, as entries and checkpoints written before version 7 of the port's profile hold it."
	^ aField class == ByteArray ifTrue: [ TesseraTce decode: aField ] ifFalse: [ aField ]
]

{ #category : #reading }
TesseraHomeEntries class >> bytesOf: aField [
	"The canonical bytes of the record that aField holds (recordOf:)."
	^ aField class == ByteArray ifTrue: [ aField ] ifFalse: [ TesseraTce encode: aField ]
]

{ #category : #reading }
TesseraHomeEntries class >> versionsOf: anEntry [
	"The object versions (OBJ, R3) that a decoded TRN or GEN records, decoded."
	^ ((anEntry at: (anEntry first = 64 ifTrue: [ 5 ] ifFalse: [ 4 ])) collect: [ :each | self recordOf: each ]) asArray
]

{ #category : #records }
TesseraHomeEntries class >> observation: anObservation [
	"OBV: the canonical bytes of the OBS anObservation, whose result may nest as deep as an OBS lets it (recordOf:)."
	^ { 66. TesseraTce encode: anObservation }
]

{ #category : #records }
TesseraHomeEntries class >> blockHome: aHome term: aTerm serials: aSerialRange effects: anEffectRange [
	"BLK [68, homeId, term, lowSerial, highSerial, lowEffect, highEffect]: the allocation block a leader commits in its term before it allocates (§1.1.1), each range { low. high }, empty when low > high."
	^ { 68. aHome. aTerm. aSerialRange first. aSerialRange last. anEffectRange first. anEffectRange last }
]

{ #category : #records }
TesseraHomeEntries class >> noOp [
	"NOP [69]: the entry a strict query that fails, or stops with MutationRequiresRequest, proposes where its observation would stand (§2.3, 'A failure is ordered as a result is'); it records nothing of the query. Log type noOp."
	^ { 69 }
]

{ #category : #records }
TesseraHomeEntries class >> transitionKey: aKey binding: aBinding outcome: anOutcome versions: someVersions effects: someEffects nextSerial: aSerial nextEffect: anEffectSerial expected: someExpected [
	"TRN; someVersions are canonical bytes (recordOf:). Its binding and its outcome stand one level down and its instructions three, no deeper than A.1's own records hold them (TesseraRecords levelsAroundOutcome, levelsAroundInstruction)."
	^ { 64. aKey. aBinding. anOutcome. someVersions asArray. someEffects asArray. aSerial. anEffectSerial. someExpected asArray }
]

{ #category : #records }
TesseraHomeEntries class >> tickHome: aHome committed: anIndex reading: aReading [
	"TCK [70, homeId, committedPosition, reading]: a tick of the home's ledger of elapsed time (§1.5, 'Elapsed time across a change of leader'): the highest log position the proposing leader then knew committed, and then its timer's reading in microseconds, taken in that order as it proposed the entry; log type tick. The port's own record: edition 18 encodes no tick."
	^ { 70. aHome. anIndex. aReading }
]

{ #category : #records }
TesseraHomeEntries class >> checkpointHome: aHome [
	"CPT [72, homeId]: every replica, applying it, captures the home's state as of the entry before it — the same on every replica — and has its voter's store keep it as a full checkpoint (§5.1, Appendix A 'Checkpoints'; TM4's slice 4b); log type checkpointControl. The port's own record."
	^ { 72. aHome }
]

{ #category : #records }
TesseraHomeEntries class >> inclusionHome: aHome cut: anIndex sum: aChecksum holders: someNodes committed: aPosition reading: aReading [
	"INC [73, homeId, cut, C, holders, committedPosition, reading]: the leader's record that the checkpoint of cut anIndex, whose content has checksum C, qualifies — a verified copy on the voters someNodes, at least two (§1.5 'Which manifests qualify', Appendix A) — and the anchor of every delay that runs from a verified inclusion (§1.5): it carries a tick, its voter's committed position and then its timer's reading, taken as it is appended (L790, L792). Log type checkpointControl. The port's own record."
	^ { 73. aHome. anIndex. aChecksum. someNodes asArray. aPosition. aReading }
]

{ #category : #records }
TesseraHomeEntries class >> retirementHome: aHome cuts: someCuts keys: somePairs [
	"RET [74, homeId, cuts, keys]: the retirement transition (§1.5 condition 4) naming each key it retires with its evidence — keys a list of [keyDigest, disposition], disposition 1 WasCommitted or 2 WasRejected (§1.4's RetiredRequest(id, disposition)) — and the cuts whose retirement delays it ends, every key their checkpoints included being retired by then. Log type retirement. The port's own record."
	^ { 74. aHome. someCuts asArray. somePairs asArray }
]

{ #category : #records }
TesseraHomeEntries class >> sessionCloseHome: aHome session: aSession kind: aKind evidence: someBytes [
	"SCL [75, homeId, sessionId, kind, evidence]: SessionClose(sessionId) (§1.5 'Closing a session'), which forbids the home to admit any new key under the session: kind 1 at its caller's request, evidence the requester's callerIdentity, which the home's session record or a verified statement of issuance names; kind 2 on the identity authority's certification that the session is closed at the authority (statement type 2, R9.3), evidence H of the certification's signed bytes. Log type sessionControl. The port's own record."
	^ { 75. aHome. aSession. aKind. someBytes }
]

{ #category : #records }
TesseraHomeEntries class >> sessionCompactHome: aHome session: aSession disposition: aCode [
	"SRT [76, homeId, sessionId, disposition]: SessionHorizonCompact for one closed session (§1.5 'Compacting a closed session'), which replaces every per-key record of the session with a SessionRetired marker and records its run — the session alone — with its disposition: 1 NoAdmissions, no key of the session admitted at the home; 2 HadAdmissions. Log type sessionControl. The port's own record."
	^ { 76. aHome. aSession. aCode }
]

{ #category : #records }
TesseraHomeEntries class >> rangeHome: aHome kind: aKind incarnation: anIncarnation number: aNumber range: aRange [
	"RSV [79, homeId, kind (1 OIDs, 2 effect IDs), incarnation, number, low, high]: a further range of the home's reservations, the one the identity authority answered for that number (§1.1.1; TM4's slice 4f5); log type rangeReservation, the port's."
	^ { 79. aHome. #(#oids #effectIds) indexOf: aKind. anIncarnation. aNumber. aRange first. aRange last }
]

{ #category : #records }
TesseraHomeEntries class >> publicationHome: aHome revision: aRevision [
	"OBP [77, homeId, revision]: an observation of publication (§2.3, 'Observations of publication'; TM5's slice 5e1), a logged observation that records its revision alone (§2.1: 'An observation of publication records its revision alone'), which edition 18's OBS, of kinds 1 and 2, has no form for; log type strictObservation. The answers are read from the state at that revision, and whether an OID is spent is a function of the committed prefix through it (§1.1.1), so a checker holding the log finds them again; every replica applies it as one revision, and it takes the home's slot of serialized admission as a state-dependent entry."
	^ { 77. aHome. aRevision }
]

{ #category : #records }
TesseraHomeEntries class >> rangeCloseHome: aHome low: aLow high: aHigh evidence: someBytes [
	"RSC [78, homeId, low, high, evidence]: the SessionClose of a certified range and its coverage (§1.5, 'Monotonic IDs, retired ranges, and horizons', 'Certified coverage'; TM6's slice 6a), evidence H of the certification's signed bytes — a statement of type 3 naming [low, high], or one of type 2 naming one session, the range of one (§1.5: a certification of one session is a range of one, recorded as coverage in the same way). Log type sessionControl; it takes the slot of serialized admission. The port's own record (T17)."
	^ { 78. aHome. aLow. aHigh. someBytes }
]

{ #category : #records }
TesseraHomeEntries class >> retiredRangeHome: aHome low: aLow high: aHigh admitted: someSessions [
	"SRR [92, homeId, low, high, admitted]: SessionRetiredRange(low, high), the compaction of a run of closed sessions to a retired range (§1.5 'The disposition of a compacted session' L857, 'Monotonic IDs, retired ranges, and horizons' L868 to L870; TM6's slice 6d). Its run is the IDs of [low, high] that no marker or retired range holds yet, which it retires; it absorbs the markers inside the range. admitted names, ascending, the sessions of the run under which a key completed at the home; every other session of the run has NoAdmissions. Log type sessionControl; it takes the slot of serialized admission. The port's own record (T17)."
	^ { 92. aHome. aLow. aHigh. someSessions asArray }
]

{ #category : #records }
TesseraHomeEntries class >> outboxControlHome: aHome changes: someChanges [
	"OBC [93, homeId, changes]: OutboxControl, the home-side state changes of outbox items (§6.4.1 L1618, L1627; TM6's slice 6h), each [effectId, code, attempt, evidence]: code 1 Registered (the journal registered the key's complete association), 2 Dispatching under attempt (the journal authorized it, before the dispatch), 3 Resolved, 4 UnresolvedDelivery under attempt (left only by reconciliation), 5 compacted (the item leaves the outbox), evidence the journal's compaction evidence for 5 and empty bytes otherwise. Log type outboxControl; it takes the slot of serialized admission. The port's own record (T17)."
	^ { 93. aHome. someChanges asArray }
]

{ #category : #records }
TesseraHomeEntries class >> fenceHome: aHome lineage: aLineage fences: someFences serials: aRange effects: anEffectRange evidence: someBytes isNew: aBoolean [
	"SFN [106, homeId, lineage, fences, [low, high], [lowEffect, highEffect], evidence, isNew]: the fences before lineage, [lineage, servingEpoch, S_fence] each, installed in the home (§6.4.3, step 3; TM9's slice 9c), with the first reservations of its new allocation incarnation, evidence H of the authority's statement (type 4), and whether the home begins in this lineage. Log type sessionControl; it takes the slot of serialized admission. The port's own record (T17)."
	^ { 106. aHome. aLineage. someFences. aRange. anEffectRange. someBytes. aBoolean }
]

{ #category : #records }
TesseraHomeEntries class >> reconciledHome: aHome lineage: aLineage kind: aKind issuer: anotherLineage content: aStructure evidence: someBytes [
	"RCN [107, homeId, lineage, kind, issuingLineage, content, evidence]: something that reconciliation proved (§6.4.4; TM9's slice 9c) about requests of issuingLineage, evidence the digest of what shows it: kind 1, that one key was never admitted there, content [sessionId, keyDigest]; kind 2, that the home holds all that was admitted under the sessions of the runs that content lists; kind 3, that a request completed whose change the restored state lacks, content [KEY, H(TCE(BIND)), outcome, receipt, [[effectId, outbox item], ...], the binding's bytes or nil] (TM9's slice 9e2); kind 4, that a person has decided about such a finding, content its key's digest, evidence the digest of what was decided. Log type sessionControl; it takes the slot of serialized admission. The port's own record (T17)."
	^ { 107. aHome. aLineage. aKind. anotherLineage. aStructure. someBytes }
]

{ #category : #records }
TesseraHomeEntries class >> baselineHome: aHome lineage: aLineage evidence: someBytes [
	"BAS [108, homeId, lineage, evidence]: the recovered baseline is declared, and the home serves from here on (§6.4.3, step 6; TM9's slice 9c), evidence H of the authority's statement that the lineage is in service (type 4). Log type sessionControl; it takes the slot of serialized admission. The port's own record (T17)."
	^ { 108. aHome. aLineage. someBytes }
]
