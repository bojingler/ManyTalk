"Wrong entries, planted: the judge of TesseraEveryStepTest has to say so of each (whyNot:before:), or its silence says little. Every replica takes them."
Class {
	#name : #TesseraStepJudgeTest,
	#superclass : #TesseraEveryStepTest,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraStepJudgeTest class >> testSelectors [
	^ ((Behavior selectorsOf: self) select: [ :each | each asString beginsWith: 'test' ]) asArray
]

{ #category : #helpers }
TesseraStepJudgeTest >> plant: anEntry type: aType [
	(log request: #propose:home:payload: withArguments: { aType. configuration home. TesseraTce encode: anEntry } asReadOnlyCopy) observation value
]

{ #category : #helpers }
TesseraStepJudgeTest >> refuse: aName [
	"Whatever was planted, the judge or a replica has to say so."
	| why |
	why := self whatIsWrong.
	self assert: why notNil description: aName , ' passes'
]

{ #category : #tests }
TesseraStepJudgeTest >> testAnEarlierAttemptAfterALaterOne [
	"Dispatching 2, and then an answer of before brings Dispatching 1."
	self shippedAndThen: #(1).
	self plant: (TesseraHomeEntries outboxControlHome: configuration home changes: { { effect. 2. 2. #[] } }) type: #outboxControl.
	self plant: (TesseraHomeEntries outboxControlHome: configuration home changes: { { effect. 2. 1. #[] } }) type: #outboxControl.
	self refuse: 'an earlier attempt after a later one'
]

{ #category : #tests }
TesseraStepJudgeTest >> testARangeRetiredWithAnOpenSession [
	"SRR of a run that holds a session still open, with a completion of its own."
	self stocked.
	self plant: (TesseraHomeEntries retiredRangeHome: configuration home low: session high: session admitted: #()) type: #sessionControl.
	self refuse: 'an open session retired with its range'
]

{ #category : #tests }
TesseraStepJudgeTest >> testACompactionThatDeniesAdmissions [
	"SRT with the disposition NoAdmissions for a session under which a request completed, whose completion is there still."
	self stocked.
	self tell: home all: { self close }.
	self plant: (TesseraHomeEntries sessionCompactHome: configuration home session: session disposition: 1) type: #sessionControl.
	self refuse: 'a session with completions compacted as one without'
]

{ #category : #tests }
TesseraStepJudgeTest >> testARetirementWithTheWrongDisposition [
	| digest |
	self stocked.
	digest := TesseraRecords digestOf: (TesseraTce decode: (self attempt: #stock:count: with: { 'widget'. 9 } token: 's1') key).
	self plant: (TesseraHomeEntries retirementHome: configuration home cuts: #() keys: { { digest. 2 } }) type: #retirement.
	self refuse: 'a committed request retired as a rejected one, before its time'
]

{ #category : #tests }
TesseraStepJudgeTest >> testABlockOfEffectIdsGivenOutAlready [
	| block |
	self stocked.
	block := (self loggedBlocks last copyFrom: 1 to: 7) asArray.
	self plant: (TesseraHomeEntries blockHome: configuration home term: 9 serials: { (block at: 5) + 1. (block at: 5) + 10 } effects: { block at: 6. block at: 7 }) type: #allocationBlock.
	self refuse: 'effect IDs given out twice, in a block that names another term than its entry''s'
]

{ #category : #tests }
TesseraStepJudgeTest >> testAnEffectIdTakenTwice [
	"Two requests under two keys, the second's effect under the ID of the first's."
	| entry key |
	self shippedAndThen: #().
	entry := TesseraTce decode: ((log request: #entriesFrom: with: 1) observation value select: [ :each | each type = #mutationCompletion ]) last payload.
	key := TesseraTce decode: (self attempt: #ship:of: with: { 1. 'widget' } token: 'other') key.
	self plant: ((entry copyFrom: 1 to: entry size) at: 2 put: key; at: 5 put: #(); at: 9 put: #(); yourself) type: #mutationCompletion.
	self refuse: 'one effect ID for two requests'
]

{ #category : #tests }
TesseraStepJudgeTest >> testTheControl [
	self shippedAndThen: #(1 2 3 5).
	self tell: home all: { self close }.
	self assert: self whatIsWrong isNil
]
