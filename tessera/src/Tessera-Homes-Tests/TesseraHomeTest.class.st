"TesseraHome against TESSERA §1.2, §1.4 and §2.3, one home in one image: each test opens a home of its own over a fresh log, its session issued by a fresh identity authority, and sends it attempts and queries as a caller does, by their canonical bytes."
Class {
	#name : #TesseraHomeTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'configuration', 'log', 'home', 'rootRef', 'caller', 'statement', 'session' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #helpers }
TesseraHomeTest >> ask: anActor to: aSelector [
	^ (anActor request: aSelector) observation value
]

{ #category : #helpers }
TesseraHomeTest >> ask: anActor to: aSelector with: anArgument [
	^ (anActor request: aSelector with: anArgument) observation value
]

{ #category : #helpers }
TesseraHomeTest >> attempt: aSelector with: someArguments token: aToken [
	^ TesseraAttempt key: (self keyOf: aToken caller: caller session: session) binding: (self bindingOf: aSelector with: someArguments) statement: statement attempt: 1
]

{ #category : #helpers }
TesseraHomeTest >> bindingOf: aSelector with: someArguments [
	^ TesseraTce encode: (TesseraRecords bindingReceiver: rootRef operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments preconditions: #() declared: (TesseraRecords declared: #()))
]

{ #category : #helpers }
TesseraHomeTest >> configurationOfHome: aHome [
	"A home with blocks of the authority's OIDs and effect IDs."
	^ TesseraHomeConfiguration
		home: aHome
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture)
		serials: (authority request: #reserveOidsFor:incarnation: with: aHome with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: aHome with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-homes-test' utf8Encoded)
		credential: (self ask: authority to: #credentialBytes)
		floor: (self ask: authority to: #floorBytes)
]

{ #category : #helpers }
TesseraHomeTest >> entries [
	^ self ask: log to: #committedIndex
]

{ #category : #helpers }
TesseraHomeTest >> keyOf: aToken caller: aCaller session: aSession [
	^ TesseraTce encode: (TesseraRecords keyTimeline: 1 home: configuration home caller: aCaller session: aSession token: aToken utf8Encoded)
]

{ #category : #helpers }
TesseraHomeTest >> lookUp: aSelector with: someArguments token: aToken [
	^ self ask: home to: #lookUp: with: (self attempt: aSelector with: someArguments token: aToken)
]

{ #category : #helpers }
TesseraHomeTest >> query: aSelector with: someArguments [
	^ self ask: home to: #query: with: (TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments declared: #()))
]

{ #category : #running }
TesseraHomeTest >> setUp [
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-homes' utf8Encoded ])) reference.
	configuration := self configurationOfHome: (self ask: authority to: #createHome).
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open.
	caller := 'caller-A' utf8Encoded.
	statement := self ask: authority to: #issueSessionTo: with: caller.
	session := (TesseraStatement fromSigned: statement) body first
]

{ #category : #helpers }
TesseraHomeTest >> submit: aSelector with: someArguments token: aToken [
	^ self ask: home to: #submit: with: (self attempt: aSelector with: someArguments token: aToken)
]

{ #category : #tests }
TesseraHomeTest >> testAHomeRebuiltFromItsLogHasTheSameState [
	| replica retry |
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self submit: #reserve:of: with: { 2. 'widget' } token: 't2'.
	self submit: #reserve:of: with: { 9. 'widget' } token: 't3'.
	self submit: #ship:of: with: { 1. 'widget' } token: 't4'.
	self query: #countOf: with: { 'widget' }.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
	self assert: (self ask: replica to: #outboxItems) equals: (self ask: home to: #outboxItems).
	self assert: (self ask: replica to: #rootReference) equals: rootRef.
	retry := self ask: replica to: #submit: with: (self attempt: #reserve:of: with: { 2. 'widget' } token: 't2').
	self assert: retry isCommitted.
	self assert: retry receipt equals: (self submit: #reserve:of: with: { 2. 'widget' } token: 't2') receipt
]

{ #category : #tests }
TesseraHomeTest >> testARequestCommitsOnceAndItsRetryAnswersTheSameReceipt [
	| first again |
	first := self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self assert: first isCommitted.
	self assert: first result equals: 5.
	self assert: first revision equals: 2.
	self assert: first receiptRecord first equals: 22.
	self assert: (first receiptRecord at: 4) equals: 2.
	again := self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self assert: again isCommitted.
	self assert: again receipt = first receipt description: 'a retry answers the exact receipt (§1.4)'.
	self assert: self entries = 2 description: 'and proposes nothing'.
	self assert: (self query: #countOf: with: { 'widget' }) result equals: 5
]

{ #category : #tests }
TesseraHomeTest >> testATransitionPastTheBoundIsNotAdmitted [
	| refused |
	refused := self submit: #grow: with: { 1000000 } token: 't1'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(transitionBytes)'.
	self assert: (self lookUp: #grow: with: { 1000000 } token: 't1') kind equals: #unrecorded
]

{ #category : #tests }
TesseraHomeTest >> testAnApplicationFailureIsRecordedAndStaysRejected [
	| rejected again |
	self submit: #stock:count: with: { 'widget'. 1 } token: 't1'.
	rejected := self submit: #reserve:of: with: { 2. 'widget' } token: 't2'.
	self assert: rejected isRejected.
	self assert: rejected reason equals: 1.
	self assert: rejected detail equals: #(#signal #Error 'not enough widget').
	self submit: #stock:count: with: { 'widget'. 5 } token: 't3'.
	again := self submit: #reserve:of: with: { 2. 'widget' } token: 't2'.
	self assert: again isRejected.
	self assert: again receipt = rejected receipt description: 'a recorded rejection closes the key (§1.4)'.
	self assert: (self query: #countOf: with: { 'widget' }) result equals: 6.
	self assert: (self query: #sold with: #()) result = 0 description: 'the rejected turn changed nothing'
]

{ #category : #tests }
TesseraHomeTest >> testAnEffectInsideTheTurnIsNotAdmittedAndRecordsNothing [
	| refused |
	refused := self submit: #spawnSomething with: #() token: 't1'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(instructionSet)'.
	self assert: self entries equals: 1.
	self assert: (self lookUp: #spawnSomething with: #() token: 't1') kind equals: #unrecorded
]

{ #category : #tests }
TesseraHomeTest >> testAnotherBindingUnderTheKeyIsAConflict [
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self assert: (self submit: #stock:count: with: { 'widget'. 6 } token: 't1') kind equals: #requestIdConflict.
	self assert: (self query: #countOf: with: { 'widget' }) result equals: 5
]

{ #category : #tests }
TesseraHomeTest >> testOpenPublishesTheRootAndLogsIt [
	self assert: rootRef class equals: TesseraQualifiedReference.
	self assert: (TesseraOids homeOf: rootRef oid) equals: configuration home.
	self assert: (self ask: home to: #revision) equals: 1.
	self assert: self entries equals: 1
]

{ #category : #tests }
TesseraHomeTest >> testResultsAreValuesOrLiveReferences [
	| item refused |
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self submit: #stock:count: with: { 'gadget'. 2 } token: 't2'.
	item := (self submit: #item: with: { 'widget' } token: 't3') result.
	self assert: item class equals: TesseraQualifiedReference.
	self assert: item timeline equals: 1.
	self assert: (TesseraOids homeOf: item oid) equals: configuration home.
	self deny: item oid = rootRef oid.
	self assert: (self query: #labels with: #()) result equals: #('gadget' 'widget').
	refused := self submit: #itemsCollection with: #() token: 't4'.
	self assert: refused isRejected.
	self assert: refused detail first equals: #resultNotAValue
]

{ #category : #tests }
TesseraHomeTest >> testSessionsAtTheHome [
	| unverified first recorded other foreign |
	unverified := self ask: home to: #submit: with: (TesseraAttempt key: (self keyOf: 't1' caller: caller session: session) binding: (self bindingOf: #stock:count: with: { 'widget'. 1 }) statement: nil attempt: 1).
	self assert: unverified kind equals: #notAdmitted.
	self assert: unverified text equals: #SessionUnverified.
	self assert: self entries = 1 description: 'a refusal proposes nothing'.
	first := self submit: #stock:count: with: { 'widget'. 1 } token: 't1'.
	self assert: first isCommitted.
	recorded := self ask: home to: #submit: with: (TesseraAttempt key: (self keyOf: 't2' caller: caller session: session) binding: (self bindingOf: #stock:count: with: { 'widget'. 1 }) statement: nil attempt: 1).
	self assert: recorded isCommitted description: 'a recorded session needs no statement'.
	other := self ask: home to: #submit: with: (TesseraAttempt key: (self keyOf: 't3' caller: 'caller-B' utf8Encoded session: session) binding: (self bindingOf: #stock:count: with: { 'widget'. 1 }) statement: statement attempt: 1).
	self assert: other kind equals: #unauthorized.
	foreign := self ask: home to: #submit: with: (TesseraAttempt key: (self keyOf: 't4' caller: caller session: session + 1) binding: (self bindingOf: #stock:count: with: { 'widget'. 1 }) statement: statement attempt: 1).
	self assert: foreign text = #SessionUnverified description: 'a statement of another session is no evidence'
]

{ #category : #tests }
TesseraHomeTest >> testStatusLookupsAreLogged [
	| before committed after |
	before := self lookUp: #stock:count: with: { 'widget'. 1 } token: 't1'.
	self assert: before kind equals: #unrecorded.
	self assert: before revision equals: 2.
	self assert: self entries = 2 description: 'a lookup is a logged observation (§2.3)'.
	committed := self submit: #stock:count: with: { 'widget'. 1 } token: 't1'.
	after := self lookUp: #stock:count: with: { 'widget'. 1 } token: 't1'.
	self assert: after isCommitted.
	self assert: after receipt equals: committed receipt.
	self assert: (self lookUp: #stock:count: with: { 'widget'. 2 } token: 't1') kind equals: #requestIdConflict
]

{ #category : #tests }
TesseraHomeTest >> testStrictQueriesReadAndAMutatingQueryIsRefused [
	| read |
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	read := self query: #countOf: with: { 'widget' }.
	self assert: read kind equals: #read.
	self assert: read result equals: 5.
	self assert: read revision equals: 3.
	self assert: (self query: #bump with: #()) kind equals: #mutationRequiresRequest.
	self assert: (self query: #sold with: #()) result = 0 description: 'the refused query changed nothing'.
	self assert: (self query: #countOf: with: { 'gadget' }) kind = #queryFailed description: 'a failing query records nothing'
]

{ #category : #tests }
TesseraHomeTest >> testWhatCannotBePersistedIsRejected [
	| refused |
	refused := self submit: #storeBlock with: #() token: 't1'.
	self assert: refused isRejected.
	self assert: refused detail first equals: #notPersistable.
	self assert: (self query: #sold with: #()) result equals: 0
]

{ #category : #tests }
TesseraHomeTest >> testEffectsBecomeSelfContainedOutboxItems [
	| shipped effectId items item obx again |
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	shipped := self submit: #ship:of: with: { 2. 'widget' } token: 't2'.
	self assert: shipped isCommitted.
	self assert: shipped result equals: 1.
	self assert: (shipped receiptRecord at: 7) size = 1 description: 'the receipt lists the effect (R7)'.
	effectId := ((shipped receiptRecord at: 7) first) at: 2.
	self assert: (TesseraOids homeOf: effectId) equals: configuration home.
	self assert: (TesseraOids serialOf: effectId) = 1 description: 'the first effect ID of the reservation (§6.4.1)'.
	items := self ask: home to: #outboxItems.
	self assert: items size equals: 1.
	item := items first.
	self assert: item first equals: effectId.
	self assert: (item at: 2) equals: #pending.
	obx := TesseraTce decode: (item at: 3).
	self assert: obx first equals: 32.
	self assert: (obx at: 2) equals: (TesseraTce decode: (self attempt: #ship:of: with: { 2. 'widget' } token: 't2') key).
	self assert: (obx at: 4) = (TesseraRecords digestOf: shipped receiptRecord) description: 'the item names its receipt by its digest (R8)'.
	self assert: (obx at: 6) equals: { 1. 1. effectId }.
	self assert: (TesseraValues valueOf: (obx at: 7)) equals: #(#ship 'widget' 2).
	again := self submit: #ship:of: with: { 2. 'widget' } token: 't2'.
	self assert: again receipt equals: shipped receipt.
	self assert: (self ask: home to: #outboxItems) size = 1 description: 'a retry enqueues nothing'.
	self assert: (self query: #countOf: with: { 'widget' }) result equals: 3
]

{ #category : #tests }
TesseraHomeTest >> testARejectedTurnOrAQueryHasNoEffects [
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self assert: (self submit: #shipAndFail: with: { 'widget' } token: 't2') isRejected.
	self assert: (self ask: home to: #outboxItems) isEmpty description: 'a rejected turn has no effect (R5.5)'.
	self assert: (self query: #notify: with: { 'widget' }) kind equals: #mutationRequiresRequest.
	self assert: (self ask: home to: #outboxItems) isEmpty.
	self should: [ TesseraOutbox enqueue: 1 ] raise: TesseraEncodingError
]

{ #category : #tests }
TesseraHomeTest >> testEffectsThatCannotBeRecorded [
	| unbounded refused bareId bare bareRoot attempt exhausted |
	unbounded := self submit: #enqueueMany: with: { 17 } token: 't1'.
	self assert: unbounded kind equals: #notAdmitted.
	self assert: unbounded text equals: #'LimitExceeded(effectsPerRequest)'.
	refused := self submit: #enqueueBlock with: #() token: 't2'.
	self assert: refused isRejected.
	self assert: refused detail first equals: #instructionNotAValue.
	bareId := self ask: authority to: #createHome.
	bare := TesseraHome spawnWith: (TesseraHomeConfiguration
		home: bareId
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture)
		serials: (authority request: #reserveOidsFor:incarnation: with: bareId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-homes-test' utf8Encoded)
		credential: (self ask: authority to: #credentialBytes)
		floor: (self ask: authority to: #floorBytes)) log: log.
	bareRoot := self ask: bare to: #open.
	attempt := TesseraAttempt
		key: (TesseraTce encode: (TesseraRecords keyTimeline: 1 home: bareId caller: caller session: session token: 'b1' utf8Encoded))
		binding: (TesseraTce encode: (TesseraRecords bindingReceiver: bareRoot operation: (TesseraRecords sendOperation: #notify:) arguments: { 'widget' } preconditions: #() declared: (TesseraRecords declared: #())))
		statement: statement
		attempt: 1.
	exhausted := self ask: bare to: #submit: with: attempt.
	self assert: exhausted kind equals: #notAdmitted.
	self assert: exhausted text = #AllocationExhausted description: 'a home without effect IDs refuses effect-producing work (§6.4.1)'
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testTheLargestReceipt [
	"§7.2, receipt cases: a result exactly at the result bound commits; a replica rebuilt from the log answers the retry with the receipt byte for byte; the status observation holds no part of the result; one byte more is not admitted."
	| committed replica retry lookup last over |
	committed := self submit: #bytesOfSize: with: { 65527 } token: 't1'.
	self assert: committed isCommitted.
	self assert: committed outcome size = TesseraProfile resultBound description: 'the RES is exactly at the result bound'.
	replica := TesseraHome spawnWith: configuration log: log.
	self ask: replica to: #recover.
	retry := self ask: replica to: #submit: with: (self attempt: #bytesOfSize: with: { 65527 } token: 't1').
	self assert: retry receipt = committed receipt description: 'the receipt, byte for byte, from the replica that took over'.
	lookup := self ask: replica to: #lookUp: with: (self attempt: #bytesOfSize: with: { 65527 } token: 't1').
	self assert: lookup receipt equals: committed receipt.
	last := (self ask: log to: #entriesFrom: with: 1) last.
	self assert: last type equals: #strictObservation.
	self assert: last payload size < 2048 description: 'the status observation holds no part of the result'.
	over := self submit: #bytesOfSize: with: { 65528 } token: 't2'.
	self assert: over kind equals: #notAdmitted.
	self assert: over text equals: #'LimitExceeded(resultBytes)'
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testTheLargestRead [
	"§7.2: a strict read whose result is at the result bound is answered, and its observation fits an entry."
	| read last |
	read := self query: #bytesOfSize: with: { 65527 }.
	self assert: read kind equals: #read.
	self assert: read result size equals: 65527.
	last := (self ask: log to: #entriesFrom: with: 1) last.
	self assert: last type equals: #strictObservation.
	self assert: last payload size < TesseraProfile entryBound
]

{ #category : #helpers }
TesseraHomeTest >> labelForBindingOfSize: aSize [
	"A label whose stock:count: binding encodes to exactly aSize bytes."
	| base |
	base := (self rawBindingOf: #stock:count: with: { ''. 1 }) size.
	^ (self labelsNear: aSize - base) detect: [ :each | (self rawBindingOf: #stock:count: with: { each. 1 }) size = aSize ]
]

{ #category : #helpers }
TesseraHomeTest >> labelsNear: anInteger [
	"Labels of lengths around anInteger, longest first (a byte string's head grows with its length)."
	^ ((anInteger + 1 to: anInteger - 4 by: -1) collect: [ :n | (ByteArray new: n) asString ]) asArray
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testTooLargeAKeyOrBinding [
	"§7.2: a key past the key bound, a binding one byte over the binding bound, and a lookup presenting either are malformed and leave no record; a binding exactly at the bound is accepted."
	| before longToken overKey label overLabel overBinding exact |
	before := self entries.
	longToken := (ByteArray new: TesseraProfile keyBound) asString.
	overKey := TesseraAttempt key: (self keyOf: longToken caller: caller session: session) binding: (self bindingOf: #stock:count: with: { 'widget'. 1 }) statement: statement attempt: 1.
	self assert: (self ask: home to: #submit: with: overKey) kind equals: #malformed.
	self assert: (self ask: home to: #lookUp: with: overKey) kind equals: #malformed.
	label := self labelForBindingOfSize: TesseraProfile bindingBound.
	overLabel := label , 'x'.
	self assert: (self rawBindingOf: #stock:count: with: { overLabel. 1 }) size = (TesseraProfile bindingBound + 1) description: 'one byte over'.
	overBinding := TesseraAttempt key: (self keyOf: 't1' caller: caller session: session) binding: (self rawBindingOf: #stock:count: with: { overLabel. 1 }) statement: statement attempt: 1.
	self assert: (self ask: home to: #submit: with: overBinding) kind equals: #malformed.
	self assert: (self ask: home to: #lookUp: with: overBinding) kind equals: #malformed.
	self assert: self entries = before description: 'no record of a malformed request'.
	exact := self submit: #stock:count: with: { label. 1 } token: 't1'.
	self assert: exact isCommitted description: 'a binding exactly at the bound is accepted'
]

{ #category : #helpers }
TesseraHomeTest >> rawBindingOf: aSelector with: someArguments [
	"The bytes of a BIND (R6) built without TesseraRecords' checks, so that one past the binding bound can be sent."
	^ TesseraTce encode: {
		11.
		TesseraValues structureOf: rootRef.
		TesseraRecords sendOperation: aSelector.
		(someArguments collect: [ :each | TesseraValues structureOf: each ]) asArray.
		#().
		(TesseraRecords declared: #()) asArray }
]

{ #category : #tests }
TesseraHomeTest >> testTheImmutableFlagIsLoggedAndRebuilt [
	"TESSERA §1.1.3, edition 16 R3: the immutable flag is bit 0 of the published version's flags in the transition the log holds; a home rebuilt from its log has the same state and finds the object deeply immutable."
	| response item transition replica answer |
	response := self submit: #publishNew:count: with: { 'catalog'. 3 } token: 't1'.
	self assert: response isCommitted.
	item := response value.
	transition := TesseraTce decode: ((self ask: log to: #entriesFrom: with: 1) last payload).
	self assert: ((transition at: 5) anySatisfy: [ :each | (TesseraObjectVersions isImmutable: each) and: [ (TesseraObjectVersions oidOf: each) = item oid ] ]) description: 'the version carries the flag'.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
	answer := self ask: replica to: #query: with: (TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: #isImmutable:) arguments: { item } declared: #())).
	self assert: answer value description: 'the rebuilt home holds the flag'
]

{ #category : #helpers }
TesseraHomeTest >> chargeOfLastTransition [
	"The transition charge of R5.5, recomputed from the log's last entry, a transition of no effects: its binding, the dependency charge of what the binding declares, its outcome and each version it records."
	| last transition binding |
	last := (self ask: log to: #entriesFrom: with: self entries) last.
	self assert: last type equals: #mutationCompletion.
	transition := TesseraTce decode: last payload.
	self assert: (transition at: 6) isEmpty.
	binding := transition at: 3.
	^ TesseraRecords chargeOfBinding: binding dependencies: (binding at: 6) size objects: (transition at: 5) outcome: (transition at: 4) effects: #()
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testATransitionAtTheBoundCommits [
	"§7.2's receipt cases, what the transition charge counts: a transition charged exactly the transition bound (R5.5; 960 KiB, TesseraProfile transitionBound) commits, so its entry fits too; one byte more is not admitted and records nothing. A growth of 64 KiB commits first; its charge, recomputed from its entry, fixes the size whose charge is the bound, since from 64 KiB on the size and the argument each have a head of five bytes and the charge grows by one with each byte."
	| probe size committed refused |
	probe := self submit: #grow: with: { 65536 } token: 'probe'.
	self assert: probe isCommitted.
	size := 65536 + (TesseraProfile transitionBound - self chargeOfLastTransition).
	committed := self submit: #grow: with: { size } token: 't1'.
	self assert: committed isCommitted.
	refused := self submit: #grow: with: { size + 1 } token: 't2'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(transitionBytes)'.
	self assert: (self lookUp: #grow: with: { size + 1 } token: 't2') kind equals: #unrecorded
]
