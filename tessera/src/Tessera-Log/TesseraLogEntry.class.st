"I am one entry of a group's log (TESSERA §2.1): the group log identity (bytes), the leader term, the log index, the home the entry belongs to, its type, its payload (the canonical bytes of the transition it carries) and its checksum, C of the canonical encoding of [group, term, index, home, type, payload]. isIntact recomputes it; a replica checks it whenever it reads me. The types are §2.1's, their codes the port's own (edition 17 encodes no entry): 1 MutationCompletion, 2 StrictObservation, 3 Retirement, 4 SessionControl, 5 CodeControl, 6 Freeze, 7 MoveClosureOrThaw, 8 Installation, 9 PlacementControl, 10 GCProtection, 11 GCTombstone, 12 OutboxControl, 13 ReferenceTransfer, 14 TimelineControl, 15 CheckpointControl, 16 MembershipControl, 17 NoOp, 18 Tick; and the port's 19 AllocationBlock, §1.1.1's control transition that takes a leader's block from its home's reservations, which §2.1's list does not name, and 20 AuthorityRecord, a record of the Phase 0 identity authority's journal (TesseraAuthorityJournal; TM4's slice 4f1), kept in a store of its own and carried by no group's log."
Class {
	#name : #TesseraLogEntry,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #group, #term, #index, #home, #type, #payload, #checksum ],
	#equalityKey : [ #group, #term, #index, #home, #type, #payload, #checksum ],
	#category : 'Tessera-Log'
}

{ #category : #checksums }
TesseraLogEntry class >> checksumOf: aStructure [
	"C (edition 17, R0): the first 16 bytes of H."
	^ (TesseraSha384 digestOf: (TesseraTce encode: aStructure)) copyFrom: 1 to: 16
]

{ #category : #'instance creation' }
TesseraLogEntry class >> group: aGroup term: aTerm index: anIndex home: aHome type: aTypeSymbol payload: someBytes [
	| type |
	type := self typeCode: aTypeSymbol.
	^ self basicNew
		setGroup: aGroup term: aTerm index: anIndex home: aHome type: type payload: someBytes
		checksum: (self checksumOf: { aGroup. aTerm. anIndex. aHome. type. someBytes });
		complete
]

{ #category : #'instance creation' }
TesseraLogEntry class >> group: aGroup term: aTerm index: anIndex home: aHome typeCode: aType payload: someBytes checksum: aChecksum [
	"An entry as storage hands it back, its checksum as stored, unchecked: isIntact tells."
	^ self basicNew setGroup: aGroup term: aTerm index: anIndex home: aHome type: aType payload: someBytes checksum: aChecksum; complete
]

{ #category : #types }
TesseraLogEntry class >> typeCode: aSymbol [
	| code |
	code := self typeNames indexOf: aSymbol.
	code = 0 ifTrue: [ ^ TesseraLogFault new signal: 'no entry type ' , aSymbol printString ].
	^ code
]

{ #category : #types }
TesseraLogEntry class >> typeNames [
	"§2.1's types, then the port's own: 19 AllocationBlock, the control transition of §1.1.1's allocation by term, which §2.1's list does not name; 20 AuthorityRecord, a record of the Phase 0 identity authority's journal (TesseraAuthorityJournal; TM4's slice 4f1), which no group's log carries; 21 RangeReservation, a further range of a home's reservations that its leader obtained from the identity authority (§1.1.1; TM4's slice 4f5). Then 22 PublicationObservation, an observation of publication, which §2.1's list names since TESSERA v1.6 (L915, L920; slice 5o), after the port's own so that every earlier code stands in the logs and checkpoints already written. Then the port's 23 JournalRecord, a record of the non-production journal's process (TesseraJournalRecords; TM6's slice 6k2), which no group's log carries either."
	^ #(#mutationCompletion #strictObservation #retirement #sessionControl #codeControl #freeze #moveClosureOrThaw #installation #placementControl #gcProtection #gcTombstone #outboxControl #referenceTransfer #timelineControl #checkpointControl #membershipControl #noOp #tick #allocationBlock #authorityRecord #rangeReservation #publicationObservation #journalRecord)
]

{ #category : #accessing }
TesseraLogEntry >> checksum [
	^ checksum
]

{ #category : #accessing }
TesseraLogEntry >> group [
	^ group
]

{ #category : #accessing }
TesseraLogEntry >> home [
	^ home
]

{ #category : #accessing }
TesseraLogEntry >> index [
	^ index
]

{ #category : #testing }
TesseraLogEntry >> isIntact [
	^ (self class checksumOf: { group. term. index. home. type. payload }) = checksum
]

{ #category : #accessing }
TesseraLogEntry >> payload [
	^ payload
]

{ #category : #initialization }
TesseraLogEntry >> setGroup: aGroup term: aTerm index: anIndex home: aHome type: aType payload: someBytes checksum: aChecksum [
	group := aGroup.
	term := aTerm.
	index := anIndex.
	home := aHome.
	type := aType.
	payload := someBytes.
	checksum := aChecksum
]

{ #category : #accessing }
TesseraLogEntry >> term [
	^ term
]

{ #category : #accessing }
TesseraLogEntry >> type [
	^ self class typeNames at: type
]

{ #category : #encoding }
TesseraLogEntry >> fields [
	"My seven fields as storage and the wire carry them (TesseraFileStore, TesseraPeerWire): the group, the term, the index, the home, the type's code, the payload and the checksum. fromFields: takes them back."
	^ { group. term. index. home. type. payload. checksum }
]

{ #category : #encoding }
TesseraLogEntry class >> fromFields: anArray [
	"The entry whose seven fields (fields) anArray holds, as storage or the wire hands them back, verified: nil when they are not an entry's — another shape, a type code no type has — or fail the entry's checksum (isIntact), so that nothing damaged is acted on (§2.1, §7.3)."
	((anArray isKindOf: Array) and: [ anArray size = 7 ]) ifFalse: [ ^ nil ].
	^ [ | entry |
		entry := self group: (anArray at: 1) term: (anArray at: 2) index: (anArray at: 3) home: (anArray at: 4) typeCode: (anArray at: 5) payload: (anArray at: 6) checksum: (anArray at: 7).
		(entry isIntact and: [ entry type notNil ]) ifTrue: [ entry ] ifFalse: [ nil ] ] on: Error do: [ :e | e return: nil ]
]
