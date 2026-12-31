"I am what a restoration left in a home's control state (TESSERA §6.4.3, 'The session fence'; §6.4.4; TM9's slice 9c), a part of its applied state and of its checkpoints; a home of the first lineage has none of me. I hold the recovery lineage in which the home serves now; every fence before it, { lineage. servingEpoch. S_fence } each, ascending; the first serial of the home's present allocation incarnation, below which every OID is spent that nothing was published under (§1.1.1); the sessions whose request table is complete though a fence closed them (settled, TesseraIdRuns); the proofs of non-admission for single keys, { session. digests } each; and the revision at which the recovered baseline was declared, nil before it.

A session at or below the last fence was issued in an earlier lineage: the first whose fence is not below it issued it (issuerOf:). Its table is incomplete (isIncomplete:) until something proves, for the lineage that issued it and through that one's fence, that the home holds all that was admitted under it. What the image says of it already, a session retired among it, is the home's to know. A later restoration makes the sessions of the lineage that it fences incomplete, and changes nothing that was settled.

I am a value: fencedBy:in:from:isNew:, settling:, proving:session:, declaredAt:, finding:session:late:items:binding:, deciding:at: and withoutLateOf: answer what I become."
Class {
	#name : #TesseraRecovery,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #lineage, #fences, #lowSerial, #settled, #proofs, #baseline, #late ],
	#equalityKey : [ #lineage, #fences, #lowSerial, #settled, #proofs, #baseline, #late ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraRecovery class >> fromTce: aStructure [
	"What tce wrote."
	^ self basicNew
		setLineage: aStructure first
			fences: (self fencesFrom: (aStructure at: 2))
			lowSerial: (aStructure at: 3)
			settled: (aStructure at: 4)
			proofs: (aStructure at: 5)
			baseline: (aStructure at: 6)
			late: (aStructure at: 7);
		complete
]

