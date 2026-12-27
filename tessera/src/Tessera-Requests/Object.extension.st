Extension { #name : #Object }

{ #category : #'*Tessera-Requests' }
Object >> publishDeeplyImmutable [
	"TESSERA §1.1.3: inside a turn, freeze the receiver and the temporaries it reaches and publish them with the turn, deeply immutable, or answer the receiver unchanged if it is deeply immutable already; a published mutable receiver aborts the turn with Rejected(ImmutabilityViolation). A value is deeply immutable as it is. Outside a turn, TesseraMutationRequiresRequest (§1.1.4). Answers the receiver."
	self isValue ifTrue: [ ^ self ].
	^ (TesseraTurn ask: (TesseraImmutability kind: #publish object: self))
		ifNil: [ TesseraMutationRequiresRequest new signal: 'publishDeeplyImmutable outside a turn (TESSERA §1.1.3, §1.1.4)' ]
]

{ #category : #'*Tessera-Requests' }
Object >> deeplyImmutableCopy [
	"TESSERA §1.1.3: inside a turn, a copy of the receiver and of everything it reaches under new OIDs, sharing the parts that are deeply immutable already, frozen and published with the turn; a deeply immutable receiver is its own copy. Outside a turn, TesseraMutationRequiresRequest (§1.1.4)."
	self isValue ifTrue: [ ^ self ].
	^ (TesseraTurn ask: (TesseraImmutability kind: #copy object: self))
		ifNil: [ TesseraMutationRequiresRequest new signal: 'deeplyImmutableCopy outside a turn (TESSERA §1.1.3, §1.1.4)' ]
]

{ #category : #'*Tessera-Requests' }
Object >> isDeeplyImmutable [
	"TESSERA §1.1.3's flag test: whether the receiver was published with the immutable flag, or frozen earlier in the running turn, answered from its publication record and from nothing it holds; a value is deeply immutable. A stand-in forwards it to its object's home, as a strict query outside a turn. Outside any home, only a value is."
	self isValue ifTrue: [ ^ true ].
	^ (TesseraTurn ask: (TesseraImmutability kind: #test object: self)) ifNil: [ false ]
]
