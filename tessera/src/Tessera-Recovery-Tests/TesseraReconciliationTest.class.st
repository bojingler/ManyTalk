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
	^ self reconcile: aBackup with: aVoter through: nil
]

{ #category : #helpers }
TesseraReconciliationTest >> reconcile: aBackup with: aVoter through: anIndexOrNil [
	"Voters 1 and 2 left what aVoter answers for each, voter 3 is lost."
	^ TesseraReconciliation
		of: aBackup
		verdicts: (TesseraVerdicts of: { aVoter value: 1. aVoter value: 2. TesseraRetainedVoter node: 3 unread: #notRetained } mechanism: 3)
		lineage: 1
		group: 1
		configurations: configurations
		through: anIndexOrNil
]

{ #category : #fixtures }
TesseraReconciliationTest >> backupThrough: anIndex [
	^ TesseraBackup of: (self voterOn: self newStore with: copies) through: anIndex deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 timeline: timeline suite: 0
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
TesseraReconciliationTest >> testAnEarlierStateIsMadeAgain [
	"The state after the last entry but one, made while the voters showed no more; and made again when they show another entry and voter 2 has checkpoints beyond it: byte for byte the same. Without the bound it is the later one."
	| first then again |
	first := self backupThrough: (copies last at: 2).
	then := self reconcile: first with: [ :node | self voter: node after: 0 committed: self last - 1 copies: #() ].
	self assert: then recovered description position first equals: self last - 1.
	again := [ :limit | (self
		reconcile: first
		with: [ :node | node = 2
			ifTrue: [ self voter: 2 after: self last committed: self last copies: { self copyOf: 1 at: self last. self copyOf: 2 at: self last } ]
			ifFalse: [ self voter: node after: 0 committed: self last copies: #() ] ]
		through: limit) recovered description ].
	self assert: (again value: self last - 1) digest equals: then recovered description digest.
	self assert: (again value: nil) position first equals: self last
]

{ #category : #tests }
TesseraReconciliationTest >> testABackupOfAnotherLogIsRefused [
	"The voters show another term committed where the backup ends."
	| other |
	other := self withItsEndInTheNextTerm: self backup.
	self
		should: [ self reconcile: other with: [ :node | self voter: node after: 0 committed: self last copies: #() ] ]
		raise: TesseraEvidenceConflict
]

{ #category : #tests }
TesseraReconciliationTest >> testAHomeThatWasNeverOpenedIsNotInTheState [
	"And nothing is said of its sessions: a home that the new group opens under its number has to learn from others what became of them."
	| ranges found |
	self tell: #ensureGenesisHomes: with: { 3 }.
	ranges := self tell: #rangesOf: with: { 3 }.
	configurations := configurations copyWith: (TesseraHomeConfiguration
		home: 3
		timeline: timeline
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture)
		serials: ranges first
		effects: ranges last
		manifest: configurations first manifest
		credential: configurations first credential
		floor: configurations first floor).
	found := self reconcile: self backup with: [ :node | self voter: node after: 0 committed: self last copies: #() ].
	self assert: (found recovered description homes collect: [ :each | each first ]) asArray equals: #(1 2) asArray.
	self assert: (found settledRunsOf: 3 from: 1 through: 2000) isEmpty.
	self assert: (found settledRunsOf: 2 from: 1 through: 2000) size equals: 1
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
TesseraReconciliationTest >> testACompletedKeyThatACheckpointAloneShowsKeepsItsSessionOpen [
	"The voters' logs begin after the backup ends, so that nothing after it can be replayed, and one home's checkpoint is of a later entry than the other's, so that the checkpoints are no image. They name completed keys by their digest, and list the keys of each session."
	| from found |
	from := (copies last at: 2) + 2.
	found := self reconcile: (self backupThrough: (copies last at: 2)) with: [ :node | self voter: node after: from committed: from copies: { self copyOf: 1 at: self last. self copyOf: 2 at: from } ].
	self assert: { found recovered description position first. found isWhole } equals: { copies last at: 2. false }.
	self assert: ((found settledRunsOf: 1 from: 1 through: 2000) collect: [ :each | each asArray ]) asArray equals: { { 1. self alice - 1 }. { self alice + 1. 2000 } }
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
		lineage: 1
		group: 1
		configurations: configurations.
	self assert: found recovered description position first equals: self last.
	^ (found reportOn: 1 issuedIn: 1 from: 1 through: 2000 evidence: #[1] since: (self backupThrough: (copies last at: 2))) at: 2
]

{ #category : #fixtures }
TesseraReconciliationTest >> retireLast: fields [
	"The result of the last request of alice's is discarded: its digest alone is left."
	| digest |
	digest := TesseraRecords digestOf: (TesseraTce decode: (TesseraTce encode: (TesseraRecords keyTimeline: timeline home: 1 caller: 'alice' utf8Encoded session: self alice token: 'c' utf8Encoded))).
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
	self assert: (runs collect: [ :each | each asArray ]) asArray equals: { { 1. self alice - 1 }. { self alice + 1. 2000 } }
]

{ #category : #tests }
TesseraReconciliationTest >> testAFindingBringsItsBindingWhereALogHasIt [
	"With the binding the work can be repeated. A checkpoint has its digest alone."
	| first var lates |
	first := self backupThrough: (copies last at: 2).
	lates := (self reconcile: first with: [ :node | self voter: node after: 0 committed: self last copies: #() ]) latesOf: 1 since: first from: 1 through: 2000.
	self deny: lates isEmpty.
	lates do: [ :each | self assert: (TesseraRecords digestOf: (TesseraTce decode: each last)) equals: (each at: 2) ].
	lates := (self reconcile: first with: [ :node | self voter: node after: self last committed: self last copies: { self copyOf: 1 at: self last. self copyOf: 2 at: self last } ]) latesOf: 1 since: first from: 1 through: 2000.
	self deny: lates isEmpty.
	self assert: (lates allSatisfy: [ :each | each last isNil ])
]

{ #category : #fixtures }
TesseraReconciliationTest >> voter: aNode holding: someEntries committed: anIndex copies: someCopies [
	"A voter that was read, whose log has someEntries from its start."
	^ TesseraRetainedVoter node: aNode base: 0 term: 0 entries: someEntries accepted: (someEntries collect: [ :each | each term ]) eligibility: nil committed: anIndex copies: someCopies restoring: false
]

{ #category : #fixtures }
TesseraReconciliationTest >> inTheNextTerm: anEntry [
	^ TesseraLogEntry group: anEntry group term: anEntry term + 1 index: anEntry index home: anEntry home type: anEntry type payload: anEntry payload
]

{ #category : #tests }
TesseraReconciliationTest >> testVotersThatCannotHaveHeldTheBackupsEndAreRefused [
	"A majority held the entry at which the backup ends, or it had not been committed. Voters that lack it are copies taken too early: what they do not show was perhaps carried out. One alone can lack it, where another could not be read."
	| early later |
	early := copies last at: 2.
	later := self backupThrough: early + 2.
	self should: [ self reconcile: later with: [ :node | self voter: node holding: (self entries copyFrom: 1 to: early) committed: early copies: #() ] ] raise: TesseraEvidenceConflict.
	self should: [ self reconcile: later with: [ :node | self voter: node holding: #() committed: 0 copies: #() ] ] raise: TesseraEvidenceConflict.
	self assert: (self reconcile: later with: [ :node | node = 1
		ifTrue: [ self voter: node holding: (self entries copyFrom: 1 to: early) committed: early copies: #() ]
		ifFalse: [ TesseraRetainedVoter node: node unread: #notRetained ] ]) recovered description position first equals: early + 2
]

{ #category : #tests }
TesseraReconciliationTest >> testNoStateIsMadeOfTwoLogs [
	"The voters show another entry committed than the backup holds, before the backup's end: in a later term, after which none of an earlier one follows; and where the backup ends in that later term too."
	| early held |
	early := copies last at: 2.
	held := (self entries copyFrom: 1 to: early) copyWith: (self inTheNextTerm: (self entries at: early + 1)).
	self should: [ self reconcile: (self backupThrough: early + 2) with: [ :node | self voter: node holding: held committed: early + 1 copies: #() ] ] raise: TesseraEvidenceConflict.
	self should: [ self reconcile: (self withItsEndInTheNextTerm: (self backupThrough: early + 2)) with: [ :node | node = 1 ifTrue: [ self voter: 1 holding: held committed: early + 1 copies: #() ] ifFalse: [ TesseraRetainedVoter node: node unread: #notRetained ] ] ] raise: TesseraEvidenceConflict
]

{ #category : #fixtures }
TesseraReconciliationTest >> withoutAnEarlyRequest: aCopy [
	"aCopy, its content changed so that it tells nothing of a request that ended before the backup's end (backupThrough:), and its checksum made to fit: a disk has no signature."
	| content digest |
	content := TesseraTce decode: aCopy last.
	digest := ((TesseraTce decode: (self copyOf: aCopy first at: (copies last at: 2)) last) at: 11) first first.
	^ self copyOf: aCopy first at: (aCopy at: 2) content: (TesseraTce encode: ((1 to: content size) collect: [ :i |
		i = 11
			ifTrue: [ (content at: 11) reject: [ :each | each first = digest ] ]
			ifFalse: [ i = 20
				ifTrue: [ (content at: 20) collect: [ :each | { each first. each last reject: [ :one | one = digest ] } ] ]
				ifFalse: [ content at: i ] ] ]) asArray)
]

{ #category : #tests }
TesseraReconciliationTest >> testACheckpointThatLacksWhatEndedIsRefused [
	"One disk was changed, or is another than was recorded: its checkpoint of home 1 tells nothing of a request that ended before its cut, as an entry shown committed shows, or the other voter's checkpoint, or the backup's. By that checkpoint alone the request would pass for one that never ran, and run again. What fits together is taken."
	| whole changed log told |
	whole := [ :node | self voter: node after: self last committed: self last copies: { self copyOf: 1 at: self last. self copyOf: 2 at: self last } ].
	changed := [ :node | self voter: node after: self last committed: self last copies: { self withoutAnEarlyRequest: (self copyOf: 1 at: self last). self copyOf: 2 at: self last } ].
	log := [ :node | self voter: node after: 0 committed: self last copies: #() ].
	told := [ :one :two | [
		self reconcile: (self backupThrough: (copies last at: 2)) with: [ :node | node = 1 ifTrue: [ one value: 1 ] ifFalse: [ two value: 2 ] ].
		'taken' ] on: TesseraEvidenceConflict do: [ :e | e return: e messageText ] ].
	self assert: (told value: whole value: whole) equals: 'taken'.
	self assert: (told value: log value: whole) equals: 'taken'.
	{ { log. changed }. { whole. changed }. { changed. changed } } do: [ :pair |
		self assert: ((told value: pair first value: pair last) includesSubstring: 'of home 1 lacks a request that is shown to have ended by entry') description: (told value: pair first value: pair last) ]
]

{ #category : #tests }
TesseraReconciliationTest >> testACheckpointOfAnotherLineageContradictsNothing [
	"Finding 52 (T106): only a checkpoint of the voters' own lineage has to tell of every request that ended before its cut. And a home's timeline is what its configuration says: of a key of another one nothing is known."
	| told zoe judged |
	told := [ :number | [
		self reconcile: (self backupThrough: (copies last at: 2)) with: [ :node |
			self voter: node after: self last committed: self last copies: {
				node = 1
					ifTrue: [ self copyOf: 1 at: self last ]
					ifFalse: [ self ending: (self withoutAnEarlyRequest: (self copyOf: 1 at: self last)) inLineage: number ].
				self copyOf: 2 at: self last } ].
		'taken' ] on: TesseraEvidenceConflict do: [ :e | e return: e messageText ] ].
	self assert: ((told value: 1) includesSubstring: 'of home 1 lacks a request').
	self assert: (told value: 2) equals: 'taken'.
	zoe := [ :timeline | TesseraRecords keyTimeline: timeline home: 1 caller: 'zoe' utf8Encoded session: 999 token: 'x' utf8Encoded ].
	judged := (self reconcile: (self backupThrough: self last) with: [ :node | self voter: node after: 0 committed: self last copies: #() ]) verdicts.
	self assert: { judged verdictOnKey: (zoe value: 1). judged verdictOnKey: (zoe value: 2) } equals: { #notAdmitted. #open }
]

{ #category : #fixtures }
TesseraReconciliationTest >> ending: aCopy inLineage: aNumber [
	"aCopy, as a home that serves that lineage would have made it."
	| bytes |
	bytes := TesseraTce encode: ((TesseraTce decode: aCopy last) asArray copyFrom: 1 to: 28) , { { aNumber. { { 1. 1. 9 } }. 1. #(). #(). nil. #() } }.
	^ { aCopy first. aCopy at: 2. TesseraMemoryStore checksumOf: bytes. bytes } asReadOnlyCopy
]

{ #category : #tests }
TesseraReconciliationTest >> testAGroupOfAnotherTimelineIsReconciledInIt [
	"Finding 52 (T106): homes of timeline 2, whose checkpoints say so. They are believed there, from the log and from the checkpoints alike, and nothing is known of a key of the first timeline."
	| zoe |
	timeline := 2.
	self prepare.
	zoe := [ :its | TesseraRecords keyTimeline: its home: 1 caller: 'zoe' utf8Encoded session: 999 token: 'x' utf8Encoded ].
	{ [ :node | self voter: node after: 0 committed: self last copies: #() ].
	[ :node | self voter: node after: self last committed: self last copies: { self copyOf: 1 at: self last. self copyOf: 2 at: self last } ] } do: [ :voters | | found |
		found := self reconcile: (self backupThrough: (copies last at: 2)) with: voters.
		self assert: found recovered description position first equals: self last.
		self assert: { found verdicts verdictOnKey: (zoe value: 2). found verdicts verdictOnKey: (zoe value: 1) } equals: { #notAdmitted. #open } ]
]

{ #category : #tests }
TesseraReconciliationTest >> testAHomeLeftOutIsRefused [
	"The voters' logs, or a checkpoint of theirs, show a home that I was not given the configuration of: the new group would begin without it."
	| k held |
	k := copies last at: 2.
	held := (self entries copyFrom: 1 to: k) copyWith: (TesseraLogEntry group: self entries first group term: self term index: k + 1 home: 3 type: #noOp payload: (TesseraTce encode: TesseraHomeEntries noOp)).
	self should: [ self reconcile: (self backupThrough: k) with: [ :node | self voter: node holding: held committed: k + 1 copies: #() ] ] raise: TesseraEvidenceConflict.
	configurations := { configurations first }.
	self
		should: [ self reconcile: (self backupThrough: k) with: [ :node | self voter: node after: self last committed: self last copies: { self copyOf: 1 at: self last. { 2. self last. #[1]. #[2] } } ] ]
		raise: TesseraEvidenceConflict
]

{ #category : #fixtures }
TesseraReconciliationTest >> withItsEndInTheNextTerm: aBackup [
	"aBackup with its last entry in the next term."
	| last entries |
	last := self inTheNextTerm: (TesseraBackup entryFrom: aBackup entries last).
	entries := (aBackup entries allButLast: 1) copyWith: (TesseraTce encode: last fields).
	^ TesseraBackup
		with: (TesseraBackupRecord suite: 0 profile: 'MT' deployment: 'deployment-1' utf8Encoded lineage: 1 group: 1 base: aBackup description base position: { last index. last term } homes: aBackup description homes entriesDigest: (TesseraSha384 digestOf: (TesseraTce encode: entries asArray)))
		copies: aBackup copies
		entries: entries
]

{ #category : #tests }
TesseraReconciliationTest >> testAGapInWhatIsAtHandLeavesTheOtherHomeOpen [
	"The voters that were read show, by a checkpoint of home 1, that the log was committed through its end, and nobody shows the last entries themselves, or not that they are the ones committed. Home 1's checkpoint holds what they did there. At home 2 they may have carried any key."
	| k gone var found |
	k := (copies last at: 2) + 1.
	gone := [ :node | self voter: node holding: (self entries copyFrom: 1 to: k) committed: k copies: { self copyOf: 1 at: self last } ].
	{ [ :node | gone value: node ].
	[ :node | node = 1 ifTrue: [ gone value: 1 ] ifFalse: [ self voter: 2 holding: self entries committed: k copies: #() ] ] } do: [ :voters |
		found := self reconcile: (self backupThrough: k) with: voters.
		self deny: found isWhole.
		self assert: (found settledRunsOf: 2 from: 1 through: 2000) isEmpty.
		#(1 2) with: #(#notAdmitted #open) do: [ :home :verdict |
			self assert: (found verdicts verdictOnKey: (TesseraRecords keyTimeline: timeline home: home caller: 'zoe' utf8Encoded session: 999 token: 'x' utf8Encoded)) equals: verdict ] ]
]

{ #category : #tests }
TesseraReconciliationTest >> testTheStateNamesTheLineageThatShowsIt [
	"The voters are of lineage 2, which began from the backup. Where none of them could be read, the state is the backup's, of lineage 1."
	| voters found |
	voters := [ :count | (1 to: 3) collect: [ :node | node <= count ifTrue: [ self voter: node after: self last committed: self last copies: { self copyOf: 1 at: self last. self copyOf: 2 at: self last } ] ifFalse: [ TesseraRetainedVoter node: node unread: #notRetained ] ] ].
	found := #(3 0) collect: [ :count |
		(TesseraReconciliation of: self backup verdicts: (TesseraVerdicts of: (voters value: count) mechanism: 3) lineage: 2 group: 5 configurations: configurations) recovered description ].
	self assert: (found collect: [ :each | { each lineage. each group } ]) asArray equals: { { 2. 5 }. { 1. 1 } }
]

{ #category : #tests }
TesseraReconciliationTest >> testAnEntryThatDoesNotApplyIsNoState [
	"A committed entry that a home cannot apply to the state before it."
	| k held |
	k := copies last at: 2.
	held := self entries copyFrom: 1 to: k.
	(1 to: k) do: [ :i | | entry |
		entry := held at: i.
		entry type = #mutationCompletion ifTrue: [
			self
				should: [ self reconcile: (self backupThrough: k) with: [ :node | self
					voter: node
					holding: (held copyWith: (TesseraLogEntry group: entry group term: self term index: k + 1 home: entry home type: entry type payload: entry payload))
					committed: k + 1
					copies: #() ] ]
				raise: TesseraEvidenceConflict ] ]
]

{ #category : #tests }
TesseraReconciliationTest >> testAMachineThatNeverInstalledTheBackupIsNoVoter [
	"Lineage 2 was given up while one of its machines alone had installed the backup. The empty stores of the others are no evidence that the backup's entries were not committed: they never were voters. In a group that began with nothing the same three contradict each other."
	| k voters found |
	k := copies last at: 2.
	voters := {
		TesseraRetainedVoter node: 1 base: k term: self term entries: #() accepted: #() eligibility: nil committed: k copies: { self copyOf: 1 at: k. self copyOf: 2 at: k } restoring: false.
		self voter: 2 holding: #() committed: 0 copies: #().
		self voter: 3 holding: #() committed: 0 copies: #() }.
	self should: [ TesseraVerdicts of: voters mechanism: 3 beganAt: 0 ] raise: TesseraEvidenceConflict.
	found := TesseraReconciliation of: (self backupThrough: k) verdicts: (TesseraVerdicts of: voters mechanism: 3 beganAt: k) lineage: 2 group: 2 configurations: configurations.
	self assert: found recovered description position first equals: k.
	self assert: (found settledRunsOf: 1 from: 1 through: 2000) isEmpty
]

{ #category : #tests }
TesseraReconciliationTest >> testACommittedKeyThatNoStateHoldsKeepsItsSessionOpen [
	"The backup ends at entry 6, and the voters' logs begin after entry 7, which nobody has any more. They know entry 9 to be committed, alice's second request to home 2, and hold a checkpoint of home 1 of entry 10: so they are no image, and nothing after the backup can be replayed. Her request is committed, no checkpoint shows it, and the state lacks it."
	| from held found |
	from := (copies last at: 2) + 1.
	held := (self entries copyFrom: from + 1 to: from + 2) copyWith: (TesseraLogEntry group: self entries first group term: self term index: from + 3 home: 1 type: #noOp payload: (TesseraTce encode: TesseraHomeEntries noOp)).
	self assert: { (held at: 2) home. (held at: 2) type } equals: { 2. #mutationCompletion }.
	found := self reconcile: (self backupThrough: (copies last at: 2)) with: [ :node | TesseraRetainedVoter
		node: node base: from term: (self entries at: from) term entries: held accepted: (held collect: [ :each | each term ]) eligibility: nil committed: from + 2
		copies: { self copyOf: 1 at: from + 3. self copyOf: 2 at: from } restoring: false ].
	self assert: found recovered description position first equals: (copies last at: 2).
	self assert: ((found settledRunsOf: 2 from: 1 through: 2000) collect: [ :each | each asArray ]) asArray equals: { { 1. self alice - 1 }. { self alice + 1. 2000 } }
]

{ #category : #tests }
TesseraReconciliationTest >> testAForksCheckpointIsNoStateOfTheHome [
	"Both voters hold home 1's checkpoint at the end of the log as one of timeline 2, and the home's configuration says timeline 1. What comes of it is either a state or a conflict that the operator is told (TesseraGroupRecovery reconcile:homes:through: handles no other error)."
	| told |
	told := [
		self reconcile: (self backupThrough: (copies last at: 2)) with: [ :node | | copy bytes |
			copy := self copyOf: 1 at: self last.
			bytes := TesseraTce encode: ((TesseraTce decode: copy last) asArray copyFrom: 1 to: 28) , { nil. 2 }.
			self voter: node after: self last committed: self last copies: { self copyOf: 1 at: self last content: bytes. self copyOf: 2 at: self last } ].
		'taken' ] on: Error do: [ :e | e return: e class name asString , ': ' , (e messageText ifNil: [ '' ]) ].
	self assert: (told = 'taken' or: [ told beginsWith: 'TesseraEvidenceConflict' ]) description: told
]

{ #category : #tests }
TesseraReconciliationTest >> reviewSubmit: aSelector with: someArguments token: someBytes unless: someBlocks [
	"What home 1 answers to alice's request."
	| root |
	root := ((homes at: 1) request: #rootReference) observation value.
	^ (((homes at: 1) request: #submit: with: (TesseraAttempt
		key: (TesseraTce encode: (TesseraRecords keyTimeline: timeline home: 1 caller: 'alice' utf8Encoded session: self alice token: someBytes))
		binding: (TesseraTce encode: (TesseraRecords bindingReceiver: root operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments preconditions: someBlocks declared: (TesseraRecords declared: #())))
		statement: session
		attempt: 1)) observation value) kind
]

{ #category : #tests }
TesseraReconciliationTest >> testEveryGenuineFindingIsAReport [
	"What home 1 really completed after the backup, found by the real reconciliation, from the logs with the binding and from the checkpoints without it: committed and rejected, with one effect and with sixteen, results and arguments that are floats, large and negative integers, nested, nil, references, bindings of almost 8 KiB, a result of 55,000 bytes and a state of 300,000, and a KEY of exactly its bound. Each is a finding that the authority and the home take (TesseraRecords isFinding:)."
	| first asked var kinds longest completed refused |
	first := self backupThrough: (copies last at: 2).
	longest := ByteArray new: 1024 - (TesseraTce encode: (TesseraRecords keyTimeline: timeline home: 1 caller: 'alice' utf8Encoded session: self alice token: (ByteArray new: 900))) size + 900.
	asked := {
		{ #ship:of:. { 1. 'widget' } }. { #ship:of:. { 999. 'widget' } }. { #reserve:of:. { 999. 'widget' } }. { #shipAndFail:. { 'widget' } }. { #enqueueMany:. { 16 } }. { #enqueueMany:. { 17 } }.
		{ #price:. { { 1.5. -0.0. 1.0e300. 1 bitShift: 200. (1 bitShift: 200) negated. nil. true. #sym. { { 'x' } } } } }. { #enqueueMany:. { 0 } }. { #countOf:. { 'nothing' } }. { #sold. #() }. { #labels. #() }. { #item:. { 'widget' } }.
		{ #itemsCollection. #() }. { #enqueueBlock. #() }. { #storeBlock. #() }. { #spawnSomething. #() }. { #grow:. { 300000 } }. { #sold. #() }. { #noSuchSelector. #() }. { #stock:count:. { String new: 7900 withAll: $p. 1 } }. { #stock:count:. { String new: 7900 withAll: $q. 1 } }. { #stock:count:. { String new: 7900 withAll: $r. 1 } }. { #stock:count:. { String new: 7900 withAll: $s. 1 } }. { #stock:count:. { String new: 7900 withAll: $t. 1 } }. { #stock:count:. { String new: 7900 withAll: $u. 1 } }. { #stock:count:. { String new: 7900 withAll: $v. 1 } }. { #labels. #() }. { #stock:count:. { 'widget'. 1 bitShift: 90 } }. { #stock:count:. { 'f'. 2.5 } } }.
	kinds := ((1 to: asked size) collect: [ :i | self reviewSubmit: (asked at: i) first with: (asked at: i) last token: ('n' , i printString) utf8Encoded unless: #() ]) asArray.
	kinds := kinds copyWith: (self reviewSubmit: #labels with: #() token: longest unless: #()).
	completed := kinds count: [ :each | #(#committed #rejected) includes: each ].
	self assert: { kinds count: [ :each | each = #committed ]. kinds count: [ :each | each = #rejected ]. kinds last } = { 19. 8. #committed } description: kinds printString.
	refused := OrderedCollection new.
	{ [ :node | self voter: node after: 0 committed: self last copies: #() ].
	[ :node | self voter: node after: self last committed: self last copies: { self copyOf: 1 at: self last. self copyOf: 2 at: self last } ] } do: [ :voters | | report |
		report := TesseraTce decode: (TesseraTce encode: ((self reconcile: first with: voters) reportOn: 1 issuedIn: 1 from: 1 through: 2000 evidence: (TesseraSha384 digestOf: #[1]) since: first)).
		self assert: (report at: 5) size = (completed + 2) description: 'found ' , (report at: 5) size printString , ', completed ' , completed printString , ' and b and c: ' , kinds printString.
		(report at: 5) do: [ :each | (TesseraRecords isFinding: each) ifFalse: [ refused add: ((TesseraTce decode: each first) at: 6) utf8Decoded ] ].
		self assert: (TesseraRecords isReport: report) | refused notEmpty ].
	self assert: refused isEmpty description: 'refused: ' , refused asArray printString , ' of ' , kinds printString
]
