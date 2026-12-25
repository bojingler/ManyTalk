"The non-production journal's loop (TesseraJournalLoop; TM6's slice 6k2) without a connection, over its records in memory (TesseraJournalRecords inMemory): a leader's calls, as payloads of TesseraJournalWire, take an item through registration, authorization, delivery, its report and its acknowledgement, each recorded before it is answered and noted with its answer; a journal started again over the same records replays them to the same state, the same notes and the recipient's same orders, and answers on from there; a record that replays to another answer, or one of another kind, stops the journal (TesseraLogFault); the notes are answered a page at a time."
Class {
	#name : #TesseraJournalLoopTest,
	#superclass : #TestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraJournalLoopTest >> call: anOperation of: aTarget with: someArguments token: aToken on: aLoop [
	"The answer of aLoop to a call of home 7's leader, through the wire both ways."
	| answer |
	answer := TesseraJournalWire answerFrom: (aLoop answerTo: (TesseraJournalWire callRequest: { 7. aTarget. anOperation. someArguments. aToken })).
	self assert: answer first equals: #answered.
	self assert: (answer at: 2) equals: 7.
	self assert: (answer at: 3) equals: aToken.
	^ answer at: 4
]

{ #category : #helpers }
TesseraJournalLoopTest >> instruction: anInteger [
	^ TesseraTce encode: { 'ship' utf8Encoded. anInteger }
]

{ #category : #helpers }
TesseraJournalLoopTest >> registration [
	"A JREG's canonical bytes for one effect, ID 7 (TesseraTestJournalTest registrationOf:effects:binding:)."
	^ TesseraTce encode: (TesseraRecords
		journalRegistrationKey: (TesseraRecords keyTimeline: 1 home: 1 caller: 'caller-A' utf8Encoded session: 1001 token: 't1' utf8Encoded)
		binding: #(1 1)
		transition: #(1 1 1 1 5)
		receipt: #(1 2 3)
		effects: { { 0. 7. self instruction: 1 } })
]

{ #category : #tests }
TesseraJournalLoopTest >> testAJournalStartedAgainReplaysWhatItRecorded [
	"§6.4.1 L1602: a durable journal outside image rollback; the process's journal killed and started again over its data directory answers on as it would have."
	| records loop again |
	records := TesseraJournalRecords inMemory.
	loop := TesseraJournalLoop records: records recipient: #idempotent connections: nil.
	self call: #register: of: #journal with: { self registration } token: 1 on: loop.
	self call: #authorize: of: #journal with: #(7) token: 2 on: loop.
	self call: #deliver: of: #recipient with: { 7. self instruction: 1. #(1 5 0) } token: 3 on: loop.
	loop stop.
	again := TesseraJournalLoop records: records reopened recipient: #idempotent connections: nil.
	self assert: again notes equals: loop notes.
	self assert: again recipient orderCount equals: 1.
	self assert: (again journal lookup: 7) equals: (loop journal lookup: 7).
	self assert: (self call: #deliver: of: #recipient with: { 7. self instruction: 1. #(1 5 0) } token: 4 on: again) first equals: #exists.
	self assert: (self call: #report:attempt:outcome:evidence: of: #journal with: { 7. 1. #exists. #[5] } token: 5 on: again) equals: #(#resolved) asArray.
	self assert: again recipient orderCount equals: 1.
	self assert: again notes size equals: 5
]

{ #category : #tests }
TesseraJournalLoopTest >> testARecipientOfAnotherModeIsRefused [
	self should: [ TesseraJournalLoop records: TesseraJournalRecords inMemory recipient: #forgetful connections: nil ] raise: Error
]

{ #category : #tests }
TesseraJournalLoopTest >> testARecordThatReplaysToAnotherAnswerStopsTheJournal [
	| records other |
	records := TesseraJournalRecords inMemory.
	records append: { 1 } , (TesseraJournalWire noteStructure: { 1. 7. #journal. #authorize:. #(7). #(#authorized 1) }).
	records detach.
	self should: [ TesseraJournalLoop records: records reopened recipient: #idempotent connections: nil ] raise: TesseraLogFault.
	other := TesseraJournalRecords inMemory.
	other append: #(2 3).
	other detach.
	self should: [ TesseraJournalLoop records: other reopened recipient: #idempotent connections: nil ] raise: TesseraLogFault
]

{ #category : #tests }
TesseraJournalLoopTest >> testAnItemGoesThroughTheJournalsLoop [
	"§6.4.1 L1602 to L1634, §6.4.2 L1638, §6.4.5: a leader's calls, each recorded before it is answered and noted with its answer, in order."
	| records loop |
	records := TesseraJournalRecords inMemory.
	loop := TesseraJournalLoop records: records recipient: #idempotent connections: nil.
	self assert: (self call: #register: of: #journal with: { self registration } token: 1 on: loop) first equals: #registered.
	self assert: (self call: #authorize: of: #journal with: #(7) token: 2 on: loop) equals: #(#authorized 1) asArray.
	self assert: (self call: #deliver: of: #recipient with: { 7. self instruction: 1. #(1 5 0) } token: 3 on: loop) first equals: #created.
	self assert: (self call: #report:attempt:outcome:evidence: of: #journal with: { 7. 1. #created. #[5] } token: 4 on: loop) equals: #(#resolved) asArray.
	self assert: (self call: #acknowledge: of: #journal with: #(7) token: 5 on: loop) first equals: #acknowledged.
	self assert: (self call: #lookup: of: #journal with: #(7) token: 6 on: loop) first equals: #acknowledged.
	self assert: records size equals: 6.
	self assert: (loop notes collect: [ :each | each at: 4 ]) asArray equals: #(#register: #authorize: #deliver: #report:attempt:outcome:evidence: #acknowledge: #lookup:) asArray.
	self assert: (loop notes collect: [ :each | each at: 3 ]) asArray equals: #(#journal #journal #recipient #journal #journal #journal) asArray.
	self assert: (loop notes allSatisfy: [ :each | (each at: 2) = 7 and: [ each first isInteger ] ]).
	self assert: (loop notes at: 2) last equals: #(#authorized 1) asArray.
	self assert: loop recipient orderCount equals: 1
]

{ #category : #tests }
TesseraJournalLoopTest >> testTheNotesAreAnsweredAPageAtATime [
	| loop first rest past |
	loop := TesseraJournalLoop records: TesseraJournalRecords inMemory recipient: #idempotent connections: nil.
	1 to: 70 do: [ :i | self call: #lookup: of: #journal with: { i } token: i on: loop ].
	first := TesseraJournalWire answerFrom: (loop answerTo: (TesseraJournalWire notesRequest: 1)).
	self assert: (first at: 2) size equals: TesseraJournalWire notesPerAnswer.
	self assert: (first at: 3).
	rest := TesseraJournalWire answerFrom: (loop answerTo: (TesseraJournalWire notesRequest: 65)).
	self assert: ((rest at: 2) collect: [ :each | (each at: 5) first ]) asArray equals: #(65 66 67 68 69 70) asArray.
	self deny: (rest at: 3).
	past := TesseraJournalWire answerFrom: (loop answerTo: (TesseraJournalWire notesRequest: 71)).
	self assert: (past at: 2) isEmpty.
	self deny: (past at: 3)
]

{ #category : #tests }
TesseraJournalLoopTest >> testNoFalsifiedRequestEndsTheJournal [
	"Each request of the journal's wire, falsified, is answered or a TesseraFrameError, which ends the channel; the journal goes on."
	| loop |
	loop := TesseraJournalLoop records: TesseraJournalRecords inMemory recipient: #idempotent connections: nil.
	self
		assert: (TesseraFalsifier
			refutationsOf: {
				{ 'register'. TesseraJournalWire callRequest: { 1. #journal. #register:. { self registration }. 1 } }.
				{ 'authorize'. TesseraJournalWire callRequest: { 1. #journal. #authorize:. { 7 }. 2 } }.
				{ 'deliver'. TesseraJournalWire callRequest: { 1. #recipient. #deliver:. { 7. self instruction: 1. #(1 5 0) }. 3 } }.
				{ 'report'. TesseraJournalWire callRequest: { 1. #journal. #report:attempt:outcome:evidence:. { 7. 1. #exists. #[5] }. 4 } } }
			refusing: { TesseraFrameError }
			do: [ :bytes | loop answerTo: bytes ])
		equals: ''
]
