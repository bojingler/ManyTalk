"TesseraJournalWire without a connection (TM6's slice 6k2): a leader's call to the non-production journal's process, its answer and the journal's notes cross the wire unchanged, Symbols and nested Arrays tagged (TCE-1 has no text), read-only at every level; text, an operation the wire does not know, a call with another number of arguments than its operation takes, deliver: of the journal, a tag the wire does not know and a payload that does not decode are refused as TesseraFrameError."
Class {
	#name : #TesseraJournalWireTest,
	#superclass : #TestCase,
	#category : 'Tessera-Net-Tests'
}

{ #category : #helpers }
TesseraJournalWireTest >> isDeeplyReadOnly: aStructure [
	aStructure isArray ifFalse: [ ^ true ].
	^ aStructure isReadOnly and: [ aStructure allSatisfy: [ :each | self isDeeplyReadOnly: each ] ]
]

{ #category : #tests }
TesseraJournalWireTest >> testACallCrossesTheWireTagged [
	| call var request |
	call := { 7. #journal. #report:attempt:outcome:evidence:. { #[7]. 1. #unknown. #[] }. 9 }.
	request := TesseraJournalWire requestFrom: (TesseraJournalWire callRequest: call).
	self assert: request first equals: #call.
	self assert: (request at: 2) equals: call.
	self assert: ((request at: 2) at: 3) == #report:attempt:outcome:evidence:.
	self assert: (((request at: 2) at: 4) at: 3) == #unknown.
	self assert: (self isDeeplyReadOnly: request).
	request := TesseraJournalWire requestFrom: (TesseraJournalWire callRequest: { 7. #recipient. #deliver:. { #[7]. #[1 2]. #(7 1 0) }. 10 }).
	self assert: ((request at: 2) at: 2) equals: #recipient.
	self assert: ((request at: 2) at: 4) equals: { #[7]. #[1 2]. #(7 1 0) asArray }.
	request := TesseraJournalWire requestFrom: (TesseraJournalWire notesRequest: 3).
	self assert: request equals: #(#notes 3) asArray
]

{ #category : #tests }
TesseraJournalWireTest >> testAnAnswerAndTheNotesCrossTheWire [
	| answer notes |
	answer := TesseraJournalWire answerFrom: (TesseraJournalWire answerBytes: { #resolved. 1. { #created. #[5] }. nil } home: 7 token: 9).
	self assert: answer equals: { #answered. 7. 9. { #resolved. 1. { #created. #[5] }. nil } }.
	self assert: (self isDeeplyReadOnly: answer).
	notes := TesseraJournalWire answerFrom: (TesseraJournalWire notesBytes: { { 123. 7. #recipient. #deliver:. { #[7]. #[1 2]. #(7 1 0) }. { #created. #[9] } } } more: true).
	self assert: notes first equals: #notes.
	self assert: (notes at: 2) size equals: 1.
	self assert: (notes at: 2) first equals: { 123. 7. #recipient. #deliver:. { #[7]. #[1 2]. #(7 1 0) asArray }. { #created. #[9] } }.
	self assert: (notes at: 3).
	self assert: (self isDeeplyReadOnly: notes)
]

{ #category : #tests }
TesseraJournalWireTest >> testTheWireRefusesWhatItHasNoFormFor [
	self should: [ TesseraJournalWire encoded: 'text' ] raise: TesseraFrameError.
	self should: [ TesseraJournalWire callRequest: { 7. #journal. #authorize:. { 'text' }. 1 } ] raise: TesseraFrameError.
	self should: [ TesseraJournalWire requestFrom: (TesseraTce encode: { 1. 7. 1. 'forget:' utf8Encoded. { 4. #(1) }. 1 }) ] raise: TesseraFrameError.
	self should: [ TesseraJournalWire requestFrom: (TesseraTce encode: { 1. 7. 1. 'authorize:' utf8Encoded. { 4. #(1 2) }. 1 }) ] raise: TesseraFrameError.
	self should: [ TesseraJournalWire requestFrom: (TesseraTce encode: { 1. 7. 1. 'deliver:' utf8Encoded. { 4. #(1 2 3) }. 1 }) ] raise: TesseraFrameError.
	self should: [ TesseraJournalWire requestFrom: (TesseraTce encode: { 1. 7. 1. 'authorize:' utf8Encoded. { 9. #(1) }. 1 }) ] raise: TesseraFrameError.
	self should: [ TesseraJournalWire answerFrom: (TesseraTce encode: { 1. 7. 9. { 1. #[1] } }) ] raise: TesseraFrameError.
	self should: [ TesseraJournalWire answerFrom: (TesseraTce encode: #(5 1)) ] raise: TesseraFrameError.
	self should: [ TesseraJournalWire requestFrom: #[255 255] ] raise: TesseraFrameError
]

{ #category : #tests }
TesseraJournalWireTest >> testNoFalsificationIsTakenIll [
	"Whatever a peer writes in place of a request or an answer, the wire reads it or refuses it with a TesseraFrameError."
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'report'. TesseraJournalWire callRequest: { 7. #journal. #report:attempt:outcome:evidence:. { #[7]. 1. #unknown. #[] }. 9 } }.
				{ 'deliver'. TesseraJournalWire callRequest: { 7. #recipient. #deliver:. { #[7]. #[1 2]. #(7 1 0) }. 10 } }.
				{ 'notes'. TesseraJournalWire notesRequest: 3 } }
			refusing: { TesseraFrameError }
			do: [ :bytes | TesseraJournalWire requestFrom: bytes ])
		equals: ''.
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'answer'. TesseraJournalWire answerBytes: { #resolved. 1. { #created. #[5] }. nil } home: 7 token: 9 }.
				{ 'notes'. TesseraJournalWire notesBytes: { { 123. 7. #recipient. #deliver:. { #[7]. #[1 2]. #(7 1 0) }. { #created. #[9] } } } more: true } }
			refusing: { TesseraFrameError }
			do: [ :bytes | TesseraJournalWire answerFrom: bytes ])
		equals: ''
]
