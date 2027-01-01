"I map ManyTalk's values onto TESSERA's values of edition 18, R2, and back, class side only and pure: nil, false, true and an Integer (of magnitude below 2^4096) are themselves; a Float is itself, the port's float type (T12); a Character is [1, codePoint]; a String [2, its UTF-8 bytes] and a Symbol [3, its UTF-8 bytes]; a ByteArray [4, bytes]; an Array a tuple [5, [value, ...]], answered back read-only, as R2 materializes a tuple frozen; a LiteralArray, the value that an array literal is, [64, [value, ...]], a kind of the port's edition (section 7; T74), answered back as itself; the reference values TesseraStoredReference, TesseraQualifiedReference and TesseraVersionReference and a TesseraBlockValue their structures [6, oid], [7, timeline, oid], [8, timeline, oid, revision] and [9, codeIdentity, inputs]. Anything else has no form in R2 yet: the port's edition adds data types as they are needed (T6). A structure that names no kind, or a kind with the wrong fields, is refused with TesseraEncodingError. Edition 18's String is a byte string; mine are UTF-8, so bytes that are not UTF-8 are refused as a String."
Class {
	#name : #TesseraValues,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Encoding'
}

{ #category : #decoding }
TesseraValues class >> bytesOf: aStructure [
	| bytes |
	bytes := self field: 2 of: aStructure size: 2.
	bytes class == ByteArray ifFalse: [ ^ self refuse: 'kind ' , aStructure first printString , ' without a byte string' ].
	^ bytes
]

{ #category : #decoding }
TesseraValues class >> characterOf: aStructure [
	| code |
	code := self field: 2 of: aStructure size: 2.
	(code isInteger and: [ code >= 0 and: [ code <= 1114111 ] ]) ifFalse: [ ^ self refuse: 'a code point outside 0 to 0x10FFFF' ].
	^ Character value: code
]

{ #category : #decoding }
TesseraValues class >> decode: aByteArray [
	^ self valueOf: (TesseraTce decode: aByteArray)
]

{ #category : #encoding }
TesseraValues class >> encode: aValue [
	^ TesseraTce encode: (self structureOf: aValue)
]

{ #category : #decoding }
TesseraValues class >> field: anIndex of: aStructure size: aSize [
	aStructure size = aSize ifFalse: [ ^ self refuse: 'kind ' , aStructure first printString , ' with ' , aStructure size printString , ' elements' ].
	^ aStructure at: anIndex
]

{ #category : #decoding }
TesseraValues class >> literalOf: aStructure [
	"The array literal of kind 64 (edition.md, section 7): its elements are what a literal may hold — a tuple, a reference or a block among them is refused."
	| structures elements |
	structures := self field: 2 of: aStructure size: 2.
	structures isArray ifFalse: [ ^ self refuse: 'an array literal without an array' ].
	elements := (structures collect: [ :each | self valueOf: each ]) asArray.
	^ [ LiteralArray withAll: elements ] on: ValueConstructionError do: [ :e | e return: (self refuse: 'an array literal that holds what no literal may') ]
]

{ #category : #decoding }
TesseraValues class >> isText: someBytes [
	"Whether someBytes are UTF-8. The kernel puts U+FFFD in the place of what is not and signals nothing, so the text is written again and compared."
	^ someBytes utf8Decoded utf8Encoded = someBytes
]

{ #category : #errors }
TesseraValues class >> refuse: aString [
	^ TesseraEncodingError new signal: 'R2 refuses: ' , aString
]

{ #category : #decoding }
TesseraValues class >> stringOf: aStructure [
	| bytes |
	bytes := self bytesOf: aStructure.
	(self isText: bytes) ifFalse: [ ^ self refuse: 'a String whose bytes are not UTF-8' ].
	^ bytes utf8Decoded
]

{ #category : #encoding }
TesseraValues class >> structureOf: aValue [
	"The R2 structure of aValue, which takes no more bytes than a transition may (TesseraProfile transitionBound), the most that any record holds."
	^ self structureOf: aValue within: (TesseraByteBudget of: TesseraProfile transitionBound)
]

{ #category : #encoding }
TesseraValues class >> structureOf: aValue within: aBudget [
	"The R2 structure of aValue, its bytes counted in aBudget. It nests within R1's bound by itself; what will hold it bounds the rest as it is encoded (TesseraTce encode:under:)."
	^ self structureOf: aValue depth: 1 within: aBudget
]

{ #category : #encoding }
TesseraValues class >> structureOf: aValue depth: anInteger within: aBudget [
	"The R2 structure of aValue, which stands anInteger deep, or TesseraEncodingBoundError past the bounds of R1; so an Array that holds itself, which nests without end, is refused and not followed. aBudget counts what the encoding takes at least and stops a value that holds the same parts over and over (TesseraByteBudget). What aValue is, is told by its class, read without a message to it (Behavior classOf:): an instance of a subclass of Array, or of a class of the application that answers true to isNil, isString or isArray, would arrive as the nil, the String or the plain Array that it is not, and is refused as any other object is; and a stand-in would send most messages to its home. A stand-in is its live reference [7, timeline, oid] (ADR-T01 D.1), by selectors it answers itself (D.3). A resident has no R2 form: it never leaves its home (B.3). Of the port's own classes four have a structure of theirs (structuredClasses)."
	| class |
	nil == aValue ifTrue: [ aBudget take: 1. ^ nil ].
	(true == aValue or: [ false == aValue ]) ifTrue: [ aBudget take: 1. ^ aValue ].
	class := Behavior classOf: aValue.
	class == SmallInteger ifTrue: [ aBudget take: 1. ^ aValue ].
	class == LargeInteger ifTrue: [
		aBudget take: 1.
		aValue abs < (1 bitShift: 4096) ifFalse: [ ^ TesseraTce refuseBound: 'an Integer of magnitude 2^4096 or more' ].
		^ aValue ].
	class == Float ifTrue: [ aBudget take: 9. ^ aValue ].
	(self is: aValue kindOf: RemoteObject) ifTrue: [
		aValue isRemote ifFalse: [ ^ self refuse: 'a resident of a home, which never leaves it' ].
		TesseraTce checkDepth: anInteger.
		aBudget take: 20.
		^ { 7. aValue timeline. aValue oid } ].
	TesseraTce checkDepth: anInteger.
	aBudget take: 3.
	class == Character ifTrue: [ ^ { 1. aValue asInteger } ].
	class == Symbol ifTrue: [ aBudget take: aValue size. ^ { 3. aValue utf8Encoded } ].
	class == String ifTrue: [ aBudget take: aValue size. ^ { 2. aValue utf8Encoded } ].
	class == ByteArray ifTrue: [ aBudget take: aValue size. ^ { 4. aValue } ].
	class == LiteralArray ifTrue: [
		TesseraTce checkDepth: anInteger + 1.
		^ { 64. (aValue collect: [ :each | self structureOf: each depth: anInteger + 2 within: aBudget ]) } ].
	class == Array ifTrue: [
		TesseraTce checkDepth: anInteger + 1.
		^ { 5. (aValue collect: [ :each | self structureOf: each depth: anInteger + 2 within: aBudget ]) asArray } ].
	(self structuredClasses anySatisfy: [ :each | each == class ]) ifTrue: [ ^ aValue tesseraStructure ].
	^ self refuse: 'no form in R2 for a ' , (self classNameOf: aValue)
]

{ #category : #decoding }
TesseraValues class >> tupleOf: aStructure [
	| elements |
	elements := self field: 2 of: aStructure size: 2.
	elements isArray ifFalse: [ ^ self refuse: 'a tuple without an array' ].
	^ (elements collect: [ :each | self valueOf: each ]) asArray asReadOnlyCopy
]

{ #category : #decoding }
TesseraValues class >> valueOf: aStructure [
	"The ManyTalk value of an R2 structure."
	| kind |
	aStructure isNil ifTrue: [ ^ nil ].
	(aStructure == true or: [ aStructure == false ]) ifTrue: [ ^ aStructure ].
	aStructure class == SmallInteger ifTrue: [ ^ aStructure ].
	aStructure isInteger ifTrue: [
		aStructure abs < (1 bitShift: 4096) ifFalse: [ ^ self refuse: 'an Integer of magnitude 2^4096 or more' ].
		^ aStructure ].
	(aStructure isKindOf: Float) ifTrue: [ ^ aStructure ].
	(aStructure isArray and: [ aStructure notEmpty and: [ aStructure first isInteger ] ])
		ifFalse: [ ^ self refuse: 'not a value of R2' ].
	kind := aStructure first.
	kind = 1 ifTrue: [ ^ self characterOf: aStructure ].
	kind = 2 ifTrue: [ ^ self stringOf: aStructure ].
	kind = 3 ifTrue: [ ^ (self stringOf: aStructure) asSymbol ].
	kind = 4 ifTrue: [ ^ self bytesOf: aStructure ].
	kind = 5 ifTrue: [ ^ self tupleOf: aStructure ].
	kind = 6 ifTrue: [ ^ TesseraStoredReference oid: (self field: 2 of: aStructure size: 2) ].
	kind = 7 ifTrue: [ ^ TesseraQualifiedReference timeline: (self field: 2 of: aStructure size: 3) oid: (aStructure at: 3) ].
	kind = 8 ifTrue: [
		^ TesseraVersionReference
			timeline: (self field: 2 of: aStructure size: 4)
			oid: (aStructure at: 3)
			revision: (aStructure at: 4) ].
	^ self valueOfKind: kind structure: aStructure
]

{ #category : #decoding }
TesseraValues class >> valueOfKind: aKind structure: aStructure [
	"Kind 9, a block by its code identity with its captured inputs, and 64, the port's array literal; any other kind is refused."
	| inputs |
	aKind = 64 ifTrue: [ ^ self literalOf: aStructure ].
	aKind = 9 ifFalse: [ ^ self refuse: 'no value kind ' , aKind printString ].
	inputs := self field: 3 of: aStructure size: 3.
	inputs isArray ifFalse: [ ^ self refuse: 'a block without an array of inputs' ].
	inputs do: [ :each | self valueOf: each ].
	^ TesseraBlockValue codeIdentity: (aStructure at: 2) inputStructures: inputs
]

{ #category : #testing }
TesseraValues class >> classNameOf: anObject [
	"The name of anObject's class, a Symbol, read without a message to anObject or to its class (Behavior classOf:, nameOf:): an application's class may override class, and its class side name. For whatever a home or a caller has to say of an object that it refuses, or that it answers."
	^ (Behavior nameOf: (Behavior classOf: anObject)) asSymbol
]

{ #category : #testing }
TesseraValues class >> is: anObject kindOf: aClass [
	"Whether anObject's class is aClass or inherits from it, read without a message to anObject or to its class, as TesseraObjectCodec is:kindOf: does it for a home."
	| var class |
	class := Behavior classOf: anObject.
	[ nil == class ] whileFalse: [
		aClass == class ifTrue: [ ^ true ].
		class := Behavior superclassOf: class ].
	^ false
]

{ #category : #values }
TesseraValues class >> structuredClasses [
	"The port's own classes whose instances answer their R2 structure themselves (tesseraStructure): an application's class that has a method of that name has none."
	^ { TesseraQualifiedReference. TesseraVersionReference. TesseraStoredReference. TesseraBlockValue }
]
