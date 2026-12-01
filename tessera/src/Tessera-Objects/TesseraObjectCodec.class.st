"I translate between the objects of one home (its TesseraHomeTable) and the object versions of TESSERA edition 16, R3 (ADR-T01 E.3). Persistent are the instances of TesseraObject's subclasses — encoded by their named fields, the field identifier the instance variable's index and the shape version 1 (decision T15), their class by the port's class identity, C of [4, name] (T14) — and the kernel's collections they hold — OrderedCollection and Array by their elements, Set by its elements and Dictionary by its keys and values, each in the order of their encodings' bytes, ByteBuffer by its bytes (format 2). A field holding a persistent object of the home is the stored reference [6, oid]; a TesseraStoredReference names an object of another home the same way; a value is its form in R2 (TesseraValues); anything else cannot be persisted and is refused with TesseraEncodingError. versionOf: answers an object's version, its flags bit 0 the immutable flag the table holds for it (§1.1.3); reachableUnpublishedFrom: the persistent objects not yet in the table that some objects reach, which a turn publishes (T16); applyAll: installs versions in the table in two passes — every object made or found, with its flag, then every field filled — so that versions may refer to each other in any order; a stored reference of the home that no version and no object of the table has is refused, one of another home becomes a TesseraStoredReference. storageOf: answers what holds a kernel collection's elements (an OrderedCollection's or a hashed collection's array), which the home records after each install so that a turn finds a store into it (TesseraHomeTable holdStorage:of:). copyGraphOf:sharing: copies a persistent object and what it reaches into new objects, sharing values and the parts a block names (deeplyImmutableCopy, §1.1.3)."
Class {
	#name : #TesseraObjectCodec,
	#superclass : #IdentityObject,
	#instVars : [ 'table', 'classes' ],
	#category : 'Tessera-Objects'
}

