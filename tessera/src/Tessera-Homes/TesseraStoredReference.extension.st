Extension { #name : #TesseraStoredReference }

{ #category : #'*Tessera-Homes' }
TesseraStoredReference >> doesNotUnderstand: aMessage [
	"A field of a home that names an object of another home holds me (TesseraObjectCodec valueOf:). Inside a transaction — a turn or a strict query — a send to me reaches the object I name as a stand-in's does (TESSERA §1.2 rule 7, 'Local state can still choose the object'; TM5's slice 5b4): the turn decides it from what was staged for its attempt (TesseraStagedRead, in the turn's timeline); outside, I understand only what a value does."
	Transaction isActive ifFalse: [ ^ super doesNotUnderstand: aMessage ].
	^ TesseraStagedRead send: aMessage selector arguments: aMessage arguments to: self timeline: nil oid: oid
]

{ #category : #'*Tessera-Homes' }
TesseraStoredReference >> isDeeplyImmutable [
	"I am a value, but the object I name need not be deeply immutable: inside a transaction its flag is answered from what was staged for the turn's attempt (TESSERA §1.1.3, 'The flag test reads no state'; TesseraStagedRead); outside, I am a value."
	Transaction isActive ifFalse: [ ^ true ].
	^ TesseraStagedRead send: #isDeeplyImmutable arguments: #() to: self timeline: nil oid: oid
]
