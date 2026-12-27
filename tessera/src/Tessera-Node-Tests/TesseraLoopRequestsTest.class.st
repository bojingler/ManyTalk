"What a loop does with bytes that no honest peer sends: the identity authority's, whose process everybody depends on. A stranger that completes the carrier's handshake and holds nothing may send any first message, and a machine that opened a channel any request; neither ends more than its own connection."
Class {
	#name : #TesseraLoopRequestsTest,
	#superclass : #TesseraIssuerTestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #tests }
TesseraLoopRequestsTest >> testAStrangersFirstMessageEndsItsConnectionAlone [
	"Through the carrier: an array of 2^32 elements in nine bytes, a bignum of 131,000 bytes, arrays in each other, no bytes at all, an empty array, one of four and one of five that hold nothing. After each the authority serves on."
	| wide nested |
	wide := ByteBuffer new: 131060 withAll: 255.
	wide at: 1 put: 16rC2; at: 2 put: 16r5A; at: 3 put: 0; at: 4 put: 1; at: 5 put: 255; at: 6 put: 238.
	nested := (ByteBuffer new: 131072 withAll: 16r81) asByteArray.
	{ #[16r9B 0 0 0 1 0 0 0 0]. #[16r9B 128 0 0 0 0 0 0 0]. wide asByteArray. nested. #[]. #[16r80]. TesseraTce encode: { nil. nil. nil. #[1] }. TesseraTce encode: { nil. nil. nil. nil. nil } } do: [ :each | | var ending var tries |
		ending := self endingAfter: each.
		tries := 1.
		[ tries < 3 and: [ ending includesSubstring: 'opening deadline' ] ] whileTrue: [
			ending := self endingAfter: each.
			tries := tries + 1 ].
		self assert: (ending beginsWith: 'TesseraTrustRefused: malformed') description: 'refused by its form, not otherwise: ' , ending ].
	self assert: (loop connections accepted allSatisfy: [ :each | each isClosed ]).
	self deny: authority isStopped
]

{ #category : #helpers }
TesseraLoopRequestsTest >> endingAfter: someBytes [
	"Why the connection ended on which a stranger sent someBytes as its first message. The opening deadline runs by the wall clock: a machine that had no time for this process may let it pass, and the caller asks again."
	| socket before |
	before := self endings size.
	socket := NetSocket connectToPort: port timeoutMillis: 2000.
	socket secureAs: #initiator.
	self stepUntil: [ socket isSecured ].
	[ self send: (TesseraTrustRecords openingPrefixOf: someBytes size) , someBytes on: socket ] on: NetError do: [ :e | e return: nil ].
	self stepUntil: [ self endings size > before ].
	socket close.
	^ self endings last
]

{ #category : #helpers }
TesseraLoopRequestsTest >> endings [
	"Why each connection ended that the loop still remembers."
	^ (loop status last select: [ :each | (each at: 2) = #ended ]) collect: [ :each | each last ]
]

{ #category : #helpers }
TesseraLoopRequestsTest >> send: someBytes on: aSocket [
	"Write someBytes while the loop reads them: both are in this process."
	| var sent |
	sent := 0.
	self stepUntil: [
		sent := sent + (aSocket tesseraWrite: (someBytes copyFrom: sent + 1 to: someBytes size) within: 0).
		sent = someBytes size ]
]

{ #category : #tests }
TesseraLoopRequestsTest >> testNoFalsifiedRequestEndsTheAuthority [
	"Each request of a voter's or a caller's, falsified, is answered, refused in words, or a TesseraFrameError, which ends the channel."
	| voter caller |
	voter := TesseraPeerFixture machine: 'node-1' role: (TesseraTrustRecords replicaOfGroup: 1).
	caller := TesseraPeerFixture machine: 'alice' role: (TesseraTrustRecords caller: 'alice' utf8Encoded).
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'lease'. TesseraAuthorityWire leaseRequest: { 'node-1' utf8Encoded. 1. ByteArray new: 16 } }.
				{ 'range'. TesseraAuthorityWire rangeRequest: { 1. 1. #effectIds. 2 } }.
				{ 'lookup'. TesseraAuthorityWire lookUpRequest: { 1. 2. { ByteArray new: 16 } } }.
				{ 'runs'. TesseraAuthorityWire runsRequest: 1 limit: 9 }.
				{ 'runs of a home'. TesseraAuthorityWire runsRequest: 1 limit: 9 home: 1 token: 4 } }
			refusing: { TesseraFrameError }
			do: [ :bytes | loop answerTo: bytes from: voter ])
		equals: ''.
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'session'. TesseraAuthorityWire sessionRequest: 'alice' }.
				{ 'close'. TesseraAuthorityWire closeRequest: 'alice' session: 1 }.
				{ 'attest'. TesseraAuthorityWire attestRequest: 'alice' session: 1 } }
			refusing: { TesseraFrameError }
			do: [ :bytes | loop answerTo: bytes from: caller ])
		equals: ''
]

{ #category : #tests }
TesseraLoopRequestsTest >> testOnlyAMessagesOwnErrorIsHeldAgainstIt [
	"A value of an unexpected kind is the message's fault and ends the connection; a record that this machine could not write is not, and nobody takes it for a refusal."
	| link |
	link := TesseraChannelLink new.
	self should: [ link judging: [ nil foo ] ] raise: TesseraTrustRefused.
	self should: [ link judging: [ #(1) at: 2 ] ] raise: TesseraTrustRefused.
	self should: [ link judging: [ TesseraAuthorityUnavailable new signal: 'stopped' ] ] raise: TesseraAuthorityUnavailable.
	self should: [ link judging: [ TesseraLogFault new signal: 'stopped' ] ] raise: TesseraLogFault.
	self should: [ link judging: [ TesseraTrustUnavailable new signal: 'no key' ] ] raise: TesseraTrustUnavailable.
	self assert: (link judging: [ 3 ]) equals: 3
]