{ #category : #'instance creation' }
TesseraRecovery class >> lineage: aLineage fences: someFences from: aSerial settled: someRuns proofs: someProofs late: someFindings [
	"What a fence installs: no baseline yet."
	^ self fromTce: { aLineage. someFences. aSerial. someRuns tce. someProofs. nil. someFindings }
]

{ #category : #'instance creation' }
TesseraRecovery class >> fencesFrom: someFences [
	^ (someFences collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #accessing }
TesseraRecovery >> lineage [
	^ lineage
]

{ #category : #accessing }
TesseraRecovery >> fences [
	^ fences
]

{ #category : #accessing }
TesseraRecovery >> lowSerial [
	^ lowSerial
]

{ #category : #accessing }
TesseraRecovery >> lastFence [
	"S_fence of the last lineage fenced, the highest session ID issued before mine."
	^ fences last last
]

{ #category : #accessing }
TesseraRecovery >> settledRuns [
	^ TesseraIdRuns fromRuns: settled
]

{ #category : #accessing }
TesseraRecovery >> proofs [
	^ proofs
]

{ #category : #accessing }
TesseraRecovery >> baseline [
	"The revision at which the recovered baseline was declared, or nil: until then the home admits nothing."
	^ baseline
]

{ #category : #testing }
TesseraRecovery >> isDeclared [
	^ baseline notNil
]

{ #category : #sessions }
TesseraRecovery >> issuerOf: aSession [
	"The lineage that issued aSession: the first whose fence is not below it, mine where there is none."
	fences do: [ :each | each last >= aSession ifTrue: [ ^ each first ] ].
	^ lineage
]

{ #category : #sessions }
TesseraRecovery >> isIncomplete: aSession [
	"Whether the home's request table may lack what was admitted under aSession."
	^ aSession <= self lastFence and: [ (self settledRuns includes: aSession) not ]
]

{ #category : #sessions }
TesseraRecovery >> incompleteRuns [
	"Every session for which isIncomplete: holds."
	^ (TesseraIdRuns from: 1 to: self lastFence) difference: self settledRuns
]

{ #category : #sessions }
TesseraRecovery >> hasProofOf: aKeyDigest session: aSession [
	"Whether a proof was committed that the key of that digest was never admitted."
	proofs do: [ :each | each first = aSession ifTrue: [ ^ each last includes: aKeyDigest ] ].
	^ false
]

{ #category : #changing }
TesseraRecovery >> settling: someRuns [
	"The table is complete for every session of someRuns; proofs for single keys of theirs have done their work."
	| runs |
	runs := self settledRuns union: someRuns.
	^ self class fromTce: { lineage. fences. lowSerial. runs tce. (proofs reject: [ :each | runs includes: each first ]) asArray. baseline. late }
]

{ #category : #changing }
TesseraRecovery >> proving: aKeyDigest session: aSession [
	| known digests |
	known := proofs detect: [ :each | each first = aSession ] ifNone: [ { aSession. #() } ].
	digests := ((known last includes: aKeyDigest) ifTrue: [ known last asArray ] ifFalse: [ known last asArray copyWith: aKeyDigest ]) sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ].
	^ self class fromTce: { lineage. fences. lowSerial. settled.
		(((proofs reject: [ :each | each first = aSession ]) asArray copyWith: { aSession. digests asArray }) sorted: [ :a :b | a first <= b first ]) asArray.
		baseline. late }
]

{ #category : #changing }
TesseraRecovery >> declaredAt: aRevision [
	^ self class fromTce: { lineage. fences. lowSerial. settled. proofs. aRevision. late }
]

{ #category : #encoding }
TesseraRecovery >> tce [
	"[lineage, fences, lowSerial, settled, proofs, baseline, late]: the last element of a home's checkpoint content."
	^ { lineage. fences. lowSerial. settled. proofs. baseline. late }
]

{ #category : #initialization }
TesseraRecovery >> setLineage: aLineage fences: someFences lowSerial: aSerial settled: someRuns proofs: someProofs baseline: aRevisionOrNil late: someFindings [
	lineage := aLineage.
	fences := someFences.
	lowSerial := aSerial.
	settled := (someRuns collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy.
	proofs := (someProofs collect: [ :each | { each first. each last asReadOnlyCopy } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	baseline := aRevisionOrNil.
	late := (someFindings collect: [ :each | { each first. each at: 2. each at: 3. ((each at: 4) collect: [ :item | item asReadOnlyCopy ]) asArray asReadOnlyCopy. each at: 5. each at: 6 } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #late }
TesseraRecovery >> late [
	"What was found completed in an earlier lineage once this one went on without it (T93), in the order of the keys' digests: { key digest. session. the bytes of LATE. the effects held, { effect ID. item } each. the revision at which a person's decision was recorded, or nil. the bytes of the binding, or nil }."
	^ late
]

{ #category : #late }
TesseraRecovery >> lateOf: aKeyDigest [
	"The finding about a key, or nil."
	^ late detect: [ :each | each first = aKeyDigest ] ifNone: [ nil ]
]

{ #category : #late }
TesseraRecovery >> finding: aKeyDigest session: aSession late: lateBytes items: someItems binding: bytesOrNil [
	^ self withLate: ((late reject: [ :each | each first = aKeyDigest ]) asArray copyWith: { aKeyDigest. aSession. lateBytes. someItems. nil. bytesOrNil })
]

{ #category : #late }
TesseraRecovery >> deciding: aKeyDigest at: aRevision [
	"A person has decided what becomes of a finding: it leaves the deployment's list with what the list alone needed, its binding and its effects, and goes on standing beside the key's answer."
	^ self withLate: (late collect: [ :each | each first = aKeyDigest ifTrue: [ { each first. each at: 2. each at: 3. #(). aRevision. nil } ] ifFalse: [ each ] ]) asArray
]

{ #category : #late }
TesseraRecovery >> withoutLateOf: someRuns [
	"The sessions of someRuns are compacted, and no key of theirs is answered singly any more: their findings go. Each was decided, since a finding that waits for a decision keeps its session from compaction (TesseraHome awaitsDecision:)."
	(late anySatisfy: [ :each | someRuns includes: (each at: 2) ]) ifFalse: [ ^ self ].
	^ self withLate: (late reject: [ :each | someRuns includes: (each at: 2) ]) asArray
]

{ #category : #late }
TesseraRecovery >> withLate: someFindings [
	^ self class fromTce: { lineage. fences. lowSerial. settled. proofs. baseline. (someFindings sorted: [ :a :b | (TesseraRecords isBytes: b first before: a first) not ]) asArray }
]
