Extension { #name : #Object }

{ #category : #'*Tessera-Requests' }
Object >> publishDeeplyImmutable [
	"TESSERA §1.1.3: inside a turn, freeze the receiver and the temporaries it reaches and publish them with the turn, deeply immutable, or answer the receiver unchanged if it is deeply immutable already; a published mutable receiver aborts the turn with Rejected(ImmutabilityViolation). A value is as immutable as the identity objects it holds: the message goes to each of them (TesseraHeldObjects), and most values hold none. Outside a turn, TesseraMutationRequiresRequest (§1.1.4). Answers the receiver."
	self isValue ifTrue: [
		(TesseraHeldObjects of: self) do: [ :each | each publishDeeplyImmutable ].
		^ self ].
	^ (TesseraTurn ask: (TesseraImmutability kind: #publish object: self))
		ifNil: [ TesseraMutationRequiresRequest new signal: 'publishDeeplyImmutable outside a turn (TESSERA §1.1.3, §1.1.4)' ]
]

{ #category : #'*Tessera-Requests' }
Object >> deeplyImmutableCopy [
	"TESSERA §1.1.3: inside a turn, a copy of the receiver and of everything it reaches under new OIDs, sharing the parts that are deeply immutable already, frozen and published with the turn; a deeply immutable receiver is its own copy. A value that holds a mutable object is not copied: TesseraEncodingError. Outside a turn, TesseraMutationRequiresRequest (§1.1.4)."
	self isValue ifTrue: [
		self isDeeplyImmutable ifTrue: [ ^ self ].
		^ TesseraEncodingError new signal: 'a value that holds a mutable object has no deeply immutable copy' ].
	^ (TesseraTurn ask: (TesseraImmutability kind: #copy object: self))
		ifNil: [ TesseraMutationRequiresRequest new signal: 'deeplyImmutableCopy outside a turn (TESSERA §1.1.3, §1.1.4)' ]
]

{ #category : #'*Tessera-Requests' }
Object >> isDeeplyImmutable [
	"TESSERA §1.1.3's flag test: whether the receiver was published with the immutable flag, or frozen earlier in the running turn, answered from its publication record and from nothing it holds. A value has no such record: it is deeply immutable if every identity object that it holds is (TesseraHeldObjects), as most values are, which hold none. A stand-in forwards the test to its object's home, as a strict query outside a turn. Outside any home, only a value is deeply immutable."
	self isValue ifTrue: [ ^ (TesseraHeldObjects of: self) allSatisfy: [ :each | each isDeeplyImmutable ] ].
	^ (TesseraTurn ask: (TesseraImmutability kind: #test object: self)) ifNil: [ false ]
]
