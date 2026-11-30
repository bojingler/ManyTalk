"I am a simulated node's durable state (the TESSERA session's TM2 design; TESSERA §2.1's storage fault model, §2.4's quotas): what I acknowledged I keep through the node's crash, and I hand back nothing I cannot verify. I hold the node's log entries (TesseraLogEntry, each with its checksum), its current term and vote (with a checksum of their own), a byte quota and the bytes used, and an epoch that counts the times I was rebuilt from peers. One writer at a time (attach:, detach:): a second process acting as the same voter is outside the fault budget (§2.1) and I refuse it (TesseraStoreRefused). Every entry I hand back is verified first: one whose checksum fails stops me — I serve nothing more until rebuilt — and signals TesseraLogFault, never skipping, truncating or guessing (§2.1). damageEntry:payload: and damageVote are fault injection for tests; rebuild empties me for a catch-up from the node's peers and counts the epoch, so that a rebuilt voter is told apart from a disk reverted to an earlier state (§2.1, a finding for the administrator: the specification's rebuild under the same identity cannot be told from a reversion without such a mark)."
Class {
	#name : #TesseraMemoryStore,
	#superclass : #IdentityObject,
	#instVars : [ 'node', 'writer', 'entries', 'term', 'vote', 'voteChecksum', 'quota', 'used', 'stopped', 'epoch' ],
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
	"Empty the log for a catch-up from the node's peers, under the node's identity, the epoch counted (§2.1: a voter that found a bad checksum is a lost domain until rebuilt from its peers). The term and vote stay when they verify, so that the node never votes twice in a term (Raft's election safety); a vote that fails its checksum becomes #abstain at its term, and the node votes again only in a later term."
	| intact |
	intact := voteChecksum = (self checksumOfTerm: term vote: vote).
	entries := OrderedCollection new.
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
