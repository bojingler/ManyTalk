"I decode the object versions a copy of a remote object reads (ADR-T01 D.11, the decisions T53 to T57; TesseraCopier) into new local objects of their classes: a snapshot's versions (SNAP, TesseraRecords snapshotRevision:root:classes:versions:outside:) and the closures of deeply immutable objects of other homes. I key the objects by OID only while I decode, so that the copies keep the originals' sharing and cycles and carry no OID: a copy is an ordinary object of its class, not remote, mutable, held by nothing of a home. A stored reference to an OID I hold is its object; to one I do not, what my outside block answers for the OID — a stand-in of a level1 copy, or a refusal. My classes map class OIDs to the classes the copier admitted (TesseraObjectCodec classForOid: refuses any other). applyAll: installs in two passes, as TesseraObjectCodec's does — every new object made, then every field filled —, and skips the versions of objects I already made, so that a copier may install closures that overlap. The home table I inherit stays unused."
Class {
	#name : #TesseraSnapshotDecoder,
	#superclass : #TesseraObjectCodec,
	#instVars : [ 'objects', 'outside' ],
	#category : 'Tessera-Requests'
}

{ #category : #'instance creation' }
TesseraSnapshotDecoder class >> classes: aDictionary outside: aBlock [
	"A decoder of the classes aDictionary maps from class OIDs, answering aBlock's value for a stored reference to an OID it does not hold."
	^ self new setClasses: aDictionary outside: aBlock
]

{ #category : #applying }
TesseraSnapshotDecoder >> applyAll: someVersions [
	"Make an object of each version whose OID I do not hold yet, then fill each of them; answer how many I made."
	| fresh |
	fresh := someVersions reject: [ :each | objects includesKey: (TesseraObjectVersions oidOf: each) ].
	fresh do: [ :each | self objectFor: each ].
	fresh do: [ :each | self fill: (objects at: (TesseraObjectVersions oidOf: each)) from: each ].
	^ fresh size
]

{ #category : #accessing }
TesseraSnapshotDecoder >> includes: anOid [
	^ objects includesKey: anOid
]

{ #category : #accessing }
TesseraSnapshotDecoder >> objectAt: anOid [
	"My object of anOid, or nil."
	^ objects at: anOid ifAbsent: [ nil ]
]

{ #category : #applying }
TesseraSnapshotDecoder >> objectFor: aVersion [
	"My object of aVersion's OID, or a new, empty one of its class, held under the OID."
	^ objects at: (TesseraObjectVersions oidOf: aVersion) ifAbsent: [ | indexed object |
		indexed := TesseraObjectVersions indexedOf: aVersion.
		object := self newInstanceOf: (self classForOid: (TesseraObjectVersions classOidOf: aVersion)) size: (indexed ifNil: [ 0 ] ifNotNil: [ :some | some size ]).
		objects at: (TesseraObjectVersions oidOf: aVersion) put: object.
		object ]
]

{ #category : #initialization }
TesseraSnapshotDecoder >> setClasses: aDictionary outside: aBlock [
	classes := aDictionary.
	objects := Dictionary new.
	outside := aBlock
]

{ #category : #applying }
TesseraSnapshotDecoder >> valueOf: aStructure [
	"A value as itself (TesseraValues); a stored reference [6, oid] as my object of the OID, else what my outside block answers for it."
	(aStructure isArray and: [ aStructure notEmpty and: [ aStructure first = 6 ] ]) ifFalse: [ ^ TesseraValues valueOf: aStructure ].
	^ objects at: (aStructure at: 2) ifAbsent: [ outside value: (aStructure at: 2) ]
]
