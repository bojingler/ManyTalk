"I am the behaviour of the actor that is a group's log in its first form: one replica, in memory, whose single vote is the majority, so a proposal commits when it is appended (TESSERA §2.1, §2.2; the log behind its seam, ADR-T01 A). beginTerm starts a new term, its leader the home replica that asks (term 0 until the first); propose:home:payload: appends an entry of a type in the current term and answers its [index, term] once committed, which is what a home's turn waits for before it applies the entry; committedIndex answers the committed prefix's end; entriesFrom: answers the committed entries from an index, each checked as it is read: an entry whose checksum fails stops me — I serve and accept nothing more, a lost failure domain (§2.1) — and signals TesseraLogFault, never skipping or guessing. A Raft group of replicas takes my place in TM2; I keep the protocol it must offer."
Class {
	#name : #TesseraLocalLog,
	#superclass : #IdentityObject,
	#instVars : [ 'group', 'term', 'entries', 'stopped', 'named' ],
	#category : 'Tessera-Log'
}

{ #category : #'instance creation' }
TesseraLocalLog class >> newActorBehaviour: aGroupIdentity [
	"No image carries a home's log (TesseraImageGuard)."
	^ TesseraImageGuard standIn: (self new setGroup: aGroupIdentity)
]

{ #category : #faults }
TesseraLocalLog >> checkServing [
	stopped ifTrue: [ TesseraLogFault new signal: 'the replica has stopped after a checksum failure' ]
]

{ #category : #reading }
TesseraLocalLog >> committedIndex [
	self checkServing.
	^ entries size
]

{ #category : #faults }
TesseraLocalLog >> damageEntry: anIndex payload: someBytes [
	"Fault injection for tests: storage hands back other bytes for an entry, with its old checksum."
	| entry |
	entry := entries at: anIndex.
	entries at: anIndex put: (TesseraLogEntry group: entry group term: entry term index: entry index home: entry home typeCode: (TesseraLogEntry typeCode: entry type) payload: someBytes checksum: entry checksum).
	^ anIndex
]

{ #category : #reading }
TesseraLocalLog >> entriesFrom: anIndex [
	"The committed entries from anIndex, each verified as it is read (§2.1)."
	| answer |
	self checkServing.
	answer := OrderedCollection new.
	anIndex to: entries size do: [ :i | | entry |
		entry := entries at: i.
		entry isIntact ifFalse: [
			stopped := true.
			^ TesseraLogFault new signal: 'entry ' , i printString , ' fails its checksum: the replica stops' ].
		answer add: entry ].
	^ answer asArray asReadOnlyCopy
]

{ #category : #testing }
TesseraLocalLog >> isStopped [
	^ stopped
]

{ #category : #proposing }
TesseraLocalLog >> propose: aTypeSymbol home: aHome payload: someBytes [
	"Append and commit an entry; answer its [index, term]."
	| entry |
	self checkServing.
	entry := TesseraLogEntry group: group term: term index: entries size + 1 home: aHome type: aTypeSymbol payload: someBytes.
	entries add: entry.
	^ { entry index. entry term } asReadOnlyCopy
]

{ #category : #initialization }
TesseraLocalLog >> setGroup: aGroupIdentity [
	group := aGroupIdentity.
	term := 0.
	entries := OrderedCollection new.
	named := Dictionary new.
	stopped := false
]

{ #category : #terms }
TesseraLocalLog >> beginTerm [
	"A new term, its leader the home replica that asks (§2.1: a change of leader, or the restart of a leader that kept its durable state, is a new term; §1.1.1). With one replica the asker is leader at once; a Raft group answers this by an election."
	self checkServing.
	term := term + 1.
	^ term
]

{ #category : #proposing }
TesseraLocalLog >> propose: aTypeSymbol home: aHome payload: someBytes term: aTermOrNil [
	"propose:home:payload: for the replica that began that term; nil where another replica of the home proposed in a later one since, and for an entry that names none. Replicas of other homes, which begin terms of their own here, take nobody's lead."
	(aTermOrNil notNil and: [ self leads: aHome in: aTermOrNil ]) ifFalse: [ ^ nil ].
	named at: aHome put: aTermOrNil.
	^ self propose: aTypeSymbol home: aHome payload: someBytes
]

{ #category : #terms }
TesseraLocalLog >> leads: aHome in: aTerm [
	"Whether the replica of aHome that began aTerm leads still: none of that home proposed in a later one since."
	^ aTerm >= (named at: aHome ifAbsent: [ 0 ])
]
