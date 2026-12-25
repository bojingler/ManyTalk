"Spike (a) of TM0, as tests: a request to a home is one actor turn that evaluates inside Transaction atomic:, leaves the transaction by an exception carrying the encoded change and result as bytes, proposes the change to its log, waits for the answer and applies the change. The tests pin that the attempt's writes are rolled back while the bytes come out (up to a 1 MiB change), that an effect inside the turn's transaction is refused before effect, and that requests in flight at once are served one turn at a time, each seeing the change the one before applied."
Class {
	#name : #SpikeTurnTest,
	#superclass : #TestCase,
	#category : 'Tessera-Spikes'
}

{ #category : #fixtures }
SpikeTurnTest >> newHome [
	"A home actor over a fresh log actor, its stock 10."
	^ self newHomeOver: (Actor spawn: SpikeLog) reference
]

{ #category : #tests }
SpikeTurnTest >> testAOneMebibyteChangeCrossesTheAbort [
	| answer |
	answer := (self newHome request: #reserve:padding: with: 3 with: 1048576) observation value.
	self assert: (answer at: 1) equals: 10.
	self assert: (answer at: 4) equals: 1048580.
	self assert: (answer at: 2) equals: 7
]

{ #category : #tests }
SpikeTurnTest >> testAnActorSendInsideTheTurnsTransactionIsRefused [
	"The home's send to its log inside the turn's transaction is refused before effect. The log
	takes no message from the home here, so the test asks it for its size afterwards: that request
	runs after the log's first turn, which builds its behaviour, so no turn of the test's actors is
	left running when it ends (a test run reports a turn left over, slice WS-K79)."
	| log |
	log := (Actor spawn: SpikeLog) reference.
	self
		assert: ((self newHomeOver: log) request: #tryActorSendInTransaction) observation value
		equals: #refused.
	self assert: (log request: #size) observation value equals: 0
]

{ #category : #tests }
SpikeTurnTest >> testRequestsAreServedOneTurnAtATime [
	| home tasks answers |
	home := self newHome.
	tasks := (1 to: 3) collect: [ :i | home request: #reserve: with: 1 ].
	answers := (tasks collect: [ :task | task observation value ]) asArray.
	self assert: (answers collect: [ :answer | answer at: 1 ]) equals: #(10 9 8) asArray.
	self assert: (answers collect: [ :answer | answer at: 2 ]) equals: #(9 8 7) asArray.
	self assert: (answers collect: [ :answer | answer at: 3 ]) equals: #(1 2 3) asArray
]

{ #category : #tests }
SpikeTurnTest >> testTheTurnLeavesItsTransactionAndAppliesTheChange [
	| answer |
	answer := (self newHome request: #reserve: with: 3) observation value.
	self assert: (answer at: 1) = 10 description: 'the abort restored the state'.
	self assert: (answer at: 2) = 7 description: 'the committed change was applied'.
	self assert: (answer at: 3) equals: 1.
	self assert: (answer at: 4) equals: 4.
	self assert: (answer at: 5) = 7 description: 'the result came out of the aborted attempt'
]

{ #category : #fixtures }
SpikeTurnTest >> newHomeOver: aLogReference [
	"A home actor over the log actor aLogReference names, its stock 10."
	^ (Actor spawn: SpikeHome with: (ActorSpec build: [ :spec | spec name: 'spike home'; arguments: aLogReference ])) reference
]
