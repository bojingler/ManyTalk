"TesseraAuthorityWire without a connection (TM4's slice 4f4): every request and every kind of answer between a node and the identity authority's process crosses the wire unchanged, read-only at every level; a payload the wire does not know, or one whose fields are not of their kinds, is refused."
Class {
	#name : #TesseraAuthorityWireTest,
	#superclass : #TestCase,
	#category : 'Tessera-Net-Tests'
}

{ #category : #helpers }
TesseraAuthorityWireTest >> facts [
	^ { 'tessera-tm3' utf8Encoded. 1. 1. { 1. 4096 }. { 1. 1024 }. #[1 2 3]. #[4 5]. 1. 1. { 'node-1' utf8Encoded. 'node-2' utf8Encoded. 'node-3' utf8Encoded }. 20000 }
]

{ #category : #helpers }
TesseraAuthorityWireTest >> isDeeplyReadOnly: aStructure [
	aStructure isArray ifFalse: [ ^ true ].
	^ aStructure isReadOnly and: [ aStructure allSatisfy: [ :each | self isDeeplyReadOnly: each ] ]
]

{ #category : #tests }
TesseraAuthorityWireTest >> testEveryKindOfAnswerCrossesTheWire [
	| var answer |
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire factsBytes: self facts).
	self assert: answer first equals: #facts.
	self assert: (answer at: 2) size equals: 11.
	1 to: 11 do: [ :i | self assert: ((answer at: 2) at: i) = (self facts at: i) description: 'fact ' , i printString ].
	self assert: (self isDeeplyReadOnly: answer).
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire sessionBytes: #[7 7 7]).
	self assert: answer first equals: #session.
	self assert: (answer at: 2) equals: #[7 7 7].
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire grantBytes: (ByteArray new: 16) statement: #[8 9]).
	self assert: answer first equals: #grant.
	self assert: (answer at: 2) equals: (ByteArray new: 16).
	self assert: (answer at: 3) equals: #[8 9].
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire refusedBytes: (ByteArray new: 16) text: 'machine is no voter').
	self assert: answer first equals: #refused.
	self assert: (answer at: 2) equals: (ByteArray new: 16).
	self assert: (answer at: 3) equals: 'machine is no voter'.
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire refusedBytes: nil text: 'no').
	self assert: (answer at: 2) isNil.
	self assert: (self isDeeplyReadOnly: answer)
]

{ #category : #tests }
TesseraAuthorityWireTest >> testEveryRequestCrossesTheWire [
	| var request |
	request := TesseraAuthorityWire requestFrom: TesseraAuthorityWire deploymentRequest.
	self assert: request first equals: #deployment.
	self assert: (request at: 2) isEmpty.
	request := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire sessionRequest: 'alice').
	self assert: request first equals: #session:.
	self assert: (request at: 2) first equals: 'alice' utf8Encoded.
	self assert: (self isDeeplyReadOnly: request).
	request := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire leaseRequest: { 'node-2' utf8Encoded. 1. (ByteArray new: 16) }).
	self assert: request first equals: #lease:.
	self assert: (request at: 2) first first equals: 'node-2' utf8Encoded.
	self assert: ((request at: 2) first at: 2) equals: 1.
	self assert: ((request at: 2) first at: 3) equals: (ByteArray new: 16).
	self assert: (self isDeeplyReadOnly: request)
]

