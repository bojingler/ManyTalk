"I stand in for a home's log while a backup is replayed (TesseraBackup copiesAtMyEndFor:; TM9's slice 9b): I hold the backup's copy of each home and its entries, all of them committed, and keep nothing that the home would have a voter do: no checkpoint stored, no prefix dropped, no outbox reported."
Class {
	#name : #TesseraBackupLog,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #copies, #entries, #position ],
	#equalityKey : [ #copies, #entries, #position ],
	#category : 'Tessera-Recovery'
}

{ #category : #'instance creation' }
TesseraBackupLog class >> of: aBackup [
	^ self basicNew
		setCopies: aBackup copies
			entries: (aBackup entries collect: [ :each | TesseraBackup entryFrom: each ]) asArray asReadOnlyCopy
			position: aBackup description position first;
		complete
]

{ #category : #'instance creation' }
TesseraBackupLog class >> copies: someCopies entries: someEntries position: anIndex [
	"What a reconciliation replays: someCopies, { home. cut. content } each, and someEntries through anIndex (TesseraReconciliation)."
	^ self basicNew
		setCopies: (someCopies collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
			entries: someEntries asReadOnlyCopy
			position: anIndex;
		complete
]

{ #category : #ports }
TesseraBackupLog >> newPort [
	^ self
]

{ #category : #reading }
TesseraBackupLog >> committedIndex [
	^ position
]

{ #category : #reading }
TesseraBackupLog >> entriesFrom: anIndex [
	^ entries select: [ :each | each index >= anIndex ]
]

{ #category : #reading }
TesseraBackupLog >> storedCheckpointOf: aHome [
	"nil for a home created after the copies were made: all its entries are here."
	^ (copies detect: [ :each | each first = aHome ] ifNone: [ ^ nil ]) last
]

{ #category : #ignoring }
TesseraBackupLog >> storeCheckpoint: someBytes home: aHome cut: anIndex [
	"None is kept: a checkpoint that an entry has the home capture is one of the old group's."
	^ nil
]

{ #category : #ignoring }
TesseraBackupLog >> crashPoint: aName [
	"No simulated run ends here (TesseraHome crashPoint:)."
	^ nil
]

{ #category : #ignoring }
TesseraBackupLog >> compactThrough: anIndex [
	^ 0
]

{ #category : #ignoring }
TesseraBackupLog >> reportOutbox: aByteCount [
	^ nil
]

{ #category : #initialization }
TesseraBackupLog >> setCopies: someCopies entries: someEntries position: anIndex [
	copies := someCopies.
	entries := someEntries.
	position := anIndex
]
