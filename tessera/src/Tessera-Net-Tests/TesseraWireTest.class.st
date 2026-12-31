"TesseraFrames and TesseraWire without a connection: a frame carries its payload and its checksum, and a damaged, truncated or oversized one is refused (§7.3); every delivery and every kind of answer crosses the wire unchanged, read-only at every level; a payload the wire does not know is refused."
Class {
	#name : #TesseraWireTest,
	#superclass : #TestCase,
	#category : 'Tessera-Net-Tests'
}

{ #category : #helpers }
TesseraWireTest >> attempt [
	^ TesseraAttempt
		key: #[1 2 3]
		binding: #[4 5 6]
		statement: #[7 8]
		attempt: 2
		references: { { #[9 9]. #TesseraStock } asReadOnlyCopy } asReadOnlyCopy
		code: { { #[10 11]. #TesseraStock. false. #sellOneFor:. 1 } asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #tests }
TesseraWireTest >> testAFrameCarriesItsPayloadAndRefusesADamagedOne [
	| frame buffer |
	frame := TesseraFrames frameOf: #[1 2 3 4 5].
	self assert: frame size equals: 4 + 5 + 16.
	self assert: (TesseraFrames payloadOf: frame) equals: #[1 2 3 4 5].
	self assert: (TesseraFrames payloadOf: (TesseraFrames frameOf: ByteArray new)) equals: ByteArray new.
	buffer := frame asByteBuffer.
	buffer at: 6 put: 99.
	self should: [ TesseraFrames payloadOf: buffer asByteArray ] raise: TesseraFrameError.
	self should: [ TesseraFrames payloadOf: (frame copyFrom: 1 to: frame size - 1) ] raise: TesseraFrameError.
	self should: [ TesseraFrames payloadOf: #[0 0] ] raise: TesseraFrameError.
	self assert: (TesseraFrames lengthOf: (TesseraFrames headerOf: 16777216)) equals: 16777216
]

{ #category : #tests }
TesseraWireTest >> testEveryDeliveryCrossesTheWire [
	| var delivery |
	delivery := TesseraWire deliveryFrom: (TesseraWire submit: self attempt).
	self assert: delivery first equals: #submit:.
	self assert: (self fieldsOf: (delivery at: 2) first) = (self fieldsOf: self attempt) description: 'the attempt, its references and code locators unchanged'.
	self assert: (delivery at: 2) first code first isReadOnly.
	self assert: (TesseraWire deliveryFrom: (TesseraWire lookUp: self attempt)) first equals: #lookUp:.
	delivery := TesseraWire deliveryFrom: (TesseraWire query: #[1 2] references: #()).
	self assert: delivery first equals: #query:references:.
	self assert: (delivery at: 2) equals: { #[1 2]. #() asArray }.
	self assert: (TesseraWire deliveryFrom: TesseraWire hello) first equals: #hello
]

{ #category : #tests }
TesseraWireTest >> testEveryKindOfAnswerCrossesTheWire [
	| responses |
	responses := {
		TesseraResponse kind: #committed outcome: #[1] receipt: #[2] revision: 3 text: nil references: { { #[9]. #TesseraStock } asReadOnlyCopy } asReadOnlyCopy.
		TesseraResponse notAdmitted: #QueueFull.
		TesseraResponse malformed: 'a binding that is not one'.
		TesseraResponse kind: #stale outcome: #[5] receipt: nil revision: 7 text: #(1 1) asArray references: #().
		TesseraResponse unrecorded: 4.
		(TesseraResponse kind: #committed outcome: #[1] receipt: #[2] revision: 3 text: nil references: #()) from: 1 serving: 2 late: #[7 8].
		(TesseraResponse read: #[1] revision: 3) from: nil serving: 2 late: nil }.
	self assert: (TesseraTce decode: (TesseraWire responseBytes: responses first)) size = 7 description: 'a home that was never restored writes what it wrote'.
	{ { 1. 2. 3 }. { 1. nil }. 2 } do: [ :lineages |
		self should: [ TesseraWire answerFrom: (TesseraTce encode: { 2. 'committed' utf8Encoded. #[1]. #[2]. 3. nil. #(). lineages. nil }) ] raise: TesseraFrameError ].
	responses do: [ :each | | crossed |
		crossed := TesseraWire answerFrom: (TesseraWire responseBytes: each).
		self assert: { crossed lineages. crossed late } equals: { each lineages. each late }.
		self assert: (self fieldsOf: crossed) = (self fieldsOf: each) description: each kind , ' crosses unchanged'.
		self assert: crossed text class = each text class description: 'a Symbol stays a Symbol, a String a String' ].
	self assert: (TesseraWire answerFrom: (TesseraWire helloBytes: { 1. 2. #[3] })) equals: { 1. 2. #[3] }.
	self should: [ TesseraWire answerFrom: (TesseraWire errorBytes: 'no') ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraWireTest >> testWhatTheWireDoesNotKnowIsRefused [
	self should: [ TesseraWire deliveryFrom: #[255] ] raise: TesseraFrameError.
	self should: [ TesseraWire deliveryFrom: (TesseraTce encode: { 1. 9. nil }) ] raise: TesseraFrameError.
	self should: [ TesseraWire deliveryFrom: (TesseraTce encode: { 1. 5. 'alice' utf8Encoded }) ] raise: TesseraFrameError.
	self should: [ TesseraWire deliveryFrom: (TesseraTce encode: { 1. 1. { 1. 2 } }) ] raise: TesseraFrameError.
	self should: [ TesseraWire deliveryFrom: (TesseraTce encode: { 2. 1. nil }) ] raise: TesseraFrameError.
	self should: [ TesseraWire answerFrom: (TesseraTce encode: { 9 }) ] raise: TesseraFrameError
]

{ #category : #helpers }
TesseraWireTest >> fieldsOf: aValue [
	"The fields of an attempt or a response, compared by their contents: the value classes compare Array and ByteArray fields by identity."
	(aValue isKindOf: TesseraAttempt) ifTrue: [ ^ { aValue key. aValue binding. aValue statement. aValue attemptId. aValue references. aValue code } ].
	^ { aValue kind. aValue outcome. aValue receipt. aValue revision. aValue text. aValue references }
]

{ #category : #tests }
TesseraWireTest >> testTheCommittedLogCrossesVerified [
	"A harness's question (T27): the delivery entries names a log index from 1; its answer carries each entry as its seven fields, rebuilt and verified on the other side, and an entry that is not intact makes the answer a TesseraFrameError."
	| deployment entries crossed damaged |
	self assert: (TesseraWire deliveryFrom: (TesseraWire entriesFrom: 3)) equals: { #entriesFrom:. #(3) asArray }.
	self should: [ TesseraWire deliveryFrom: (TesseraTce encode: { 1. 6. 0 }) ] raise: TesseraFrameError.
	deployment := TesseraExampleDeployment withStock: 1.
	entries := deployment entries.
	deployment close.
	crossed := TesseraWire answerFrom: (TesseraWire entriesBytes: entries).
	self assert: crossed size equals: entries size.
	self assert: (crossed collect: [ :each | each fields ]) = (entries collect: [ :each | each fields ]) description: 'every entry crosses unchanged'.
	self assert: crossed isReadOnly.
	damaged := entries first fields.
	damaged at: 6 put: #[1 2 3].
	self should: [ TesseraWire answerFrom: (TesseraTce encode: { 6. { damaged } }) ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraWireTest >> testADeliveryNamesItsHome [
	"TM5's slice 5i1: a delivery may name the home it is for as its fourth element (delivery:toHome:), read as a third element of the delivery, for a node that runs replicas of several homes; one that names none reads as before, and a home that is not an integer is refused."
	| plain named |
	plain := TesseraWire deliveryFrom: (TesseraWire entriesFrom: 3).
	named := TesseraWire deliveryFrom: (TesseraWire delivery: (TesseraWire entriesFrom: 3) toHome: 2).
	self assert: { #entriesFrom:. #(3) asArray } equals: plain.
	self assert: { #entriesFrom:. #(3) asArray. 2 } equals: named.
	self assert: #hello equals: (TesseraWire deliveryFrom: (TesseraWire delivery: TesseraWire hello toHome: 7)) first.
	self assert: 7 equals: (TesseraWire deliveryFrom: (TesseraWire delivery: (TesseraWire delivery: TesseraWire hello toHome: 5) toHome: 7)) last.
	self should: [ TesseraWire deliveryFrom: (TesseraTce encode: { 1. 4. nil. #[1] }) ] raise: TesseraFrameError.
	self assert: { #range. #oids. 2. #(5 9) asArray. 2 } equals: (TesseraAuthorityWire answerFrom: (TesseraAuthorityWire rangeBytes: #oids number: 2 range: #(5 9) home: 2))
]

{ #category : #tests }
TesseraWireTest >> testNoFalsificationIsTakenIll [
	"Whatever a peer writes in place of a delivery or an answer, the wire reads it or refuses it with a TesseraFrameError."
	| deployment entries |
	deployment := TesseraExampleDeployment withStock: 1.
	entries := deployment entries.
	deployment close.
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'submit'. TesseraWire submit: self attempt }.
				{ 'query'. TesseraWire query: #[1 2] references: self attempt references }.
				{ 'query at a home'. TesseraWire delivery: (TesseraWire query: #[1 2] references: self attempt references) toHome: 7 }.
				{ 'entries'. TesseraWire entriesFrom: 3 }.
				{ 'hello'. TesseraWire hello } }
			refusing: { TesseraFrameError }
			do: [ :bytes | TesseraWire deliveryFrom: bytes ])
		equals: ''.
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'response'. TesseraWire responseBytes: (TesseraResponse kind: #committed outcome: #[1] receipt: #[2] revision: 3 text: nil references: self attempt references) }.
				{ 'stale'. TesseraWire responseBytes: (TesseraResponse kind: #stale outcome: #[5] receipt: nil revision: 7 text: #(1 1) asArray references: #()) }.
				{ 'hello'. TesseraWire helloBytes: { 1. 2. #[3] } }.
				{ 'error'. TesseraWire errorBytes: 'no' }.
				{ 'log'. TesseraWire entriesBytes: { entries first } } }
			refusing: { TesseraFrameError }
			do: [ :bytes | TesseraWire answerFrom: bytes ])
		equals: ''
]