{ #category : #tests }
TesseraAuthorityWireTest >> testWhatTheWireDoesNotKnowIsRefused [
	| var broken |
	self should: [ TesseraAuthorityWire requestFrom: #[1 2 3] ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: #()) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: #(1 3)) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: #(3)) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: { 2. 5 }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: { 5. #[1]. #[1]. #[1] }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: { 5. #[1]. 1 }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 1. 2 }) ] raise: TesseraFrameError.
	broken := self facts copy.
	broken at: 4 put: #(5 1).
	self should: [ TesseraAuthorityWire answerFrom: (TesseraAuthorityWire factsBytes: broken) ] raise: TesseraFrameError.
	broken := self facts copy.
	broken at: 11 put: 0.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraAuthorityWire factsBytes: broken) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire factsBytes: #(1 2) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 6. #[1] }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 7. 3. #[1] }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 2. nil }) ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraAuthorityWireTest >> testTheFactsOfALaterLineageCrossTheWire [
	"Asked for by another request than in the first lineage, whose bytes stay as every version knows them; thirteen fields, the twelfth empty where the deployment has one home. Each part of the thirteenth is judged. (TM9's slice 9g3.)"
	| crossing digest origin |
	self assert: (TesseraAuthorityWire deploymentRequestIn: 1) equals: (TesseraTce encode: #(1)).
	self assert: (TesseraAuthorityWire requestFrom: (TesseraAuthorityWire deploymentRequestIn: 1)) equals: #(#deployment #()).
	self assert: (TesseraAuthorityWire requestFrom: (TesseraAuthorityWire deploymentRequestIn: 3)) equals: #(#deployment #(2)).
	digest := TesseraSha384 digestOf: 'a backup' utf8Encoded.
	origin := { 1. 1. digest }.
	crossing := [ :further :its | | answer |
		answer := [ TesseraAuthorityWire answerFrom: (TesseraAuthorityWire factsBytes: self facts , { further. its }) ] on: TesseraFrameError do: [ :e | e return: nil ].
		answer notNil and: [
			self assert: (self isDeeplyReadOnly: answer).
			(TesseraTce encode: (answer at: 2)) = (TesseraTce encode: self facts , { further. its }) ] ].
	self assert: (crossing value: #() value: { 2. { 3 }. { 2 }. origin }).
	self assert: (crossing value: #() value: { 1. { 3 }. { 1 }. nil }).
	self assert: (crossing value: { { 2. { 1. 4096 }. { 1. 1024 } } } value: { 2. { 3 }. { 2. 1 }. origin }).
	{
		{ 2. { 3 }. { 2. 1 }. origin }.
		{ 2. { 3 }. #(). origin }.
		{ 2. #(). { 2 }. origin }.
		{ 0. { 3 }. { 2 }. nil }.
		{ 2. { 3 }. { 0 }. origin }.
		{ 2. { 3 }. { 2 }. { 2. 1. digest } }.
		{ 2. { 3 }. { 2 }. { 0. 1. digest } }.
		{ 2. { 3 }. { 2 }. { 1. 1. #[1 2] } }.
		{ 2. { 3 }. { 2 }. { 1. digest } }.
		{ 2. { 3 }. { 2 } }.
		{ 2. 3. { 2 }. origin }.
		{ nil. { 3 }. { 2 }. origin } } doWithIndex: [ :each :i | self deny: (crossing value: #() value: each) description: i printString ].
	self should: [ TesseraAuthorityWire answerFrom: (TesseraAuthorityWire factsBytes: self facts , { #() }) ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraAuthorityWireTest >> testAFurtherRangeCrossesTheWire [
	"TM4's slice 4f5: a home's request for a further range, [8, home, incarnation, kind, number], and the authority's answer, [8, kind, number, low, high], cross unchanged; a kind that is neither OIDs nor effect IDs, or a range whose low is above its high, is refused."
	| var request var answer |
	request := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire rangeRequest: { 1. 1. #effectIds. 2 }).
	self assert: request first equals: #range:.
	self assert: (request at: 2) first equals: { 1. 1. #effectIds. 2 }.
	self assert: (self isDeeplyReadOnly: request).
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire rangeBytes: #oids number: 2 range: #(1048577 2097152)).
	self assert: answer equals: { #range. #oids. 2. #(1048577 2097152) asArray }.
	self assert: (self isDeeplyReadOnly: answer).
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: #(8 1 1 3 2)) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: #(8 1 2 9 3)) ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraAuthorityWireTest >> testALookupCrossesTheWire [
	"TM5's slice 5i2: a staging leader's lookup, { home. token. oids }, and its answer, { home. token. { oid. range } each }, the range the record { home. low. high } of the reservation that holds the OID or nil (TESSERA v1.6, slice 5m), cross the authority's wire read-only; a lookup of no OID, an OID that is not 16 bytes and an answer whose pairs are not of their kinds — a home without its range, a range whose low lies above its high — are refused."
	| oid other range request answer |
	oid := TesseraOids oidOfHome: 2 serial: (2 raisedTo: 40) + 7.
	other := TesseraOids oidOfHome: 9 serial: 5.
	range := { 2. 2 raisedTo: 40. (2 raisedTo: 41) - 1 }.
	request := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire lookUpRequest: { 2. 17. { oid. other } }).
	self assert: request = { #lookUp:. { { 2. 17. { oid. other } } } } description: 'the lookup as it went'.
	self assert: request isReadOnly.
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire lookedUpBytes: 2 token: 17 answers: { { oid. range }. { other. nil } }).
	self assert: answer = { #lookedUp. 2. 17. { { oid. range }. { other. nil } } } description: 'the answer as it went'.
	self assert: (answer at: 4) first isReadOnly.
	self assert: ((answer at: 4) first at: 2) isReadOnly.
	self should: [ TesseraAuthorityWire lookUpRequest: { 2. 17. #() } ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire lookUpRequest: { 2. 17. { #[1 2 3] } } ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 9. 2. 17. { { oid. #[7] } } }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 9. 2. 17. { { oid. 2 } } }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 9. 2. 17. { { oid. { 2. 9. 3 } } } }) ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraAuthorityWireTest >> testACloseAndTheClosedRunsCrossTheWire [
	"Records 3 and 4 (TM6's slices 6b and 6c): a close at the authority [3, caller, session] answered [3, statement], and a request for the runs closed there [4, low, limit] answered [4, statements, more], or a home's [4, low, limit, home, token] answered with its home and token again; read-only at every level, and their malformed forms refused."
	| var request var answer |
	request := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire closeRequest: 'alice' session: 1004).
	self assert: request first equals: #close:.
	self assert: (request at: 2) first equals: { 'alice' utf8Encoded. 1004 }.
	self assert: (self isDeeplyReadOnly: request).
	request := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire runsRequest: 1001 limit: 64).
	self assert: request first equals: #runs:.
	self assert: (request at: 2) first equals: #(1001 64) asArray.
	self assert: (self isDeeplyReadOnly: request).
	request := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire runsRequest: 1001 limit: 64 home: 2 token: 7).
	self assert: (request at: 2) first equals: #(1001 64 2 7) asArray.
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire closedBytes: #[3 3]).
	self assert: answer equals: { #closed. #[3 3] }.
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire runsBytes: { #[1]. #[2] } more: true).
	self assert: answer first equals: #runs.
	self assert: (answer at: 2) equals: { #[1]. #[2] }.
	self assert: (answer at: 3).
	self assert: (self isDeeplyReadOnly: answer).
	self deny: ((TesseraAuthorityWire answerFrom: (TesseraAuthorityWire runsBytes: #() more: false)) at: 3).
	answer := TesseraAuthorityWire answerFrom: (TesseraAuthorityWire runsBytes: { #[1] } more: false home: 2 token: 7).
	self assert: answer equals: { #runs. { #[1] }. false. 2. 7 }.
	self assert: (self isDeeplyReadOnly: answer).
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: { 3. #[1]. #[1] }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: { 4. 1001 }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: { 4. 1001. 64. 2 }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 4. { 5 }. true }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 4. #(). 1 }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 4. #(). true. 2 }) ] raise: TesseraFrameError.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 3. 7 }) ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraAuthorityWireTest >> testNoFalsificationIsTakenIll [
	"Whatever a peer writes in place of a request or an answer, the wire reads it or refuses it with a TesseraFrameError."
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'session'. TesseraAuthorityWire sessionRequest: 'alice' }.
				{ 'close'. TesseraAuthorityWire closeRequest: 'alice' session: 5 }.
				{ 'lease'. TesseraAuthorityWire leaseRequest: { 'node-2' utf8Encoded. 1. (ByteArray new: 16) } }.
				{ 'range'. TesseraAuthorityWire rangeRequest: { 1. 1. #effectIds. 2 } }.
				{ 'lookup'. TesseraAuthorityWire lookUpRequest: { 1. 2. { ByteArray new: 16 } } }.
				{ 'runs'. TesseraAuthorityWire runsRequest: 1 limit: 9 home: 1 token: 4 }.
				{ 'attest'. TesseraAuthorityWire attestRequest: 'alice' session: 5 }.
				{ 'rotating'. TesseraAuthorityWire rotatingRequest: true }.
				{ 'act'. TesseraAuthorityWire actRequest: TesseraAuthorityWire acts first argument: { 'node-1' utf8Encoded } key: (ByteArray new: 16) } }
			refusing: { TesseraFrameError }
			do: [ :bytes | TesseraAuthorityWire requestFrom: bytes ])
		equals: ''.
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'facts'. TesseraAuthorityWire factsBytes: self facts , { { { 2. #(1 2). #(3 4) } } } }.
				{ 'grant'. TesseraAuthorityWire grantBytes: (ByteArray new: 16) statement: #[8 9] }.
				{ 'refused'. TesseraAuthorityWire refusedBytes: (ByteArray new: 16) text: 'no' }.
				{ 'range'. TesseraAuthorityWire rangeBytes: #oids number: 2 range: #(1048577 2097152) home: 3 }.
				{ 'runs'. TesseraAuthorityWire runsBytes: { #[1]. #[2] } more: true home: 1 token: 2 }.
				{ 'looked up'. TesseraAuthorityWire lookedUpBytes: 1 token: 2 answers: { { ByteArray new: 16. nil } } } }
			refusing: { TesseraFrameError }
			do: [ :bytes | TesseraAuthorityWire answerFrom: bytes ])
		equals: ''
]

{ #category : #tests }
TesseraAuthorityWireTest >> testALeaseRequestMayNameTheStorageOfItsVoter [
	| request storage |
	storage := (ByteBuffer new: 16 withAll: 5) asByteArray.
	request := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire leaseRequest: { 'node-2' utf8Encoded. 1. ByteArray new: 16. storage }).
	self assert: request first equals: #lease:.
	self assert: (request at: 2) first size equals: 4.
	self assert: ((request at: 2) first at: 4) equals: storage.
	self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: { 5. #[1]. 1. ByteArray new: 16. #[1 2] }) ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraAuthorityWireTest >> testTheStepsOfARestoration [
	"Each step's request is read as it was made; one whose argument is of another kind, or too long or short, is no request, whoever asks."
	| digest storage good |
	digest := ByteArray withAll: (Array new: 48 withAll: 7).
	storage := ByteArray withAll: (Array new: 16 withAll: 7).
	good := {
		{ #register. { #[1]. #[2]. #[3] }. { { #[1]. #[2] }. { #[1]. #[2]. 3 }. nil } }.
		{ #reserve. { 1. { { 2. { #[1]. #[2] }. digest } } }. { { 1. { { 2. { 1 }. digest } } }. { 1. { { 2. #[1]. digest } } }. { 1. { { 2. { #[1] } } } }. { -1. #() }. { 1. nil } } }.
		{ #makeIssuer. nil. { #[1]. 1 } }.
		{ #beginIssuer. nil. { #[1]. 1 } }.
		{ #fence. { 1. 2 }. { 1. { 1 }. { 1. nil }. { 1. -2 } } }.
		{ #recover. { 2. 2. #[1]. 1. #[3] }. { { 2. #[1] }. { 2. 2. #[1]. 1 }. { 2. nil. #[1]. 1. #[3] }. { 2. 2. 3. 1. #[3] }. { 2. 2. #[1]. nil. #[3] }. { 2. 2. #[1]. 1. nil }. { 2. 2. #[1]. 1. 3 } } }.
		{ #confirm. { 2. storage }. { { 2. #[1] }. { nil. storage }. storage } }.
		{ #show. { 2. storage }. { { 2. digest }. { 2 } } }.
		{ #declare. { 2. { { 2. #[1] } } }. { { 2. { { 2 } } }. { 2. { { #[1]. 2 } } }. { 2. #[1] } } }.
		{ #surrender. { 1. false }. { 1. nil. { 1 }. { -1. false }. { nil. true }. { 1. 1 }. { 1. nil }. { 1. true. true } } }.
		{ #destroy. digest. { nil. 1 } }.
		{ #standing. nil. { 1 } }.
		{ #keep. { 1. 1. #[1]. 2. digest }. { nil. #[1]. { 1. 1. #[1]. 2 }. { 1. 1. 5. 2. digest }. { 1. 1. #[1]. 2. 3 }. { -1. 1. #[1]. 2. digest }. { 1. nil. #[1]. 2. digest }. { 1. 1. #[1]. nil. digest } } }.
		{ #settle. { 2. 1. #[1]. #[2] }. { { 2. #[1] }. { 2. 1. #[1] }. { 2. nil. #[1]. #[2] }. { 2. 1. 3. #[2] }. { 2. 1. #[1]. 2 }. nil } }.
		{ #orders. { 2. { 1. digest. #[1] } }. { { 2 }. { nil. nil }. { 2. #[1] }. { 2. { 1. digest } }. { 2. { 1. #[1]. #[1] } }. { 2. { #[1]. digest. #[1] } }. { 2. { 1. digest. 1 } } } }.
		{ #unreserve. 3. { nil. #[3]. -1. { 3 } } }.
		{ #decisions. { 1. 501 }. { 1. { 1 }. { nil. 1 }. { 1. nil }. { 1. 1. 1 } } }.
		{ #destroyOlder. digest. { nil. 1. { digest } } }.
		{ #keep. { 1. 1. #[1]. 0. nil }. #() }.
		{ #surrender. { 1. true }. #() }.
		{ #orders. { 2. nil }. #() } }.
	self assert: ((good copyFrom: 1 to: good size - 3) collect: [ :each | each first ]) asArray equals: TesseraAuthorityWire steps asArray.
	good do: [ :each | | read |
		read := TesseraAuthorityWire requestFrom: (TesseraAuthorityWire stepRequest: each first argument: (each at: 2) key: #[9]).
		self assert: read first equals: #step:.
		self assert: (TesseraTce encode: ((read at: 2) first at: 2)) equals: (TesseraTce encode: (each at: 2)).
		self assert: { (read at: 2) first first. (read at: 2) first last } equals: { each first. #[9] }.
		each last do: [ :bad |
			self should: [ TesseraAuthorityWire requestFrom: (TesseraAuthorityWire stepRequest: each first argument: bad key: #[9]) ] raise: TesseraFrameError ] ].
	{ { 13. 0. nil. #[] }. { 13. 19. nil. #[] }. { 13. 12. nil. 1 }. { 13. 12. nil } } do: [ :each |
		self should: [ TesseraAuthorityWire requestFrom: (TesseraTce encode: each) ] raise: TesseraFrameError ].
	self assert: (TesseraAuthorityWire answerFrom: (TesseraAuthorityWire stepBytes: #destroy result: digest)) equals: { #step. #destroy. digest }.
	self should: [ TesseraAuthorityWire answerFrom: (TesseraTce encode: { 13. 19. nil }) ] raise: TesseraFrameError
]
