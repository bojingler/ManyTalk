"A machine that stays on its channel to the issuer, where that channel is quiet (TesseraCredentialKeeper quietMillis; §6.5.3; Appendix A, 'Order check interval'): when it asks again, and what its operator reads where the channel gives no answer. That a path which forgot the channel is found out so is a_node_that_only_listens_finds_a_forgotten_path's to show, across processes."
Class {
	#name : #TesseraQuietChannelTest,
	#superclass : #TesseraIssuerTestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #helpers }
TesseraQuietChannelTest >> losesItsAnswer: aKeeper [
	"The question that aKeeper asked on its channel finds no answer, and the keeper is on another channel again."
	aKeeper instVarNamed: 'answered' put: false.
	(aKeeper instVarNamed: 'link') closeBecause: 'no answer'.
	aKeeper step.
	self stepUntil: [ aKeeper isStaying ]
]

{ #category : #tests }
TesseraQuietChannelTest >> testTheShorterOfTwoTimesCounts [
	"Half a minute, or the order check interval where a deployment has a shorter one."
	self assert: (TesseraCredentialKeeper quietMillisWithin: TesseraProfile orderCheckIntervalMicros // 1000) equals: 30000.
	self assert: (TesseraCredentialKeeper quietMillisWithin: 20000) equals: 20000
]

{ #category : #tests }
TesseraQuietChannelTest >> testMachinesDoNotAskAtOneTime [
	"Each asks between 22.5 and 30 seconds after its last answer, by chance: machines that came back together, once the issuer's process had started again, spread."
	| keeper times |
	keeper := self stayingKeeperOf: 'node-4'.
	self assert: ((keeper instVarNamed: 'dueAt') - keeper now between: 15000 and: 30000).
	times := (1 to: 200) collect: [ :i | keeper quietMillis ].
	self assert: (times allSatisfy: [ :each | each between: 22500 and: 30000 ]).
	self assert: times asSet size > 100
]

{ #category : #tests }
TesseraQuietChannelTest >> testAQuietMachineAsksOnItsChannel [
	"Once the time is over it asks on the channel that it has, and stays there."
	| keeper link before |
	keeper := self stayingKeeperOf: 'node-4'.
	link := keeper instVarNamed: 'link'.
	before := lines size.
	keeper instVarNamed: 'dueAt' put: keeper now.
	keeper step.
	self deny: keeper isStaying.
	self stepUntil: [ keeper isStaying ].
	self assert: (keeper instVarNamed: 'link') == link.
	self assert: (keeper instVarNamed: 'dueAt') > (keeper now + 15000).
	self assert: lines size equals: before
]

{ #category : #tests }
TesseraQuietChannelTest >> testTheOperatorHearsOfASilentChannelOnceAnHour [
	"The first is told at once, those of the next hour with one line and their number."
	| keeper before told |
	keeper := self stayingKeeperOf: 'node-4'.
	before := lines size.
	told := [ (lines copyFrom: before + 1 to: lines size) asArray ].
	self losesItsAnswer: keeper.
	self assert: told value equals: { 'the channel to the identity authority gave no answer (no answer) and is made again' }.
	2 timesRepeat: [ self losesItsAnswer: keeper ].
	self assert: told value size equals: 1.
	keeper instVarNamed: 'endingToldAt' put: keeper now - 3600000.
	self losesItsAnswer: keeper.
	self assert: told value size equals: 2.
	self assert: told value last equals: 'the channel to the identity authority gave no answer (no answer) and is made again, 3 times since the last such line'
]
