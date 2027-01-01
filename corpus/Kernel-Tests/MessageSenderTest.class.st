"Who sent a message, as the receiver's turn learns it from the runtime (ChangeJournal writerOfSender, ChangeJournalBinding >> valueOfSender; ADR-017's note, ADR-035 K.4 item 6)."
Class {
	#name : #MessageSenderTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
MessageSenderTest >> actor [
	^ (Actor spawn: MessageSenderFixture) reference
]

{ #category : #tests }
MessageSenderTest >> testATurnKnowsWhoSentItsMessage [
	"What the sender had bound as it sent the message: nothing, or its writer and its workspace; the value of then, also
	where it has ended since or bound another one. A child of the turn and a process that runs no turn are told nothing."
	| actor nobody |
	actor := self actor.
	nobody := { nil. nil } asReadOnlyCopy.
	self assert: { nil. nil. nobody. false } equals: (actor request: #sender) value.
	ChangeJournal origin: 'w1' writer: 'evaluation in workspace w1' throughTools: false during: [
		self assert: { 'evaluation in workspace w1'. 'w1'. nobody. true } equals: (actor request: #sender) value.
		self assert: nil equals: ChangeJournal writerOfSender.
		actor send: #note ].
	self assert: { 'evaluation in workspace w1'. 'w1'. nobody. true } equals: (actor request: #noted) value.
	ChangeJournal writer: 'browser session 3' during: [
		self assert: { 'browser session 3'. nil. nobody. false } equals: (actor request: #sender) value ].
	self assert: { nil. nil. nobody. false } equals: (actor request: #sender) value
]

{ #category : #tests }
MessageSenderTest >> testWhatAnEvaluationStartsSendsAsTheEvaluation [
	"A future of the evaluation, and an actor that it spawned: whom they ask is told the evaluation's writer, in every turn."
	| actor var told var own |
	actor := self actor.
	told := ChangeJournal origin: 'w1' writer: 'evaluation in workspace w1' throughTools: false during: [
		own := self actor.
		[ (actor request: #sender) value ] future value ].
	self assert: #('evaluation in workspace w1' 'w1') asArray equals: { told at: 1. told at: 2 }.
	told := (own request: #senderOfRequestTo: with: actor) value.
	self assert: #('evaluation in workspace w1' 'w1') asArray equals: { told at: 1. told at: 2 }
]
