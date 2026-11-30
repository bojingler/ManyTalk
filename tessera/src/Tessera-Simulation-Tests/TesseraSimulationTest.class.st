"Tessera-Simulation's pieces against the TESSERA session's TM2 design and TESSERA §2.1, §2.4: the seeded generator is splitmix64 (its published outputs for seed 0) and a pure function of its seed; the event queue orders by time and then by arrival; the memory store keeps through a crash what it acknowledged, refuses a second writer and a write past its quota before effect, and stops at a damaged entry or vote until it is rebuilt, keeping its vote."
Class {
	#name : #TesseraSimulationTest,
	#superclass : #TestCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraSimulationTest >> entry: anIndex term: aTerm payload: someBytes [
	^ TesseraLogEntry group: 'group-s' utf8Encoded term: aTerm index: anIndex home: 2 type: #mutationCompletion payload: someBytes
]

{ #category : #tests }
TesseraSimulationTest >> testADamagedEntryStopsTheNodeUntilItIsRebuiltWithItsVote [
	| store |
	store := TesseraMemoryStore node: 1 quota: 1000.
	store attach: #first.
	store append: (self entry: 1 term: 1 payload: #[1]) by: #first.
	store setTerm: 3 vote: 2 by: #first.
	store damageEntry: 1 payload: #[9].
	self should: [ store entryAt: 1 ] raise: TesseraLogFault.
	self assert: store isStopped.
	self should: [ store append: (self entry: 2 term: 1 payload: #[2]) by: #first ] raise: TesseraLogFault.
	self assert: store rebuild equals: 1.
	self deny: store isStopped.
	self assert: store lastIndex equals: 0.
	self assert: store termAndVote = #(3 2) description: 'a rebuilt voter keeps the vote it cast'.
	store damageVote.
	self should: [ store termAndVote ] raise: TesseraLogFault.
	store rebuild.
	self assert: store termAndVote = #(3 #abstain) description: 'a vote it cannot verify: no vote in that term'
]

{ #category : #tests }
TesseraSimulationTest >> testASecondWriterAndAWritePastTheQuotaAreRefusedBeforeEffect [
	| store |
	store := TesseraMemoryStore node: 1 quota: 4.
	store attach: #first.
	self should: [ store attach: #second ] raise: TesseraStoreRefused.
	self should: [ store append: (self entry: 1 term: 1 payload: #[1]) by: #second ] raise: TesseraStoreRefused.
	store append: (self entry: 1 term: 1 payload: #[1 2 3]) by: #first.
	self should: [ store append: (self entry: 2 term: 1 payload: #[4 5]) by: #first ] raise: TesseraStoreRefused.
	self assert: store lastIndex equals: 1.
	self assert: store used equals: 3
]

{ #category : #tests }
TesseraSimulationTest >> testEventsComeInTheOrderOfTheirTimeThenOfTheirArrival [
	| q out |
	q := TesseraEventQueue new.
	q add: #c at: 5.
	q add: #a at: 1.
	q add: #d at: 5.
	q add: #b at: 3.
	q add: #dropped at: 4.
	self assert: (q removeAllSuchThat: [ :e | e = #dropped ]) equals: 1.
	self assert: q nextTime equals: 1.
	out := OrderedCollection new.
	[ q isEmpty ] whileFalse: [ out add: q next last ].
	self assert: out asArray equals: #(#a #b #c #d).
	self assert: q nextTime isNil
]

{ #category : #tests }
TesseraSimulationTest >> testTheGeneratorIsSplitmix64AndAFunctionOfItsSeed [
	| r a b |
	r := TesseraSeededRandom seed: 0.
	self assert: r next equals: 16rE220A8397B1DCDAF.
	self assert: r next equals: 16r6E789E6AA1B965F4.
	self assert: r next equals: 16r06C45D188009454F.
	a := TesseraSeededRandom seed: 42.
	b := TesseraSeededRandom seed: 42.
	self assert: ((1 to: 20) collect: [ :i | a nextBelow: 1000 ]) asArray equals: ((1 to: 20) collect: [ :i | b nextBelow: 1000 ]) asArray
]

{ #category : #tests }
TesseraSimulationTest >> testTheStoreKeepsWhatItAcknowledgedThroughACrash [
	| store |
	store := TesseraMemoryStore node: 1 quota: 1000.
	store attach: #first.
	store append: (self entry: 1 term: 1 payload: #[1 2 3]) by: #first.
	store append: (self entry: 2 term: 1 payload: #[4]) by: #first.
	store setTerm: 2 vote: 3 by: #first.
	store detach: #first.
	store attach: #second.
	self assert: store lastIndex equals: 2.
	self assert: store lastTerm equals: 1.
	self assert: ((store entriesFrom: 1) collect: [ :each | each payload ]) asArray equals: { #[1 2 3]. #[4] }.
	self assert: store termAndVote equals: #(2 3).
	self assert: store used equals: 4.
	store truncateFrom: 2 by: #second.
	self assert: store lastIndex equals: 1
]
