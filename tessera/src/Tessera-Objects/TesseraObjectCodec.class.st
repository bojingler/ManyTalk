"I translate between the objects of one home (its TesseraHomeTable) and the object versions of TESSERA edition 18, R3 (ADR-T01 E.3). Persistent are the instances of TesseraObject's subclasses — encoded by their named fields, the field identifier the instance variable's index and the shape version 1 (decision T15), their class by the port's class identity, C of [4, name] (T14) — and the kernel's collections they hold — OrderedCollection and Array by their elements, Set by its elements and Dictionary by its keys and values, each in the order of their encodings' bytes, ByteBuffer by its bytes (format 2). A field holding a persistent object of the home is the stored reference [6, oid]; an object of another home is named the same way, and a stand-in in the field (valueOf:); a value is its form in R2 (TesseraValues); anything else cannot be persisted and is refused with TesseraEncodingError. versionOf: answers an object's version, its flags bit 0 the immutable flag the table holds for it (§1.1.3); reachableUnpublishedFrom: the persistent objects not yet in the table that some objects reach, which a turn publishes (T16); applyAll: installs versions in the table in two passes — every object made or found, with its flag, then every field filled — so that versions may refer to each other in any order; a stored reference of the home that no version and no object of the table has is refused, one of another home becomes a TesseraStoredReference. storageOf: answers what holds a kernel collection's elements (an OrderedCollection's or a hashed collection's array), which the home records after each install so that a turn finds a store into it (TesseraHomeTable holdStorage:of:). copyGraphOf:sharing: copies a persistent object and what it reaches into new objects, sharing values and the parts a block names (deeplyImmutableCopy, §1.1.3). foreign, while a turn runs, maps the staged copies of other homes' objects that the turn may hold to the OIDs of the objects they copy (TESSERA §1.2 rule 7; TM5's slice 5b4; foreign:, TesseraHome stagedRead:in:): a field holding one is the stored reference [6, oid] of its object, and none is persistent here, so that none is published with the turn; a TesseraStagedCodec makes the copies."
Class {
	#name : #TesseraObjectCodec,
	#superclass : #IdentityObject,
	#instVars : [ 'table', 'classes', 'foreign', 'budget', 'awaited', 'awaiting', 'holder', 'timeline', 'valueClasses', 'hashBounds' ],
	#category : 'Tessera-Objects'
}

