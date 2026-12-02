"I am a simulated node's durable state (the TESSERA session's TM2 design; TESSERA §2.1's storage fault model, §2.4's quotas): what I acknowledged I keep through the node's crash, and I hand back nothing I cannot verify. I hold the node's log entries (TesseraLogEntry, each with its checksum), its current term and vote (with a checksum of their own), a byte quota and the bytes used, an epoch that counts the times I was rebuilt from peers, and the home's latest full checkpoint (§5.1, Appendix A 'Checkpoints'; TM4's slice 4b): its content's bytes with the home, the cut and C of the content, replaced only by a later copy (putCheckpoint:home:cut:by:) and verified whenever it is read (checkpointManifest, checkpointBytes), so that a damaged copy is neither reported nor loaded. One writer at a time (attach:, detach:): a second process acting as the same voter is outside the fault budget (§2.1) and I refuse it (TesseraStoreRefused). Every entry I hand back is verified first: one whose checksum fails stops me — I serve nothing more until rebuilt — and signals TesseraLogFault, never skipping, truncating or guessing (§2.1). damageEntry:payload:, damageVote, damageCheckpoint and withholdCheckpoints: (§7.3's checkpoint storage taken away: a copy is refused before effect) are fault injection for tests; rebuild empties me for a catch-up from the node's peers and counts the epoch, so that a rebuilt voter is told apart from a disk reverted to an earlier state (§2.1, a finding for the administrator: the specification's rebuild under the same identity cannot be told from a reversion without such a mark)."
Class {
	#name : #TesseraMemoryStore,
	#superclass : #IdentityObject,
	#instVars : [ 'node', 'writer', 'entries', 'term', 'vote', 'voteChecksum', 'quota', 'used', 'stopped', 'epoch', 'checkpoint', 'withheld' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraMemoryStore class >> node: aNode quota: aByteCount [
	^ self new setNode: aNode quota: aByteCount
]

{ #category : #log }
TesseraMemoryStore >> append: anEntry by: anIncarnation [
	"Acknowledge anEntry, the next one, durably; refused past the quota before effect (§2.4)."
	self checkWriter: anIncarnation.
	anEntry index = (entries size + 1) ifFalse: [ ^ TesseraStoreRefused new signal: 'entry ' , anEntry index printString , ' is not the next one' ].
	used + anEntry payload size > quota ifTrue: [ ^ TesseraStoreRefused new signal: 'node ' , node printString , ' would pass its quota' ].
	entries add: anEntry.
	used := used + anEntry payload size.
	^ anEntry index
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
	entry := entries at: anIndex.
	entries at: anIndex put: (TesseraLogEntry group: entry group term: entry term index: entry index home: entry home typeCode: (TesseraLogEntry typeCode: entry type) payload: someBytes checksum: entry checksum).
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
	"The entries from anIndex on, each verified as it is read."
	^ ((anIndex to: entries size) collect: [ :i | self entryAt: i ]) asArray
]

{ #category : #log }
TesseraMemoryStore >> entryAt: anIndex [
	"The entry at anIndex, verified as it is read (§2.1)."
	| entry |
	stopped ifTrue: [ ^ TesseraLogFault new signal: 'node ' , node printString , ' has stopped after a checksum failure' ].
	entry := entries at: anIndex.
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
	^ entries size
]

{ #category : #log }
TesseraMemoryStore >> lastTerm [
	"The term of the last entry, 0 when there is none."
	^ entries isEmpty ifTrue: [ 0 ] ifFalse: [ (self entryAt: entries size) term ]
]

{ #category : #accessing }
TesseraMemoryStore >> node [
	^ node
]

{ #category : #faults }
TesseraMemoryStore >> rebuild [
	"Empty the log and the checkpoint for a catch-up from the node's peers, under the node's identity, the epoch counted (§2.1: a voter that found a bad checksum is a lost domain until rebuilt from its peers). The term and vote stay when they verify, so that the node never votes twice in a term (Raft's election safety); a vote that fails its checksum becomes #abstain at its term, and the node votes again only in a later term."
	| intact |
	intact := voteChecksum = (self checksumOfTerm: term vote: vote).
	entries := OrderedCollection new.
	checkpoint := nil.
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
	quota := aByteCount.
	used := 0.
	stopped := false.
	epoch := 0.
	checkpoint := nil.
	withheld := false.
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
	"Drop the entries from anIndex on (Raft: a follower's suffix that conflicts with its leader's log)."
	self checkWriter: anIncarnation.
	[ entries size >= anIndex ] whileTrue: [ used := used - entries removeLast payload size ].
	^ entries size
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
	"{ home. cut. C } of the copy I hold, verified as it is read; nil when I hold none, or when it fails its checksum."
	checkpoint ifNil: [ ^ nil ].
	(self class checksumOf: checkpoint last) = (checkpoint at: 3) ifFalse: [ ^ nil ].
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
