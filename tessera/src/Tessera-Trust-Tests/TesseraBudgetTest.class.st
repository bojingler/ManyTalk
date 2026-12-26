"What a sender that has proved nothing can have a machine read (§6.5.4; TesseraProfile openingElements and recordElements, TesseraTce decode:elements:): a message has its bound of bytes, and one of elements, so that no opening message holds a node's loop for long. From the review before the merge with main: a map of 32,000 entries, 128 KiB, had taken 1.8 seconds."
Class {
	#name : #TesseraBudgetTest,
	#superclass : #TestCase,
	#category : 'Tessera-Trust-Tests'
}

{ #category : #tests }
TesseraBudgetTest >> testElementsOfAllDepthsCount [
	| bytes |
	bytes := TesseraTce encode: { { 1. 2. 3 }. { 4 }. { { 5. 6 } } }.
	self assert: (TesseraTce decode: bytes elements: 10) = (TesseraTce decode: bytes).
	self should: [ TesseraTce decode: bytes elements: 9 ] raise: TesseraEncodingError.
	self should: [ TesseraTce decode: bytes elements: 2 ] raise: TesseraEncodingError
]

{ #category : #tests }
TesseraBudgetTest >> testAMapCountsItsKeysAndItsValues [
	| map bytes |
	map := Dictionary new.
	map at: 1 put: 10; at: 2 put: 20.
	bytes := TesseraTce encode: map.
	self assert: ((TesseraTce decode: bytes elements: 4) at: 2) equals: 20.
	self should: [ TesseraTce decode: bytes elements: 3 ] raise: TesseraEncodingError
]

{ #category : #tests }
TesseraBudgetTest >> testCostlyMessagesAreRefusedUnread [
	"The costliest messages the opening bound allows, as the first message of a stranger, to each reader of one: refused before a hundredth of them is read, so in a few thousand steps where they had taken millions."
	| map many costly |
	map := Dictionary new.
	0 to: 15000 do: [ :i | map at: i put: nil ].
	many := Array new: 131000 withAll: 0.
	costly := { TesseraTce encode: map. TesseraTce encode: many. TesseraTce encode: { many copyFrom: 1 to: 60000. 1. 2. 3 }. TesseraTce encode: { 1. 2. 3. 4. many copyFrom: 1 to: 60000 } }.
	costly do: [ :bytes | | reader |
		self assert: bytes size <= TesseraProfile openingBound.
		reader := (TesseraBoundedReader on: bytes) elements: TesseraProfile openingElements; yourself.
		self should: [ TesseraTce decode: bytes from: reader depth: 1 ] raise: TesseraEncodingError.
		self assert: reader position < 100 description: 'read ' , reader position printString , ' bytes of a message that is refused'.
		self deny: (TesseraIssuerDesk isRequest: bytes).
		self should: [ TesseraKeyRequest fromBytes: bytes ] raise: TesseraTrustRefused.
		self should: [ TesseraChannelContext fromBytes: bytes ] raise: TesseraTrustRefused.
		self should: [ TesseraCredential fromSigned: (TesseraTrustRecords signed: bytes signature: #[1]) ] raise: TesseraTrustRefused.
		self should: [ TesseraFloor fromSigned: (TesseraTrustRecords signed: bytes signature: #[1]) ] raise: TesseraTrustRefused ]
]
