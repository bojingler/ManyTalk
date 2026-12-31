"I am a simulated node's durable state (the TESSERA session's TM2 design; TESSERA §2.1's storage fault model, §2.4's quotas): what I acknowledged I keep through the node's crash, and I hand back nothing I cannot verify. I hold the node's log entries (TesseraLogEntry, each with its checksum), its current term and vote (with a checksum of their own), a byte quota and the bytes used, an epoch that counts the times I was rebuilt from peers, and the latest full checkpoint of each home of my group (§5.1, Appendix A 'Checkpoints'; TM4's slice 4b, a copy per home since TM5's slice 5a1): its content's bytes with the home, the cut and C of the content, replaced only by a later copy of the same home (putCheckpoint:home:cut:by:) and verified as it is read (checkpointManifestOf:, checkpointBytesOf:; checkpointManifest and checkpointBytes name the copy of a group's one home), so that a damaged copy is neither reported nor loaded. My log may begin after a base (TM4's slice 4b2): compactThrough:by: drops the entries through a cut that the copy of every home of my group covers (homes:, as the world or the node tells me them; coveredCut), and never further (§2.4, L1015: what the prefix did is then in the copies), so that the group's log keeps whatever one of its homes still needs; installSnapshot:cut:term:by: takes a leader's copies in place of the entries I lack. The base and its entry's term (baseTerm) answer for the dropped prefix: termAt: the base answers baseTerm, lastIndex and lastTerm count from them, and an entry at or below the base is gone (TesseraLogCompacted). Once my log is compacted, a copy that fails its checksum stops me, since nothing stands in for the prefix.

For fencing mechanism 3 (§6.4.3, 'Across a restart'; TM4's slice 4f2) I keep with every entry the term of the leader from which the voter accepted it (append:acceptedIn:by:, acceptedTermAt:; append:by: takes the entry's own term, a leader's), and the voter's durable record of eligibility (recordEligibility:by:, eligibility): { logIndex. logTerm. term. vote }, how far its log is eligible by index and term, and the term and vote that are, with a checksum of its own, and kept with it how far the voter knew my log to be committed (recordEligibility:committed:by:, commitPosition; TM9's slice 9a1), which a restoration reads. The voter writes it only after the validation it records; a truncation lowers it first to the entry before the cut, so that it never names an index whose entry changed; a compaction and a snapshot leave it, since what lies at or below the base was committed; a rebuild drops it. None recorded, nothing is eligible after a restart until the voter validates again; a record that fails its checksum stops me, as a damaged term and vote do.

One writer at a time (attach:, detach:): a second process acting as the same voter is outside the fault budget (§2.1) and I refuse it (TesseraStoreRefused). Every entry, checkpoint, term and vote and record of eligibility I hand back is verified first: one whose checksum fails stops me — I serve nothing more until rebuilt; a checkpoint only once my log is compacted — and signals TesseraLogFault, never skipping, truncating or guessing (§2.1). A record is checked once while it stays the same (verifiedEntries by index, verifiedCopies by home since slice 6i2, verifiedVote, verifiedEligibility): my records are immutable values that change only through my own methods, the fault injection among them, and a damaged record is another value, which the next read checks; a check at every read had made the checksums most of a simulated run's steps (TM5's slice 5a1), and the copies, reported at every heartbeat, most of a run's with several large homes (slice 6i2). damageEntry:payload:, damageVote, damageEligibility, damageCheckpoint (every copy), damageCheckpointOf: and withholdCheckpoints: (§7.3's checkpoint storage taken away: a copy is refused before effect) are fault injection for tests; rebuild empties me for a catch-up from the node's peers and counts the epoch, so that a rebuilt voter is told apart from a disk reverted to an earlier state (§2.1, a finding for the administrator: the specification's rebuild under the same identity cannot be told from a reversion without such a mark)."
Class {
	#name : #TesseraMemoryStore,
	#superclass : #IdentityObject,
	#instVars : [ 'node', 'writer', 'entries', 'term', 'vote', 'voteChecksum', 'quota', 'used', 'stopped', 'epoch', 'checkpoints', 'withheld', 'base', 'baseHomes', 'baseTerm', 'accepted', 'eligibility', 'eligibilityChecksum', 'committed', 'homes', 'verifiedEntries', 'verifiedVote', 'verifiedEligibility', 'verifiedCopies', 'restoring', 'onDisk' ],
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
	"The writer's process ended (a crash): what it wrote stays, save a record that was delayed (delayRecord)."
	writer = anIncarnation ifTrue: [
		writer := nil.
		self loseDelayedRecord ].
	^ anIncarnation
]

