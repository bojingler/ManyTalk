"I am a home's object table (TESSERA §1.1.1; ADR-T01 B.4, T16): every identity object of the home with its OID, both ways, and the allocation block the home's leader allocates OIDs from (grantSerials:to:, a block of serials of the home's reservation). allocateOid answers the next OID or signals TesseraAllocationExhausted. A turn allocates inside the transaction it abandons, which rolls my counter back with everything else; the turn carries the highest serial it took out with its change, and advanceSerialTo: moves the counter past it, never back, so that no OID is given out twice, published or not (§1.1.1: 'Aborted temporaries disappear, but allocated OIDs are not reused'). immutable holds the OIDs published with the immutable flag (§1.1.3; R3's flags bit 0), which the codec writes into their versions and sets again from them on apply; the flag is never cleared. published holds each OID's publication: the home revision of the entry that published it (notePublished:at:, publishedAt:), which a supplier's statement of staged objects and facts names for each (edition 18 R9.3, type 14; §1.2 rule 4; TM5's slice 5b2), and which a checkpoint carries (publications, restorePublications:). ordered keeps the OIDs in the order of their bytes (objectsInOidOrder, inOidOrder:). owners and storage index the storage of the home's kernel collections — the array that holds an OrderedCollection's or a hashed collection's elements, which the table does not register (TesseraObjectCodec storageOf:) — both ways, as the home records it after each install (holdStorage:of:), so that a turn finds a store into such an array as a store into its collection (ownerOfStorage:; TesseraHome writtenPublished). I belong to the home's actor and live in its region."
Class {
	#name : #TesseraHomeTable,
	#superclass : #IdentityObject,
	#instVars : [ 'home', 'oids', 'objects', 'nextSerial', 'limit', 'immutable', 'ordered', 'owners', 'storage', 'published' ],
	#category : 'Tessera-Objects'
}

