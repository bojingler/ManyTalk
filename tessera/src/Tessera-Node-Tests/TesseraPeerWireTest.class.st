"TesseraPeerWire: every message of the voters comes back as it went, entries verified, an append's answer with no copy, one or several, and a leader's checkpoints (#snapshot, TM4's slice 4b2; a copy per home since TM5's slice 5a1) among them; a payload that is no message — a damaged entry, an unknown code, a field of the wrong kind, an answer's copy a field short or no list of copies, a snapshot without a copy or with a C that is not 16 bytes or a content that is no bytes, bytes that do not decode — is refused as nil, never acted on (§7.3). And TesseraFrameReader over a loopback connection in one process: a frame is taken only once it has arrived whole, a damaged one is refused (TesseraFrameError), and a connection that ends is a NetError."
Class {
	#name : #TesseraPeerWireTest,
	#superclass : #TestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraPeerWireTest >> entry: anIndex [
	^ TesseraLogEntry group: 'g' utf8Encoded term: 2 index: anIndex home: 7 type: #noOp payload: (ByteArray withAll: { anIndex. 1. 2 })
]

{ #category : #helpers }
TesseraPeerWireTest >> next: aReader [
	"The next payload, asked for up to twenty times (each waits a millisecond at most), or nil."
	20 timesRepeat: [ | payload |
		payload := aReader nextPayload.
		payload isNil ifFalse: [ ^ payload ] ].
	^ nil
]

{ #category : #tests }
TesseraPeerWireTest >> testAFrameIsTakenOnlyWhole [
	| listener var out var in var reader var frame |
	listener := NetListener on: 0.
	out := nil.
	in := nil.
	[ out := NetSocket connectToPort: listener port timeoutMillis: 2000.
	in := listener acceptTimeout: 2000.
	reader := TesseraFrameReader on: in.
	self assert: reader nextPayload isNil description: 'nothing has arrived'.
	frame := TesseraFrames frameOf: #[1 2 3 4 5 6 7 8 9 10].
	out write: (frame copyFrom: 1 to: 2).
	self assert: (self next: reader) isNil description: 'half a header'.
	out write: (frame copyFrom: 3 to: 12).
	self assert: (self next: reader) isNil description: 'a header and part of the payload'.
	out write: (frame copyFrom: 13 to: frame size) , (TesseraFrames frameOf: #[42]).
	self assert: (self next: reader) equals: #[1 2 3 4 5 6 7 8 9 10].
	self assert: (self next: reader) equals: #[42].
	frame := TesseraFrames frameOf: #[7 7 7].
	out write: (frame copyFrom: 1 to: 4) , #[8] , (frame copyFrom: 6 to: frame size).
	self should: [ self next: reader ] raise: TesseraFrameError.
	out close.
	self should: [ self next: reader ] raise: NetError ]
		ensure: [
			out isNil ifFalse: [ out close ].
			in isNil ifFalse: [ in close ].
			listener close ]
]

{ #category : #tests }
TesseraPeerWireTest >> testEveryMessageComesBackAsItWent [
	"Each message, an append's answer with the voter's checkpoints — none, one or several (TM4's slice 4b; a copy per home since TM5's slice 5a1) — and a leader's checkpoints sent in place of entries (#snapshot, TM4's slice 4b2) among them."
	| messages copy other sum |
	copy := { #[1 2 3]. 5. #[9 9 9 9 9 9 9 9 9 9 9 9 9 9 9 9] }.
	other := { #[1 2 4]. 7. #[8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8] }.
	sum := #[7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7].
	messages := { #(#requestVote 3 1 5 2). #(#vote 3 2 true). #(#vote 3 2 false). #(#preVote 4 1 5 2). #(#preVoted 3 2 4 true). { #append. 3. 1. 4. 2. { self entry: 5. self entry: 6 }. 4 }. { #append. 3. 1. 0. 0. Array new: 0. 0 }. { #appended. 3. 2. true. 6. { copy }. 4 }. { #appended. 3. 2. true. 6. { copy. other }. 6 }. { #appended. 3. 2. false. 0. Array new: 0. 9 }. { #snapshot. 3. 1. 9. 2. { { #[1 2 3]. 9. sum. #[4 5 6 7] } } }. { #snapshot. 3. 1. 9. 2. { { #[1 2 3]. 9. sum. #[4 5 6 7] }. { #[1 2 4]. 11. sum. #[8] } } } }.
	messages do: [ :each | | back |
		back := TesseraPeerWire messageOf: (TesseraPeerWire bytesOf: each).
		self assert: back size equals: each size.
		1 to: each size do: [ :i | i = 6 & (each first = #append)
			ifTrue: [ self assert: ((back at: 6) collect: [ :e | e fields ]) asArray equals: ((each at: 6) collect: [ :e | e fields ]) asArray ]
			ifFalse: [ self assert: (back at: i) equals: (each at: i) ] ] ]
]

{ #category : #tests }
TesseraPeerWireTest >> testWhatIsNoMessageIsRefused [
	| damaged sum |
	damaged := (self entry: 1) fields copy.
	damaged at: 6 put: #[9 9].
	sum := #[7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7].
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: { 3. 3. 1. 0. 0. { damaged }. 0 })) isNil description: 'an entry that fails its checksum'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: #(9 3 1))) isNil description: 'an unknown code'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: #(2 3 2 1))) isNil description: 'a vote whose grant is no Boolean'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: #(1 3 1 5))) isNil description: 'a request for a vote one field short'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: { 4. 3. 2. true. 6. { { #[1]. 5 } }. 5 })) isNil description: 'an answer whose copy is one field short'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: { 4. 3. 2. true. 6. { #[1]. 5. sum }. 5 })) isNil description: 'an answer whose copies are no list of copies'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: { 4. 3. 2. false. 6. #() })) isNil description: 'an answer that does not name the append it answers'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: { 5. 3. 1. 9. 2. { { #[1]. 9. #[7 7]. #[4] } } })) isNil description: 'a snapshot whose C is not 16 bytes'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: { 5. 3. 1. 9. 2. { { #[1]. 9. sum. 4 } } })) isNil description: 'a snapshot whose content is no bytes'.
	self assert: (TesseraPeerWire messageOf: (TesseraTce encode: { 5. 3. 1. 9. 2. #() })) isNil description: 'a snapshot without a copy'.
	self assert: (TesseraPeerWire messageOf: #[255 0]) isNil description: 'bytes that do not decode'.
	self should: [ TesseraPeerWire bytesOf: #(#gossip 1) ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraPeerWireTest >> testAnAnswersCopyCrossesToAnotherActor [
	"An append's answer carries the voter's checkpoints, { home. cut. C } each; the copies read from the wire are read-only, each and the list, as the voter's own are, so that the leader's list of holders can be put in a reply cell for the home's actor (TM4's slice 4g: a mutable copy ended the node's loops with a BoundaryViolation)."
	| back cell |
	back := TesseraPeerWire messageOf: (TesseraPeerWire bytesOf: { #appended. 3. 2. true. 6. { { #[1 2 3]. 5. #[9 9 9 9 9 9 9 9 9 9 9 9 9 9 9 9] }. { #[1 2 4]. 6. #[8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8] } }. 6 }).
	cell := SharedQueue new: 1.
	cell nextPut: { 2. back at: 6 } asReadOnlyCopy.
	self assert: (cell next last = (back at: 6)) description: 'the copies cross as they came'
]

{ #category : #tests }
TesseraPeerWireTest >> testNoFalsificationIsTakenIll [
	"Whatever stands in place of a voter's message, the wire reads it or answers nil."
	| copy sum |
	copy := { #[1 2 3]. 5. ByteArray new: 16 }.
	sum := ByteArray new: 16.
	self
		assert: (TesseraFalsifier
			refutationsOf: ({ #(#requestVote 3 1 5 2). { #append. 3. 1. 4. 2. { self entry: 5. self entry: 6 }. 4 }. { #appended. 3. 2. true. 6. { copy }. 6 }. { #snapshot. 3. 1. 9. 2. { { #[1]. 9. sum. #[4] } } } }
				collect: [ :each | { each first asString. TesseraPeerWire bytesOf: each } ])
			refusing: #()
			do: [ :bytes | TesseraPeerWire messageOf: bytes ])
		equals: ''
]
