"Storage classes on a simulated group of three with one home (TESSERA §2.4, 'Admission is budgeted in bytes and work'; Appendix A, Group storage quota, Normal admission, Reserves, Per-home quota, Encoded sizes; §7.3 'Checkpoints withheld'; TM4's slice 4e, and the per-home quota since TM6's slice 6i2): each voter's store has a quota Q scaled to 80,000 bytes (storeQuota, reported as a gate run must), of which the home may take an eighth (the per-home quota, scaled with Q) with its log and what it holds, the group's normal entries 70% with both, reclamation control 10% and readiness 5%, each class from its own share. With checkpoint storage taken from every voter, the home admits writes until its quota is full with what they can add to its copy, and reads until its log alone fills it; then it refuses a write NotAdmitted(ResourceExhausted) and a read Unavailable(resourceExhausted), while a closure and a new leader's block commit from their own shares; with the storage given back, a checkpoint qualifies, the voters compact, and the refused sale commits under its key. The profile's shares and the classes of the entry types; the control entries within the control record bound. Several homes and entries of the largest size are TesseraHomeQuotaTest's and TesseraGeneralExhaustionTest's."
Class {
	#name : #TesseraStorageClassTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraStorageClassTest >> configure: aConfiguration [
	^ (aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000
]

{ #category : #running }
TesseraStorageClassTest >> storeQuota [
	"Q scaled to 80,000 bytes, so that five sales and more fill the home's quota (an eighth of Q, 10,000 bytes: the home's log, and what its next copy can take of them), reclamation control has 8,000, readiness 4,000, and a checkpoint copy of the home fits (§2.4; Appendix A, reported as a gate run must)."
	^ 80000
]

{ #category : #helpers }
TesseraStorageClassTest >> storageAt: aNode [
	"{ node. normal. reclamation. readiness. used. quota } of aNode's store (TesseraWorld storage)."
	^ self storage detect: [ :each | each first = aNode ]
]

{ #category : #helpers }
TesseraStorageClassTest >> sell: aToken attempt: anInteger at: aNode [
	^ self submit: (self attempt: #sellOneFor: with: { aToken } token: aToken session: alice attempt: anInteger) at: aNode
]

{ #category : #helpers }
TesseraStorageClassTest >> withholdAll: aBoolean [
	"Checkpoint storage taken from, or given back to, every voter (§7.3 'Checkpoints withheld'): no copy is kept, nothing qualifies, no prefix is dropped."
	#(1 2 3) do: [ :each | self fault: { #withhold. each. aBoolean } asReadOnlyCopy ]
]

{ #category : #helpers }
TesseraStorageClassTest >> fillAt: aNode [
	"Sell, token after token, until a sale is refused; answer { the tokens sold. the refused token. its response }, the refusal nil if none came within 40 sales."
	| sold var refused var token |
	sold := OrderedCollection new.
	1 to: 40 do: [ :i |
		refused isNil ifTrue: [ | response |
			response := self sell: 's' , i printString attempt: 1 at: aNode.
			response isCommitted
				ifTrue: [ sold add: 's' , i printString ]
				ifFalse: [
					refused := response.
					token := 's' , i printString ] ] ].
	^ { sold asArray. token. refused }
]

{ #category : #tests }
TesseraStorageClassTest >> testNormalAdmissionStopsAtItsShareAndSparesTheReserves [
	"§2.4 and §7.3 'Checkpoints withheld', with checkpoint storage taken from every voter: the home admits writes until its quota is full with its log and what its copy can take of them, then refuses a write — NotAdmitted(ResourceExhausted), nothing recorded — and is still read, until its log alone fills the quota; then it refuses a status lookup and a mutating retry of a key it recorded, which a status observation answers — OutcomeUnknown, §1.4 rule 5: both belong to an identified mutating request, whose authoritative lookup cannot be completed, and L770 makes Unavailable no substitute there (the administrator's reading of §2.4's 'reads', 2026-12-04) — and a strict read — Unavailable(resourceExhausted) —, the normal entries never past the home's quota. What is reserved is not spent on them: a closure, reclamation control, commits from its own share, and a new leader's allocation block, readiness, from its own, after which the new leader refuses a sale as the old one did. The replicas agree."
	| leader filled mine var retry next refusedThere carol |
	leader := self leader.
	self withholdAll: true.
	self assert: (self submit: (self attempt: #replenish: with: #(50) token: 'r1' session: bob attempt: 1) at: leader) isCommitted.
	filled := self fillAt: leader.
	self assert: filled last notNil description: 'the home''s quota fills within 40 sales'.
	self assert: filled first size >= 5.
	self assert: filled last kind equals: #notAdmitted.
	self assert: filled last text equals: #ResourceExhausted.
	self assert: (self lookUp: (self attempt: #sellOneFor: with: { filled at: 2 } token: (filled at: 2) session: alice attempt: 2) at: leader) kind equals: #unrecorded.
	self assert: (self queryAt: leader selector: #count with: #()) kind equals: #read.
	self assert: (self fillLogAt: leader) notNil description: 'a status lookup is refused once the log is full'.
	1 to: 100 do: [ :i |
		(retry isNil or: [ retry kind ~= #outcomeUnknown ]) ifTrue: [
			retry := self sell: filled first first attempt: 1 + i at: leader.
			retry kind = #outcomeUnknown ifFalse: [
				self assert: retry isCommitted description: 'a retry of a recorded sale is answered its record while there is room' ] ] ].
	self assert: retry kind equals: #outcomeUnknown.
	self assert: (self queryAt: leader selector: #count with: #()) kind equals: #unavailable.
	mine := self storageAt: leader.
	self assert: (mine at: 2) <= self homeShare.
	self assert: (mine at: 2) + 200 > self homeShare description: 'the home''s log in fact fills its quota'.
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self close: (TesseraSessionClose session: carol session requester: nil statement: (authority request: #closeSession:requestedBy: with: carol session with: carol caller) observation value) at: leader) kind equals: #closed.
	self assert: ((self storageAt: leader) at: 3) > (mine at: 3) description: 'the closure took reclamation share'.
	self assert: ((self storageAt: leader) at: 2) equals: (mine at: 2).
	self fault: { #crash. leader } asReadOnlyCopy.
	self runFor: 3000.
	next := self leader.
	refusedThere := self sell: (filled at: 2) attempt: 2 at: next.
	self assert: refusedThere kind equals: #notAdmitted.
	self assert: refusedThere text equals: #ResourceExhausted.
	self assert: ((self storageAt: next) at: 4) > (mine at: 4) description: 'the new leader''s block took readiness share'.
	self assert: ((self storageAt: next) at: 2) <= self homeShare.
	self fault: { #restart. leader } asReadOnlyCopy.
	self runFor: 3000.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraStorageClassTest >> testAdmissionResumesOnceTheStorageIsGivenBack [
	"§7.3 'Checkpoints withheld', its fourth point: once checkpoint storage is given back, a checkpoint qualifies, the voters drop their logs' prefix, the home's quota has room again, and the sale that was refused under its key is admitted and commits."
	| leader filled retried mine |
	leader := self leader.
	self withholdAll: true.
	self submit: (self attempt: #replenish: with: #(50) token: 'r1' session: bob attempt: 1) at: leader.
	filled := self fillAt: leader.
	self assert: filled last text equals: #ResourceExhausted.
	self runFor: 20000.
	self assert: (self bases allSatisfy: [ :each | (each at: 2) = 0 ]) description: 'no prefix dropped while storage is withheld'.
	self withholdAll: false.
	self runFor: 30000.
	self assert: (self bases count: [ :each | (each at: 2) > 0 ]) >= 2 description: 'a checkpoint qualified and the voters compacted'.
	mine := self storageAt: self leader.
	self assert: (mine at: 2) < self homeShare.
	retried := self sell: (filled at: 2) attempt: 2 at: self leader.
	self assert: retried isCommitted.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraStorageClassTest >> testTheSharesOfAStoreAndTheClassesOfEntries [
	"Appendix A: of Q, 8 GiB, normal entries may fill up to the normal high-water mark of 70%, one home's up to the per-home quota, 1 GiB, reclamation control 10%, election and readiness 5%, recovery 15%; the per-home quota scales with Q. Retirement, session control, checkpoint control and outbox control are reclamation (§2.4 L1021); an allocation block, a further range and a tick readiness; requests, observations — strict ones and, since TESSERA v1.6's slice 5o, observations of publication of their own type —, a NoOp, a home's creation (PlacementControl) and an installation normal. What an entry can add to its home's copy: nothing for an observation, a NoOp and a tick, twice its bytes and the completion charge for what makes a home larger, its bytes and the control charge for a control entry (TM6's slice 6i2)."
	| q |
	q := TesseraProfile storageQuota.
	self assert: (TesseraProfile storageShareOf: #normal quota: q) equals: (q * 7 / 10) floor.
	self assert: (TesseraProfile storageShareOf: #reclamation quota: q) equals: (q / 10) floor.
	self assert: (TesseraProfile storageShareOf: #readiness quota: q) equals: (q / 20) floor.
	self assert: (TesseraProfile storageShareOf: #recovery quota: q) equals: (q * 3 / 20) floor.
	self assert: (TesseraProfile homeShareOf: q) equals: TesseraProfile homeQuota.
	self assert: (TesseraProfile homeShareOf: 16000) equals: 2000.
	#(#retirement #sessionControl #checkpointControl #outboxControl) do: [ :each | self assert: (TesseraProfile storageClassOf: each) equals: #reclamation ].
	#(#allocationBlock #rangeReservation #tick) do: [ :each | self assert: (TesseraProfile storageClassOf: each) equals: #readiness ].
	#(#mutationCompletion #strictObservation #publicationObservation #noOp #placementControl #installation) do: [ :each | self assert: (TesseraProfile storageClassOf: each) equals: #normal ].
	#(#strictObservation #publicationObservation #noOp #tick) do: [ :each | self assert: (TesseraProfile copyGrowthOf: each size: 100) equals: 0 ].
	#(#mutationCompletion #placementControl #installation) do: [ :each | self assert: (TesseraProfile copyGrowthOf: each size: 100) equals: 200 + TesseraProfile completionCharge ].
	#(#retirement #sessionControl #checkpointControl #outboxControl #allocationBlock #rangeReservation) do: [ :each | self assert: (TesseraProfile copyGrowthOf: each size: 100) equals: 100 + TesseraProfile controlCharge ]
]

{ #category : #tests }
TesseraStorageClassTest >> testControlEntriesStayWithinTheControlRecordBound [
	"Appendix A, Encoded sizes and Batching: a control record of at most 64 KiB, at most 256 records to a control entry. Each control entry of the port is one record, and the largest stays within the bound: a retirement at its batch of 1,024 keys with the largest home ID, cut and disposition, a session's closure on a certification's digest, its compaction, a checkpoint and an inclusion record with every voter as holder, at the largest integers an entry can carry."
	| largest digest retirement entries |
	largest := (2 raisedTo: 64) - 1.
	digest := TesseraSha384 digestOf: 'key' utf8Encoded.
	retirement := TesseraHomeEntries
		retirementHome: largest
		cuts: { largest. largest }
		keys: ((1 to: TesseraProfile retirementBatch) collect: [ :i | { digest. 2 } ]) asArray.
	entries := {
		retirement.
		TesseraHomeEntries sessionCloseHome: largest session: largest kind: 2 evidence: digest.
		TesseraHomeEntries sessionCompactHome: largest session: largest disposition: 2.
		TesseraHomeEntries checkpointHome: largest.
		TesseraHomeEntries inclusionHome: largest cut: largest sum: digest holders: #(1 2 3) committed: largest reading: largest }.
	entries do: [ :each | self assert: (TesseraTce encode: each) size <= TesseraProfile controlRecordBound ]
]

{ #category : #helpers }
TesseraStorageClassTest >> homeShare [
	^ TesseraProfile homeShareOf: self storeQuota
]

{ #category : #helpers }
TesseraStorageClassTest >> fillLogAt: aNode [
	"Status lookups of keys never used, eight at once, each logging its observation, until one is refused; answer the refusal, or nil if none came within 100 rounds."
	| var refused |
	1 to: 100 do: [ :round |
		refused isNil ifTrue: [ | queues |
			queues := ((1 to: 8) collect: [ :i | | token |
				token := 'u' , round printString , '-' , i printString.
				self deliver: (self attempt: #sellOneFor: with: { token } token: token session: alice attempt: 1) operation: #lookUp: at: aNode after: 0 ]) asArray.
			self runFor: 500.
			refused := (queues collect: [ :each | self responseOn: each ]) detect: [ :each | each kind = #outcomeUnknown ] ifNone: [ nil ] ] ].
	^ refused
]
