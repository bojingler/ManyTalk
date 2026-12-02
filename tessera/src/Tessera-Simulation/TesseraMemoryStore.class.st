"I am a simulated node's durable state (the TESSERA session's TM2 design; TESSERA §2.1's storage fault model, §2.4's quotas): what I acknowledged I keep through the node's crash, and I hand back nothing I cannot verify. I hold the node's log entries (TesseraLogEntry, each with its checksum), its current term and vote (with a checksum of their own), a byte quota and the bytes used, an epoch that counts the times I was rebuilt from peers, and the home's latest full checkpoint (§5.1, Appendix A 'Checkpoints'; TM4's slice 4b): its content's bytes with the home, the cut and C of the content, replaced only by a later copy (putCheckpoint:home:cut:by:) and verified whenever it is read (checkpointManifest, checkpointBytes), so that a damaged copy is neither reported nor loaded. My log may begin after a base (TM4's slice 4b2): compactThrough:by: drops the entries through a cut that the copy I hold covers, and never further (§2.4, L1020: what the prefix did is then in the copy), and installSnapshot:home:cut:term:sum:by: takes a leader's checkpoint in place of the entries I lack. The base and its entry's term (baseTerm) answer for the dropped prefix: termAt: the base answers baseTerm, lastIndex and lastTerm count from them, and an entry at or below the base is gone (TesseraLogCompacted). Once my log is compacted, a copy that fails its checksum stops me, since nothing stands in for the prefix.