{ #category : #classes }
TesseraObjectCodec class >> classOidOf: aClass [
	"T14: C of the canonical encoding of [4, the class's name]."
	^ (TesseraSha384 digestOf: (TesseraTce encode: { 4. (Behavior nameOf: aClass) utf8Encoded })) copyFrom: 1 to: 16
]

{ #category : #classes }
TesseraObjectCodec class >> kernelCollectionClasses [
	^ { OrderedCollection. Array. Set. Dictionary. ByteBuffer }
]

{ #category : #classes }
TesseraObjectCodec class >> commonClasses [
	"The classes of most fields, which a codec knows from its start (isValueClass:)."
	^ { UndefinedObject. True. False. SmallInteger. LargeInteger. Float. Character. String. Symbol. ByteArray }
]

{ #category : #'instance creation' }
TesseraObjectCodec class >> on: aTable classes: someClasses timeline: aTimeline [
	"A codec of a home in aTimeline, in which a field's references are resolved (TESSERA §1.1.1)."
	^ (self on: aTable classes: someClasses) setTimeline: aTimeline
]

{ #category : #'instance creation' }
TesseraObjectCodec class >> on: aTable classes: someClasses [
	^ self new setTable: aTable classes: someClasses
]

{ #category : #applying }
TesseraObjectCodec >> applyAll: someVersions [
	"Install versions in the table: every object made or found first, with the immutable flag a version carries (§1.1.3, R3's flags bit 0), then every field filled (fillAll:into:)."
	someVersions do: [ :version |
		self objectFor: version.
		(TesseraObjectVersions isImmutable: version) ifTrue: [ table markImmutable: (TesseraObjectVersions oidOf: version) ] ].
	self fillAll: someVersions into: [ :version | table objectAt: (TesseraObjectVersions oidOf: version) ].
	^ someVersions size
]

{ #category : #applying }
TesseraObjectCodec >> fillAll: someVersions into: aBlock [
	"Fill the object that aBlock answers for each version, all of them made before. A Set or a Dictionary places what it holds by its hash and its equality, which an Array, an OrderedCollection, a Set, a Dictionary and a resident that defines them take from what they hold: one that places an object is filled last, with all others of its kind (TesseraHashedFill). Whatever versions a turn committed can be installed, and nothing is lost by it."
	| placing fill |
	placing := OrderedCollection new.
	someVersions do: [ :version | | object |
		self fillingFor: (TesseraObjectVersions oidOf: version).
		object := aBlock value: version.
		((self isHashed: object) and: [ self placesObjects: object from: (TesseraObjectVersions indexedOf: version) ])
			ifTrue: [ placing add: { object. version } ]
			ifFalse: [ self fill: object from: version ] ].
	placing isEmpty ifTrue: [
		holder := nil.
		^ self ].
	fill := TesseraHashedFill on: self.
	self keepsFailingKeys ifTrue: [ fill keepFailingKeys ].
	placing do: [ :each | | slots |
		holder := TesseraObjectVersions oidOf: (each at: 2).
		slots := self slotsOf: each first from: (TesseraObjectVersions indexedOf: (each at: 2)).
		fill add: each first slots: slots keys: (self keysOf: slots in: each first) ].
	holder := nil.
	fill fill
]

{ #category : #awaiting }
TesseraObjectCodec >> fillingFor: anOid [
	"The object of anOid is filled from a version of it now: what it awaited until now, it holds no more, unless the version names it again."
	holder := anOid.
	awaiting ifNil: [ ^ self ].
	(awaiting removeKey: anOid ifAbsent: [ ^ self ]) do: [ :oid | | holders |
		holders := awaited at: oid.
		holders remove: anOid.
		holders isEmpty ifTrue: [ awaited removeKey: oid ] ]
]

{ #category : #awaiting }
TesseraObjectCodec >> await: anOid [
	"The object being filled holds a reference to anOid, an OID of the home under which nothing is published yet."
	holder ifNil: [ ^ self ].
	awaiting ifNil: [
		awaited := Dictionary new.
		awaiting := Dictionary new ].
	(awaited at: anOid ifAbsentPut: [ Set new ]) add: holder.
	(awaiting at: holder ifAbsentPut: [ Set new ]) add: anOid
]

{ #category : #awaiting }
TesseraObjectCodec >> holdersAwaiting: someOids [
	"The OIDs of the home's objects that hold a reference to one of someOids since before an object was published under it (valueOf:), each once: the home fills them again from their versions, so that they hold the object, as at a replica that is rebuilt."
	| found |
	awaited ifNil: [ ^ #() ].
	found := Set new.
	someOids do: [ :oid | (awaited at: oid ifAbsent: [ #() ]) do: [ :each | found add: each ] ].
	^ found asArray
]

{ #category : #applying }
TesseraObjectCodec >> placesObjects: aCollection in: aVersion [
	"Whether aCollection, a Set or a Dictionary of which aVersion is the version, has a key that is an object."
	^ self placesObjects: aCollection from: (TesseraObjectVersions indexedOf: aVersion)
]

{ #category : #applying }
TesseraObjectCodec >> placesObjects: aCollection from: someStructures [
	"Whether a key that aCollection, a Set or a Dictionary, places is an object: a stored reference, [6, oid]. A value has a hash of its own."
	1 to: someStructures size by: ((self is: aCollection kindOf: Dictionary) ifTrue: [ 2 ] ifFalse: [ 1 ]) do: [ :i | | each |
		each := someStructures at: i.
		(each isArray and: [ each notEmpty and: [ each first = 6 ] ]) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #applying }
TesseraObjectCodec >> slotsOf: aCollection from: someStructures [
	"What aCollection, a Set or a Dictionary, is to hold: its members, or its Associations."
	(self is: aCollection kindOf: Dictionary) ifFalse: [ ^ someStructures collect: [ :each | self valueOf: each ] ].
	^ (1 to: someStructures size by: 2) collect: [ :i | Association key: (self valueOf: (someStructures at: i)) value: (self valueOf: (someStructures at: i + 1)) ]
]

{ #category : #applying }
TesseraObjectCodec >> keysOf: someSlots in: aCollection [
	"The keys of someSlots, which aCollection holds or is to hold."
	^ (self is: aCollection kindOf: Dictionary) ifTrue: [ someSlots collect: [ :each | each key ] ] ifFalse: [ someSlots ]
]

{ #category : #applying }
TesseraObjectCodec >> keepsFailingKeys [
	"Whether a key stays in its collection, and is only not found, where the = or the hash of a resident's class fails for it (TesseraHashedFill keepFailingKeys). What I fill is committed: it is applied."
	^ true
]

{ #category : #testing }
TesseraObjectCodec >> isHashed: anObject [
	"Whether anObject, a persistent object, places what it holds by its hash."
	^ self isHashedClass: (Behavior classOf: anObject)
]

{ #category : #testing }
TesseraObjectCodec >> isHashedClass: aClass [
	"Whether aClass is Set or Dictionary, whose objects place what they hold by its hash, and have a hash of their own of every member or key (TesseraHashedFill hashOf:)."
	^ Set == aClass or: [ Dictionary == aClass ]
]

{ #category : #testing }
TesseraObjectCodec >> comparesContents: aClass [
	"Whether the hash or the equality of aClass's objects reads other objects that they hold: Array, OrderedCollection, Set, Dictionary, and the class of a resident that defines = or hash, or inherits one from below RemoteObject; read without a message to the class. A value has its own, and a ByteBuffer's reads its bytes alone."
	| var class |
	(Array == aClass or: [ OrderedCollection == aClass or: [ self isHashedClass: aClass ] ]) ifTrue: [ ^ true ].
	(ByteBuffer == aClass or: [ Behavior isValueClass: aClass ]) ifTrue: [ ^ false ].
	class := aClass.
	[ nil == class or: [ RemoteObject == class ] ] whileFalse: [
		((Behavior includesSelector: #= in: class) or: [ Behavior includesSelector: #hash in: class ]) ifTrue: [ ^ true ].
		class := Behavior superclassOf: class ].
	^ false
]

{ #category : #publishing }
TesseraObjectCodec >> childrenOf: anObject [
	"The objects a persistent object holds: a resident's slots (read by instVarAt:, which a class of a home may not define — walkSelectors — and counted by Behavior allInstanceVariableNamesOf:, without a message to its class), none of a ByteBuffer's, a Dictionary's keys and values, a sequence's elements."
	(self is: anObject kindOf: TesseraObject) ifTrue: [ ^ (1 to: (Behavior allInstanceVariableNamesOf: (Behavior classOf: anObject)) size) collect: [ :i | anObject instVarAt: i ] ].
	(self is: anObject kindOf: ByteBuffer) ifTrue: [ ^ #() ].
	(self is: anObject kindOf: Dictionary) ifTrue: [ ^ anObject keys asArray , anObject values asArray ].
	^ anObject asArray
]

{ #category : #applying }
TesseraObjectCodec >> classForOid: aClassOid [
	"The class of the home's configuration that aClassOid names (classOidOf:). One that it does not name, but the image has, is named in the error: a home whose log holds an object of it opens once its configuration names it."
	^ classes at: aClassOid ifAbsent: [ | unnamed |
		unnamed := TesseraObject allSubclasses detect: [ :each | (self class classOidOf: each) = aClassOid ] ifNone: [ nil ].
		TesseraEncodingError new signal: (unnamed
			ifNil: [ 'no class of the home, nor of this image, has the class OID ' , (TesseraTce hexOf: aClassOid) ]
			ifNotNil: [ 'the home holds an object of ' , unnamed name , ', which its configuration does not name' ]) ]
]

{ #category : #encoding }
TesseraObjectCodec >> collectionVersionOf: aCollection oid: anOid [
	| bytes |
	bytes := aCollection isKindOf: ByteBuffer.
	^ TesseraObjectVersions
		oid: anOid
		classOid: (self class classOidOf: (Behavior classOf: aCollection))
		shape: 1
		immutable: (table isImmutable: aCollection)
		format: (bytes ifTrue: [ 2 ] ifFalse: [ 1 ])
		named: Dictionary new
		indexed: (bytes ifTrue: [ aCollection asByteArray ] ifFalse: [ self indexedOf: aCollection ])
]

{ #category : #encoding }
TesseraObjectCodec >> fieldStructureOf: aValue [
	"A field's structure: a persistent object of the home or a stand-in held in a field is a stored reference [6, oid] (TESSERA §1.1.1; ADR-T01 D.1), and so is a staged copy of another home's object (foreign; §1.2 rule 7), a value its R2 form."
	| class |
	class := Behavior classOf: aValue.
	(class == UndefinedObject or: [ class == SmallInteger ]) ifTrue: [
		budget ifNotNil: [ budget take: 1 ].
		^ aValue ].
	(self isValueClass: class) ifTrue: [
		^ budget isNil ifTrue: [ TesseraValues structureOf: aValue ] ifFalse: [ TesseraValues structureOf: aValue within: budget ] ].
	(self isForeign: aValue) ifTrue: [ ^ { 6. foreign at: aValue } ].
	(self isStandIn: aValue) ifTrue: [
		aValue timeline = timeline ifFalse: [ ^ TesseraEncodingError new signal: 'a field names no timeline: a home cannot keep a reference to an object of another one' ].
		^ { 6. aValue oid } ].
	(self isPersistent: aValue) ifTrue: [ ^ { 6. self oidOfRegistered: aValue } ].
	^ TesseraEncodingError new signal: 'a home cannot persist a ' , (TesseraValues classNameOf: aValue)
]

{ #category : #encoding }
TesseraObjectCodec >> within: aBudget do: aBlock [
	"What aBlock answers; aBudget counts the values of every version it has me make."
	budget := aBudget.
	^ aBlock ensure: [ budget := nil ]
]

{ #category : #applying }
TesseraObjectCodec >> fill: anObject from: aVersion [
	(self is: anObject kindOf: TesseraObject) ifTrue: [ ^ self fillNamed: anObject from: aVersion ].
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
	"A Set and a Dictionary get a table of the size that their contents ask for, as at a replica that is rebuilt: one that was large once would be walked at that cost for ever."
	(self isHashed: aCollection)
		ifTrue: [ aCollection tesseraTake: (Array new: (TesseraKeyTable capacityFor: ((self is: aCollection kindOf: Dictionary) ifTrue: [ someStructures size // 2 ] ifFalse: [ someStructures size ]))) tally: 0 ]
		ifFalse: [ aCollection removeAll ].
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
	named size = (Behavior allInstanceVariableNamesOf: (Behavior classOf: anObject)) size ifFalse: [ ^ TesseraEncodingError new signal: 'a version of ' , (TesseraValues classNameOf: anObject) , ' with another shape' ].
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
	"Whether anObject is one of the home's own persistent objects: a resident or a kernel collection — never a stand-in, which names an object of its home by its OID (ADR-T01 D.1), nor a staged copy of another home's object (isForeign:). Told by its class, read without a message to it (is:kindOf:, isValue:)."
	| class |
	(self isValue: anObject) ifTrue: [ ^ false ].
	(self isStandIn: anObject) ifTrue: [ ^ false ].
	(self isForeign: anObject) ifTrue: [ ^ false ].
	(self is: anObject kindOf: TesseraObject) ifTrue: [ ^ true ].
	class := Behavior classOf: anObject.
	^ self class kernelCollectionClasses anySatisfy: [ :each | each == class ]
]

{ #category : #encoding }
TesseraObjectCodec >> namedVersionOf: anObject oid: anOid [
	"The version of a resident. An object of a class that the home's configuration does not name has none: no replica could make it again from the entry (classForOid:), and a home that had committed one would apply nothing any more (T83)."
	| named classOid |
	classOid := self class classOidOf: (Behavior classOf: anObject).
	(classes includesKey: classOid) ifFalse: [ ^ TesseraEncodingError new signal: 'a home cannot persist a ' , (TesseraValues classNameOf: anObject) , ': its configuration does not name the class' ].
	named := Dictionary new.
	1 to: (Behavior allInstanceVariableNamesOf: (Behavior classOf: anObject)) size do: [ :i | named at: i put: (self fieldStructureOf: (anObject instVarAt: i)) ].
	^ TesseraObjectVersions oid: anOid classOid: classOid shape: 1 immutable: (table isImmutable: anObject) format: 0 named: named indexed: nil
]

{ #category : #applying }
TesseraObjectCodec >> newInstanceOf: aClass size: aSize [
	"A new object of aClass: a kernel collection of aSize, or a resident by basicNew, which a class of a home may not define on its class side (walkClassSelectors). Compared by the kernel's classes' ==, never aClass's."
	Array == aClass ifTrue: [ ^ Array new: aSize ].
	ByteBuffer == aClass ifTrue: [ ^ ByteBuffer new: aSize ].
	(OrderedCollection == aClass or: [ Set == aClass or: [ Dictionary == aClass ] ]) ifTrue: [ ^ aClass new ].
	^ aClass basicNew
]

{ #category : #applying }
TesseraObjectCodec >> newInstanceOf: aClass size: aSize oid: anOid [
	"newInstanceOf:size: for the object of anOid: a resident has the OID's identity hash, at every replica, after every recovery and in a staged copy (ADR-T01 B.4); a collection, which is private to its home, has one of this image's."
	(self class kernelCollectionClasses anySatisfy: [ :each | each == aClass ]) ifTrue: [ ^ self newInstanceOf: aClass size: aSize ].
	^ aClass privateNewWithOid: anOid
]

{ #category : #applying }
TesseraObjectCodec >> objectFor: aVersion [
	"The table's object of aVersion's OID, or a new, empty one of its class, registered."
	| oid indexed |
	oid := TesseraObjectVersions oidOf: aVersion.
	(table objectAt: oid) ifNotNil: [ :found | ^ found ].
	indexed := TesseraObjectVersions indexedOf: aVersion.
	^ table
		register: (self newInstanceOf: (self classForOid: (TesseraObjectVersions classOidOf: aVersion)) size: (indexed ifNil: [ 0 ] ifNotNil: [ :some | some size ]) oid: oid)
		as: oid;
		objectAt: oid
]

{ #category : #encoding }
TesseraObjectCodec >> oidOfRegistered: anObject [
	^ (table oidOf: anObject) ifNil: [ TesseraEncodingError new signal: 'a ' , (TesseraValues classNameOf: anObject) , ' the home has not published' ]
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
		(self identitiesIn: next) do: [ :child |
			((self isPersistent: child) and: [ (seen includes: child) not and: [ (table includes: child) not ] ]) ifTrue: [
				seen add: child.
				found add: child.
				queue add: child ] ] ].
	^ found asArray
]

{ #category : #initialization }
TesseraObjectCodec >> setTimeline: aTimeline [
	timeline := aTimeline
]

{ #category : #initialization }
TesseraObjectCodec >> setTable: aTable classes: someClasses [
	table := aTable.
	timeline := 1.
	classes := Dictionary new.
	(someClasses , self class kernelCollectionClasses) do: [ :each | classes at: (self class classOidOf: each) put: each ].
	self class commonClasses , classes values do: [ :each | self isValueClass: each ]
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
	"A field's value: a value, an object of the home, or, for a stored reference to an object of another home, its stand-in in the home's timeline, == to every other stand-in of the object. Its class is TesseraObject, since a field names an object by its OID alone (§1.1.1) and only its own home knows the class. A reference to an OID of the home under which nothing is published is a stand-in too, since a turn may store one (§1.1.2); it becomes the object once one is published there (holdersAwaiting:)."
	| oid |
	(aStructure isArray and: [ aStructure notEmpty and: [ aStructure first = 6 ] ]) ifFalse: [ ^ TesseraValues valueOf: aStructure ].
	oid := aStructure at: 2.
	(table isOwnOid: oid) ifTrue: [
		(table objectAt: oid) ifNotNil: [ :resident | ^ resident ].
		self await: oid ].
	^ RemoteStandIn for: TesseraObject oid: oid timeline: timeline
]

{ #category : #encoding }
TesseraObjectCodec >> versionOf: anObject [
	| oid |
	oid := self oidOfRegistered: anObject.
	(self is: anObject kindOf: TesseraObject) ifTrue: [ ^ self namedVersionOf: anObject oid: oid ].
	^ self collectionVersionOf: anObject oid: oid
]

{ #category : #testing }
TesseraObjectCodec >> isStandIn: anObject [
	"A stand-in answers isRemote itself, from RemoteStandIn's own methods (ADR-T01 D.3); a resident answers isRemote false — and a class of a home may not define isRemote (walkSelectors), so that the send runs no application method."
	^ (self is: anObject kindOf: RemoteObject) and: [ anObject isRemote ]
]

{ #category : #copying }
TesseraObjectCodec >> copyGraphOf: anObject sharing: aBlock [
	"copyGraphOf:sharing:counting:, and nobody counts."
	^ self copyGraphOf: anObject sharing: aBlock counting: [ :each | nil ]
]

{ #category : #immutability }
TesseraObjectCodec >> copyGraphOf: anObject sharing: aBlock counting: aCounter [
	"A copy of the persistent object anObject and of every persistent object it reaches through objects copied, each a new object of its class whose children are the copies; a child that is no persistent object (a value), or for which aBlock answers true (a part to share), is the child itself (§1.1.3, deeplyImmutableCopy). The Sets and the Dictionaries are filled last, as fillAll:into: fills them. aCounter is given each object before its copy is made, and may signal. Answers { the copy of anObject. every copy, in the order made. the residents whose own hash was asked to place keys in them }."
	| copies order queue fill |
	copies := IdentityDictionary new.
	order := OrderedCollection new.
	queue := OrderedCollection new.
	aCounter value: anObject.
	copies at: anObject put: (self emptyCopyOf: anObject).
	order add: anObject.
	queue add: anObject.
	[ queue isEmpty ] whileFalse: [ | next |
		next := queue removeFirst.
		(self identitiesIn: next) do: [ :child |
			((self isPersistent: child) and: [ (copies includesKey: child) not and: [ (aBlock value: child) not ] ]) ifTrue: [
				aCounter value: child.
				copies at: child put: (self emptyCopyOf: child).
				order add: child.
				queue add: child ] ] ].
	(order reject: [ :each | self isHashed: each ]) do: [ :each | self fillCopy: (copies at: each) of: each from: copies ].
	fill := TesseraHashedFill on: self.
	(order select: [ :each | self isHashed: each ]) do: [ :each | | slots |
		slots := (self is: each kindOf: Dictionary) ifTrue: [ each associations ] ifFalse: [ each asArray ].
		fill add: (copies at: each) slots: (self copiesOf: slots in: each from: copies) keys: (self keysOf: slots in: each) ].
	fill fill.
	^ { copies at: anObject. (order collect: [ :each | copies at: each ]) asArray. fill asked }
]

{ #category : #copying }
TesseraObjectCodec >> emptyCopyOf: anObject [
	"A new, empty object of anObject's class (read without a message to it), of its size where the class is indexed."
	(self is: anObject kindOf: TesseraObject) ifTrue: [ ^ self newInstanceOf: (Behavior classOf: anObject) size: 0 ].
	^ self newInstanceOf: (Behavior classOf: anObject) size: anObject size
]

{ #category : #copying }
TesseraObjectCodec >> fillCopy: aCopy of: anOriginal from: someCopies [
	"Fill aCopy with anOriginal's children, each its copy in someCopies or, if it has none, itself; told by anOriginal's class, read without a message to it."
	| mapped |
	mapped := [ :each | someCopies at: each ifAbsent: [ each ] ].
	(self is: anOriginal kindOf: TesseraObject) ifTrue: [
		1 to: (Behavior allInstanceVariableNamesOf: (Behavior classOf: anOriginal)) size do: [ :i | aCopy instVarAt: i put: (mapped value: (anOriginal instVarAt: i)) ].
		^ aCopy ].
	(self is: anOriginal kindOf: ByteBuffer) ifTrue: [ ^ self fillBytes: aCopy from: anOriginal asByteArray ].
	Array == (Behavior classOf: anOriginal) ifTrue: [
		1 to: anOriginal size do: [ :i | aCopy at: i put: (mapped value: (anOriginal at: i)) ].
		^ aCopy ].
	anOriginal do: [ :each | aCopy add: (mapped value: each) ].
	^ aCopy
]

{ #category : #storage }
TesseraObjectCodec >> storageOf: aCollection [
	"What holds the elements of a kernel collection of the home — an OrderedCollection's or a hashed collection's array —: the objects it reaches through its slots, named and indexed, that are neither values nor objects of the table nor stand-ins, in the order found; none for an Array or a ByteBuffer, which hold their elements themselves. A store into one of them changes the collection without writing it (TesseraHomeTable ownerOfStorage:, TesseraHome writtenPublished)."
	| queue marked found |
	queue := OrderedCollection with: aCollection.
	marked := IdentitySet with: aCollection.
	found := OrderedCollection new.
	[ queue isEmpty ] whileFalse: [
		(self slotsOf: queue removeFirst) do: [ :each |
			(each isValue or: [ (self isStandIn: each) or: [ (marked includes: each) or: [ table includes: each ] ] ]) ifFalse: [
				marked add: each.
				found add: each.
				queue add: each ] ] ].
	^ found asArray
]

{ #category : #storage }
TesseraObjectCodec >> slotsOf: anObject [
	"What anObject holds in its named and its indexed slots; nothing for a byte object, whose slots hold bytes. Read by number: what comes here is a kernel collection of the home or its storage, and no kernel class changes its variables while its objects exist (Foundation §28.3; PackageManager refuses it). An object of an ordinary class, which can, is never persisted (fieldStructureOf:)."
	| named |
	(self is: anObject kindOf: ByteBuffer) ifTrue: [ ^ #() ].
	named := (1 to: (Behavior allInstanceVariableNamesOf: (Behavior classOf: anObject)) size) collect: [ :i | anObject instVarAt: i ].
	^ named asArray , ((1 to: anObject basicSize) collect: [ :i | anObject basicAt: i ]) asArray
]

{ #category : #testing }
TesseraObjectCodec >> is: anObject kindOf: aClass [
	"Whether anObject's class is aClass or inherits from it, read without a message to anObject or to its class (Behavior classOf:, superclassOf:): the home walks a turn's objects with its step limit paused, where no method of an application's class may run (T47; main's review of the pause)."
	| var class |
	class := Behavior classOf: anObject.
	[ nil == class ] whileFalse: [
		aClass == class ifTrue: [ ^ true ].
		class := Behavior superclassOf: class ].
	^ false
]

{ #category : #testing }
TesseraObjectCodec >> isValue: anObject [
	"Whether anObject is a value, told by its class (isValueClass: of Behavior classOf:), without a message to it."
	^ self isValueClass: (Behavior classOf: anObject)
]

{ #category : #testing }
TesseraObjectCodec >> isValueClass: aClass [
	"Whether aClass's instances are values (Behavior isValueClass:), asked of each class once: a class keeps its superclass for as long as it is there (Foundation §28.6.1: another superclass takes a new version, which is another class). Every field of an object is asked this, several times in a turn."
	valueClasses ifNil: [ valueClasses := IdentityDictionary new ].
	^ valueClasses at: aClass ifAbsent: [ valueClasses at: aClass put: (Behavior isValueClass: aClass) ]
]

{ #category : #testing }
TesseraObjectCodec >> identitiesIn: anObject [
	"The children of anObject (childrenOf:) that are no values, in their order: of them alone anything is asked when objects are found, frozen and copied. Most fields hold values, and neighbours mostly one of the same class as the one before, so a value's class is looked up where it differs from the last one's."
	| found var last |
	found := OrderedCollection new.
	last := nil.
	(self childrenOf: anObject) do: [ :child | | class |
		class := Behavior classOf: child.
		class == last ifFalse: [
			(self isValueClass: class) ifTrue: [ last := class ] ifFalse: [ found add: child ] ] ].
	^ found
]

{ #category : #walking }
TesseraObjectCodec class >> walkSelectors [
	"What the home's walk over a turn's objects — publication, freezing, copying, their snapshots — sends to a resident, an object of a class of the home, where no send-free form exists: the identity tables' identityHash and ==, isRemote (a stand-in answers it from the kernel), and the slots' instVarAt: and instVarAt:put:. The walk runs with the turn's step limit paused (T47), so a class of a home may not define them (overridesOf:; TesseraHome open refuses such a class): no method of an application then runs uncounted. Everything else the walk asks of an object's class it reads without a message (Behavior classOf:, superclassOf:, allInstanceVariableNamesOf:, isValueClass:)."
	^ #(#identityHash #== #isRemote #instVarAt: #instVarAt:put:)
]

{ #category : #walking }
TesseraObjectCodec class >> walkClassSelectors [
	"What the walk sends to a class of the home itself: basicNew, for a copy (deeplyImmutableCopy), and privateNewWithOid:, for an object whose OID is known."
	^ #(#basicNew #privateNewWithOid:)
]

{ #category : #walking }
TesseraObjectCodec class >> overridesOf: aClass [
	"The selectors of walkSelectors (instance side) and walkClassSelectors (class side) that aClass, or a superclass of it below TesseraObject, defines; read without a message to the classes (Behavior includesSelector:in:, superclassOf:, classSideOf:)."
	| found var class |
	found := OrderedCollection new.
	class := aClass.
	[ nil == class or: [ TesseraObject == class ] ] whileFalse: [
		self walkSelectors do: [ :each | (Behavior includesSelector: each in: class) ifTrue: [ found add: each ] ].
		self walkClassSelectors do: [ :each | (Behavior includesSelector: each in: (Behavior classSideOf: class)) ifTrue: [ found add: each ] ].
		class := Behavior superclassOf: class ].
	^ found asArray
]

{ #category : #initialization }
TesseraObjectCodec >> hashBounds: aBlockOrNil [
	"From now on a key's hash that a class of the application defines is asked within aBlockOrNil: it is given a block to evaluate, and how many keys are placed in it and things read for that. nil: within none (TesseraHashedFill placeLate:)."
	hashBounds := aBlockOrNil
]

{ #category : #accessing }
TesseraObjectCodec >> askingHashesOf: aCount during: aBlock [
	"aBlock, in which classes of the application are asked for the hash of keys, aCount of them and of the things that they read together, within the bounds that I was given for it (hashBounds:)."
	^ hashBounds isNil ifTrue: [ aBlock value ] ifFalse: [ hashBounds value: aBlock value: aCount ]
]

{ #category : #immutability }
TesseraObjectCodec >> leastEncodedSizeOf: anObject [
	"How many bytes edition 18's R3 writes for the persistent object anObject at the least, told without writing it and without a message to it: 40 for the version's own parts, and one for each thing that it holds, a key and its value being two, or each byte."
	| class |
	class := Behavior classOf: anObject.
	(self is: anObject kindOf: TesseraObject) ifTrue: [ ^ 40 + (Behavior allInstanceVariableNamesOf: class) size ].
	^ 40 + ((self is: anObject kindOf: Dictionary) ifTrue: [ anObject size * 2 ] ifFalse: [ anObject size ])
]

{ #category : #accessing }
TesseraObjectCodec >> foreign: anIdentityDictionaryOrNil [
	"While a turn runs, the map from the staged copies it may hold to the OIDs of the objects they copy, filled as the turn makes them (TesseraTurn foreign); nil once it is over."
	foreign := anIdentityDictionaryOrNil
]

{ #category : #testing }
TesseraObjectCodec >> isForeign: anObject [
	"Whether anObject is a staged copy of another home's object that the running turn may hold (foreign:)."
	^ foreign notNil and: [ foreign includesKey: anObject ]
]

{ #category : #testing }
TesseraObjectCodec >> oidOfForeign: anObject [
	"The OID of the other home's object that anObject, a staged copy the running turn may hold, copies, or nil (foreign:)."
	foreign ifNil: [ ^ nil ].
	^ foreign at: anObject ifAbsent: [ nil ]
]

{ #category : #copying }
TesseraObjectCodec >> copiesOf: someSlots in: aCollection from: someCopies [
	"The slots of aCollection's copy: someSlots, its own, with the copies of what they hold."
	| mapped |
	mapped := [ :each | someCopies at: each ifAbsent: [ each ] ].
	(self is: aCollection kindOf: Dictionary) ifFalse: [ ^ someSlots collect: mapped ].
	^ someSlots collect: [ :each | Association key: (mapped value: each key) value: (mapped value: each value) ]
]