{ #category : #classes }
TesseraObjectCodec class >> classOidOf: aClass [
	"T14: C of the canonical encoding of [4, the class's name]."
	^ (TesseraSha384 digestOf: (TesseraTce encode: { 4. aClass name utf8Encoded })) copyFrom: 1 to: 16
]

{ #category : #classes }
TesseraObjectCodec class >> kernelCollectionClasses [
	^ { OrderedCollection. Array. Set. Dictionary. ByteBuffer }
]

{ #category : #'instance creation' }
TesseraObjectCodec class >> on: aTable classes: someClasses [
	^ self new setTable: aTable classes: someClasses
]

{ #category : #applying }
TesseraObjectCodec >> applyAll: someVersions [
	"Install versions in the table: every object made or found first, with the immutable flag a version carries (§1.1.3, R3's flags bit 0), then every field filled."
	someVersions do: [ :version |
		self objectFor: version.
		(TesseraObjectVersions isImmutable: version) ifTrue: [ table markImmutable: (TesseraObjectVersions oidOf: version) ] ].
	someVersions do: [ :version | self fill: (table objectAt: (TesseraObjectVersions oidOf: version)) from: version ].
	^ someVersions size
]

{ #category : #publishing }
TesseraObjectCodec >> childrenOf: anObject [
	(anObject isKindOf: TesseraObject) ifTrue: [ ^ (1 to: anObject class allInstanceVariableNames size) collect: [ :i | anObject instVarAt: i ] ].
	(anObject isKindOf: ByteBuffer) ifTrue: [ ^ #() ].
	(anObject isKindOf: Dictionary) ifTrue: [ ^ anObject keys asArray , anObject values asArray ].
	^ anObject asArray
]

{ #category : #applying }
TesseraObjectCodec >> classForOid: aClassOid [
	^ classes at: aClassOid ifAbsent: [ TesseraEncodingError new signal: 'no class of the home has the class OID ' , (TesseraTce hexOf: aClassOid) ]
]

{ #category : #encoding }
TesseraObjectCodec >> collectionVersionOf: aCollection oid: anOid [
	| bytes |
	bytes := aCollection isKindOf: ByteBuffer.
	^ TesseraObjectVersions
		oid: anOid
		classOid: (self class classOidOf: aCollection class)
		shape: 1
		immutable: (table isImmutable: aCollection)
		format: (bytes ifTrue: [ 2 ] ifFalse: [ 1 ])
		named: Dictionary new
		indexed: (bytes ifTrue: [ aCollection asByteArray ] ifFalse: [ self indexedOf: aCollection ])
]

{ #category : #encoding }
TesseraObjectCodec >> fieldStructureOf: aValue [
	"A field's structure: a persistent object of the home or a stand-in held in a field is a stored reference [6, oid] (TESSERA §1.1.1; ADR-T01 D.1), a value its R2 form."
	(self isStandIn: aValue) ifTrue: [ ^ { 6. aValue oid } ].
	(self isPersistent: aValue) ifTrue: [ ^ { 6. self oidOfRegistered: aValue } ].
	aValue class == TesseraStoredReference ifTrue: [ ^ aValue tesseraStructure ].
	aValue isValue ifFalse: [ ^ TesseraEncodingError new signal: 'a home cannot persist a ' , aValue class name ].
	^ TesseraValues structureOf: aValue
]

{ #category : #applying }
TesseraObjectCodec >> fill: anObject from: aVersion [
	(anObject isKindOf: TesseraObject) ifTrue: [ ^ self fillNamed: anObject from: aVersion ].
	(anObject isKindOf: ByteBuffer) ifTrue: [ ^ self fillBytes: anObject from: (TesseraObjectVersions indexedOf: aVersion) ].
	(anObject isKindOf: Array) ifTrue: [ ^ self fillArray: anObject from: (TesseraObjectVersions indexedOf: aVersion) ].
	^ self fillCollection: anObject from: (TesseraObjectVersions indexedOf: aVersion)
]

{ #category : #applying }
TesseraObjectCodec >> fillArray: anArray from: someStructures [
	anArray size = someStructures size ifFalse: [ ^ TesseraEncodingError new signal: 'a version of an Array with another size' ].
	1 to: someStructures size do: [ :i | anArray at: i put: (self valueOf: (someStructures at: i)) ].
	^ anArray
]

{ #category : #applying }
TesseraObjectCodec >> fillBytes: aBuffer from: someBytes [
	1 to: someBytes size do: [ :i | aBuffer at: i put: (someBytes at: i) ].
	^ aBuffer
]

{ #category : #applying }
TesseraObjectCodec >> fillCollection: aCollection from: someStructures [
	aCollection removeAll.
	(aCollection isKindOf: Dictionary) ifTrue: [
		1 to: someStructures size by: 2 do: [ :i | aCollection at: (self valueOf: (someStructures at: i)) put: (self valueOf: (someStructures at: i + 1)) ].
		^ aCollection ].
	someStructures do: [ :each | aCollection add: (self valueOf: each) ].
	^ aCollection
]

{ #category : #applying }
TesseraObjectCodec >> fillNamed: anObject from: aVersion [
	| named |
	named := TesseraObjectVersions namedOf: aVersion.
	named size = anObject class allInstanceVariableNames size ifFalse: [ ^ TesseraEncodingError new signal: 'a version of ' , anObject class name , ' with another shape' ].
	named keysAndValuesDo: [ :field :structure | anObject instVarAt: field put: (self valueOf: structure) ].
	^ anObject
]

{ #category : #encoding }
TesseraObjectCodec >> indexedOf: aCollection [
	"The elements' structures; a Set's in the order of their bytes, a Dictionary's keys and values in the order of the keys' bytes."
	(aCollection isKindOf: Dictionary) ifTrue: [ ^ self indexedOfDictionary: aCollection ].
	(aCollection isKindOf: Set) ifTrue: [
		^ self sortedByEncoding: (aCollection asArray collect: [ :each | self fieldStructureOf: each ]) key: [ :each | each ] ].
	^ (aCollection asArray collect: [ :each | self fieldStructureOf: each ]) asArray
]

{ #category : #encoding }
TesseraObjectCodec >> indexedOfDictionary: aDictionary [
	| pairs sorted flat |
	pairs := OrderedCollection new.
	aDictionary keysAndValuesDo: [ :key :value | pairs add: { self fieldStructureOf: key. self fieldStructureOf: value } ].
	sorted := self sortedByEncoding: pairs asArray key: [ :pair | pair first ].
	flat := OrderedCollection new.
	sorted do: [ :pair | flat add: pair first; add: (pair at: 2) ].
	^ flat asArray
]

{ #category : #testing }
TesseraObjectCodec >> isPersistent: anObject [
	"Whether anObject is one of the home's own persistent objects: a resident or a kernel collection — never a stand-in, which names an object of its home by its OID (ADR-T01 D.1)."
	anObject isValue ifTrue: [ ^ false ].
	(self isStandIn: anObject) ifTrue: [ ^ false ].
	^ (anObject isKindOf: TesseraObject) or: [ self class kernelCollectionClasses includes: anObject class ]
]

{ #category : #encoding }
TesseraObjectCodec >> namedVersionOf: anObject oid: anOid [
	| named |
	named := Dictionary new.
	1 to: anObject class allInstanceVariableNames size do: [ :i | named at: i put: (self fieldStructureOf: (anObject instVarAt: i)) ].
	^ TesseraObjectVersions oid: anOid classOid: (self class classOidOf: anObject class) shape: 1 immutable: (table isImmutable: anObject) format: 0 named: named indexed: nil
]

{ #category : #applying }
TesseraObjectCodec >> newInstanceOf: aClass size: aSize [
	aClass == Array ifTrue: [ ^ Array new: aSize ].
	aClass == ByteBuffer ifTrue: [ ^ ByteBuffer new: aSize ].
	(aClass == OrderedCollection or: [ aClass == Set or: [ aClass == Dictionary ] ]) ifTrue: [ ^ aClass new ].
	^ aClass basicNew
]

{ #category : #applying }
TesseraObjectCodec >> objectFor: aVersion [
	"The table's object of aVersion's OID, or a new, empty one of its class, registered."
	| oid indexed |
	oid := TesseraObjectVersions oidOf: aVersion.
	(table objectAt: oid) ifNotNil: [ :found | ^ found ].
	indexed := TesseraObjectVersions indexedOf: aVersion.
	^ table
		register: (self newInstanceOf: (self classForOid: (TesseraObjectVersions classOidOf: aVersion)) size: (indexed ifNil: [ 0 ] ifNotNil: [ :some | some size ]))
		as: oid;
		objectAt: oid
]

{ #category : #encoding }
TesseraObjectCodec >> oidOfRegistered: anObject [
	^ (table oidOf: anObject) ifNil: [ TesseraEncodingError new signal: 'a ' , anObject class name , ' the home has not published' ]
]

{ #category : #publishing }
TesseraObjectCodec >> reachableUnpublishedFrom: someObjects [
	"The persistent objects not in the table that someObjects are or reach, through objects not in the table, in the order found."
	| queue seen found |
	queue := OrderedCollection new.
	seen := IdentitySet new.
	found := OrderedCollection new.
	someObjects do: [ :each |
		((self isPersistent: each) and: [ (seen includes: each) not ]) ifTrue: [
			seen add: each.
			queue add: each.
			(table includes: each) ifFalse: [ found add: each ] ] ].
	[ queue isEmpty ] whileFalse: [ | next |
		next := queue removeFirst.
		(self childrenOf: next) do: [ :child |
			((self isPersistent: child) and: [ (seen includes: child) not and: [ (table includes: child) not ] ]) ifTrue: [
				seen add: child.
				found add: child.
				queue add: child ] ] ].
	^ found asArray
]

{ #category : #initialization }
TesseraObjectCodec >> setTable: aTable classes: someClasses [
	table := aTable.
	classes := Dictionary new.
	(someClasses , self class kernelCollectionClasses) do: [ :each | classes at: (self class classOidOf: each) put: each ]
]

{ #category : #encoding }
TesseraObjectCodec >> sortedByEncoding: someItems key: aBlock [
	^ (someItems asArray sorted: [ :x :y |
		(TesseraRecords isBytes: (TesseraTce encode: (aBlock value: y)) before: (TesseraTce encode: (aBlock value: x))) not ]) asArray
]

{ #category : #accessing }
TesseraObjectCodec >> table [
	^ table
]

{ #category : #applying }
TesseraObjectCodec >> valueOf: aStructure [
	| oid |
	(aStructure isArray and: [ aStructure notEmpty and: [ aStructure first = 6 ] ]) ifFalse: [ ^ TesseraValues valueOf: aStructure ].
	oid := aStructure at: 2.
	(table isOwnOid: oid) ifFalse: [ ^ TesseraStoredReference oid: oid ].
	^ (table objectAt: oid) ifNil: [ TesseraEncodingError new signal: 'a stored reference to an OID the home has not published' ]
]

{ #category : #encoding }
TesseraObjectCodec >> versionOf: anObject [
	| oid |
	oid := self oidOfRegistered: anObject.
	(anObject isKindOf: TesseraObject) ifTrue: [ ^ self namedVersionOf: anObject oid: oid ].
	^ self collectionVersionOf: anObject oid: oid
]

{ #category : #testing }
TesseraObjectCodec >> isStandIn: anObject [
	"A stand-in answers isKindOf: and isRemote itself (ADR-T01 D.3); a resident answers isRemote false."
	^ (anObject isKindOf: RemoteObject) and: [ anObject isRemote ]
]

{ #category : #copying }
TesseraObjectCodec >> copyGraphOf: anObject sharing: aBlock [
	"A copy of the persistent object anObject and of every persistent object it reaches through objects copied, each a new object of its class whose children are the copies; a child that is no persistent object (a value), or for which aBlock answers true (a part to share), is the child itself (§1.1.3, deeplyImmutableCopy). Answers { the copy of anObject. every copy, in the order made }."
	| copies order queue |
	copies := IdentityDictionary new.
	order := OrderedCollection new.
	queue := OrderedCollection new.
	copies at: anObject put: (self emptyCopyOf: anObject).
	order add: anObject.
	queue add: anObject.
	[ queue isEmpty ] whileFalse: [ | next |
		next := queue removeFirst.
		(self childrenOf: next) do: [ :child |
			((self isPersistent: child) and: [ (copies includesKey: child) not and: [ (aBlock value: child) not ] ]) ifTrue: [
				copies at: child put: (self emptyCopyOf: child).
				order add: child.
				queue add: child ] ] ].
	order do: [ :each | self fillCopy: (copies at: each) of: each from: copies ].
	^ { copies at: anObject. (order collect: [ :each | copies at: each ]) asArray }
]

{ #category : #copying }
TesseraObjectCodec >> emptyCopyOf: anObject [
	"A new, empty object of anObject's class, of its size where the class is indexed."
	(anObject isKindOf: TesseraObject) ifTrue: [ ^ self newInstanceOf: anObject class size: 0 ].
	^ self newInstanceOf: anObject class size: anObject size
]

{ #category : #copying }
TesseraObjectCodec >> fillCopy: aCopy of: anOriginal from: someCopies [
	"Fill aCopy with anOriginal's children, each its copy in someCopies or, if it has none, itself."
	| mapped |
	mapped := [ :each | someCopies at: each ifAbsent: [ each ] ].
	(anOriginal isKindOf: TesseraObject) ifTrue: [
		1 to: anOriginal class allInstanceVariableNames size do: [ :i | aCopy instVarAt: i put: (mapped value: (anOriginal instVarAt: i)) ].
		^ aCopy ].
	(anOriginal isKindOf: ByteBuffer) ifTrue: [ ^ self fillBytes: aCopy from: anOriginal asByteArray ].
	(anOriginal isKindOf: Dictionary) ifTrue: [
		anOriginal keysAndValuesDo: [ :key :value | aCopy at: (mapped value: key) put: (mapped value: value) ].
		^ aCopy ].
	anOriginal class == Array ifTrue: [
		1 to: anOriginal size do: [ :i | aCopy at: i put: (mapped value: (anOriginal at: i)) ].
		^ aCopy ].
	anOriginal do: [ :each | aCopy add: (mapped value: each) ].
	^ aCopy
]

{ #category : #storage }
TesseraObjectCodec >> storageOf: aCollection [
	"What holds the elements of a kernel collection of the home — an OrderedCollection's or a hashed collection's array —: the objects it reaches through its slots, named and indexed, that are neither values nor objects of the table, in the order found; none for an Array or a ByteBuffer, which hold their elements themselves. A store into one of them changes the collection without writing it (TesseraHomeTable ownerOfStorage:, TesseraHome writtenPublished)."
	| queue marked found |
	queue := OrderedCollection with: aCollection.
	marked := IdentitySet with: aCollection.
	found := OrderedCollection new.
	[ queue isEmpty ] whileFalse: [
		(self slotsOf: queue removeFirst) do: [ :each |
			(each isValue or: [ (marked includes: each) or: [ table includes: each ] ]) ifFalse: [
				marked add: each.
				found add: each.
				queue add: each ] ] ].
	^ found asArray
]

{ #category : #storage }
TesseraObjectCodec >> slotsOf: anObject [
	"What anObject holds in its named and its indexed slots; nothing for a byte object, whose slots hold bytes."
	| named |
	(anObject isKindOf: ByteBuffer) ifTrue: [ ^ #() ].
	named := (1 to: anObject class allInstanceVariableNames size) collect: [ :i | anObject instVarAt: i ].
	^ named asArray , ((1 to: anObject basicSize) collect: [ :i | anObject basicAt: i ]) asArray
]
