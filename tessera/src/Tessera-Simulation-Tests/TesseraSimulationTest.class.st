"Tessera-Simulation's pieces against the TESSERA session's TM2 design and TESSERA §2.1, §2.4: the seeded generator is splitmix64 (its published outputs for seed 0) and a pure function of its seed; the event queue orders by time and then by arrival; the memory store keeps through a crash what it acknowledged, refuses a second writer and a write past its quota before effect, and stops at a damaged entry or vote until it is rebuilt, keeping its vote; it keeps each entry's term of acceptance and the voter's record of eligibility, which a truncation and a snapshot that drops every entry lower, a compaction keeps, damage stops and a rebuild drops (§6.4.3; TM4's slice 4f2)."
Class {
	#name : #TesseraSimulationTest,
	#superclass : #TestCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraSimulationTest >> entry: anIndex term: aTerm payload: someBytes [
	^ TesseraLogEntry group: 'group-s' utf8Encoded term: aTerm index: anIndex home: 2 type: #mutationCompletion payload: someBytes
]

{ #category : #tests }
TesseraSimulationTest >> testADamagedEntryStopsTheNodeUntilItIsRebuiltWithItsVote [
	"§2.1 L904: a damaged acknowledged entry stops the store; a rebuild empties the log and keeps the term and vote, whose record verifies. A record of the term and vote that does not verify refuses the rebuild, the store staying stopped: the node votes no more under its membership (TESSERA v1.6, slice 5p; until then it abstained in that term alone)."
	| store |
	store := TesseraMemoryStore node: 1 quota: 1000.
	store attach: #first.
	store append: (self entry: 1 term: 1 payload: #[1]) by: #first.
	store setTerm: 3 vote: 2 by: #first.
	store damageEntry: 1 payload: #[9].
	self should: [ store entryAt: 1 ] raise: TesseraLogFault.
	self assert: store isStopped.
	self should: [ store append: (self entry: 2 term: 1 payload: #[2]) by: #first ] raise: TesseraLogFault.
	self assert: store rebuild equals: 1.
	self deny: store isStopped.
	self assert: store lastIndex equals: 0.
	self assert: store termAndVote = #(3 2) asArray description: 'a rebuilt voter keeps the vote it cast'.
	store damageVote.
	self should: [ store termAndVote ] raise: TesseraLogFault.
	self should: [ store rebuild ] raise: TesseraStoreRefused.
	self assert: store isStopped.
	self should: [ store termAndVote ] raise: TesseraLogFault
]

{ #category : #tests }
TesseraSimulationTest >> testASecondWriterAndAWritePastTheQuotaAreRefusedBeforeEffect [
	| store |
	store := TesseraMemoryStore node: 1 quota: 4.
	store attach: #first.
	self should: [ store attach: #second ] raise: TesseraStoreRefused.
	self should: [ store append: (self entry: 1 term: 1 payload: #[1]) by: #second ] raise: TesseraStoreRefused.
	store append: (self entry: 1 term: 1 payload: #[1 2 3]) by: #first.
	self should: [ store append: (self entry: 2 term: 1 payload: #[4 5]) by: #first ] raise: TesseraStoreRefused.
	self assert: store lastIndex equals: 1.
	self assert: store used equals: 3
]

{ #category : #tests }
TesseraSimulationTest >> testEventsComeInTheOrderOfTheirTimeThenOfTheirArrival [
	| q out |
	q := TesseraEventQueue new.
	q add: #c at: 5.
	q add: #a at: 1.
	q add: #d at: 5.
	q add: #b at: 3.
	q add: #dropped at: 4.
	self assert: (q removeAllSuchThat: [ :e | e = #dropped ]) equals: 1.
	self assert: q nextTime equals: 1.
	out := OrderedCollection new.
	[ q isEmpty ] whileFalse: [ out add: q next last ].
	self assert: out asArray equals: #(#a #b #c #d) asArray.
	self assert: q nextTime isNil
]

{ #category : #tests }
TesseraSimulationTest >> testTheGeneratorIsSplitmix64AndAFunctionOfItsSeed [
	| r a b |
	r := TesseraSeededRandom seed: 0.
	self assert: r next equals: 16rE220A8397B1DCDAF.
	self assert: r next equals: 16r6E789E6AA1B965F4.
	self assert: r next equals: 16r06C45D188009454F.
	a := TesseraSeededRandom seed: 42.
	b := TesseraSeededRandom seed: 42.
	self assert: ((1 to: 20) collect: [ :i | a nextBelow: 1000 ]) asArray equals: ((1 to: 20) collect: [ :i | b nextBelow: 1000 ]) asArray
]

{ #category : #tests }
TesseraSimulationTest >> testTheStoreKeepsWhatItAcknowledgedThroughACrash [
	| store |
	store := TesseraMemoryStore node: 1 quota: 1000.
	store attach: #first.
	store append: (self entry: 1 term: 1 payload: #[1 2 3]) by: #first.
	store append: (self entry: 2 term: 1 payload: #[4]) by: #first.
	store setTerm: 2 vote: 3 by: #first.
	store detach: #first.
	store attach: #second.
	self assert: store lastIndex equals: 2.
	self assert: store lastTerm equals: 1.
	self assert: ((store entriesFrom: 1) collect: [ :each | each payload ]) asArray equals: { #[1 2 3]. #[4] }.
	self assert: store termAndVote equals: #(2 3) asArray.
	self assert: store used equals: 4.
	store truncateFrom: 2 by: #second.
	self assert: store lastIndex equals: 1
]

{ #category : #tests }
TesseraSimulationTest >> testTheStoreKeepsTermsOfAcceptanceAndARecordOfEligibility [
	"§6.4.3 'Across a restart' on the memory store (TM4's slice 4f2): each entry's term of acceptance; the record of eligibility kept through a crash, lowered first by a truncation, kept by a compaction, lowered to the cut by a snapshot that drops every entry, stopping the node when damaged, dropped by a rebuild."
	| store other bytes |
	store := TesseraMemoryStore node: 1 quota: 1000.
	store attach: 1.
	store append: (self entry: 1 term: 1 payload: #[1]) acceptedIn: 2 by: 1.
	store append: (self entry: 2 term: 2 payload: #[2]) by: 1.
	store append: (self entry: 3 term: 2 payload: #[3]) by: 1.
	self should: [ store append: (self entry: 4 term: 3 payload: #[4]) acceptedIn: 2 by: 1 ] raise: TesseraStoreRefused.
	self assert: (store acceptedTermAt: 1) equals: 2.
	self assert: (store acceptedTermAt: 3) equals: 2.
	self assert: store eligibility isNil.
	store recordEligibility: { 3. 2. 2. 1 } by: 1.
	self should: [ store recordEligibility: { 3. 1. 2. 1 } by: 1 ] raise: TesseraStoreRefused.
	store detach: 1.
	store attach: 2.
	self assert: store eligibility equals: { 3. 2. 2. 1 }.
	store truncateFrom: 3 by: 2.
	self assert: store eligibility equals: { 2. 2. 2. 1 }.
	bytes := #[9 9].
	store putCheckpoint: bytes home: 2 cut: 1 by: 2.
	store compactThrough: 1 by: 2.
	self assert: store eligibility equals: { 2. 2. 2. 1 }.
	self should: [ store acceptedTermAt: 1 ] raise: TesseraLogCompacted.
	self assert: (store acceptedTermAt: 2) equals: 2.
	store damageEligibility.
	self should: [ store eligibility ] raise: TesseraLogFault.
	self assert: store isStopped.
	store rebuild.
	self assert: store eligibility isNil.
	other := TesseraMemoryStore node: 2 quota: 1000.
	other attach: 1.
	1 to: 3 do: [ :i | other append: (self entry: i term: 2 payload: #[1]) by: 1 ].
	other recordEligibility: { 3. 2. 2. nil } by: 1.
	other installSnapshot: bytes home: 2 cut: 2 term: 3 sum: (TesseraMemoryStore checksumOf: bytes) by: 1.
	self assert: other eligibility equals: { 2. 3. 2. nil }.
	self assert: other lastIndex equals: 2
]

{ #category : #tests }
TesseraSimulationTest >> testAStoreKeepsACopyPerHome [
	"TM5's slice 5a1: a simulated store keeps the copy of each home of its group; a compaction stops at the least of their cuts and a home told but without a copy holds the base, so that the log keeps what one home still needs; a snapshot carries every copy through the least cut and installs them together, a copy of the follower's that covers less going; a damaged copy stops the store once its log is compacted."
	| store other manifests |
	store := TesseraMemoryStore node: 1 quota: 10000.
	store attach: 1.
	1 to: 6 do: [ :i | store append: (self entry: i term: 1 payload: #[1]) by: 1 ].
	store homes: #(2 1).
	self assert: store homes asArray equals: #(1 2) asArray.
	store putCheckpoint: #[1 1] home: 1 cut: 5 by: 1.
	self assert: store coveredCut isNil.
	self assert: (store compactThrough: 4 by: 1) equals: 0.
	store putCheckpoint: #[2 2 2] home: 2 cut: 3 by: 1.
	self assert: store coveredCut equals: 3.
	self assert: (store compactThrough: 4 by: 1) equals: 0.
	self assert: (store compactThrough: 3 by: 1) equals: 3.
	self assert: store used equals: 8.
	self assert: store snapshotCut equals: 3.
	self assert: (store snapshotCopies collect: [ :each | each first ]) asArray equals: #(1 2) asArray.
	self should: [ store checkpointManifest ] raise: Error.
	other := TesseraMemoryStore node: 2 quota: 10000.
	other attach: 1.
	1 to: 2 do: [ :i | other append: (self entry: i term: 1 payload: #[1]) by: 1 ].
	other putCheckpoint: #[9] home: 3 cut: 1 by: 1.
	self should: [ other installSnapshot: store snapshotCopies cut: 3 term: 1 by: 1 ] raise: TesseraStoreRefused.
	other putCheckpoint: #[9] home: 3 cut: 3 by: 1.
	manifests := other installSnapshot: store snapshotCopies cut: 3 term: 1 by: 1.
	self assert: (manifests collect: [ :each | each first ]) asArray equals: #(1 2) asArray.
	self assert: other base equals: 3.
	self assert: other lastIndex equals: 3.
	self assert: other checkpointHomes asArray equals: #(1 2 3) asArray.
	self assert: (other checkpointBytesOf: 2) equals: #[2 2 2].
	store damageCheckpointOf: 2.
	self should: [ store coveredCut ] raise: TesseraLogFault.
	self assert: store isStopped
]

{ #category : #tests }
TesseraSimulationTest >> testAHomesInclusionCompactsAsFarAsEveryCopyCovers [
	"TM5's slice 5a2 (L1015): a home's inclusion record compacts the log where the store's copy of that home covers its cut, and only through the least cut of every home's copy; nothing while one home has none. So a later home's record compacts what the earlier one's copy covers."
	| store |
	store := TesseraMemoryStore node: 1 quota: 10000.
	store attach: 1.
	1 to: 8 do: [ :i | store append: (self entry: i term: 1 payload: #[1]) by: 1 ].
	store homes: #(1 2).
	store putCheckpoint: #[1] home: 1 cut: 3 by: 1.
	self assert: (store compactThrough: 3 home: 1 by: 1) equals: 0.
	store putCheckpoint: #[2] home: 2 cut: 6 by: 1.
	self assert: (store compactThrough: 7 home: 2 by: 1) equals: 0.
	self assert: (store compactThrough: 6 home: 2 by: 1) equals: 3.
	self assert: (store compactThrough: 6 by: 1) equals: 3.
	store putCheckpoint: #[1 1] home: 1 cut: 8 by: 1.
	self assert: (store compactThrough: 8 home: 1 by: 1) equals: 6.
	self assert: (store termAt: 6) equals: 1
]

{ #category : #tests }
TesseraSimulationTest >> testTheHistoryWritersVersionThreeCarriesDeclaredDependencies [
	"TM5's slice 5a4: the history format's version 3 writes a binding's declared dependencies (edition 18's BIND, §1.2 rule 2) — a read of a live reference, a test, a read of a version reference with the home revision it names — in the binding's order; versions 1 and 2 write none."
	| here read tested older binding three two |
	here := TesseraQualifiedReference timeline: 1 oid: (TesseraOids oidOfHome: 1 serial: 1).
	read := TesseraOids oidOfHome: 2 serial: 1.
	tested := TesseraOids oidOfHome: 2 serial: 2.
	older := TesseraOids oidOfHome: 2 serial: 3.
	binding := TesseraRecords bindingReceiver: here operation: (TesseraRecords sendOperation: #replenish:) arguments: #(1) preconditions: #() declared: (TesseraRecords declared: {
		TesseraRecords read: (TesseraQualifiedReference timeline: 1 oid: read).
		TesseraRecords test: (TesseraQualifiedReference timeline: 1 oid: tested).
		TesseraRecords read: (TesseraVersionReference timeline: 1 oid: older revision: 7) }).
	three := ((TesseraHistoryWriter new version: 3; yourself) binding: binding) text.
	two := ((TesseraHistoryWriter new version: 2; yourself) binding: binding) text.
	self assert: (three includesSubstring: '{"mode":"read","ref":"' , (TesseraTce hexOf: read) , '","timeline":1}').
	self assert: (three includesSubstring: '{"mode":"test","ref":"' , (TesseraTce hexOf: tested) , '","timeline":1}').
	self assert: (three includesSubstring: '{"mode":"read","ref":"' , (TesseraTce hexOf: older) , '","timeline":1,"revision":7}').
	self assert: ((TesseraHistoryWriter new version: 3; yourself) binding: (TesseraRecords bindingReceiver: here operation: (TesseraRecords sendOperation: #count) arguments: #() preconditions: #() declared: #())) text equals: '{"receiver":"' , (TesseraTce hexOf: here oid) , '","selector":"count","args":[],"declared":[]}'.
	self deny: (two includesSubstring: '"declared"')
]

{ #category : #tests }
TesseraSimulationTest >> testTheStoreKeepsHowFarItsLogIsCommitted [
	"TM9's slice 9a1; §6.4.4, 'Shown committed, by state made from it': the commit position a voter records with its eligibility, on the memory store: kept through a crash and by a truncation after it, never lowered, refused past the log, at least the base, a snapshot's cut where that drops every entry, gone with a rebuild; and verified with the record it is kept with."
	| store other bytes |
	store := TesseraMemoryStore node: 1 quota: 1000.
	store attach: 1.
	1 to: 4 do: [ :i | store append: (self entry: i term: 1 payload: #[1]) by: 1 ].
	self assert: store commitPosition equals: 0.
	store recordEligibility: { 4. 1. 1. 1 } committed: 2 by: 1.
	self should: [ store recordEligibility: { 4. 1. 1. 1 } committed: 5 by: 1 ] raise: TesseraStoreRefused.
	store detach: 1.
	store attach: 2.
	self assert: store commitPosition equals: 2.
	store recordEligibility: { 4. 1. 1. 1 } by: 2.
	store recordEligibility: { 4. 1. 1. 1 } committed: 1 by: 2.
	self assert: store commitPosition equals: 2.
	store truncateFrom: 4 by: 2.
	self assert: store commitPosition equals: 2.
	self assert: store eligibility equals: { 3. 1. 1. 1 }.
	bytes := #[9 9].
	store putCheckpoint: bytes home: 2 cut: 3 by: 2.
	store compactThrough: 3 by: 2.
	self assert: store commitPosition equals: 3.
	store damageEligibility.
	self should: [ store commitPosition ] raise: TesseraLogFault.
	store rebuild.
	self assert: store commitPosition equals: 0.
	other := TesseraMemoryStore node: 2 quota: 1000.
	other attach: 1.
	1 to: 3 do: [ :i | other append: (self entry: i term: 2 payload: #[1]) by: 1 ].
	other recordEligibility: { 3. 2. 2. nil } committed: 3 by: 1.
	other installSnapshot: bytes home: 2 cut: 2 term: 3 sum: (TesseraMemoryStore checksumOf: bytes) by: 1.
	self assert: other commitPosition equals: 2
]
