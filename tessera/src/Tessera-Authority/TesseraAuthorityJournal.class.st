"I am the Phase 0 identity authority's journal (TM4's slice 4f1; TESSERA §1.1.1, L1569, L1571, L3362: the authority records an act before it answers it): every act that changes its state is one record, an Array of TCE-1 values whose first element is its number (TesseraAuthority's records 80 to 88), appended and made durable before the act is answered, and the authority's state is what replaying my records in order rebuilds. I keep them in a voter's store, as log entries of group 'authority', term 1, home 0 and the port's own type authorityRecord, numbered from 1: a TesseraMemoryStore, which a simulated world keeps across the authority's crash as it keeps a voter's, or a TesseraFileStore under the prefix authority (a process's data directory, or a TesseraMemoryDisk in the tests), which syncs each record before append: answers and cuts a torn last record when it is opened. The store's term and vote stay unused. One writer at a time: I attach to the store with my incarnation (on:incarnation:), and a crash detaches me (detach), what I appended staying; reopened answers the journal of the same store for the writer's next incarnation, on which a restarted authority replays (TesseraAuthority restart; TM4's slice 4f3). records answers every record in order, each verified as the store reads it; a record that does not decode stops the authority (TesseraLogFault). My class's group and recordType name my entries, so that a subclass keeps another process's records with the same mechanism (TesseraJournalRecords, the non-production journal's; TM6's slice 6k2)."
Class {
	#name : #TesseraAuthorityJournal,
	#superclass : #IdentityObject,
	#instVars : [ 'store', 'incarnation' ],
	#category : 'Tessera-Authority'
}

{ #category : #records }
TesseraAuthorityJournal class >> group [
	"The log identity of my entries."
	^ 'authority' utf8Encoded
]

{ #category : #'instance creation' }
TesseraAuthorityJournal class >> inMemory [
	"A journal of its own in memory, for an authority nothing restarts."
	^ self on: (TesseraMemoryStore node: 0 quota: self quota) incarnation: 1
]

{ #category : #'instance creation' }
TesseraAuthorityJournal class >> on: aStore incarnation: anIncarnation [
	"The journal kept in aStore, a voter's store (TesseraMemoryStore, TesseraFileStore), written by anIncarnation alone."
	^ self new setStore: aStore incarnation: anIncarnation
]

{ #category : #bounds }
TesseraAuthorityJournal class >> quota [
	"The bytes of records a journal's store keeps: 64 MiB, which a deployment of Phase 0 never fills (a lease grant every half lease, a session record per issuance and closure)."
	^ 64 * 1024 * 1024
]

{ #category : #records }
TesseraAuthorityJournal >> append: aRecord [
	"aRecord, an Array of TCE-1 values, made durable as my next entry before I answer (the store syncs it), and the count of my entries after it (markHeld); answers its index."
	| index |
	index := store lastIndex + 1.
	store
		append: (TesseraLogEntry group: self class group term: 1 index: index home: 0 type: self class recordType payload: (TesseraTce encode: aRecord))
		by: incarnation.
	self markHeld.
	^ index
]

{ #category : #records }
TesseraAuthorityJournal >> markHeld [
	"The store records how many entries I hold (recordEligibility:by:, a voter's record of what it may report): after each one, before it is answered, and when I am opened with one more than it says, whose answer a stop prevented. So a store whose log file is gone, empty or has lost its last entries stops, where it would open with less, and the authority would give out a session or a range a second time (§6.4.1)."
	| held |
	held := store eligibility.
	(store lastIndex > 0 and: [ held isNil or: [ (held at: 1) < store lastIndex ] ]) ifTrue: [
		store recordEligibility: { store lastIndex. store lastTerm. store termAndVote first. store termAndVote last } by: incarnation ]
]

{ #category : #writers }
TesseraAuthorityJournal >> detach [
	"My writer's process ended (a crash): what I appended stays in the store."
	store detach: incarnation
]

{ #category : #records }
TesseraAuthorityJournal >> records [
	"Every record in order, each verified as the store reads it; one that is not a record of my kind (my class's group and recordType), or does not decode, stops the process that replays me."
	^ (store entriesFrom: 1) collect: [ :each |
		(each type = self class recordType and: [ each group = self class group ]) ifFalse: [ ^ TesseraLogFault new signal: 'entry ' , each index printString , ' of the ' , self class group utf8Decoded , ' journal is not a ' , self class recordType , ' entry' ].
		[ TesseraTce decode: each payload ] on: TesseraEncodingError do: [ :e | ^ TesseraLogFault new signal: 'record ' , each index printString , ' of the ' , self class group utf8Decoded , ' journal does not decode' ] ]
]

{ #category : #initialization }
TesseraAuthorityJournal >> setStore: aStore incarnation: anIncarnation [
	store := aStore.
	incarnation := anIncarnation.
	store attach: anIncarnation.
	store isStopped ifFalse: [ self markHeld ]
]

{ #category : #records }
TesseraAuthorityJournal >> size [
	^ store lastIndex
]

{ #category : #accessing }
TesseraAuthorityJournal >> store [
	^ store
]

{ #category : #accessing }
TesseraAuthorityJournal >> incarnation [
	"My writer's incarnation, the one my store admits."
	^ incarnation
]

{ #category : #writers }
TesseraAuthorityJournal >> reopened [
	"The journal of my store for my writer's next incarnation, after a crash detached me (detach): what I appended stays, and replaying it rebuilds the authority (TesseraAuthority restart)."
	^ self class on: store incarnation: incarnation + 1
]

{ #category : #records }
TesseraAuthorityJournal class >> recordType [
	"The log type of my entries: the port's own authorityRecord (code 20). A subclass keeps the records of another process with the same mechanism under a type of its own (TesseraJournalRecords; TM6's slice 6k2)."
	^ #authorityRecord
]
