"Storage classes on a simulated group of three (TESSERA §2.4, 'Admission is budgeted in bytes and work'; Appendix A, Group storage quota, Normal admission, Reserves, Per-home quota, Encoded sizes; §7.3 'Checkpoints withheld'; TM4's slice 4e): each voter's store has a quota Q scaled to 16,000 bytes (storeQuota, reported as a gate run must), of which normal entries may fill an eighth (the per-home quota, scaled with Q), reclamation control 10% and readiness 5%, each class from its own share. With checkpoint storage taken from every voter, the home admits until the normal share is in fact full, then refuses a write NotAdmitted(ResourceExhausted) and a read Unavailable(resourceExhausted), while a closure and a new leader's block commit from their own shares; with the storage given back, a checkpoint qualifies, the voters compact, and the refused sale commits under its key. The profile's shares and the classes of the entry types; the control entries within the control record bound."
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
	"Q scaled to 16,000 bytes, so that about ten sales fill the normal share (an eighth of Q, the per-home quota scaled with Q: 2,000 bytes), reclamation control has 1,600, readiness 800, and a checkpoint copy of the home fits (§2.4; Appendix A, reported as a gate run must)."
	^ 16000
]

{ #category : #helpers }
TesseraStorageClassTest >> storageAt: aNode [
	"{ node. normal. reclamation. readiness. used. quota } of aNode's store (TesseraWorld storage)."
	^ self storage detect: [ :each | each first = aNode ]
]

{ #category : #helpers }
TesseraStorageClassTest >> share: aClass [
	^ TesseraProfile storageShareOf: aClass quota: self storeQuota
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
	"§2.4 and §7.3 'Checkpoints withheld', with checkpoint storage taken from every voter: the home admits until the normal share is in fact full, then refuses a write — NotAdmitted(ResourceExhausted), nothing recorded —, a status lookup and a mutating retry of a key it recorded, which a status observation answers — OutcomeUnknown, §1.4 rule 5: both belong to an identified mutating request, whose authoritative lookup cannot be completed, and L757 makes Unavailable no substitute there (the administrator's reading of §2.4's 'reads', 2026-12-04) — and a strict read — Unavailable(resourceExhausted) —, the normal entries never past their share. What is reserved is not spent on them: a closure, reclamation control, commits from its own share, and a new leader's allocation block, readiness, from its own, after which the new leader refuses a sale as the old one did. The replicas agree."
	| leader filled mine var read var retry next refusedThere carol |
	leader := self leader.
	self withholdAll: true.
	self assert: (self submit: (self attempt: #replenish: with: #(50) token: 'r1' session: bob attempt: 1) at: leader) isCommitted.
	filled := self fillAt: leader.
	self assert: filled last notNil description: 'the normal share fills within 40 sales'.
	self assert: filled first size >= 5.
	self assert: filled last kind equals: #notAdmitted.
	self assert: filled last text equals: #ResourceExhausted.
	self assert: (self lookUp: (self attempt: #sellOneFor: with: { filled at: 2 } token: (filled at: 2) session: alice attempt: 2) at: leader) kind equals: #unrecorded.
	1 to: 100 do: [ :i |
		(read isNil or: [ read kind ~= #outcomeUnknown ]) ifTrue: [
			read := self lookUp: (self attempt: #sellOneFor: with: { 'u' , i printString } token: 'u' , i printString session: alice attempt: 1) at: leader ] ].
	self assert: read kind equals: #outcomeUnknown.
	1 to: 100 do: [ :i |
		(retry isNil or: [ retry kind ~= #outcomeUnknown ]) ifTrue: [
			retry := self sell: filled first first attempt: 1 + i at: leader.
			retry kind = #outcomeUnknown ifFalse: [
				self assert: retry isCommitted description: 'a retry of a recorded sale is answered its record while there is room' ] ] ].
	self assert: retry kind equals: #outcomeUnknown.
	self assert: (self queryAt: leader selector: #count with: #()) kind equals: #unavailable.
	mine := self storageAt: leader.
	self assert: (mine at: 2) <= (self share: #normal).
	self assert: (mine at: 2) + 200 > (self share: #normal) description: 'the normal share is in fact full'.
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
	self assert: ((self storageAt: next) at: 2) <= (self share: #normal).
	self fault: { #restart. leader } asReadOnlyCopy.
	self runFor: 3000.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraStorageClassTest >> testAdmissionResumesOnceTheStorageIsGivenBack [
	"§7.3 'Checkpoints withheld', its fourth point: once checkpoint storage is given back, a checkpoint qualifies, the voters drop their logs' prefix, the normal share has room again, and the sale that was refused under its key is admitted and commits."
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
	self assert: (mine at: 2) < (self share: #normal).
	retried := self sell: (filled at: 2) attempt: 2 at: self leader.
	self assert: retried isCommitted.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraStorageClassTest >> testTheSharesOfAStoreAndTheClassesOfEntries [
	"Appendix A: of Q, 8 GiB, normal entries may fill up to the per-home quota, 1 GiB (the normal high-water mark of 70% being above it), reclamation control 10%, election and readiness 5%, recovery 15%; the per-home quota scales with Q. Retirement, session control and checkpoint control are reclamation; an allocation block and a tick readiness; requests, observations — strict ones and, since TESSERA v1.6's slice 5o, observations of publication of their own type —, a NoOp, a home's creation (PlacementControl) and an installation normal."
	| q |
	q := TesseraProfile storageQuota.
	self assert: (TesseraProfile storageShareOf: #normal quota: q) equals: TesseraProfile homeQuota.
	self assert: (TesseraProfile storageShareOf: #reclamation quota: q) equals: (q / 10) floor.
	self assert: (TesseraProfile storageShareOf: #readiness quota: q) equals: (q / 20) floor.
	self assert: (TesseraProfile storageShareOf: #recovery quota: q) equals: (q * 3 / 20) floor.
	self assert: (TesseraProfile storageShareOf: #normal quota: 16000) equals: 2000.
	#(#retirement #sessionControl #checkpointControl) do: [ :each | self assert: (TesseraProfile storageClassOf: each) equals: #reclamation ].
	#(#allocationBlock #tick) do: [ :each | self assert: (TesseraProfile storageClassOf: each) equals: #readiness ].
	#(#mutationCompletion #strictObservation #publicationObservation #noOp #placementControl #installation) do: [ :each | self assert: (TesseraProfile storageClassOf: each) equals: #normal ]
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