{ #category : #'instance creation' }
TesseraHomeTable class >> home: aHome [
	^ self new setHome: aHome
]

{ #category : #allocating }
TesseraHomeTable >> advanceSerialTo: aSerial [
	"Never back (§1.1.1)."
	nextSerial := nextSerial max: aSerial
]

{ #category : #allocating }
TesseraHomeTable >> allocateOid [
	| oid |
	nextSerial > limit ifTrue: [ ^ TesseraAllocationExhausted new signal: 'home ' , home printString , ' has no serial left in its block' ].
	oid := TesseraOids oidOfHome: home serial: nextSerial.
	nextSerial := nextSerial + 1.
	^ oid
]

{ #category : #allocating }
TesseraHomeTable >> isSpent [
	"Whether no serial of the block is left."
	^ nextSerial > limit
]

{ #category : #allocating }
TesseraHomeTable >> grantSerials: aLow to: aHigh [
	"A block of the home's reserved serials to allocate from."
	nextSerial := nextSerial max: aLow.
	limit := aHigh
]

{ #category : #allocating }
TesseraHomeTable >> spendBlock [
	"What is left of the block is burned: allocateOid finds none before a further one is granted."
	nextSerial := nextSerial max: limit + 1
]

{ #category : #accessing }
TesseraHomeTable >> home [
	^ home
]

{ #category : #'looking up' }
TesseraHomeTable >> includes: anObject [
	^ oids includesKey: anObject
]

{ #category : #'looking up' }
TesseraHomeTable >> isOwnOid: anOid [
	^ (TesseraOids homeOf: anOid) = home
]

{ #category : #allocating }
TesseraHomeTable >> nextSerial [
	^ nextSerial
]

{ #category : #'looking up' }
TesseraHomeTable >> objectAt: anOid [
	^ objects at: anOid ifAbsent: [ nil ]
]

{ #category : #'looking up' }
TesseraHomeTable >> oidOf: anObject [
	^ oids at: anObject ifAbsent: [ nil ]
]

{ #category : #registering }
TesseraHomeTable >> register: anObject as: anOid [
	(TesseraOids homeOf: anOid) = home ifFalse: [ ^ TesseraEncodingError new signal: 'an OID of home ' , (TesseraOids homeOf: anOid) printString , ' registered in home ' , home printString ].
	(objects includesKey: anOid) ifFalse: [ self insertOrdered: anOid ].
	oids at: anObject put: anOid.
	objects at: anOid put: anObject.
	^ anOid
]

{ #category : #allocating }
TesseraHomeTable >> remainingSerials [
	^ limit - nextSerial + 1 max: 0
]

{ #category : #initialization }
TesseraHomeTable >> setHome: aHome [
	home := aHome.
	oids := IdentityDictionary new.
	objects := Dictionary new.
	nextSerial := 1.
	limit := 0.
	immutable := Set new.
	ordered := OrderedCollection new.
	owners := IdentityDictionary new.
	storage := IdentityDictionary new.
	published := Dictionary new
]

{ #category : #accessing }
TesseraHomeTable >> size [
	^ objects size
]

{ #category : #accessing }
TesseraHomeTable >> objectsInOidOrder [
	"The home's objects in the order of their OIDs' bytes, which within one home is the order of their serials: a turn's trace and its versions follow it, so that they do not depend on the image's hashes. The order is kept as OIDs are registered (insertOrdered:), not sorted at each call."
	^ (ordered collect: [ :oid | objects at: oid ]) asArray
]

{ #category : #immutability }
TesseraHomeTable >> isImmutable: anObject [
	"Whether anObject is an object of the home that carries the immutable flag."
	^ (oids at: anObject ifAbsent: [ nil ]) ifNil: [ false ] ifNotNil: [ :oid | immutable includes: oid ]
]

{ #category : #immutability }
TesseraHomeTable >> isImmutableOid: anOid [
	"Whether the object of anOid carries the immutable flag."
	^ immutable includes: anOid
]

{ #category : #immutability }
TesseraHomeTable >> markImmutable: anOid [
	"Give the object of anOid the immutable flag (§1.1.3), for good."
	immutable add: anOid.
	^ anOid
]

{ #category : #registering }
TesseraHomeTable >> insertOrdered: anOid [
	"Keep the OIDs in the order of their bytes as they are registered (objectsInOidOrder): a new OID is most often the highest, appended; any other goes where a binary search puts it."
	| var low var high |
	(ordered isEmpty or: [ TesseraRecords isBytes: ordered last before: anOid ]) ifTrue: [ ^ ordered addLast: anOid ].
	low := 1.
	high := ordered size.
	[ low <= high ] whileTrue: [ | mid |
		mid := (low + high) // 2.
		(TesseraRecords isBytes: (ordered at: mid) before: anOid)
			ifTrue: [ low := mid + 1 ]
			ifFalse: [ high := mid - 1 ] ].
	ordered add: anOid beforeIndex: low
]

{ #category : #storage }
TesseraHomeTable >> holdStorage: someObjects of: aCollection [
	"Record someObjects as what holds the elements of aCollection, a kernel collection of the home (TesseraObjectCodec storageOf:), in place of what was recorded for it before: applying a version fills a collection anew, into an array of its own."
	(storage at: aCollection ifAbsent: [ #() ]) do: [ :each | owners removeKey: each ifAbsent: [ nil ] ].
	someObjects do: [ :each | owners at: each put: aCollection ].
	storage at: aCollection put: someObjects asArray
]

{ #category : #accessing }
TesseraHomeTable >> inOidOrder: someObjects [
	"someObjects, objects of the home, each once, in the order of their OIDs' bytes (objectsInOidOrder), picked from my order where they are many (oidsInOrder:): a turn that publishes 10,000 objects sorted their OIDs by their bytes, some 70 million steps, until slice 5q."
	^ (self oidsInOrder: (someObjects collect: [ :each | oids at: each ]) asSet) collect: [ :oid | objects at: oid ]
]

{ #category : #storage }
TesseraHomeTable >> ownerOfStorage: anObject [
	"The kernel collection of the home whose elements anObject holds, or nil."
	^ owners at: anObject ifAbsent: [ nil ]
]

{ #category : #publication }
TesseraHomeTable >> notePublished: anOid at: aRevision [
	"anOid was published by the entry that advanced the home to aRevision, unless it was published before: a publication is never moved (§1.1.1)."
	published at: anOid ifAbsentPut: [ aRevision ]
]

{ #category : #publication }
TesseraHomeTable >> publications [
	"Every publication as [oid, revision], in the order of the OIDs' bytes, for a checkpoint's content."
	^ (ordered asArray select: [ :each | published includesKey: each ]) collect: [ :each | { each. published at: each } ]
]

{ #category : #publication }
TesseraHomeTable >> publishedAt: anOid [
	"The home revision at which anOid was published, or nil where nothing is published under it."
	^ published at: anOid ifAbsent: [ nil ]
]

{ #category : #publication }
TesseraHomeTable >> restorePublications: somePairs [
	"Install the publications a checkpoint carried, [oid, revision] each, in place of those an install noted."
	published := Dictionary new.
	somePairs do: [ :each | published at: each first put: each last ]
]

{ #category : #accessing }
TesseraHomeTable >> oidsInOrder: aSetOfOids [
	"The OIDs of aSetOfOids, OIDs of my objects, in the order of their bytes: sorted where they are few against me, and picked from my own order where they are many (ordered, insertOrdered:), which costs one lookup for each of my OIDs in place of n log n comparisons of bytes — a dependency set of 10,000 objects (TESSERA v1.6 Appendix A L3332; slice 5q). Where my order lacks one of them, they are sorted."
	| picked |
	aSetOfOids size * 16 < ordered size ifTrue: [ ^ (aSetOfOids asArray sorted: [ :a :b | TesseraRecords isBytes: a before: b ]) asArray ].
	picked := (ordered select: [ :each | aSetOfOids includes: each ]) asArray.
	picked size = aSetOfOids size ifTrue: [ ^ picked ].
	^ (aSetOfOids asArray sorted: [ :a :b | TesseraRecords isBytes: a before: b ]) asArray
]