{ #category : #log }
TesseraMemoryStore >> entriesFrom: anIndex [
	"The entries from anIndex on, each verified as it is read; from at or below my base they are gone (TesseraLogCompacted). Once stopped I answer none, as a store in files does."
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	^ ((anIndex to: self lastIndex) collect: [ :i | self entryAt: i ]) asArray
]

{ #category : #log }
TesseraMemoryStore >> entryAt: anIndex [
	"The entry at anIndex, verified as it is read (§2.1), once: an entry identical to the one that verified at anIndex is not checked again (verifiedEntries; an entry is a value, so a damaged one is another); one at or below my base was dropped with the prefix (TesseraLogCompacted)."
	| entry |
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	anIndex <= base ifTrue: [ ^ TesseraLogCompacted new signal: 'entry ' , anIndex printString , ' of node ' , node printString , ' is compacted: its log begins after ' , base printString ].
	entry := entries at: anIndex - base.
	(verifiedEntries at: anIndex ifAbsent: [ nil ]) == entry ifTrue: [ ^ entry ].
	entry isIntact ifFalse: [
		stopped := true.
		^ TesseraLogFault new signal: 'entry ' , anIndex printString , ' of node ' , node printString , ' fails its checksum: the node stops' ].
	verifiedEntries at: anIndex put: entry.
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
	"Empty the log, its base, the record of eligibility and the checkpoints for a catch-up from the node's peers, under the node's identity, the epoch counted (§2.1: a voter that found a bad checksum is a lost domain until rebuilt from its peers). A rebuild restores the log and state alone: the term and vote are the node's own, and stay where their record verifies, so that the node never votes twice in a term (Raft's election safety; §2.1 L904). Where it does not verify, the node may have cast a vote it no longer knows of, and its term too is unknown: it votes no more under its membership and rejoins only as a new voter, by a change of configuration (L904; TESSERA v1.6, slice 5p), so I refuse (TesseraStoreRefused) and stay stopped, changing nothing, as TesseraFileStore does with neither copy of the record intact. The homes of my group stay: they are the group's, not my state."
	voteChecksum = (self checksumOfTerm: term vote: vote) ifFalse: [
		stopped := true.
		^ TesseraStoreRefused new signal: 'the record of the term and vote of node ' , node printString , ' does not verify: it votes no more under its membership, and rejoins only as a new voter' ].
	entries := OrderedCollection new.
	verifiedEntries := Dictionary new.
	accepted := Dictionary new.
	base := 0.
	baseHomes := nil.
	baseTerm := 0.
	checkpoints := Dictionary new.
	verifiedCopies := Dictionary new.
	eligibility := nil.
	committed := 0.
	eligibilityChecksum := nil.
	verifiedEligibility := nil.
	used := 0.
	stopped := false.
	epoch := epoch + 1.
	restoring := true.
	writer := nil.
	^ epoch
]

{ #category : #faults }
TesseraMemoryStore >> isRestoring [
	"Whether I was rebuilt and do not hold yet what my voter once acknowledged (TesseraFileStore isRestoring)."
	^ restoring
]

{ #category : #faults }
TesseraMemoryStore >> endRestoring: anIncarnation [
	"My voter holds its leader's log through where it ended after the rebuild: from now on it votes again."
	self checkWriter: anIncarnation.
	restoring := false
]

{ #category : #initialization }
TesseraMemoryStore >> setNode: aNode quota: aByteCount [
	node := aNode.
	writer := nil.
	entries := OrderedCollection new.
	verifiedEntries := Dictionary new.
	accepted := Dictionary new.
	base := 0.
	baseHomes := nil.
	baseTerm := 0.
	quota := aByteCount.
	used := 0.
	stopped := false.
	epoch := 0.
	restoring := false.
	checkpoints := Dictionary new.
	verifiedCopies := Dictionary new.
	homes := nil.
	withheld := false.
	eligibility := nil.
	committed := 0.
	eligibilityChecksum := nil.
	verifiedEligibility := nil.
	verifiedVote := nil.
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
	"{ term. vote }, verified as they are read, once: while they and their checksum are the ones that verified (verifiedVote) they are not checked again, and damageVote makes them others."
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	(verifiedVote notNil and: [ (verifiedVote at: 1) = term and: [ (verifiedVote at: 2) = vote and: [ (verifiedVote at: 3) == voteChecksum ] ] ]) ifTrue: [ ^ { term. vote } ].
	voteChecksum = (self checksumOfTerm: term vote: vote) ifFalse: [
		stopped := true.
		^ TesseraLogFault new signal: 'the term and vote of node ' , node printString , ' fail their checksum: the node stops' ].
	verifiedVote := { term. vote. voteChecksum } asReadOnlyCopy.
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
		verifiedEntries removeKey: self lastIndex ifAbsent: [ nil ].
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
	"C (edition 18, R0): the first 16 bytes of H."
	^ (TesseraSha384 digestOf: someBytes) copyFrom: 1 to: 16
]

{ #category : #checkpoints }
TesseraMemoryStore >> checkpointBytes [
	"The content of the copy of my group's one home (checkpointBytesOf:), verified as it is read; nil when I hold none, or when it fails its checksum."
	^ self soleHome ifNil: [ nil ] ifNotNil: [ :home | self checkpointBytesOf: home ]
]

{ #category : #checkpoints }
TesseraMemoryStore >> checkpointManifest [
	"{ home. cut. C } of the copy of my group's one home (checkpointManifestOf:), verified as it is read; nil when I hold none, or when it fails its checksum."
	^ self soleHome ifNil: [ nil ] ifNotNil: [ :home | self checkpointManifestOf: home ]
]

{ #category : #faults }
TesseraMemoryStore >> damageCheckpoint [
	"Have storage hand back other bytes for every copy I hold, each with its checksum as stored: each then fails verification."
	checkpoints keys asArray do: [ :home | self damageCheckpointOf: home ]
]

{ #category : #checkpoints }
TesseraMemoryStore >> putCheckpoint: someBytes home: aHome cut: anIndex by: anIncarnation [
	"Keep aHome's checkpoint content as of cut anIndex in place of that home's copy before it, and answer its manifest { home. cut. C } as read back and verified. Refused before effect while checkpoint storage is withheld (§7.3) or when the quota cannot hold it (§2.4); a copy no later than the one held of the home changes nothing."
	| held before |
	self checkWriter: anIncarnation.
	withheld ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no checkpoint storage' ].
	held := checkpoints at: aHome ifAbsent: [ nil ].
	(held notNil and: [ (held at: 2) >= anIndex ]) ifTrue: [ ^ self checkpointManifestOf: aHome ].
	before := held ifNil: [ 0 ] ifNotNil: [ :copy | copy last size ].
	used - before + someBytes size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	checkpoints at: aHome put: { aHome. anIndex. self class checksumOf: someBytes. someBytes } asReadOnlyCopy.
	used := used - before + someBytes size.
	^ self checkpointManifestOf: aHome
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
	"Drop the entries through aCut, a qualifying checkpoint's cut (§2.4, §5.1), when the copy of every home of my group covers it — each one's cut at aCut or later, verified now (coveredCut) — and never further, so that what the prefix did stays in the copies (L1015) and the group's log keeps whatever one of its homes still needs; the bytes the entries took are free again (L2562). The base's term is the cut's entry's. A cut I cannot drop through changes nothing. The record of eligibility stays: what lies at or below the base was committed. Answers my base."
	| covered cutTerm |
	self checkWriter: anIncarnation.
	(aCut > base and: [ aCut <= self lastIndex ]) ifFalse: [ ^ base ].
	covered := self coveredCut.
	(covered notNil and: [ covered >= aCut ]) ifFalse: [ ^ base ].
	cutTerm := (self entryAt: aCut) term.
	baseHomes := self checkpointHomes.
	[ base < aCut ] whileTrue: [
		used := used - entries removeFirst payload size.
		base := base + 1.
		accepted removeKey: base ifAbsent: [ nil ].
		verifiedEntries removeKey: base ifAbsent: [ nil ] ].
	baseTerm := cutTerm.
	^ base
]

{ #category : #checkpoints }
TesseraMemoryStore >> installSnapshot: someBytes home: aHome cut: aCut term: aTerm sum: aSum by: anIncarnation [
	"A leader's checkpoint of aHome as of cut aCut in place of the entries I lack (installSnapshot:cut:term:by: with that one copy): answers the copy's manifest { home. cut. C }."
	^ (self installSnapshot: { { aHome. aCut. aSum. someBytes } } cut: aCut term: aTerm by: anIncarnation) first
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
	"recordEligibility:committed:by:, the commit position as I hold it."
	^ self recordEligibility: aRecord committed: committed by: anIncarnation
]

{ #category : #eligibility }
TesseraMemoryStore >> commitPosition [
	"How far my log is known to be committed, as far as my voter recorded it (recordEligibility:committed:by:), and at least through my base, since a checkpoint covers committed entries alone. One voter's durable commit position shows that the entries it covers were committed (§6.4.4, 'Shown committed, by state made from it'). Verified as the record of eligibility is, with which it is kept."
	self eligibility.
	^ committed max: base
]

{ #category : #eligibility }
TesseraMemoryStore >> recordEligibility: aRecord committed: anIndex by: anIncarnation [
	"Durably record aRecord { logIndex. logTerm. term. vote }: the voter's log is eligible through logIndex, whose entry has logTerm, and the term and vote are those eligible (§6.4.3 'Across a restart'); and that my log is committed through anIndex, as the voter knows it then (commitPosition; TM9's slice 9a1). The voter calls it only after the validation it records has succeeded ('The record follows the validation'). Refused for an index past my log, a log term that is not its entry's, or a commit position past my log."
	self checkWriter: anIncarnation.
	anIndex <= self lastIndex ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' holds no committed entry ' , anIndex printString ].
	((aRecord at: 1) between: base and: self lastIndex) ifFalse: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' holds no entry ' , (aRecord at: 1) printString ].
	(self termAt: (aRecord at: 1)) = (aRecord at: 2) ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , (aRecord at: 1) printString , ' of node ' , node printString , ' is not of term ' , (aRecord at: 2) printString ].
	committed := committed max: anIndex.
	^ self writeEligibility: aRecord
]

{ #category : #eligibility }
TesseraMemoryStore >> eligibility [
	"The record of eligibility { logIndex. logTerm. term. vote }, verified as it is read, once (verifiedEligibility: the read-only record and the checksum that verified; damageEligibility makes another), or nil when none was recorded; one that fails its checksum stops me."
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	eligibility isNil ifTrue: [ ^ nil ].
	(verifiedEligibility notNil and: [ verifiedEligibility first == eligibility and: [ verifiedEligibility last == eligibilityChecksum ] ]) ifTrue: [ ^ eligibility ].
	eligibilityChecksum = (self checksumOfEligibility: eligibility) ifFalse: [
		stopped := true.
		^ TesseraLogFault new signal: 'the record of eligibility of node ' , node printString , ' fails its checksum: the node stops' ].
	verifiedEligibility := { eligibility. eligibilityChecksum } asReadOnlyCopy.
	^ eligibility
]

{ #category : #faults }
TesseraMemoryStore >> delayRecord [
	"From now on my record of eligibility and the commit position kept with it do not reach the disk, though my voter goes on as if they had (§7.6 L2714, L2715): a crash loses them (loseDelayedRecord), and writeDelayedRecord lets them arrive."
	onDisk := { eligibility. eligibilityChecksum. committed }
]

{ #category : #faults }
TesseraMemoryStore >> writeDelayedRecord [
	onDisk := nil
]

{ #category : #faults }
TesseraMemoryStore >> loseDelayedRecord [
	"What a crash leaves of a record that was delayed."
	onDisk isNil ifTrue: [ ^ self ].
	eligibility := onDisk first.
	eligibilityChecksum := onDisk at: 2.
	committed := onDisk last.
	onDisk := nil
]

{ #category : #faults }
TesseraMemoryStore >> writeLaterVote [
	"A term seven above mine and a vote for node 3 in it, as a fenced voter may write them that keeps running and checks its lease only afterwards (§7.6 L2738). No validation covers them, so my record of eligibility says nothing of them."
	^ self writeTerm: term + 7 vote: 3
]

{ #category : #faults }
TesseraMemoryStore >> recordUnvalidated [
	"What a broken voter does that writes its record of eligibility with the write, before it validates (§7.6 L2716): it covers my whole log."
	^ self writeEligibility: { self lastIndex. self lastTerm. self termAndVote first. self termAndVote last }
]

{ #category : #eligibility }
TesseraMemoryStore >> writeEligibility: aRecord [
	eligibility := aRecord asArray asReadOnlyCopy.
	eligibilityChecksum := self checksumOfEligibility: eligibility.
	^ eligibility
]

{ #category : #eligibility }
TesseraMemoryStore >> checksumOfEligibility: aRecord [
	"C of the record of eligibility and of the commit position kept with it, a vote that is a Symbol (#abstain) by its UTF-8 bytes, since the canonical encoding has no Symbol."
	| voted |
	voted := aRecord at: 4.
	^ TesseraLogEntry checksumOf: { 'eligible' utf8Encoded. node. aRecord at: 1. aRecord at: 2. aRecord at: 3. (voted isSymbol ifTrue: [ voted asString utf8Encoded ] ifFalse: [ voted ]). committed }
]

{ #category : #faults }
TesseraMemoryStore >> damageEligibility [
	"Have storage hand back another record of eligibility than was written, its checksum as stored: it then fails verification."
	eligibility isNil ifTrue: [ ^ self ].
	eligibility := { (eligibility at: 1) + 1. eligibility at: 2. eligibility at: 3. eligibility at: 4 } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> checkpointBytesOf: aHome [
	"The content of aHome's copy, verified as it is read; nil when I hold none, or when it fails its checksum."
	(self checkpointManifestOf: aHome) ifNil: [ ^ nil ].
	^ (checkpoints at: aHome) last
]

{ #category : #checkpoints }
TesseraMemoryStore >> checkpointHomes [
	"The homes whose copies I hold, in ascending order (verified or not)."
	^ (checkpoints keys asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> checkpointManifestOf: aHome [
	"{ home. cut. C } of aHome's copy, verified as it is read, once: a copy identical to the one that verified is not checked again (verifiedCopies; a copy is a read-only value, so a damaged one is another); nil when I hold none, or when it fails its checksum. A copy that fails while my log begins after a base stops me (TesseraLogFault): the prefix is gone, and nothing stands in for it (L1015)."
	| copy |
	copy := checkpoints at: aHome ifAbsent: [ ^ nil ].
	(verifiedCopies at: aHome ifAbsent: [ nil ]) == copy ifFalse: [
		(self class checksumOf: copy last) = (copy at: 3) ifFalse: [
			base > 0 ifTrue: [
				stopped := true.
				^ TesseraLogFault new signal: 'the checkpoint of node ' , node printString , ' for home ' , aHome printString , ' fails its checksum where its log begins after ' , base printString , ': the node stops' ].
			^ nil ].
		verifiedCopies at: aHome put: copy ].
	^ { copy first. copy at: 2. copy at: 3 } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> coveredCut [
	"The cut through which every home of my group has a verified copy — the least of their copies' cuts —, or nil when one of them has none (or I know no home): no compaction may pass it (L1015)."
	| known |
	known := self homes.
	known isEmpty ifTrue: [ ^ nil ].
	^ known inject: nil into: [ :least :home | | manifest |
		manifest := self checkpointManifestOf: home.
		manifest isNil ifTrue: [ ^ nil ].
		least isNil ifTrue: [ manifest at: 2 ] ifFalse: [ least min: (manifest at: 2) ] ]
]

{ #category : #faults }
TesseraMemoryStore >> damageCheckpointOf: aHome [
	"Have storage hand back other bytes for aHome's copy, its checksum as stored: it then fails verification."
	| copy |
	copy := checkpoints at: aHome ifAbsent: [ ^ self ].
	checkpoints at: aHome put: { copy first. copy at: 2. copy at: 3. #[0] } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> homes [
	"The homes of my group as far as I know, in ascending order: those that I was told (homes:), those whose copies I hold, and those of which my log has an entry. My log may tell me of a home before the node does: where a home is added and the nodes are started again one after the other, the last one runs without it for a while. What it let go of that home's would be missed later, when it is told, so that no compaction passes a home that is here and has no copy."
	| found |
	found := self homesOfEntriesThrough: self lastIndex.
	found addAll: checkpoints keys.
	homes ifNotNil: [ found addAll: homes ].
	^ (found asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> homesOfEntriesThrough: anIndex [
	"The homes with an entry in my log at or below anIndex, a Set."
	| found |
	found := Set new.
	1 to: (anIndex - base min: entries size) do: [ :i | found add: (entries at: i) home ].
	^ found
]

{ #category : #checkpoints }
TesseraMemoryStore >> homes: aCollection [
	"The homes of my group (TM5's slice 5a1), told by the world or the node, again when one is created: a compaction keeps whatever one of them still needs, and a home without a verified copy holds my base where it is."
	homes := (aCollection asArray sorted: [ :a :b | a <= b ]) asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> installSnapshot: someCopies cut: aCut term: aTerm by: anIncarnation [
	"Take a leader's checkpoints in place of the entries I lack (Raft's InstallSnapshot; TM4's slice 4b2, a copy per home since TM5's slice 5a1): someCopies, each { home. cut. C. content } with its cut at aCut or later and its content checked against its C before anything changes, kept as that home's copy; my log made to begin after aCut, whose entry has term aTerm — the entries after it kept when mine holds the cut's entry in aTerm, every entry dropped otherwise; and a copy of mine that covers aCut, of a home the leader sent none of, stays. Refused before effect while checkpoint storage is withheld (§7.3), for content that fails its C, for a copy before aCut, for a cut at or below my base, past the quota (§2.4), and where I hold a copy of a home that covers less than aCut and the leader sent none of it, as TesseraFileStore says. The record of eligibility is set to the cut where every entry is dropped and it named one there or after it. Answers the manifests { home. cut. C } of the copies taken, in their order."
	| keep kept copies size |
	self checkWriter: anIncarnation.
	withheld ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' has no checkpoint storage' ].
	someCopies do: [ :copy |
		(self class checksumOf: copy last) = (copy at: 3) ifFalse: [ ^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' fails its checksum' ].
		(copy at: 2) < aCut ifTrue: [ ^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' holds a copy before its cut' ] ].
	aCut <= base ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' holds its log through ' , base printString , ' already' ].
	keep := aCut <= self lastIndex and: [ (self entryAt: aCut) term = aTerm ].
	kept := keep
		ifTrue: [ (self entriesFrom: aCut + 1) inject: 0 into: [ :sum :each | sum + each payload size ] ]
		ifFalse: [ 0 ].
	copies := Dictionary new.
	checkpoints keysAndValuesDo: [ :home :copy |
		(copy at: 2) >= aCut
			ifTrue: [ copies at: home put: copy ]
			ifFalse: [ (someCopies anySatisfy: [ :sent | sent first = home ]) ifFalse: [
				^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' lacks home ' , home printString , ', of which it holds a checkpoint' ] ] ].
	someCopies do: [ :copy | copies at: copy first put: { copy first. copy at: 2. copy at: 3. copy last } asReadOnlyCopy ].
	((self homesOfEntriesThrough: (keep ifTrue: [ aCut ] ifFalse: [ aCut min: committed ])) reject: [ :home | copies includesKey: home ]) do: [ :home |
		^ TesseraStoreRefused new signal: 'a snapshot for node ' , node printString , ' lacks home ' , home printString , ', of which it holds committed entries' ].
	size := copies values inject: 0 into: [ :sum :copy | sum + copy last size ].
	kept + size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	(keep not and: [ eligibility notNil and: [ (self eligibility at: 1) >= aCut or: [ committed > aCut ] ] ]) ifTrue: [
		committed := aCut.
		self writeEligibility: { aCut. aTerm. eligibility at: 3. eligibility at: 4 } ].
	keep
		ifTrue: [ [ base < aCut ] whileTrue: [
				entries removeFirst.
				base := base + 1.
				accepted removeKey: base ifAbsent: [ nil ].
				verifiedEntries removeKey: base ifAbsent: [ nil ] ] ]
		ifFalse: [
			entries := OrderedCollection new.
			verifiedEntries := Dictionary new.
			accepted := Dictionary new.
			base := aCut ].
	baseTerm := aTerm.
	checkpoints := copies.
	baseHomes := self checkpointHomes.
	used := kept + size.
	^ (someCopies collect: [ :copy | self checkpointManifestOf: copy first ]) asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> snapshotCopies [
	"{ home. cut. C. content } of every copy I hold that verifies, in ascending order of home: what InstallSnapshot carries."
	^ ((self checkpointHomes select: [ :home | (self checkpointManifestOf: home) notNil ]) collect: [ :home | checkpoints at: home ]) asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> snapshotCut [
	"Where a snapshot of my copies can make a follower's log begin (TesseraRaftNode sendSnapshot:): the least, over the homes of my group, of the cut of the home's verified copy, or of my base for a home of which I hold none — a home created after my base has all its entries after it. Never below my base: what lies at or below it is in the copies."
	^ self homes inject: nil into: [ :least :home | | cut |
		cut := (self checkpointManifestOf: home) ifNil: [ base ] ifNotNil: [ :manifest | manifest at: 2 ].
		least isNil ifTrue: [ cut ] ifFalse: [ least min: cut ] ]
]

{ #category : #checkpoints }
TesseraMemoryStore >> soleHome [
	"My group's one home, or nil when I know none; a store whose group has several homes is asked by home."
	| known |
	known := self homes.
	known isEmpty ifTrue: [ ^ nil ].
	known size = 1 ifFalse: [ ^ self error: 'node ' , node printString , ' holds the copies of several homes: the home must be named' ].
	^ known first
]

{ #category : #checkpoints }
TesseraMemoryStore >> checkpointManifests [
	"{ home. cut. C } of every copy I hold that verifies, in ascending order of home (checkpointManifestOf: each): what an answer to an append carries (TesseraRaftNode heldCopies), so asked at every heartbeat: none at once when I hold none, and no sorting for one."
	| found |
	checkpoints isEmpty ifTrue: [ ^ #() ].
	found := OrderedCollection new.
	(checkpoints size = 1 ifTrue: [ checkpoints keys asArray ] ifFalse: [ self checkpointHomes ]) do: [ :home |
		(self checkpointManifestOf: home) ifNotNil: [ :manifest | found add: manifest ] ].
	^ found asArray asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> compactThrough: aCut home: aHome by: anIncarnation [
	"Drop the entries through aCut, the cut of aHome's qualifying checkpoint (its inclusion record's, §1.5, §5.1), when my verified copy of aHome covers it, and only as far as the copy of every home of my group covers (coveredCut): through the least of aCut and the other homes' cuts, nothing while one home has no copy, so that the group's log keeps whatever one of its homes still needs (L1015; TM5's slice 5a2). Each home's inclusion record thus compacts what all have covered, whichever home checkpointed last; with one home this is compactThrough:by:. Answers my base."
	| own covered |
	self checkWriter: anIncarnation.
	own := self checkpointManifestOf: aHome.
	(own notNil and: [ (own at: 2) >= aCut ]) ifFalse: [ ^ base ].
	covered := self coveredCut.
	covered isNil ifTrue: [ ^ base ].
	^ self compactThrough: (aCut min: covered) by: anIncarnation
]

{ #category : #checkpoints }
TesseraMemoryStore >> copySizes [
	"{ home. cut. size } of every copy I hold, whether or not it verifies: what the copies take of my quota (TesseraStorageAccount, TM6's slice 6i2), asked at every proposal, so without reading a copy."
	^ (checkpoints values collect: [ :each | { each first. each at: 2. each last size } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraMemoryStore >> startOf: aHome [
	"The index after which every entry of aHome lies in my log although I hold no copy of the home: my base, where the home is none of those whose copies stand in for what the log no longer holds (baseHomes) and so was created later. nil where I hold a copy, and where one is missing: a home whose state is lost must not begin empty."
	(checkpoints includesKey: aHome) ifTrue: [ ^ nil ].
	base = 0 ifTrue: [ ^ 0 ].
	^ (baseHomes notNil and: [ (baseHomes includes: aHome) not ]) ifTrue: [ base ] ifFalse: [ nil ]
]
