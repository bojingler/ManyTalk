"I name the code of a clean block (decision T22; TESSERA edition 16 R2's block value, R4's code identity; ADR-T01 G item 1), class side only and pure. A block's code identity is H of the canonical encoding of the port's record [67, className, isMeta, selector, disassembly, blockIndex]: the name of the instance side of its home method's class and the method's side, the method's selector and its disassembly (CompiledMethod >> disassembly: canonical, no address, the same under both compilers and without sources; hood item H10), each as UTF-8 bytes, and the block's index among the method's blocks, from 1. requestBlockOf: describes a block for a request — its value of kind 9, whose inputs are its copied values in manifest order, its locator { identity. className. isMeta. selector. blockIndex }, which travels beside the binding (TesseraAttempt code), and the captured values. blockFor:locators: is the home's side: it finds the method a locator names, and answers it with the block's index only when that block is clean, takes as many inputs, and has the identity the binding carries; a locator is trusted to find code, never to name it."
Class {
	#name : #TesseraCode,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Homes'
}

{ #category : #homes }
TesseraCode class >> blockFor: aBlockStructure locators: someLocators [
	"{ compiled method. block index } of a block value [9, identity, inputs] whose code one of someLocators names, when that block of this image is clean, takes as many inputs and has the identity carried; nil otherwise."
	| identity locator method index |
	identity := aBlockStructure at: 2.
	locator := someLocators detect: [ :each | each isArray and: [ each size = 5 and: [ each first = identity ] ] ] ifNone: [ nil ].
	locator ifNil: [ ^ nil ].
	method := self methodNamed: (locator at: 2) meta: (locator at: 3) selector: (locator at: 4).
	index := locator at: 5.
	(method notNil and: [ index isInteger and: [ method isCleanBlockAt: index ] ]) ifFalse: [ ^ nil ].
	(method blocks at: index) captureManifest immutableBindingNames size = (aBlockStructure at: 3) size ifFalse: [ ^ nil ].
	(self identityOf: method blockIndex: index) = identity ifFalse: [ ^ nil ].
	^ { method. index }
]

{ #category : #identities }
TesseraCode class >> descriptionOf: aCompiledMethod blockIndex: anInteger [
	"The port's record 67 of the block at anInteger of aCompiledMethod (T22)."
	| class |
	class := aCompiledMethod methodClass.
	^ { 67.
		(Behavior nameOf: (Behavior instanceSideOf: class)) asString utf8Encoded.
		Behavior isMeta: class.
		aCompiledMethod selector asString utf8Encoded.
		aCompiledMethod disassembly utf8Encoded.
		anInteger }
]

{ #category : #identities }
TesseraCode class >> identityOf: aCompiledMethod blockIndex: anInteger [
	"The block's code identity, 48 bytes: H(TCE(record 67))."
	^ TesseraRecords digestOf: (self descriptionOf: aCompiledMethod blockIndex: anInteger)
]

{ #category : #identities }
TesseraCode class >> locatorOf: aCompiledMethod blockIndex: anInteger identity: someBytes [
	"What lets a home find the block's code: { identity. className. isMeta. selector. blockIndex }, read-only."
	| class |
	class := aCompiledMethod methodClass.
	^ { someBytes. (Behavior nameOf: (Behavior instanceSideOf: class)) asSymbol. Behavior isMeta: class. aCompiledMethod selector. anInteger } asReadOnlyCopy
]

{ #category : #homes }
TesseraCode class >> methodNamed: aClassName meta: aBoolean selector: aSelector [
	"The compiled method a locator names, or nil."
	| class side |
	class := Smalltalk at: aClassName ifAbsent: [ nil ].
	(class isKindOf: Behavior) ifFalse: [ ^ nil ].
	side := aBoolean == true ifTrue: [ Behavior classSideOf: class ] ifFalse: [ class ].
	^ side compiledMethodAt: aSelector ifAbsent: [ nil ]
]

{ #category : #requests }
TesseraCode class >> requestBlockOf: aBlock [
	"{ aBlock as a value of kind 9. its locator. its captured values } for a request; CleanBlockError for a block that is not clean, TesseraEncodingError for a captured value that is no value of R2."
	| parts identity |
	parts := aBlock cleanParts.
	identity := self identityOf: parts first blockIndex: (parts at: 2).
	^ { TesseraBlockValue codeIdentity: identity inputs: (parts at: 3).
		self locatorOf: parts first blockIndex: (parts at: 2) identity: identity.
		parts at: 3 }
]
