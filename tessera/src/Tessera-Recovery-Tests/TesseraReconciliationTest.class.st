"TesseraReconciliation over evidence put together by hand (TESSERA §6.4.4; TM9's slice 9e2): the log, the homes and the checkpoints are TesseraBackupTest's, and each voter is given the part of them that the case is about. TesseraReconciledGroupTest reconciles whole groups; here are the cases that such a run hardly comes to, above all voters that show more to be committed than anybody can still replay."
Class {
	#name : #TesseraReconciliationTest,
	#superclass : #TesseraBackupTest,
	#category : 'Tessera-Recovery-Tests'
}

{ #category : #accessing }
TesseraReconciliationTest class >> testSelectors [
	"My own; TesseraBackupTest's run there."
	^ super testSelectors select: [ :each | self includesSelector: each ]
]

{ #category : #fixtures }
TesseraReconciliationTest >> entries [
	^ (log request: #entriesFrom: with: 1) observation value
]

{ #category : #fixtures }
TesseraReconciliationTest >> copyOf: aHome at: anIndex [
	"{ home. cut. C. content } of the home's state after entry anIndex."
	| replica |
	replica := TesseraHome newActorBehaviour: { configurations at: aHome. log }.
	replica applyThrough: anIndex.
	^ self copyOf: aHome at: anIndex content: replica checkpointBytes
]

{ #category : #fixtures }
TesseraReconciliationTest >> copyOf: aHome at: anIndex content: someBytes [
	^ { aHome. anIndex. (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16. someBytes }
]

{ #category : #fixtures }
TesseraReconciliationTest >> voter: aNode after: aBase committed: anIndex copies: someCopies [
	"A voter whose log goes from aBase to the end, which recorded entry anIndex as committed and nothing as eligible."
	| held |
	held := self entries.
	^ TesseraRetainedVoter
		node: aNode
		base: aBase
		term: (aBase = 0 ifTrue: [ 0 ] ifFalse: [ (held at: aBase) term ])
		entries: (held copyFrom: aBase + 1 to: held size)
		accepted: ((held copyFrom: aBase + 1 to: held size) collect: [ :each | each term ])
		eligibility: nil
		committed: anIndex
		copies: someCopies
		restoring: false
]

{ #category : #fixtures }
TesseraReconciliationTest >> reconcile: aBackup with: aVoter [
	"Voters 1 and 2 left what aVoter answers for each, voter 3 is lost."
	^ TesseraReconciliation
		of: aBackup
		verdicts: (TesseraVerdicts of: { aVoter value: 1. aVoter value: 2. TesseraRetainedVoter node: 3 unread: #notRetained } mechanism: 3)
		configurations: configurations
]

{ #category : #fixtures }
TesseraReconciliationTest >> backupThrough: anIndex [
	^ TesseraBackup of: (self voterOn: self newStore with: copies) through: anIndex deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 timeline: 1 suite: 0
]

{ #category : #fixtures }
TesseraReconciliationTest >> alice [
	^ (TesseraStatement fromSigned: session) body first
]

{ #category : #tests }
TesseraReconciliationTest >> testTheStateIsTheSameWhateverItWasMadeFrom [
	"From the backup and the logs after it, or from the voters' own checkpoints: one state, byte for byte."
	| first found |
	first := self backupThrough: (copies last at: 2).
	found := {
		self reconcile: first with: [ :node | self voter: node after: 0 committed: self last copies: #() ].
		self reconcile: first with: [ :node | self voter: node after: self last - 1 committed: self last copies: { self copyOf: 1 at: self last - 1. self copyOf: 2 at: self last - 1 } ].
		self reconcile: self backup with: [ :node | TesseraRetainedVoter node: node unread: #notRetained ] }.
	self assert: (found allSatisfy: [ :each | each recovered description digest = found first recovered description digest ]).
	self assert: found first recovered description position equals: { self last. self term }.
	self assert: found first recovered copies first last = (self stateOf: 1).
	self assert: found first isWhole
]

{ #category : #tests }
TesseraReconciliationTest >> testABackupOfAnotherLogIsRefused [
	"The voters show another term committed where the backup ends."
	| backup var last var other |
	backup := self backup.
	last := TesseraLogEntry fromFields: (TesseraTce decode: backup entries last).
	last := TesseraLogEntry group: last group term: last term + 1 index: last index home: last home type: last type payload: last payload.
	other := (backup entries allButLast: 1) copyWith: (TesseraTce encode: last fields).
	other := TesseraBackup
		with: (TesseraBackupRecord suite: 0 profile: 'MT' deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 base: backup description base position: { last index. last term } homes: backup description homes entriesDigest: (TesseraSha384 digestOf: (TesseraTce encode: other asArray)))
		copies: backup copies
		entries: other.
	self
		should: [ self reconcile: other with: [ :node | self voter: node after: 0 committed: self last copies: #() ] ]
		raise: TesseraEvidenceConflict
]

{ #category : #tests }
TesseraReconciliationTest >> testAHomeThatWasNeverOpenedIsNotInTheState [
	| ranges |
	self tell: #ensureGenesisHomes: with: { 3 }.
	ranges := self tell: #rangesOf: with: { 3 }.
	configurations := configurations copyWith: (TesseraHomeConfiguration
		home: 3
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture)
		serials: ranges first
		effects: ranges last
		manifest: configurations first manifest
		credential: configurations first credential
		floor: configurations first floor).
	self assert: ((self reconcile: self backup with: [ :node | self voter: node after: 0 committed: self last copies: #() ]) recovered description homes collect: [ :each | each first ]) asArray equals: #(1 2) asArray
]

{ #category : #tests }
TesseraReconciliationTest >> testAKeyThatIsShownCompletedAndCannotBeReplayedKeepsItsSessionOpen [
	"The voters recorded a commit through entry k. A checkpoint of home 1 goes further, and shows a request of alice's completed that the state at k lacks. Every other session is settled there. At home 2 the entries after k are open."
	| k found |
	k := (copies last at: 2) + 1.
	found := self reconcile: (self backupThrough: (copies last at: 2)) with: [ :node | self voter: node after: 0 committed: k copies: { self copyOf: 1 at: self last } ].
	self assert: { found recovered description position first. found isWhole } equals: { k. false }.
	#(1 2) do: [ :home | self assert: ((found settledRunsOf: home from: 1 through: 2000) collect: [ :each | each asArray ]) asArray equals: { { 1. self alice - 1 }. { self alice + 1. 2000 } } ]
]

{ #category : #tests }
TesseraReconciliationTest >> testACompletedKeyOfNobodyKnowsWhichSessionSettlesNothing [
	"The voters' logs begin after the backup ends, so that nothing after it can be replayed, and one home's checkpoint is of a later entry than the other's, so that the checkpoints are no image. They name keys by their digest alone."
	| from found |
	from := (copies last at: 2) + 2.
	found := self reconcile: (self backupThrough: (copies last at: 2)) with: [ :node | self voter: node after: from committed: from copies: { self copyOf: 1 at: self last. self copyOf: 2 at: from } ].
	self assert: { found recovered description position first. found isWhole } equals: { copies last at: 2. false }.
	self assert: (found settledRunsOf: 1 from: 1 through: 2000) isEmpty
]

{ #category : #tests }
TesseraReconciliationTest >> testACompactionThatTheStateLacksKeepsItsSessionsOpen [
	"A checkpoint of home 1 after the last entry that can be replayed shows session 900 retired, and no key that the state lacks."
	| k fields copy found |
	k := (copies last at: 2) + 1.
	fields := (TesseraTce decode: (self copyOf: 1 at: k) last) asArray copy.
	fields at: 3 put: self last; at: 28 put: { { 900. 900 } }.
	copy := self copyOf: 1 at: self last content: (TesseraTce encode: fields).
	found := self reconcile: (self backupThrough: (copies last at: 2)) with: [ :node | (node = 1)
		ifTrue: [ self voter: 1 after: 0 committed: k copies: { copy } ]
		ifFalse: [ TesseraRetainedVoter node: 2 base: 0 term: 0 entries: (self entries copyFrom: 1 to: k) accepted: ((self entries copyFrom: 1 to: k) collect: [ :each | each term ]) eligibility: nil committed: k copies: #() restoring: false ] ].
	self assert: found isWhole not.
	self assert: ((TesseraIdRuns fromRuns: (found settledRunsOf: 1 from: 1 through: 2000)) includes: 899).
	self deny: ((TesseraIdRuns fromRuns: (found settledRunsOf: 1 from: 1 through: 2000)) includes: 900)
]

{ #category : #fixtures }
TesseraReconciliationTest >> after: aBlock readingLogs: aBoolean [
	"The runs of home 1 that a group which began from the backup may take for settled, once voter 1 is found with a checkpoint of the end that aBlock has changed; voter 2 has the log from two entries after the backup where aBoolean says so, so that a key's session is known and nothing can be replayed from the backup."
	| fields found |
	fields := (TesseraTce decode: (self copyOf: 1 at: self last) last) asArray copy.
	aBlock value: fields.
	found := TesseraReconciliation
		of: (self backupThrough: (copies last at: 2))
		verdicts: (TesseraVerdicts of: {
			self voter: 1 after: self last committed: self last copies: { self copyOf: 1 at: self last content: (TesseraTce encode: fields). self copyOf: 2 at: self last }.
			(aBoolean ifTrue: [ self voter: 2 after: (copies last at: 2) + 1 committed: (copies last at: 2) + 1 copies: { self copyOf: 1 at: (copies last at: 2) + 1. self copyOf: 2 at: (copies last at: 2) + 1 } ] ifFalse: [ self voter: 2 after: self last committed: self last copies: { self copyOf: 1 at: self last content: (TesseraTce encode: fields). self copyOf: 2 at: self last } ]).
			TesseraRetainedVoter node: 3 unread: #notRetained } mechanism: 3)
		configurations: configurations.
	self assert: found recovered description position first equals: self last.
	^ (found reportOn: 1 issuedIn: 1 from: 1 through: 2000 evidence: #[1] since: (self backupThrough: (copies last at: 2))) at: 2
]

{ #category : #fixtures }
TesseraReconciliationTest >> retireLast: fields [
	"The result of the last request of alice's is discarded: its digest alone is left."
	| digest |
	digest := TesseraRecords digestOf: (TesseraTce decode: (TesseraTce encode: (TesseraRecords keyTimeline: 1 home: 1 caller: 'alice' utf8Encoded session: self alice token: 'c' utf8Encoded))).
	self assert: ((fields at: 11) anySatisfy: [ :each | each first = digest ]).
	fields at: 11 put: ((fields at: 11) reject: [ :each | each first = digest ]) asArray.
	fields at: 17 put: { { digest. 1 } }
]

{ #category : #tests }
TesseraReconciliationTest >> testWhatALaterFindingCannotTellStaysOpen [
	"The group began from the backup and has gone on. The voters found since show everything through the end. What the group lacks and can be told of its key alone is told (latesOf:since:), and settles the session. A result that was discarded since, or a session compacted since, cannot be told."
	| var runs |
	runs := self after: [ :fields | nil ] readingLogs: false.
	self assert: (runs collect: [ :each | each asArray ]) asArray equals: { { 1. 2000 } }.
	runs := self after: [ :fields | fields at: 28 put: { { 900. 900 } } ] readingLogs: false.
	self assert: (runs collect: [ :each | each asArray ]) asArray equals: { { 1. 899 }. { 901. 2000 } }.
	runs := self after: [ :fields | self retireLast: fields ] readingLogs: true.
	self assert: (runs collect: [ :each | each asArray ]) asArray equals: { { 1. self alice - 1 }. { self alice + 1. 2000 } }.
	runs := self after: [ :fields | self retireLast: fields ] readingLogs: false.
	self assert: runs isEmpty
]

{ #category : #tests }
TesseraReconciliationTest >> testAFindingBringsItsBindingWhereALogHasIt [
	"With the binding the work can be repeated. A checkpoint has its digest alone."
	| first var lates |
	first := self backupThrough: (copies last at: 2).
	lates := (self reconcile: first with: [ :node | self voter: node after: 0 committed: self last copies: #() ]) latesOf: 1 since: first.
	self deny: lates isEmpty.
	lates do: [ :each | self assert: (TesseraRecords digestOf: (TesseraTce decode: each last)) equals: (each at: 2) ].
	lates := (self reconcile: first with: [ :node | self voter: node after: self last committed: self last copies: { self copyOf: 1 at: self last. self copyOf: 2 at: self last } ]) latesOf: 1 since: first.
	self deny: lates isEmpty.
	self assert: (lates allSatisfy: [ :each | each last isNil ])
]
