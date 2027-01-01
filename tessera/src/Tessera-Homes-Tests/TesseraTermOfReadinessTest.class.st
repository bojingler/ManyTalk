"What a leader evaluated in one term is proposed in that term alone (TESSERA §2.1, §1.2): here two replicas over one log, of which the second becomes the leader after the first was ready, commits, and the first then goes on with what it had. Until now its entry was committed. It rested on a state of before, so every replica refused it, and the home with it, for good: the entry stands in the log."
Class {
	#name : #TesseraTermOfReadinessTest,
	#superclass : #TesseraHomeTest,
	#instVars : [ 'first', 'second' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraTermOfReadinessTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ ((Behavior selectorsOf: self) select: [ :each | each asString beginsWith: 'test' ]) asArray
]

{ #category : #helpers }
TesseraTermOfReadinessTest >> begin [
	"first is ready in its term, and its port is told of no other; second leads after it."
	first := TesseraHome spawnWith: configuration log: (TesseraStaleTermAddress of: log).
	self ask: first to: #recover.
	self assert: (self stock: 5 token: 't1' at: first) isCommitted.
	second := TesseraHome spawnWith: configuration log: log.
	self ask: second to: #recover
]

{ #category : #helpers }
TesseraTermOfReadinessTest >> stock: aCount token: aToken at: aReplica [
	^ self ask: aReplica to: #submit: with: (self attempt: #stock:count: with: { 'widget'. aCount } token: aToken)
]

{ #category : #helpers }
TesseraTermOfReadinessTest >> reserve: aCount token: aToken at: aReplica [
	^ self ask: aReplica to: #submit: with: (self attempt: #reserve:of: with: { aCount. 'widget' } token: aToken)
]

{ #category : #helpers }
TesseraTermOfReadinessTest >> checkTheHomeLives [
	"A replica that reads the whole log holds what the others hold, and serves."
	| third |
	third := TesseraHome spawnWith: configuration log: log.
	self ask: third to: #recover.
	self deny: (self ask: third to: #isQuarantined).
	self assert: (self stock: 1 token: 'last' at: third) isCommitted.
	self ask: second to: #applyThrough: with: (log request: #committedIndex) observation value.
	self deny: (self ask: second to: #isQuarantined).
	self assert: (self ask: second to: #stateDigest) equals: (self ask: third to: #stateDigest)
]

{ #category : #tests }
TesseraTermOfReadinessTest >> testTheSameRequestUnderAnotherLeader [
	"The caller heard nothing of the first and asked the second, which answered. The first commits nothing, and says what it knows: nothing for certain. The answer stays the one that was given."
	| answered late |
	self begin.
	answered := self reserve: 2 token: 't2' at: second.
	self assert: answered isCommitted.
	late := self reserve: 2 token: 't2' at: first.
	self assert: late kind equals: #outcomeUnknown.
	self assert: (self reserve: 2 token: 't2' at: second) receipt equals: answered receipt.
	self checkTheHomeLives
]

{ #category : #tests }
TesseraTermOfReadinessTest >> testAnotherRequestUnderAnotherLeader [
	"Two requests about one object: the first's rests on the object as it was before the second's."
	self begin.
	self assert: (self reserve: 2 token: 't2' at: second) isCommitted.
	self assert: (self reserve: 2 token: 't3' at: first) kind equals: #outcomeUnknown.
	self assert: (self reserve: 2 token: 't3' at: second) isCommitted.
	self checkTheHomeLives
]

{ #category : #tests }
TesseraTermOfReadinessTest >> testAQueryUnderAnotherLeader [
	"A strict query is ordered by an entry, too: its answer would be one of before the second's commit, told after it. Whoever asked hears that the home is unavailable (TesseraHome worldServe:)."
	| query |
	self begin.
	self assert: (self reserve: 2 token: 't2' at: second) isCommitted.
	query := TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: #countOf:) arguments: { 'widget' } declared: #()).
	self should: [ (first request: #query: with: query) observation value ] raise: TesseraLeadershipLost.
	self assert: (self ask: second to: #query: with: query) result equals: 3.
	self checkTheHomeLives
]

{ #category : #tests }
TesseraTermOfReadinessTest >> testAnEffectUnderAnotherLeader [
	"A request that changes no object and enqueues an instruction. Nothing that it read is another one since, so that no replica would refuse a second entry for it: it would have run twice, with two effects and two receipts."
	| notify answered |
	self begin.
	notify := [ :replica | self ask: replica to: #submit: with: (self attempt: #notify: with: { 'widget' } token: 't2') ].
	answered := notify value: second.
	self assert: answered isCommitted.
	self assert: (notify value: first) kind equals: #outcomeUnknown.
	self ask: second to: #applyThrough: with: (log request: #committedIndex) observation value.
	self assert: (self ask: second to: #outboxItems) size equals: 1.
	self assert: (notify value: second) receipt equals: answered receipt.
	self checkTheHomeLives
]