For fencing mechanism 3 (§6.4.3, 'Across a restart'; TM4's slice 4f2) I keep with every entry the term of the leader from which the voter accepted it (append:acceptedIn:by:, acceptedTermAt:; append:by: takes the entry's own term, a leader's), and the voter's durable record of eligibility (recordEligibility:by:, eligibility): { logIndex. logTerm. term. vote }, how far its log is eligible by index and term, and the term and vote that are, with a checksum of its own. The voter writes it only after the validation it records; a truncation lowers it first to the entry before the cut, so that it never names an index whose entry changed; a compaction and a snapshot leave it, since what lies at or below the base was committed; a rebuild drops it. None recorded, nothing is eligible after a restart until the voter validates again; a record that fails its checksum stops me, as a damaged term and vote do.

One writer at a time (attach:, detach:): a second process acting as the same voter is outside the fault budget (§2.1) and I refuse it (TesseraStoreRefused). Every entry I hand back is verified first: one whose checksum fails stops me — I serve nothing more until rebuilt — and signals TesseraLogFault, never skipping, truncating or guessing (§2.1). damageEntry:payload:, damageVote, damageEligibility, damageCheckpoint and withholdCheckpoints: (§7.3's checkpoint storage taken away: a copy is refused before effect) are fault injection for tests; rebuild empties me for a catch-up from the node's peers and counts the epoch, so that a rebuilt voter is told apart from a disk reverted to an earlier state (§2.1, a finding for the administrator: the specification's rebuild under the same identity cannot be told from a reversion without such a mark)."
Class {
	#name : #TesseraMemoryStore,
	#superclass : #IdentityObject,
	#instVars : [ 'node', 'writer', 'entries', 'term', 'vote', 'voteChecksum', 'quota', 'used', 'stopped', 'epoch', 'checkpoint', 'withheld', 'base', 'baseTerm', 'accepted', 'eligibility', 'eligibilityChecksum' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraMemoryStore class >> node: aNode quota: aByteCount [
	^ self new setNode: aNode quota: aByteCount
]

{ #category : #log }
TesseraMemoryStore >> append: anEntry by: anIncarnation [
	"Acknowledge anEntry, the next one, durably, accepted in its own term (a leader's entry, or a journal's); refused past the quota before effect (§2.4)."
	^ self append: anEntry acceptedIn: anEntry term by: anIncarnation
]

{ #category : #writers }
TesseraMemoryStore >> attach: anIncarnation [
	"anIncarnation becomes the one writer; another while one is attached is refused (§2.1: two processes acting as one voter are outside the fault budget)."
	(writer notNil and: [ writer ~= anIncarnation ]) ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has a writer attached already' ].
	writer := anIncarnation.
	^ anIncarnation
]

{ #category : #writers }
TesseraMemoryStore >> checkWriter: anIncarnation [
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	writer = anIncarnation ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' is written by its attached writer alone' ]
]

{ #category : #faults }
TesseraMemoryStore >> damageEntry: anIndex payload: someBytes [
	"Fault injection: storage hands back other bytes for an acknowledged entry, with its old checksum."
	| entry |
	entry := entries at: anIndex - base.
	entries at: anIndex - base put: (TesseraLogEntry group: entry group term: entry term index: entry index home: entry home typeCode: (TesseraLogEntry typeCode: entry type) payload: someBytes checksum: entry checksum).
	^ anIndex
]

{ #category : #faults }
TesseraMemoryStore >> damageVote [
	"Fault injection: storage hands back another vote with the old checksum."
	vote := #damaged.
	^ vote
]

{ #category : #writers }
TesseraMemoryStore >> detach: anIncarnation [
	"The writer's process ended (a crash): what it wrote stays."
	writer = anIncarnation ifTrue: [ writer := nil ].
	^ anIncarnation
]

{ #category : #log }
TesseraMemoryStore >> entriesFrom: anIndex [
	"The entries from anIndex on, each verified as it is read; from at or below my base they are gone (TesseraLogCompacted)."
	^ ((anIndex to: self lastIndex) collect: [ :i | self entryAt: i ]) asArray
]

{ #category : #log }
TesseraMemoryStore >> entryAt: anIndex [
	"The entry at anIndex, verified as it is read (§2.1); one at or below my base was dropped with the prefix (TesseraLogCompacted)."
	| entry |
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	anIndex <= base ifTrue: [ ^ TesseraLogCompacted new signal: 'entry ' , anIndex printString , ' of node ' , node printString , ' is compacted: its log begins after ' , base printString ].
	entry := entries at: anIndex - base.
	entry isIntact ifFalse: [
		stopped := true.
		^ TesseraLogFault new signal: 'entry ' , anIndex printString , ' of node ' , node printString , ' fails its checksum: the node stops' ].
	^ entry
]

{ #category : #accessing }
TesseraMemoryStore >> epoch [
	^ epoch
]

{ #category : #accessing }
TesseraMemoryStore >> isStopped [
	^ stopped
]

{ #category : #log }
TesseraMemoryStore >> lastIndex [
	"The index of my last entry, my base when none follows it."
	^ base + entries size
]

{ #category : #log }
TesseraMemoryStore >> lastTerm [
	"The term of the last entry; when none follows my base, the base's (0 for an empty log)."
	^ entries isEmpty ifTrue: [ baseTerm ] ifFalse: [ (self entryAt: self lastIndex) term ]
]

{ #category : #accessing }
TesseraMemoryStore >> node [
	^ node
]

{ #category : #faults }
TesseraMemoryStore >> rebuild [
	"Empty the log, its base, the record of eligibility and the checkpoint for a catch-up from the node's peers, under the node's identity, the epoch counted (§2.1: a voter that found a bad checksum is a lost domain until rebuilt from its peers). The term and vote stay when they verify, so that the node never votes twice in a term (Raft's election safety); a vote that fails its checksum becomes #abstain at its term, and the node votes again only in a later term."
	| intact |
	intact := voteChecksum = (self checksumOfTerm: term vote: vote).
	entries := OrderedCollection new.
	accepted := Dictionary new.
	base := 0.
	baseTerm := 0.
	checkpoint := nil.
	eligibility := nil.
	eligibilityChecksum := nil.
	used := 0.
	stopped := false.
	epoch := epoch + 1.
	writer := nil.
	intact ifFalse: [ self writeTerm: term vote: #abstain ].
	^ epoch
]

{ #category : #initialization }
TesseraMemoryStore >> setNode: aNode quota: aByteCount [
	node := aNode.
	writer := nil.
	entries := OrderedCollection new.
	accepted := Dictionary new.
	base := 0.
	baseTerm := 0.
	quota := aByteCount.
	used := 0.
	stopped := false.
	epoch := 0.
	checkpoint := nil.
	withheld := false.
	eligibility := nil.
	eligibilityChecksum := nil.
	self writeTerm: 0 vote: nil
]

{ #category : #'term and vote' }
TesseraMemoryStore >> setTerm: aTerm vote: aNodeOrNil by: anIncarnation [
	"Durably record the current term and the vote cast in it, before the node answers anything that depends on them (Raft)."
	self checkWriter: anIncarnation.
	^ self writeTerm: aTerm vote: aNodeOrNil
]

{ #category : #'term and vote' }
TesseraMemoryStore >> termAndVote [
	"{ term. vote }, verified as they are read."
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	voteChecksum = (self checksumOfTerm: term vote: vote) ifFalse: [
		stopped := true.
		^ TesseraLogFault new signal: 'the term and vote of node ' , node printString , ' fail their checksum: the node stops' ].
	^ { term. vote }
]

{ #category : #log }
TesseraMemoryStore >> truncateFrom: anIndex by: anIncarnation [
	"Drop the entries from anIndex on (Raft: a follower's suffix that conflicts with its leader's log); never at or below my base, which a checkpoint of committed entries covers. A record of eligibility that reaches anIndex is lowered first, to the entry before it (§6.4.3: it never names an index whose entry changed)."
	self checkWriter: anIncarnation.
	anIndex <= base ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' keeps its entries through its base ' , base printString ].
	(eligibility notNil and: [ (self eligibility at: 1) >= anIndex ]) ifTrue: [
		self writeEligibility: { anIndex - 1. self termAt: anIndex - 1. eligibility at: 3. eligibility at: 4 } ].
	[ self lastIndex >= anIndex ] whileTrue: [
		accepted removeKey: self lastIndex ifAbsent: [ nil ].
		used := used - entries removeLast payload size ].
	^ self lastIndex
]

{ #category : #accessing }
TesseraMemoryStore >> used [
	^ used
]

{ #category : #'term and vote' }
TesseraMemoryStore >> writeTerm: aTerm vote: aNodeOrNil [
	term := aTerm.
	vote := aNodeOrNil.
	voteChecksum := self checksumOfTerm: aTerm vote: aNodeOrNil.
	^ aTerm
]

{ #category : #'term and vote' }
TesseraMemoryStore >> checksumOfTerm: aTerm vote: aVote [
	"C of the term and vote record, a vote that is a Symbol (#abstain, a damage) by its UTF-8 bytes, since the canonical encoding has no Symbol."
	^ TesseraLogEntry checksumOf: { 'vote' utf8Encoded. node. aTerm. (aVote isSymbol ifTrue: [ aVote asString utf8Encoded ] ifFalse: [ aVote ]) }
]

{ #category : #checkpoints }
TesseraMemoryStore class >> checksumOf: someBytes [
	"C (edition 16, R0): the first 16 bytes of H."
	^ (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16
]

{ #category : #checkpoints }
TesseraMemoryStore >> checkpointBytes [
	"The content of the copy I hold, verified as it is read; nil when I hold none, or when it fails its checksum."
	self checkpointManifest ifNil: [ ^ nil ].
	^ checkpoint last
]

{ #category : #checkpoints }
TesseraMemoryStore >> checkpointManifest [
	"{ home. cut. C } of the copy I hold, verified as it is read; nil when I hold none, or when it fails its checksum. A copy that fails while my log begins after a base stops me (TesseraLogFault): the prefix is gone, and nothing stands in for it (L1020)."
	checkpoint ifNil: [ ^ nil ].
	(self class checksumOf: checkpoint last) = (checkpoint at: 3) ifFalse: [
		base > 0 ifTrue: [
			stopped := true.
			^ TesseraLogFault new signal: 'the checkpoint of node ' , node printString , ' fails its checksum where its log begins after ' , base printString , ': the node stops' ].
		^ nil ].
	^ { checkpoint first. checkpoint at: 2. checkpoint at: 3 } asReadOnlyCopy
]

{ #category : #faults }
TesseraMemoryStore >> damageCheckpoint [
	"Have storage hand back other bytes for the copy I hold, its checksum as stored: it then fails verification."
	checkpoint ifNil: [ ^ self ].
	checkpoint := { checkpoint first. checkpoint at: 2. checkpoint at: 3. #[0] } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> putCheckpoint: someBytes home: aHome cut: anIndex by: anIncarnation [
	"Keep aHome's checkpoint content as of cut anIndex in place of the copy before it, and answer its manifest { home. cut. C } as read back and verified. Refused before effect while checkpoint storage is withheld (§7.3) or when the quota cannot hold it (§2.4); a copy no later than the one held changes nothing."
	| before |
	self checkWriter: anIncarnation.
	withheld ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no checkpoint storage' ].
	(checkpoint notNil and: [ (checkpoint at: 2) >= anIndex ]) ifTrue: [ ^ self checkpointManifest ].
	before := checkpoint ifNil: [ 0 ] ifNotNil: [ :held | held last size ].
	used - before + someBytes size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	checkpoint := { aHome. anIndex. self class checksumOf: someBytes. someBytes } asReadOnlyCopy.
	used := used - before + someBytes size.
	^ self checkpointManifest
]

{ #category : #faults }
TesseraMemoryStore >> withholdCheckpoints: aBoolean [
	"Take checkpoint storage away (aBoolean true), or give it back: §7.3's 'Checkpoints withheld'."
	withheld := aBoolean
]

{ #category : #log }
TesseraMemoryStore >> base [
	"The index my log begins after: the entries through it were dropped with a compacted prefix (0 when none was)."
	^ base
]

{ #category : #log }
TesseraMemoryStore >> termAt: anIndex [
	"The term of the entry at anIndex: at my base the base's term (0 at index 0 of an uncompacted log), after it the entry's own, verified; below it the entry is gone (TesseraLogCompacted)."
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	anIndex = base ifTrue: [ ^ baseTerm ].
	^ (self entryAt: anIndex) term
]

{ #category : #checkpoints }
TesseraMemoryStore >> compactThrough: aCut by: anIncarnation [
	"Drop the entries through aCut, a qualifying checkpoint's cut (§2.4, §5.1), when the copy I hold covers it — its cut at aCut or later, verified now — and never further, so that what the prefix did stays in a copy (L1020); the bytes the entries took are free again (L2540). The base's term is the cut's entry's. A cut I cannot drop through changes nothing. The record of eligibility stays: what lies at or below the base was committed. Answers my base."
	| manifest cutTerm |
	self checkWriter: anIncarnation.
	(aCut > base and: [ aCut <= self lastIndex ]) ifFalse: [ ^ base ].
	manifest := self checkpointManifest.
	(manifest notNil and: [ (manifest at: 2) >= aCut ]) ifFalse: [ ^ base ].
	cutTerm := (self entryAt: aCut) term.
	[ base < aCut ] whileTrue: [
		used := used - entries removeFirst payload size.
		base := base + 1.
		accepted removeKey: base ifAbsent: [ nil ] ].
	baseTerm := cutTerm.
	^ base
]

{ #category : #checkpoints }
TesseraMemoryStore >> installSnapshot: someBytes home: aHome cut: aCut term: aTerm sum: aSum by: anIncarnation [
	"Take a leader's checkpoint of aHome as of cut aCut, whose entry has term aTerm, in place of the entries I lack (Raft's InstallSnapshot; TM4's slice 4b2): its content checked against aSum (C) before anything changes, kept as my copy, and my log made to begin after aCut — the entries after it kept when mine holds the cut's entry in aTerm, every entry dropped otherwise. Refused before effect while checkpoint storage is withheld (§7.3), for content that fails aSum, for a cut at or below my base, and past the quota (§2.4). The record of eligibility is lowered to the cut where every entry is dropped and it named one after it. Answers the copy's manifest { home. cut. C }."
	| keep kept |
	self checkWriter: anIncarnation.
	withheld ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no checkpoint storage' ].
	(self class checksumOf: someBytes) = aSum ifFalse: [ ^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' fails its checksum' ].
	aCut <= base ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' holds its log through ' , base printString , ' already' ].
	keep := aCut <= self lastIndex and: [ (self entryAt: aCut) term = aTerm ].
	kept := keep
		ifTrue: [ (self entriesFrom: aCut + 1) inject: 0 into: [ :sum :each | sum + each payload size ] ]
		ifFalse: [ 0 ].
	kept + someBytes size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	(keep not and: [ eligibility notNil and: [ (self eligibility at: 1) > aCut ] ]) ifTrue: [
		self writeEligibility: { aCut. aTerm. eligibility at: 3. eligibility at: 4 } ].
	keep
		ifTrue: [ [ base < aCut ] whileTrue: [
				entries removeFirst.
				base := base + 1.
				accepted removeKey: base ifAbsent: [ nil ] ] ]
		ifFalse: [
			entries := OrderedCollection new.
			accepted := Dictionary new.
			base := aCut ].
	baseTerm := aTerm.
	checkpoint := { aHome. aCut. aSum. someBytes } asReadOnlyCopy.
	used := kept + someBytes size.
	^ self checkpointManifest
]

{ #category : #accessing }
TesseraMemoryStore >> quota [
	"The bytes I may hold, entries and checkpoint copy together (§2.4; Appendix A's Q, scaled): past it a write is refused before effect."
	^ quota
]

{ #category : #log }
TesseraMemoryStore >> append: anEntry acceptedIn: aTerm by: anIncarnation [
	"Acknowledge anEntry, the next one, durably, with aTerm, the term of the leader from which the voter accepted it (§6.4.3 'Across a restart': recorded with the entry whether or not the voter keeps a record of eligibility); refused past the quota before effect (§2.4)."
	self checkWriter: anIncarnation.
	anEntry index = (self lastIndex + 1) ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , anEntry index printString , ' is not the next one' ].
	aTerm < anEntry term ifTrue: [ ^ TesseraStoreRefused new signal: 'entry ' , anEntry index printString , ' of term ' , anEntry term printString , ' cannot be accepted in the earlier term ' , aTerm printString ].
	used + anEntry payload size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	entries add: anEntry.
	accepted at: anEntry index put: aTerm.
	used := used + anEntry payload size.
	^ anEntry index
]

{ #category : #log }
TesseraMemoryStore >> acceptedTermAt: anIndex [
	"The term of the leader from which the voter accepted the entry at anIndex (§6.4.3); an entry at or below my base is gone (TesseraLogCompacted)."
	self entryAt: anIndex.
	^ accepted at: anIndex
]

{ #category : #eligibility }
TesseraMemoryStore >> recordEligibility: aRecord by: anIncarnation [
	"Durably record aRecord { logIndex. logTerm. term. vote }: the voter's log is eligible through logIndex, whose entry has logTerm, and the term and vote are those eligible (§6.4.3 'Across a restart'). The voter calls it only after the validation it records has succeeded ('The record follows the validation'). Refused for an index past my log or a log term that is not its entry's."
	self checkWriter: anIncarnation.
	((aRecord at: 1) between: base and: self lastIndex) ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' holds no entry ' , (aRecord at: 1) printString ].
	(self termAt: (aRecord at: 1)) = (aRecord at: 2) ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , (aRecord at: 1) printString , ' of node ' , node printString , ' is not of term ' , (aRecord at: 2) printString ].
	^ self writeEligibility: aRecord
]

{ #category : #eligibility }
TesseraMemoryStore >> eligibility [
	"The record of eligibility { logIndex. logTerm. term. vote }, verified as it is read, or nil when none was recorded; one that fails its checksum stops me."
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	eligibility isNil ifTrue: [ ^ nil ].
	eligibilityChecksum = (self checksumOfEligibility: eligibility) ifFalse: [
		stopped := true.
		^ TesseraLogFault new signal: 'the record of eligibility of node ' , node printString , ' fails its checksum: the node stops' ].
	^ eligibility
]

{ #category : #eligibility }
TesseraMemoryStore >> writeEligibility: aRecord [
	eligibility := aRecord asArray asReadOnlyCopy.
	eligibilityChecksum := self checksumOfEligibility: eligibility.
	^ eligibility
]

{ #category : #eligibility }
TesseraMemoryStore >> checksumOfEligibility: aRecord [
	"C of the record of eligibility, a vote that is a Symbol (#abstain) by its UTF-8 bytes, since the canonical encoding has no Symbol."
	| voted |
	voted := aRecord at: 4.
	^ TesseraLogEntry checksumOf: { 'eligible' utf8Encoded. node. aRecord at: 1. aRecord at: 2. aRecord at: 3. (voted isSymbol ifTrue: [ voted asString utf8Encoded ] ifFalse: [ voted ]) }
]

{ #category : #faults }
TesseraMemoryStore >> damageEligibility [
	"Have storage hand back another record of eligibility than was written, its checksum as stored: it then fails verification."
	eligibility isNil ifTrue: [ ^ self ].
	eligibility := { (eligibility at: 1) + 1. eligibility at: 2. eligibility at: 3. eligibility at: 4 } asReadOnlyCopy
]
