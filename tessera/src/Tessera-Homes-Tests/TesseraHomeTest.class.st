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
	^ self configurationOfHome: aHome classes: #(#TesseraShopFixture #TesseraItemFixture)
]

{ #category : #helpers }
TesseraHomeTest >> configurationOfHome: aHome classes: someNames [
	^ TesseraHomeConfiguration
		home: aHome
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: someNames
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
	"The home's third entry, after its block and its root (§1.1.1, §1.1.2)."
	| first again |
	first := self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self assert: first isCommitted.
	self assert: first result equals: 5.
	self assert: first revision equals: 3.
	self assert: first receiptRecord first equals: 22.
	self assert: (first receiptRecord at: 4) equals: 3.
	again := self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self assert: again isCommitted.
	self assert: again receipt = first receipt description: 'a retry answers the exact receipt (§1.4)'.
	self assert: self entries = 4 description: 'the retry of a recorded key is answered by a logged observation of its status (§6.2), and nothing runs again'.
	self assert: (self ask: log to: #entriesFrom: with: 4) first type equals: #strictObservation.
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
	self assert: rejected detail equals: #(#signal #Error 'not enough widget') asArray.
	self submit: #stock:count: with: { 'widget'. 5 } token: 't3'.
	again := self submit: #reserve:of: with: { 2. 'widget' } token: 't2'.
	self assert: again isRejected.
	self assert: again receipt = rejected receipt description: 'a recorded rejection closes the key (§1.4)'.
	self assert: (self query: #countOf: with: { 'widget' }) result equals: 6.
	self assert: (self query: #sold with: #()) result = 0 description: 'the rejected turn changed nothing'
]

{ #category : #tests }
TesseraHomeTest >> testAnEffectInsideTheTurnIsNotAdmittedAndRecordsNothing [
	| before refused |
	before := self entries.
	refused := self submit: #spawnSomething with: #() token: 't1'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(instructionSet)'.
	self assert: self entries equals: before.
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
	"§1.1.2, §2.1, §1.1.1: the home's first entry is the allocation block of term 1, its readiness entry; the root's publication follows, under an OID of that block."
	| first block |
	self assert: rootRef class equals: TesseraQualifiedReference.
	self assert: (TesseraOids homeOf: rootRef oid) equals: configuration home.
	self assert: (self ask: home to: #revision) equals: 2.
	self assert: self entries equals: 2.
	first := (self ask: log to: #entriesFrom: with: 1) first.
	self assert: first type equals: #allocationBlock.
	self assert: first term equals: 1.
	block := TesseraTce decode: first payload.
	self assert: block first equals: 68.
	self assert: ((TesseraOids serialOf: rootRef oid) between: (block at: 4) and: (block at: 5))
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
	self assert: (self query: #labels with: #()) result equals: #('gadget' 'widget') asArray.
	refused := self submit: #itemsCollection with: #() token: 't4'.
	self assert: refused isRejected.
	self assert: refused detail first equals: #resultNotAValue
]

{ #category : #tests }
TesseraHomeTest >> testSessionsAtTheHome [
	| before unverified first recorded other foreign |
	before := self entries.
	unverified := self ask: home to: #submit: with: (TesseraAttempt key: (self keyOf: 't1' caller: caller session: session) binding: (self bindingOf: #stock:count: with: { 'widget'. 1 }) statement: nil attempt: 1).
	self assert: unverified kind equals: #notAdmitted.
	self assert: unverified text equals: #SessionUnverified.
	self assert: self entries = before description: 'a refusal proposes nothing'.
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
	self assert: before revision equals: 3.
	self assert: self entries = 3 description: 'a lookup is a logged observation (§2.3), after the block and the root'.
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
	self assert: read revision equals: 4.
	self assert: (self query: #bump with: #()) kind equals: #mutationRequiresRequest.
	self assert: (self query: #sold with: #()) result = 0 description: 'the refused query changed nothing'.
	self assert: (self query: #countOf: with: { 'gadget' }) kind = #queryFailed description: 'a failing query records nothing of itself'.
	self assert: (self ask: log to: #entriesFrom: with: 1) last type equals: #noOp.
	self assert: ((self ask: log to: #entriesFrom: with: 1) select: [ :each | each type = #noOp ]) size = 2 description: 'the refused query and the failure each ordered by a NoOp where its observation would stand (§2.3)'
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
TesseraHomeTest >> testAClassThatTheHomeDoesNotNameCannotBePersisted [
	"The decision T83, every committed entry can be applied: a turn that would publish an object of a class that the home's configuration does not name is recorded as rejected (#notPersistable), frozen or stored in a field, and the home goes on. It committed such an entry, which no replica could apply: the home answered nobody again, after a restart neither."
	#(#publishShelfHolding: #keepShelfHolding:) do: [ :selector | | refused |
		refused := self submit: selector with: { 3 } token: selector asString.
		self assert: refused isRejected description: selector , ': ' , refused printString.
		self assert: refused detail first equals: #notPersistable.
		self assert: (refused detail last includesSubstring: 'TesseraShelfFixture') description: refused detail last ].
	self assert: (self submit: #stock:count: with: { 'widget'. 5 } token: 'after') isCommitted.
	self assert: (self query: #countOf: with: { 'widget' }) result equals: 5
]

{ #category : #tests }
TesseraHomeTest >> testWhateverATurnLeavesTheHomeGoesOn [
	"The decision T83: a turn's changes are committed only if every replica can apply them. Whatever state a turn leaves an object in, its request is committed, recorded as rejected or not admitted; the home answers afterwards, and a replica that is rebuilt from the log has the same state."
	#(#keysOfEveryKind #aSetOfItself #aDictionaryOfItself #aReadOnlyArray #aListCutShort #anEmptiedSet #anArray #anArrayResized #halfACharacter #anotherTimeline) do: [ :kind | | response replica |
		response := self submit: #oddState: with: { kind } token: kind asString.
		self assert: response isCommitted = (#(#anArrayResized #anotherTimeline) includes: kind) not description: kind , ': ' , response printString.
		self assert: (self query: #sold with: #()) result = 0 description: kind.
		replica := TesseraHome spawnWith: configuration log: log.
		self assert: (self ask: replica to: #recover) = (self ask: home to: #revision) description: kind.
		self assert: (self ask: replica to: #stateDigest) = (self ask: home to: #stateDigest) description: kind ]
]

{ #category : #tests }
TesseraHomeTest >> testASurrogateIsKeptAsTheCharacterItIs [
	"A Character is any code point (Foundation §1.11; edition 18, R2, kind 1: 0 to 0x10FFFF), a surrogate too: a home keeps it, as a key, an argument and a result, beside U+FFFD. A text has U+FFFD in its place before a home sees it, so two texts of surrogates are one key. A replica rebuilt from the log holds and answers the same, to the byte."
	| replica kept half text arguments committed |
	half := Character value: 16rD800.
	text := String with: half.
	self assert: (self submit: #oddState: with: { #surrogates } token: 't1') isCommitted.
	kept := { 16rD800. 16rDFFF. 16rFFFD. 4. 16rFFFD }.
	self assert: (self query: #surrogates with: #()) result asArray equals: kept.
	arguments := { { half }. { text } }.
	committed := (1 to: 2) collect: [ :i | self submit: #returning: with: (arguments at: i) token: 'r' , i printString ].
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
	(1 to: 2) do: [ :i |
		self assert: (committed at: i) isCommitted.
		self assert: (committed at: i) result equals: (arguments at: i) first.
		self assert: (self ask: replica to: #submit: with: (self attempt: #returning: with: (arguments at: i) token: 'r' , i printString)) receipt equals: (committed at: i) receipt ].
	home := replica.
	self assert: (self query: #surrogates with: #()) result asArray equals: kept
]

{ #category : #tests }
TesseraHomeTest >> testAHomeWhoseRootClassIsNotNamedDoesNotOpen [
	"As a turn's: the genesis of a root whose class the configuration does not name is refused before anything is committed."
	| fresh other opened |
	fresh := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	other := TesseraHome spawnWith: (self configurationOfHome: (self ask: authority to: #createHome) classes: #(#TesseraItemFixture)) log: fresh.
	opened := [ self ask: other to: #open. 'opened' ] on: Error do: [ :e | e return: e messageText ].
	self assert: (opened includesSubstring: 'TesseraShopFixture') description: opened.
	self deny: ((self ask: fresh to: #entriesFrom: with: 1) anySatisfy: [ :each | each type = #placementControl ])
]

{ #category : #tests }
TesseraHomeTest >> testAHomeWhoseLogHoldsAnUnnamedClassSaysSoAndRecoversOnceItIsNamed [
	"A home of a version before 0.11 could commit an object of a class that its configuration does not name, and answered nobody again (T83). Its log is whole: the replica that is rebuilt from it names the class it lacks, and one whose configuration names the class has the home's state."
	| less said replica |
	self assert: (self submit: #stock:count: with: { 'widget'. 1 } token: 't1') isCommitted.
	less := TesseraHome spawnWith: (self configurationOfHome: configuration home classes: #(#TesseraShopFixture)) log: log.
	said := [ self ask: less to: #recover. 'recovered' ] on: Error do: [ :e | e return: e messageText ].
	self assert: (said includesSubstring: 'TesseraItemFixture') description: said.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) = (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) = (self ask: home to: #stateDigest)
]

{ #category : #tests }
TesseraHomeTest >> testAnArrayLiteralStaysOneInAField [
	"T74 (tessera/docs/edition.md, section 7): an array literal arrives as itself, a field holds it as the value it is, and a replica rebuilt from the log holds the same; an Array with the same elements arrives as a tuple and equals neither."
	| replica query |
	self assert: (self submit: #price: with: { #('gadget' 5 #(1.5 nil)) } token: 't1') result equals: true.
	self assert: (self query: #priceIs: with: { #('gadget' 5 #(1.5 nil)) }) result asArray equals: { true. true }.
	self assert: (self query: #priceIs: with: { { 'gadget'. 5. { 1.5. nil } } }) result asArray equals: { false. false }.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
	query := TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: #priceIs:) arguments: { #('gadget' 5 #(1.5 nil)) } declared: #()).
	self assert: (self ask: replica to: #query: with: query) result asArray equals: { true. true }.
	self assert: (self submit: #price: with: { { 'gadget'. 5 } } token: 't2') result equals: false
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
	self assert: (TesseraValues valueOf: (obx at: 7)) equals: #(#ship 'widget' 2) asArray.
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
	"TESSERA §1.1.3, edition 18 R3: the immutable flag is bit 0 of the published version's flags in the transition the log holds; a home rebuilt from its log has the same state and finds the object deeply immutable."
	| response item transition replica answer |
	response := self submit: #publishNew:count: with: { 'catalog'. 3 } token: 't1'.
	self assert: response isCommitted.
	item := response value.
	transition := TesseraTce decode: ((self ask: log to: #entriesFrom: with: 1) last payload).
	self assert: ((TesseraHomeEntries versionsOf: transition) anySatisfy: [ :each | (TesseraObjectVersions isImmutable: each) and: [ (TesseraObjectVersions oidOf: each) = item oid ] ]) description: 'the version carries the flag'.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
	answer := self ask: replica to: #query: with: (TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: #isImmutable:) arguments: { item } declared: #())).
	self assert: answer value description: 'the rebuilt home holds the flag'
]

{ #category : #helpers }
TesseraHomeTest >> chargeOfLastTransition [
	"The transition charge of R5.5, recomputed from the log's last entry, a transition of no effects: its binding, the dependency charge of its dependency set — the objects its expected versions record (TESSERA v1.6 §1.3 L582; slice 5q; until then the dependencies the binding declared) —, its outcome and each version it records."
	| transition |
	transition := self lastTransition.
	self assert: (transition at: 6) isEmpty.
	^ TesseraRecords chargeOfBinding: (transition at: 3) dependencies: (transition at: 9) size objects: (TesseraHomeEntries versionsOf: transition) outcome: (transition at: 4) effects: #()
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

{ #category : #helpers }
TesseraHomeTest >> lastTransition [
	"The log's last entry, a transition (TRN [64, key, binding, outcome, versions, effects, …], decision T17), decoded."
	| last |
	last := (self ask: log to: #entriesFrom: with: self entries) last.
	self assert: last type equals: #mutationCompletion.
	^ TesseraTce decode: last payload
]

{ #category : #helpers }
TesseraHomeTest >> labelForBindingOfSize: aSize of: aSelector with: someArguments [
	"A label that, as aSelector's first argument before someArguments, makes its binding encode to exactly aSize bytes."
	| base |
	base := (self rawBindingOf: aSelector with: { '' } , someArguments) size.
	^ (self labelsNear: aSize - base) detect: [ :each | (self rawBindingOf: aSelector with: { each } , someArguments) size = aSize ]
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testATransitionLargerThanAnEntryIsNotAdmitted [
	"§7.2's receipt cases, a transition larger than an entry: a turn that publishes a deeply immutable price list of 2,000 objects of 1 KiB, within the private-allocation and turn-work bounds, reading nothing of another home and producing no effect, passes the transition bound by the charges of its own evaluation (§1.3). Every attempt is NotAdmitted(LimitExceeded(transitionBytes)), nothing is proposed or recorded, and a status lookup finds the key unrecorded."
	| before first again |
	before := self entries.
	first := self submit: #publishPriceList:of: with: #(2000 1024) token: 't1'.
	again := self submit: #publishPriceList:of: with: #(2000 1024) token: 't1'.
	{ first. again } do: [ :each |
		self assert: each kind equals: #notAdmitted.
		self assert: each text equals: #'LimitExceeded(transitionBytes)' ].
	self assert: self entries = before description: 'no entry is proposed'.
	self assert: (self lookUp: #publishPriceList:of: with: #(2000 1024) token: 't1') kind equals: #unrecorded
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testAListLargerThanATransitionIsPublishedOverThreeTurns [
	"§7.2: the same price list published over three turns, each freezing a part that refers to the parts before it, commits in each turn (§1.1.3, §1.3: a structure larger than one transition is published over several turns)."
	| answers |
	answers := ((1 to: 3) collect: [ :i | self submit: #publishPriceListPart:of: with: { #(667 667 666) at: i. 1024 } token: 'part-' , i printString ]) asArray.
	self assert: (answers allSatisfy: [ :each | each isCommitted ]).
	self assert: (answers collect: [ :each | each result ]) asArray equals: #(667 1334 2000) asArray.
	self assert: (self query: #isPriceListImmutable with: #()) result.
	self assert: (self query: #priceListEntries with: #()) result equals: 2000
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testAPriceListRejectedAfterItsPublicationIsChargedNoObject [
	"§7.2: the price list's turn with a last instruction that signals a small application failure is recorded as rejected with that failure, charged its binding, its dependencies and its reason, and no object or effect, whatever it froze before (§1.3); a status lookup returns the rejection. (Its run against an interpreter written apart, with every early stop §1.3 permits, waits for TM2's reference model.)"
	| rejected transition lookup |
	rejected := self submit: #publishPriceListThenFail:of: with: #(2000 1024) token: 't1'.
	self assert: rejected isRejected.
	self assert: rejected detail equals: #(#signal #Error 'price list withdrawn') asArray.
	transition := self lastTransition.
	self assert: (transition at: 5) isEmpty description: 'no object is recorded or charged'.
	self assert: (transition at: 6) isEmpty description: 'nor any effect'.
	self assert: self chargeOfLastTransition < 1024 description: 'the binding and the reason alone'.
	lookup := self lookUp: #publishPriceListThenFail:of: with: #(2000 1024) token: 't1'.
	self assert: lookup isRejected.
	self assert: lookup receipt equals: rejected receipt
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testAPriceListAtTheTransitionBoundCommits [
	"§7.2: the price list shrunk until its charge is exactly the transition bound commits, so its entry fits the entry bound; with one byte more it is refused. A list of 870 entries of 1 KiB and a last one of 1 KiB commits first; its charge, recomputed from its entry, fixes the size of the last entry that brings the charge to the bound (its bytes and the argument keep heads of three bytes, so the charge grows by one with each byte)."
	| probe last committed refused |
	probe := self submit: #publishPriceList:of:last: with: #(870 1024 1024) token: 'probe'.
	self assert: probe isCommitted.
	last := 1024 + (TesseraProfile transitionBound - self chargeOfLastTransition).
	self assert: (last between: 256 and: 65534) description: 'the heads stay three bytes'.
	committed := self submit: #publishPriceList:of:last: with: { 870. 1024. last } token: 't1'.
	self assert: committed isCommitted.
	self assert: self chargeOfLastTransition equals: TesseraProfile transitionBound.
	refused := self submit: #publishPriceList:of:last: with: { 870. 1024. last + 1 } token: 't2'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(transitionBytes)'
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testWhatATurnDropsIsNotCharged [
	"§7.2, what the transition charge counts: a turn that holds up to the private-allocation bound (3,000 objects of about 1,300 bytes: under 4 MiB and 10,000 objects) and publishes one small object commits, charged that object and not what it dropped (§1.3)."
	| committed |
	committed := self submit: #hold:of:thenPublishLittle: with: { 3000. 1300. 'small' } token: 't1'.
	self assert: committed isCommitted.
	self assert: committed result equals: 3000.
	self assert: self chargeOfLastTransition < 1024 description: 'what it allocated and dropped is not charged'
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testAStoreIntoALargeObjectIsChargedItsWholeVersion [
	"§7.2, what the transition charge counts: a turn that stores into one small field of a large published object is charged the whole version of that object (§1.3)."
	| bumped |
	self assert: (self submit: #holdLarge: with: #(500000) token: 't1') isCommitted.
	bumped := self submit: #bumpLarge with: #() token: 't2'.
	self assert: bumped isCommitted.
	self assert: bumped result equals: 1.
	self assert: self chargeOfLastTransition > 500000 description: 'the whole version of the object it stored into'
]

{ #category : #'tests - receipts' }
TesseraHomeTest >> testATurnAtEveryOtherBoundCommits [
	"§7.2, what the transition charge counts: a turn with its binding at the binding bound, its result at the result bound and its effects at their bounds (P0-default-24: 16 of them, 64 KiB of encoded instructions) commits; those charges stay under the transition bound, and its outbox records under the outbox-record bound (256 KiB). One byte more of effects is not admitted (LimitExceeded(effectBytes), the port's name). The dependency set at its bound waits for declared dependencies (TM5)."
	| size label committed items refused |
	size := 4096 - ((TesseraTce encode: (TesseraValues structureOf: (ByteArray new: 4096))) size - 4096).
	label := self labelForBindingOfSize: TesseraProfile bindingBound of: #atEveryBound:effects:of:extra:result: with: { 16. size. 0. 65527 }.
	committed := self submit: #atEveryBound:effects:of:extra:result: with: { label. 16. size. 0. 65527 } token: 't1'.
	self assert: committed isCommitted.
	self assert: committed outcome size = TesseraProfile resultBound description: 'the result at its bound'.
	items := self ask: home to: #outboxItems.
	self assert: items size equals: TesseraProfile effectsPerRequest.
	self assert: (items inject: 0 into: [ :sum :each | sum + (TesseraTce encode: ((TesseraTce decode: (each at: 3)) at: 7)) size ]) = TesseraProfile effectBytes description: 'the effects at their bound'.
	self assert: (items inject: 0 into: [ :sum :each | sum + (each at: 3) size ]) < 262144 description: 'the outbox records under their bound'.
	refused := self submit: #atEveryBound:effects:of:extra:result: with: { label. 16. size. 1. 65527 } token: 't2'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(effectBytes)'
]

{ #category : #helpers }
TesseraHomeTest >> reopenWithSerials: aCount blocksOf: aBlockSize effects: anEffectBlock reserving: aSerialReserve and: anEffectReserve [
	"Replace the test's home by one over a fresh log, its reservation aCount OIDs of a further range the authority reserves, its blocks and reserves shrunk as a gate run may shrink them (Appendix A, Identity reservations)."
	| reserved |
	reserved := (authority request: #reserveOidsFor:incarnation: with: configuration home with: 1) observation value.
	configuration := (TesseraHomeConfiguration
		home: configuration home
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture)
		serials: { reserved first. reserved first + aCount - 1 }
		effects: { configuration lowEffect. configuration highEffect }
		manifest: configuration manifest
		credential: configuration credential
		floor: configuration floor) withBlocksOf: aBlockSize effects: anEffectBlock reserving: aSerialReserve and: anEffectReserve.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open
]

{ #category : #helpers }
TesseraHomeTest >> ask: aHome query: aSelector at: aSerial with: someArguments [
	"A strict query sent to the OID of the home's given serial, under which an object may or may not be published."
	^ self ask: aHome to: #query: with: (TesseraTce encode: (TesseraRecords
		queryReceiver: (TesseraQualifiedReference timeline: 1 oid: (TesseraOids oidOfHome: configuration home serial: aSerial))
		operation: (TesseraRecords sendOperation: aSelector)
		arguments: someArguments
		declared: #()))
]

{ #category : #helpers }
TesseraHomeTest >> loggedBlocks [
	"The allocation blocks in the log, in order, each BLK [68, home, term, lowSerial, highSerial, lowEffect, highEffect] decoded."
	^ ((self ask: log to: #entriesFrom: with: 1) select: [ :each | each type = #allocationBlock ]) asArray collect: [ :each | TesseraTce decode: each payload ]
]

{ #category : #helpers }
TesseraHomeTest >> serialsOfLastTransition [
	"The serials of the OIDs whose versions the log's last entry, a transition, records."
	^ (TesseraHomeEntries versionsOf: self lastTransition) collect: [ :each | TesseraOids serialOf: (TesseraObjectVersions oidOf: each) ]
]

{ #category : #'tests - allocation' }
TesseraHomeTest >> testANewTermCommitsItsBlockBeforeItAllocates [
	"§1.1.1, §2.1: a replica that takes over begins a new term and commits a block of its own, its readiness entry, before it admits anything; it allocates from that block alone, disjoint from every earlier one by the committed order of the blocks."
	| replica committed blocks serials |
	replica := TesseraHome spawnWith: configuration log: log.
	self ask: replica to: #recover.
	committed := self ask: replica to: #submit: with: (self attempt: #stock:count: with: { 'widget'. 1 } token: 't1').
	self assert: committed isCommitted.
	blocks := self loggedBlocks.
	self assert: (blocks collect: [ :each | each at: 3 ]) asArray equals: #(1 2) asArray.
	self assert: ((blocks at: 2) at: 4) > ((blocks at: 1) at: 5) description: 'the next unused part of the reservation'.
	serials := self serialsOfLastTransition select: [ :each | each > ((blocks at: 1) at: 5) ].
	self assert: serials notEmpty description: 'the new item'.
	self assert: (serials allSatisfy: [ :each | each between: ((blocks at: 2) at: 4) and: ((blocks at: 2) at: 5) ]) description: 'taken from the new term''s block'
]

{ #category : #'tests - allocation' }
TesseraHomeTest >> testAnOidBurnedInItsTermIsNotYetPublishedUntilALaterTerm [
	"§1.1.1, 'Spent OIDs', and §7.2's one-home repeat of 'Two runs, one prefix': a turn that took OIDs and was NotAdmitted burned them — the next turn takes none of them —; a send to one is Rejected(NotYetPublished) while its block is the current term's, and Rejected(ObjectGone) once a later term begins, decided from the applied prefix alone."
	| genesis first refused replica |
	genesis := TesseraTce decode: ((self ask: log to: #entriesFrom: with: 1) detect: [ :each | each type = #placementControl ]) payload.
	first := genesis at: 5.
	refused := self submit: #publishPriceList:of: with: #(3 400000) token: 't1'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(transitionBytes)'.
	self assert: (self ask: home query: #countOf: at: first with: { 'widget' }) reason equals: 10.
	self assert: (self submit: #stock:count: with: { 'widget'. 1 } token: 't2') isCommitted.
	self assert: (self serialsOfLastTransition anySatisfy: [ :each | each between: first and: first + 3 ]) not description: 'the burned OIDs stay burned'.
	self assert: (self serialsOfLastTransition anySatisfy: [ :each | each >= (first + 4) ]) description: 'the new item above them'.
	replica := TesseraHome spawnWith: configuration log: log.
	self ask: replica to: #recover.
	self assert: (self ask: replica query: #countOf: at: first with: { 'widget' }) reason equals: 11.
	self assert: (self ask: replica query: #countOf: at: (self loggedBlocks last at: 5) with: { 'widget' }) reason = 10 description: 'an OID of the new term''s block is not spent'
]

{ #category : #'tests - allocation' }
TesseraHomeTest >> testAFurtherBlockComesBeforeATurnTheBlocksCannotSupply [
	"§1.1.1: a leader commits a further block before the blocks it holds can no longer supply the largest allocation one turn may make — here blocks of 8 OIDs and a turn's most 6, as a gate run may shrink them —; every OID a turn publishes lies in a block committed before it."
	| var held entries |
	self reopenWithSerials: 64 blocksOf: 8 effects: 4 reserving: 6 and: 0.
	1 to: 4 do: [ :i | self assert: (self submit: #stock:count: with: { 'item-' , i printString. 1 } token: 't' , i printString) isCommitted ].
	self assert: self loggedBlocks size > 1 description: 'a further block of the term'.
	self assert: (self loggedBlocks allSatisfy: [ :each | (each at: 3) = 1 ]).
	held := OrderedCollection new.
	entries := self ask: log to: #entriesFrom: with: 1.
	entries do: [ :each | | payload |
		payload := TesseraTce decode: each payload.
		payload first = 68 ifTrue: [ held add: payload ].
		payload first = 64 ifTrue: [
			(TesseraHomeEntries versionsOf: payload) do: [ :version | | serial |
				serial := TesseraOids serialOf: (TesseraObjectVersions oidOf: version).
				self assert: (held anySatisfy: [ :block | serial between: (block at: 4) and: (block at: 5) ]) ] ] ]
]

{ #category : #'tests - allocation' }
TesseraHomeTest >> testWhenTheReservationIsSpentOnlyWorkThatAllocatesIsRefused [
	"§1.1.1, step 3: when no block can be taken, work that allocates is refused with AllocationExhausted until the authority extends the reservation, and all other work goes on; a new leader is ready all the same, its block empty."
	| refused replica |
	self reopenWithSerials: 3 blocksOf: 8 effects: 4 reserving: 1 and: 0.
	self assert: (self submit: #stock:count: with: { 'widget'. 1 } token: 't1') isCommitted.
	refused := self submit: #stock:count: with: { 'gadget'. 1 } token: 't2'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #AllocationExhausted.
	self assert: (self submit: #reserve:of: with: { 1. 'widget' } token: 't3') isCommitted description: 'work that allocates nothing goes on'.
	replica := TesseraHome spawnWith: configuration log: log.
	self ask: replica to: #recover.
	self assert: (self ask: replica to: #lookUp: with: (self attempt: #stock:count: with: { 'widget'. 1 } token: 't1')) isCommitted.
	self assert: ((self loggedBlocks last at: 4) > (self loggedBlocks last at: 5)) description: 'the new term''s block is empty'.
	self assert: (self ask: replica to: #submit: with: (self attempt: #stock:count: with: { 'gizmo'. 1 } token: 't4')) text equals: #AllocationExhausted
]

{ #category : #tests }
TesseraHomeTest >> testAStoreIntoACollectionsArrayIsAChangeOfTheCollection [
	"A turn encodes only the published objects it wrote (TesseraHome writtenPublished). A store that writes nothing but the array holding a kernel collection's elements — at:put: into an OrderedCollection, another item under a label a Dictionary holds — is a change of the collection: the transition records its version and publishes what the store made reachable, again after applying gave the collection an array of its own; a query that makes such a store is refused (R5.6); a replica rebuilt from the log holds the same state."
	| replaced replica |
	self assert: (self submit: #keepList: with: #(3) token: 't1') isCommitted.
	self assert: (self submit: #putInList:at: with: #(9 2) token: 't2') isCommitted.
	self assert: (self query: #listAt: with: #(2)) result equals: 9.
	self assert: (self submit: #putInList:at: with: #(8 3) token: 't3') isCommitted.
	self assert: (self query: #listAt: with: #(3)) result = 8 description: 'the array the last apply made is known as the list''s'.
	self assert: (self query: #putInList:at: with: #(7 1)) kind equals: #mutationRequiresRequest.
	self assert: (self query: #listAt: with: #(1)) result = 1 description: 'the refused query changed nothing'.
	self assert: (self submit: #stock:count: with: { 'widget'. 5 } token: 't4') isCommitted.
	replaced := self submit: #replace:count: with: { 'widget'. 8 } token: 't5'.
	self assert: replaced isCommitted.
	self assert: (self query: #countOf: with: { 'widget' }) result = 8 description: 'the new item published through the Dictionary'.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest)
]

{ #category : #tests }
TesseraHomeTest >> testAHomeRecoveredFromACheckpointHasTheSameState [
	"A full checkpoint (§5.1, TM4's slice 4b): the content captured at a cut, as the bytes a voter stores, restores a fresh replica to the same state, which then applies only the entries after the cut and answers a retry from the record."
	| bytes cut replica retry |
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self submit: #reserve:of: with: { 2. 'widget' } token: 't2'.
	self submit: #reserve:of: with: { 9. 'widget' } token: 't3'.
	bytes := self ask: home to: #checkpointBytes.
	cut := (TesseraTce decode: bytes) at: 3.
	self submit: #ship:of: with: { 1. 'widget' } token: 't4'.
	self query: #countOf: with: { 'widget' }.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recoverFrom: with: bytes) equals: (self ask: home to: #revision).
	self assert: cut < (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
	self assert: (self ask: replica to: #outboxItems) equals: (self ask: home to: #outboxItems).
	self assert: (self ask: replica to: #rootReference) equals: rootRef.
	self assert: (self ask: replica to: #checkpointBytes) equals: (self ask: home to: #checkpointBytes).
	retry := self ask: replica to: #submit: with: (self attempt: #reserve:of: with: { 2. 'widget' } token: 't2').
	self assert: retry isCommitted
]

{ #category : #tests }
TesseraHomeTest >> testAHomeRecoveredFromACheckpointFindsEveryKey [
	"What a request put under a key is found from then on, at the home as at a replica recovered from a checkpoint, whatever else the home holds (TesseraHashedFill). An entry fills what a turn changed, here a Dictionary of five keys, and a checkpoint everything at once: fifty of them, whose keys' hashes read 1.2 million objects and values together."
	| replica |
	1 to: 50 do: [ :i | self assert: (self submit: #shelve: with: { i } token: 'shelf ' , i printString) isCommitted ].
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recoverFrom: with: (self ask: home to: #checkpointBytes)) equals: (self ask: home to: #revision).
	{ home. replica } with: #('the home' 'the replica') do: [ :each :name | | lost |
		lost := OrderedCollection new.
		1 to: 50 do: [ :shelf | 1 to: 5 do: [ :place |
			(self ask: each query: #hasPlace:on: with: { place. shelf }) result ifFalse: [ lost add: { shelf. place } ] ] ].
		self assert: lost isEmpty description: name , ' does not find ' , lost size printString , ' of 250 places' ]
]

{ #category : #tests }
TesseraHomeTest >> testACheckpointKeepsTheImmutableFlag [
	"TESSERA §1.1.3 through a full checkpoint (§5.1): the immutable flag travels in the published version's flags, so a home recovered from a checkpoint finds the object deeply immutable."
	| response item replica answer |
	response := self submit: #publishNew:count: with: { 'catalog'. 3 } token: 't1'.
	self assert: response isCommitted.
	item := response value.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recoverFrom: with: (self ask: home to: #checkpointBytes)) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
	answer := self ask: replica to: #query: with: (TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: #isImmutable:) arguments: { item } declared: #())).
	self assert: answer value description: 'the recovered home holds the flag'
]

{ #category : #helpers }
TesseraHomeTest >> ask: aHome query: aSelector with: someArguments [
	"A strict query sent to the root at aHome, one of the home's replicas."
	^ self ask: aHome to: #query: with: (TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments declared: #()))
]

{ #category : #helpers }
TesseraHomeTest >> reopenWithOutboxQuota: aByteCount [
	"Replace the test's home by one over a fresh log, its configuration the same but for an outbox quota of aByteCount bytes, as a gate run may scale it (Appendix A, Outbox quota): the same home, reservations and root."
	configuration := configuration withOutboxQuota: aByteCount.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open
]

{ #category : #helpers }
TesseraHomeTest >> chargeOfItem: someBytes [
	"What the outbox quota is charged at admission for the item whose OBX's canonical bytes are someBytes (R8): the item with its transition's term, index and revision at their largest, 2^64 - 1, as the leader encodes it before its entry has them."
	| item largest transition |
	largest := (2 raisedTo: 64) - 1.
	item := TesseraTce decode: someBytes.
	transition := { (item at: 5) first. largest. largest. (item at: 5) at: 4. largest }.
	^ (TesseraTce encode: ((1 to: item size) collect: [ :i | i = 5 ifTrue: [ transition ] ifFalse: [ item at: i ] ])) size
]

{ #category : #'tests - outbox quota' }
TesseraHomeTest >> testTheOutboxQuotaChargesAnItemAtItsLargestSize [
	"§2.4, 'Outbox backlog isolation': each pending item is charged to the outbox quota at its full self-contained size, at admission (Appendix A, Outbox record), before its entry has a term, an index and a revision. The leader charges the item with those three at their largest, nine bytes each: an outbox quota one byte smaller than that refuses the request — NotAdmitted(OutboxBacklogExceeded), nothing in the outbox, the key unrecorded —, a quota of exactly that admits it, and the item applied is the same, no larger than its charge."
	| item charge refused committed |
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self assert: (self submit: #ship:of: with: { 1. 'widget' } token: 't2') isCommitted.
	item := (self ask: home to: #outboxItems) first at: 3.
	charge := self chargeOfItem: item.
	self assert: charge - item size = 24 description: 'term, index and revision, one byte each when applied, nine bytes each in the charge'.
	self reopenWithOutboxQuota: charge - 1.
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	refused := self submit: #ship:of: with: { 1. 'widget' } token: 't2'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #OutboxBacklogExceeded.
	self assert: (self ask: home to: #outboxItems) isEmpty.
	self assert: (self lookUp: #ship:of: with: { 1. 'widget' } token: 't2') kind equals: #unrecorded.
	self reopenWithOutboxQuota: charge.
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	committed := self submit: #ship:of: with: { 1. 'widget' } token: 't2'.
	self assert: committed isCommitted.
	self assert: ((self ask: home to: #outboxItems) first at: 3) = item description: 'the same item as on a home with the default quota'.
	self assert: (self ask: home to: #outboxBacklog) equals: item size
]

{ #category : #'tests - outbox quota' }
TesseraHomeTest >> testAFullOutboxRefusesOnlyEffectProducingMutations [
	"§2.4, 'Outbox backlog isolation', rules 1 and 2: a home at its outbox quota refuses a new effect-producing mutation with NotAdmitted(OutboxBacklogExceeded), which proposes nothing and is not recorded against the key — a lookup finds the key unrecorded, and its retry is refused again while the backlog stands (in Phase 0a no item leaves the outbox; dispatch is Phase 0c's) —, while a mutation without effects, a strict read, a retry lookup and a retry of a recorded effect-producing key are answered as before."
	| charge shipped before refused |
	self submit: #stock:count: with: { 'widget'. 5 } token: 't0'.
	self submit: #ship:of: with: { 1. 'widget' } token: 't1'.
	charge := self chargeOfItem: ((self ask: home to: #outboxItems) first at: 3).
	self reopenWithOutboxQuota: charge * 2.
	self submit: #stock:count: with: { 'widget'. 9 } token: 't0'.
	shipped := self submit: #ship:of: with: { 1. 'widget' } token: 't1'.
	self assert: shipped isCommitted.
	self assert: (self submit: #ship:of: with: { 1. 'widget' } token: 't2') isCommitted.
	before := self entries.
	refused := self submit: #ship:of: with: { 1. 'widget' } token: 't3'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #OutboxBacklogExceeded.
	self assert: self entries = before description: 'the refusal proposed nothing'.
	self assert: (self lookUp: #ship:of: with: { 1. 'widget' } token: 't3') kind equals: #unrecorded.
	self assert: (self submit: #ship:of: with: { 1. 'widget' } token: 't3') text equals: #OutboxBacklogExceeded.
	self assert: (self submit: #stock:count: with: { 'gadget'. 4 } token: 't4') isCommitted.
	self assert: (self query: #countOf: with: { 'widget' }) result equals: 7.
	self assert: (self submit: #ship:of: with: { 1. 'widget' } token: 't1') receipt equals: shipped receipt.
	self assert: (self ask: home to: #outboxItems) size equals: 2.
	self assert: (self ask: home to: #outboxBacklog) <= (charge * 2)
]

{ #category : #'tests - outbox quota' }
TesseraHomeTest >> testTheConfigurationCarriesTheBoundsOfAGateRun [
	"A configuration starts with the profile's outbox quota and maxBatch (Appendix A: 32 MiB, 1), with no cache of verified objects and facts (§1.2 rule 8; TM5's slice 5f) and with the profile's bound of a dependency set (Appendix A L3332: 10,000; slice 5q); a gate run scales the first, and each copying method changes what it sets alone (copyWith:), the cache's room and the dependency set's bound among them. maxBatch is carried as a parameter (§7.1), and a value other than 1 is refused: home batches (§1.2) are not built."
	| scaled cached bounded |
	self assert: configuration outboxQuota equals: TesseraProfile outboxQuota.
	self assert: configuration maxBatch equals: 1.
	self assert: configuration cacheBytes equals: 0.
	self assert: configuration dependencySet equals: TesseraProfile dependencySet.
	scaled := (((configuration withOutboxQuota: 4096) withQueueOf: 8 groupsOf: 2) withRetirementAfter: 60000000 inclusionLag: 1000000) withMaxBatch: 1.
	self assert: scaled outboxQuota equals: 4096.
	self assert: scaled maxBatch equals: 1.
	self assert: scaled queuePositions equals: 8.
	self assert: scaled groupBound equals: 2.
	self assert: scaled retireAfter equals: 60000000.
	self assert: scaled inclusionLag equals: 1000000.
	self assert: scaled tickInterval equals: configuration tickInterval.
	self assert: scaled dispositionBound equals: configuration dispositionBound.
	self assert: scaled blockSerials equals: configuration blockSerials.
	self assert: scaled home equals: configuration home.
	self assert: scaled manifest equals: configuration manifest.
	self assert: scaled dependencySet equals: TesseraProfile dependencySet.
	cached := scaled withCacheBytes: TesseraProfile stagingCacheBytes.
	self assert: cached cacheBytes equals: TesseraProfile stagingCacheBytes.
	self assert: cached outboxQuota equals: 4096.
	self assert: (cached withOutboxQuota: 8192) cacheBytes equals: TesseraProfile stagingCacheBytes.
	bounded := cached withDependencySet: 100.
	self assert: bounded dependencySet equals: 100.
	self assert: bounded cacheBytes equals: TesseraProfile stagingCacheBytes.
	self assert: (bounded withOutboxQuota: 8192) dependencySet equals: 100.
	self should: [ configuration withMaxBatch: 2 ] raise: Error
]

{ #category : #tests }
TesseraHomeTest >> testATurnPastTheWorkBoundIsNotAdmittedAndRecordsNothing [
	"Appendix A, Turn work; edition 18 §1.3: an operation that never ends is stopped at the bound (TesseraProfile turnWork; hood item H3, ADR-T01 G item 3), NotAdmitted(LimitExceeded(turnWork)); nothing is recorded, its retry is stopped the same, and the home goes on."
	| before refused again |
	before := self entries.
	refused := self submit: #spin with: #() token: 't1'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(turnWork)'.
	self assert: self entries equals: before.
	self assert: (self lookUp: #spin with: #() token: 't1') kind equals: #unrecorded.
	again := self submit: #spin with: #() token: 't1'.
	self assert: again text equals: #'LimitExceeded(turnWork)'.
	self assert: (self submit: #stock:count: with: { 'widget'. 1 } token: 't2') isCommitted
]

{ #category : #tests }
TesseraHomeTest >> testAHandlerInsideTheTurnDoesNotOutliveTheWorkBound [
	"The bound ends the whole attempt: a handler of every exception and an ensure: block around the loop do not run (hood item H3), so the turn is NotAdmitted(LimitExceeded(turnWork)) as without them, and the store it made before the loop is gone."
	| refused |
	refused := self submit: #spinGuarded with: #() token: 't1'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(turnWork)'.
	self assert: (self query: #sold with: #()) result equals: 0
]

{ #category : #helpers }
TesseraHomeTest >> assert: aResponse answers: aValue [
	"aResponse committed aValue; else say what it is."
	self assert: aResponse isCommitted description: aResponse kind printString , ' ' , aResponse text printString , ' ' , (aResponse outcome ifNil: [ '' ] ifNotNil: [ :bytes | (TesseraTce decode: bytes) printString ]).
	self assert: aResponse result equals: aValue
]

{ #category : #helpers }
TesseraHomeTest >> openWith: aConfiguration [
	"Another home in my home's place, over a fresh log, under aConfiguration."
	configuration := aConfiguration.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open
]

{ #category : #tests }
TesseraHomeTest >> testATurnPastTheHeapBoundIsNotAdmittedAndRecordsNothing [
	"Appendix A, Private allocation; edition 18 §1.3; T88: a turn that allocates without end is stopped at the bound (TesseraHomeConfiguration privateHeap), NotAdmitted(LimitExceeded(privateAllocation)), whether it keeps what it makes, makes one thing larger than any heap, or calls itself, whatever handler or ensure: block is around it, and in the rule of a write-once binding. Nothing is recorded, a retry is stopped the same, and the home goes on. The kernel ended the process before, and whoever asked heard nothing."
	self assert: configuration privateHeap equals: 256 * 1048576.
	self assert: ((configuration withPrivateHeap: 5) withPrivateObjects: 20) privateHeap equals: 5.
	self openWith: (configuration withPrivateHeap: 8 * 1048576).
	{ { #hoard. #() }. { #hoardGuarded. #() }. { #runOutOfMemory. #() }. { #recurse. #() }. { #drop:. { 9 } }. { #readARuleThat:. { #hoards } } } do: [ :each | | before |
		before := self entries.
		2 timesRepeat: [ | refused |
			refused := self submit: each first with: each last token: each first.
			self assert: refused kind equals: #notAdmitted.
			self assert: refused text = #'LimitExceeded(privateAllocation)' description: each first , ': ' , refused text printString ].
		self assert: self entries equals: before.
		self assert: (self lookUp: each first with: each last token: each first) kind equals: #unrecorded ].
	self assert: (self query: #sold with: #()) result equals: 0.
	self assert: (self submit: #drop: with: { 7 } token: 'fits') isCommitted
]

{ #category : #tests }
TesseraHomeTest >> testTheHeapBoundRefusesNoTurnWithinTheEditionsBounds [
	"The largest turn that was found within edition 18's work, objects and encoded bytes allocates 185.8 MiB (T88), and passes; so does one Array of 4 MiB as the edition counts it, 32 MiB here. A turn that asks for more than 256 MiB does not, kept or not."
	self assert: (self submit: #drop: with: { 186 } token: 't1') isCommitted.
	self assert: (self submit: #drop: with: { 257 } token: 't2') text equals: #'LimitExceeded(privateAllocation)'.
	self assert: (self submit: #runOutOfMemory with: #() token: 't3') text equals: #'LimitExceeded(privateAllocation)'
]

{ #category : #tests }
TesseraHomeTest >> testAQueryPastTheHeapBoundIsUnavailable [
	self openWith: (configuration withPrivateHeap: 8 * 1048576).
	#(#hoard #runOutOfMemory #recurse) do: [ :each | | answer |
		answer := self query: each with: #().
		self assert: answer kind equals: #unavailable.
		self assert: answer text equals: #'LimitExceeded(privateAllocation)' ].
	self assert: (self query: #sold with: #()) result equals: 0
]

{ #category : #tests }
TesseraHomeTest >> testTheHomesOwnWorkIsNotOnTheTurnsHeap [
	"What the home allocates while it freezes for the turn does not count toward the turn's bound, as it is no step of the turn's work (T47): a catalogue of 200 entries of 1,000 bytes takes the turn less than 300,000 bytes, and with the home's work for it more than 1,300,000."
	#(200000 700000) with: { #'LimitExceeded(privateAllocation)'. nil } do: [ :bytes :reason |
		self openWith: ((self configurationOfHome: (self ask: authority to: #createHome) classes: #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)) withPrivateHeap: bytes).
		self assert: (self submit: #publishCatalogue:of: with: { 200. 1000 } token: 't1') text equals: reason ]
]

{ #category : #tests }
TesseraHomeTest >> testDeeplyImmutableCopiesCountTowardThePrivateAllocation [
	"§1.1.3, 'Bounds': a copy counts against the private allocation, 4 MiB by its encoded size (edition 18, R5.5), which the home counts before it makes one. Three copies of 1 MiB are within it, and the turn goes on to its own failure, which is recorded; a fourth passes it, as one of 4 MiB does, whatever handler is around it, and nothing is recorded. A hundred of 4 MiB ended the process of the turn before."
	self assert: (self submit: #copyABufferOf:times: with: { 1048576. 3 } token: 't1') isRejected.
	self assert: (self submit: #copyTogether:buffersOf: with: { 3. 1048576 } token: 't2') isRejected.
	self assert: (self submit: #copyTogether:buffersOf: with: { 4. 1048576 } token: 't4') text equals: #'LimitExceeded(privateAllocation)'.
	{ { 1048576. 4 }. { 4194304. 1 }. { 4194304. 100 } } doWithIndex: [ :each :i | | refused |
		refused := self submit: #catching:with: with: { #copyABufferOf:times:. each } token: 'u' , i printString.
		self assert: refused kind equals: #notAdmitted.
		self assert: refused text equals: #'LimitExceeded(privateAllocation)'.
		self assert: (self lookUp: #catching:with: with: { #copyABufferOf:times:. each } token: 'u' , i printString) kind equals: #unrecorded ].
	self assert: (self submit: #keepNew: with: { 'a' } token: 't3') isCommitted
]

{ #category : #tests }
TesseraHomeTest >> testCopiesInADiscardedChildCountToo [
	"Edition 18 R5.5 gives nothing back: what a child transaction copied counts, though it is discarded and the turn's own sum with it. Twelve copies of 4,000,000 bytes held the home for 8.7 s before, and a turn could make a thousand. The serials that such children took beside them stay burned, one by one: of three children three, and of five four, since the fourth copy passes the bound: each takes more than its 1,048,576 bytes as encoded."
	| last |
	last := (self submit: #keepNew: with: { 0 } token: 'k') result.
	self assert: (self submit: #copyAndDiscard:buffersOf: with: { 3. 1048576 } token: 't1') answers: last + 4.
	self assert: (self submit: #copyAndDiscard:buffersOf: with: { 5. 1048576 } token: 't2') text equals: #'LimitExceeded(privateAllocation)'.
	self assert: (self submit: #keepNew: with: { 1 } token: 'k2') result equals: last + 9
]

{ #category : #tests }
TesseraHomeTest >> testSmallCopiesInADiscardedChildCountToo [
	"Two children each copy an Array of 2,200 buffers of 1,000 bytes, none of which has a whole KiB, and with the second the turn passes the bound. Twenty children with 4,000 each held the home for 38.6 s before."
	self assert: (self submit: #copyAndDiscard:rowsOf:buffersOf: with: { 2. 2200. 1000 } token: 't') text equals: #'LimitExceeded(privateAllocation)'
]

{ #category : #tests }
TesseraHomeTest >> testATurnPaysForTheKeysOfItsSecondCopy [
	"The home asks a key for its hash in each copy of a Set, and from its second copy on the turn asks for it once too. So with a hash of some 500,000 steps two copies are within a turn's work and three are not; before, a turn could make sixty, which took the home 1.4 s. It pays for a copy that a child transaction made and discarded as well. Where a hash costs little, a hundred copies are nothing to speak of."
	self reopenWithClasses: #(#TesseraCostlyKeyFixture).
	self assert: (self submit: #copy:timesASetWhoseKeyDoes: with: { 2. #(40000) asArray } token: 't1') result equals: 'copied'.
	self assert: (self submit: #copy:timesASetWhoseKeyDoes: with: { 3. #(40000) asArray } token: 't2') text equals: #'LimitExceeded(turnWork)'.
	self assert: (self submit: #discardCopies:ofASetWhoseKeyDoes: with: { 3. #(40000) asArray } token: 't3') text equals: #'LimitExceeded(turnWork)'.
	self assert: (self submit: #copy:timesASetWhoseKeyDoes: with: { 100. nil } token: 't4') result equals: 'copied'
]

{ #category : #tests }
TesseraHomeTest >> testSerialsAndCopiesShareOneNumber [
	"What outlives a discarded child is one number for both (keptUnit). A turn takes eight serials in and out of discarded children, with copies between them, and the next object has the ninth, however the turn ends: by an error, at a bound of its work or of its heap, or where its copies pass the 4 MiB."
	| var last |
	last := (self submit: #keepNew: with: { 0 } token: 'k') result.
	{ { 1048576. #noSuchMessage }. { 1048576. #spin }. { 1048576. #runOutOfMemory }. { 1468006. #yourself } } withIndexDo: [ :each :index | | next |
		self submit: #makeAndCopyInNestedChildren:then: with: each token: 'm' , index printString.
		next := (self submit: #keepNew: with: { 1 } token: 'n' , index printString) result.
		self assert: next - last = 9 description: each last printString , ' ' , (next - last) printString.
		last := next ]
]

{ #category : #tests }
TesseraHomeTest >> testTheHashOfACopiedKeyIsWithinBounds [
	"deeplyImmutableCopy of a Set asks each key for its hash, with the turn's bounds paused (T47), and a class of the application may define that. One that asks for a tebibyte ends the turn at the bound on its heap and one without an end at the bound on its work: it ended the process of the turn before, or held the home for ever. One whose hash takes most of a turn's work is copied: it is asked twice at the least, and each time within a turn's bounds."
	self reopenWithClasses: #(#TesseraCostlyKeyFixture).
	self assert: (self submit: #copyASetOf:thatDo: with: { 1. 1 bitShift: 40 } token: 't1') text equals: #'LimitExceeded(privateAllocation)'.
	self assert: (self submit: #copyASetOf:thatDo: with: { 1. #spin } token: 't2') text equals: #'LimitExceeded(turnWork)'.
	self assert: (self submit: #copyASetOf:thatDo: with: { 1. { 60000 } } token: 't3') answers: 1
]

{ #category : #tests }
TesseraHomeTest >> testTheHomesWorkOnManyKeysIsNotTheirs [
	"1,500 keys with a hash of their own: to place the copies takes the home more than a turn's work in a round, and is no work of their class's hash."
	self reopenWithClasses: #(#TesseraCostlyKeyFixture).
	self assert: (self submit: #copyASetOf:thatDo: with: { 1500. 10 } token: 't1') answers: 1500
]

{ #category : #tests }
TesseraHomeTest >> testTheHomesWorkOnKeysThatReadMuchIsNotTheirs [
	"The same of 40 keys that hold one with a hash of its own and read much beside it. They were refused in every other run while they were counted as the first round met them: how long the home takes goes by the identity hashes of the image."
	self reopenWithClasses: #(#TesseraCostlyKeyFixture).
	self assert: (self submit: #copyKeysThatRead: with: { 40 } token: 't1') answers: 40
]

{ #category : #tests }
TesseraHomeTest >> testTheHashOfAStagedKeyIsWithinBounds [
	"The same where a turn first reads what was staged for it from another home: its copies are made with the turn's bounds paused, and a Set among them places its keys."
	| there maker |
	there := (TesseraHomeTable home: 8) grantSerials: 1 to: 100; yourself.
	maker := TesseraObjectCodec on: there classes: { TesseraCostlyKeyFixture }.
	#((40 #isAllocationLimit) (#spin #isStepLimit)) do: [ :each | | key set versions here turn |
		key := TesseraCostlyKeyFixture new.
		set := Set with: key.
		key task: (each first == #spin ifTrue: [ #spin ] ifFalse: [ 1 bitShift: each first ]).
		{ set. key } do: [ :one | there register: one as: there allocateOid ].
		versions := { maker versionOf: set. maker versionOf: key }.
		self reopenWithClasses: #(#TesseraCostlyKeyFixture).
		here := (TesseraHomeTable home: 7) grantSerials: 1 to: 100; yourself.
		home := TesseraHome basicNew.
		home instVarNamed: 'configuration' put: configuration; instVarNamed: 'table' put: here.
		home instVarNamed: 'codec' put: (TesseraObjectCodec on: here classes: { TesseraCostlyKeyFixture }).
		turn := TesseraTurn new staging: (TesseraStagedVersionsStub of: versions); yourself.
		self assert: ([ Transaction atomic: [ home makeCopiesIn: turn ]. #made ] on: TransactionFailure do: [ :e | e return: (e perform: each last) ]) equals: true ]
]

{ #category : #tests }
TesseraHomeTest >> testARuleWithoutEndIsStoppedAtTheWorkBound [
	"The rule of a write-once binding runs in the turn that reads it first, and within its bounds: one that never ends held the home for ever, until the kernel read the bound there too."
	self assert: (self submit: #readARuleThat: with: { #spins } token: 't1') text equals: #'LimitExceeded(turnWork)'.
	self assert: (self query: #readARuleThat: with: { #spins }) text equals: #'LimitExceeded(turnWork)'.
	self assert: (self submit: #readARuleThat: with: { #answers } token: 't2') result equals: 3
]

{ #category : #tests }
TesseraHomeTest >> testAQueryPastTheWorkBoundIsUnavailable [
	"A strict query is bounded as a turn is: one that never ends is stopped at the bound and answered Unavailable(LimitExceeded(turnWork)), as the home answers a query any refusal."
	| answer |
	answer := self query: #spin with: #().
	self assert: answer kind equals: #unavailable.
	self assert: answer text equals: #'LimitExceeded(turnWork)'.
	self assert: (self query: #sold with: #()) result equals: 0
]

{ #category : #tests }
TesseraHomeTest >> testAHomeWhoseClassDefinesWhatTheWalkSendsDoesNotOpen [
	"T47, main's review of the pause: the home walks a turn's objects with its work bound paused, so no method of the application may run there. A class of the home that defines what the walk sends its objects (TesseraObjectCodec walkSelectors) — here instVarAt:, a loop that never ends — is refused when the home opens, and the home publishes nothing."
	| other configuration replica refused |
	other := self ask: authority to: #createHome.
	configuration := TesseraHomeConfiguration
		home: other
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraOverridingFixture)
		serials: (authority request: #reserveOidsFor:incarnation: with: other with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: other with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-homes-test' utf8Encoded)
		credential: (self ask: authority to: #credentialBytes)
		floor: (self ask: authority to: #floorBytes).
	self assert: (TesseraObjectCodec overridesOf: TesseraOverridingFixture) equals: #(#instVarAt:) asArray.
	self assert: (TesseraObjectCodec overridesOf: TesseraShopFixture) isEmpty.
	replica := TesseraHome spawnWith: configuration log: (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-2' utf8Encoded ])) reference.
	refused := [ self ask: replica to: #open. nil ] on: TesseraEncodingError do: [ :e | e return: e messageText ].
	self assert: refused notNil description: 'the home is refused'.
	self assert: (refused includesSubstring: 'instVarAt:') description: refused
]

{ #category : #helpers }
TesseraHomeTest >> dependenciesOfLastTransition [
	"The OIDs of the last transition's dependency set, as its expected versions record them (TRN's ninth field, { oid. C(TCE(OBJ)) } each; TESSERA v1.6 §1.3 L582, slice 5q)."
	^ (self lastTransition at: 9) collect: [ :pair | pair first ]
]

{ #category : #'tests - dependencies' }
TesseraHomeTest >> testATurnRecordsEachObjectItReadOnce [
	"TESSERA v1.6 §1.3 L582, §2.1 L923 (slice 5q): a request that reads three items twice each and stores into nothing records its dependency set — the shop, its items' Dictionary and the three items, each once — with the version it read."
	| answer dependencies read |
	self submit: #stock:count: with: { 'a'. 1 } token: 't1'.
	self submit: #stock:count: with: { 'b'. 2 } token: 't2'.
	self submit: #stock:count: with: { 'c'. 3 } token: 't3'.
	read := #('a' 'b' 'c') collect: [ :each | (self query: #item: with: { each }) result oid ].
	answer := self submit: #sumOfCountsOf: with: { #('a' 'b' 'c') } token: 't4'.
	self assert: answer isCommitted.
	self assert: answer result equals: 12.
	dependencies := self dependenciesOfLastTransition.
	self assert: dependencies size equals: 5.
	self assert: dependencies asSet size equals: 5.
	self assert: (dependencies includes: rootRef oid).
	read do: [ :each | self assert: (dependencies includes: each) description: 'an item read is a dependency' ]
]

{ #category : #'tests - dependencies' }
TesseraHomeTest >> testARejectedTurnRecordsItsDependencies [
	"TESSERA v1.6 §1.3 L582–583, §7.2 L2206 (slice 5q): a turn recorded as rejected changes no object and records its dependency set as a commit does — the shop, its Dictionary and the two items it read before it failed —, since the binding and the dependencies are borne by every outcome."
	| rejected transition |
	self submit: #stock:count: with: { 'a'. 1 } token: 't1'.
	self submit: #stock:count: with: { 'b'. 2 } token: 't2'.
	rejected := self submit: #sumOfCountsThenFail: with: { #('a' 'b') } token: 't3'.
	self assert: rejected isRejected.
	transition := self lastTransition.
	self assert: (transition at: 5) isEmpty.
	self assert: (transition at: 9) size equals: 4.
	self assert: ((transition at: 9) collect: [ :pair | pair first ]) asSet size equals: 4
]

{ #category : #'tests - dependencies' }
TesseraHomeTest >> testADependencySetAtItsBoundCommitsAndOnePastIsRefused [
	"Appendix A L3332, §7.2 L2205 (TESSERA v1.6; slice 5q): a configuration carries the profile's bound of 10,000 objects; a dependency set at the bound commits, and with one object more the attempt is refused NotAdmitted(LimitExceeded(dependencySet)), nothing recorded against its key. The bound is scaled to 100 here, as a run may scale it (reopenWithDependencySet:): the shop, the Array it keeps and 98 items of it read. At the profile's bound the case would publish 9,999 objects in one turn, some 8 seconds in the image and past a test's step budget under manytalk test."
	| committed refused |
	self assert: TesseraProfile dependencySet equals: 10000.
	self assert: configuration dependencySet equals: TesseraProfile dependencySet.
	self reopenWithDependencySet: 100.
	self assert: configuration dependencySet equals: 100.
	self assert: (self submit: #keepItems: with: { 99 } token: 't1') isCommitted.
	committed := self submit: #sumOfKeptItems: with: { 98 } token: 't2'.
	self assert: committed isCommitted.
	self assert: committed result equals: 98.
	self assert: self dependenciesOfLastTransition size equals: 100.
	refused := self submit: #sumOfKeptItems: with: { 99 } token: 't3'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(dependencySet)'.
	self assert: (self lookUp: #sumOfKeptItems: with: { 99 } token: 't3') kind equals: #unrecorded.
	self assert: (self submit: #sumOfKeptItems: with: { 98 } token: 't2') receipt equals: committed receipt
]

{ #category : #'tests - dependencies' }
TesseraHomeTest >> testAnObjectStoredIntoIsADependencyAndOnePublishedIsNot [
	"TESSERA v1.6 §1.3 L582 (slice 5q): an object a turn read and stored into is in its dependency set once — reserving an item reads and stores into the shop (its count sold) and the item, and reads the Dictionary —; an object the turn publishes is not, since it expects no version: adding an item reads the shop and stores into the Dictionary, and the new item is no dependency."
	| item reserved added restocked |
	self submit: #stock:count: with: { 'a'. 5 } token: 't1'.
	item := (self query: #item: with: { 'a' }) result oid.
	self assert: (self submit: #reserve:of: with: { 2. 'a' } token: 't2') isCommitted.
	reserved := self dependenciesOfLastTransition.
	self assert: reserved size equals: 3.
	self assert: (reserved includes: rootRef oid).
	self assert: (reserved includes: item).
	self assert: (self submit: #stock:count: with: { 'b'. 1 } token: 't3') isCommitted.
	restocked := self dependenciesOfLastTransition.
	added := (self query: #item: with: { 'b' }) result oid.
	self assert: restocked size equals: 2.
	self assert: (restocked includes: rootRef oid).
	self deny: (restocked includes: added) description: 'an object the turn publishes is no dependency'
]

{ #category : #helpers }
TesseraHomeTest >> reopenWithDependencySet: aCount [
	"Replace the test's home by one over a fresh log, its configuration the same but for a dependency set's bound of aCount objects, as a run may scale it (TesseraHomeConfiguration withDependencySet:; Appendix A L3332): the same home, reservations and root."
	configuration := configuration withDependencySet: aCount.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open
]

{ #category : #'tests - dependencies' }
TesseraHomeTest >> testAnObjectWhoseFlagIsTestedIsADependency [
	"TESSERA v1.6 §1.3 L582 (slice 5q): an object of the home whose flag a turn tests is in its dependency set, though the test reads nothing of it — the home answers it from its table (TesseraHome isDeeplyImmutable:in:) —, whether the flag is set or not: a frozen catalogue and a mutable item, each tested by isImmutable:. Found by the checker written apart (T27), whose rule for shop-2's testIfMarked: a history of TesseraLookupTest broke."
	| frozen item testedFrozen testedItem |
	frozen := (self submit: #publishNew:count: with: { 'catalog'. 3 } token: 't1') value.
	self submit: #stock:count: with: { 'a'. 5 } token: 't2'.
	item := (self query: #item: with: { 'a' }) result.
	testedFrozen := self submit: #isImmutable: with: { frozen } token: 't3'.
	self assert: testedFrozen isCommitted.
	self assert: testedFrozen result.
	self assert: (self dependenciesOfLastTransition includes: frozen oid).
	testedItem := self submit: #isImmutable: with: { item } token: 't4'.
	self assert: testedItem isCommitted.
	self deny: testedItem result.
	self assert: (self dependenciesOfLastTransition includes: item oid).
	self deny: (self dependenciesOfLastTransition includes: frozen oid) description: 'only what this turn tested'
]

{ #category : #helpers }
TesseraHomeTest >> reopenWithOpenSessions: aCount [
	"Replace the test's home by one over a fresh log, its configuration the same but for the bound on the sessions recorded and open at the home, aCount, as a run may scale it (TesseraHomeConfiguration withOpenSessions:; Appendix A L3361; decision T64): the same home, reservations and root."
	configuration := configuration withOpenSessions: aCount.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open
]

{ #category : #helpers }
TesseraHomeTest >> use: aToken of: anIssuance [
	"A request under the session anIssuance names, by its caller, presenting the statement: { issuance bytes. caller }; answers the home's response."
	| issued |
	issued := TesseraStatement fromSigned: anIssuance first.
	^ self ask: home to: #submit: with: (TesseraAttempt
		key: (self keyOf: aToken caller: anIssuance last session: issued body first)
		binding: (self bindingOf: #stock:count: with: { 'widget'. 1 })
		statement: anIssuance first
		attempt: 1)
]

{ #category : #tests }
TesseraHomeTest >> testOpenSessionsAtTheirBound [
	"§7.3 'Open sessions at their bounds' (L2556), the home's half; §1.4 L627, L1104; Appendix A L3361 (TM6's slice 6e): a configuration carries the profile's bound of 10,000, which the case scales to 3 (decision T64). With three sessions recorded and open, a first use of a fourth, on a statement of issuance that verifies, is refused NotAdmitted(LimitExceeded(openSessions)) before it is evaluated and records nothing; a request under a recorded session still commits, and a caller's request to close an unrecorded session is still admitted. Once one recorded session is closed at its caller's request, the refused request is admitted; once another is closed on the authority's certification, a range of one (§1.5 L832), a further first use is too."
	| issuances before refused unrecorded certification |
	self assert: TesseraProfile openSessionsAtAHome equals: 10000.
	self assert: configuration openSessions equals: TesseraProfile openSessionsAtAHome.
	self reopenWithOpenSessions: 3.
	issuances := (1 to: 6) collect: [ :each | | caller |
		caller := ('caller-' , each printString) utf8Encoded.
		{ self ask: authority to: #issueSessionTo: with: caller. caller } ].
	(1 to: 3) do: [ :each | self assert: (self use: 'first' of: (issuances at: each)) isCommitted ].
	before := self entries.
	refused := self use: 'first' of: (issuances at: 4).
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(openSessions)'.
	self assert: self entries = before description: 'the refusal records nothing'.
	self assert: (self use: 'second' of: issuances first) isCommitted description: 'a recorded session is never refused for the bound'.
	unrecorded := issuances at: 5.
	self assert: (self ask: home to: #closeSession: with: (TesseraSessionClose
		session: (TesseraStatement fromSigned: unrecorded first) body first
		requester: unrecorded last
		statement: unrecorded first)) kind equals: #closed.
	self assert: (self ask: home to: #closeSession: with: (TesseraSessionClose
		session: (TesseraStatement fromSigned: (issuances at: 2) first) body first
		requester: (issuances at: 2) last
		statement: nil)) kind equals: #closed.
	self assert: (self use: 'first' of: (issuances at: 4)) isCommitted description: 'admitted once a recorded session closed'.
	self assert: (self use: 'first' of: (issuances at: 6)) text equals: #'LimitExceeded(openSessions)'.
	certification := (authority request: #closeSession:requestedBy: with: (TesseraStatement fromSigned: (issuances at: 3) first) body first with: (issuances at: 3) last) observation value.
	self assert: (self ask: home to: #closeSession: with: (TesseraSessionClose
		session: (TesseraStatement fromSigned: (issuances at: 3) first) body first
		requester: nil
		statement: certification)) kind equals: #closed.
	self assert: (self use: 'first' of: (issuances at: 6)) isCommitted description: 'admitted once a recorded session closed by a range'
]

{ #category : #'gate runs' }
TesseraHomeTest >> openSessionsAtTheProfilesCount [
	"The run at the profile's count that decision T64 asks for, apart from the suites, whose step budget it would pass (TM6's slice 6e): 10,000 sessions recorded and open at the home of the default configuration, each by its first use, and the first use of one more refused NotAdmitted(LimitExceeded(openSessions)). Answers { the refusal's text. the sessions recorded. the microseconds it took }. Run in the image after setUp: (TesseraHomeTest selector: #testOpenSessionsAtTheirBound) setUp; openSessionsAtTheProfilesCount."
	| count issuances started refused |
	count := configuration openSessions.
	started := SystemClock continuousMicros.
	issuances := (1 to: count + 1) collect: [ :each | | caller |
		caller := ('caller-' , each printString) utf8Encoded.
		{ self ask: authority to: #issueSessionTo: with: caller. caller } ].
	(1 to: count) do: [ :each | (self use: 'first' of: (issuances at: each)) isCommitted ifFalse: [ ^ { #notCommitted. each. 0 } ] ].
	refused := self use: 'first' of: issuances last.
	^ { refused text. count. SystemClock continuousMicros - started }
]

{ #category : #'tests - bytes from outside' }
TesseraHomeTest >> testNoFalsifiedRequestIsTakenIll [
	"Whatever a caller puts in place of the key, the binding or the statement of an attempt, or of a query, the home answers: no turn of it fails."
	| attempt |
	attempt := self attempt: #stock:count: with: { 'widget'. 1 } token: 't1'.
	self
		assert: (TesseraFalsifier refutationsOf: { { 'key'. attempt key } } refusing: #() do: [ :bytes |
			self ask: home to: #lookUp: with: (TesseraAttempt key: bytes binding: attempt binding statement: statement attempt: 1).
			self ask: home to: #submit: with: (TesseraAttempt key: bytes binding: attempt binding statement: statement attempt: 1) ])
		equals: ''.
	self
		assert: (TesseraFalsifier refutationsOf: { { 'binding'. attempt binding } } refusing: #() do: [ :bytes |
			self ask: home to: #lookUp: with: (TesseraAttempt key: attempt key binding: bytes statement: statement attempt: 1).
			self ask: home to: #submit: with: (TesseraAttempt key: attempt key binding: bytes statement: statement attempt: 1) ])
		equals: ''
]

{ #category : #'tests - bytes from outside' }
TesseraHomeTest >> testNoFalsifiedStatementOrQueryIsTakenIll [
	"As testNoFalsifiedRequestIsTakenIll, of the statement of a session's issuance and of a strict query."
	| attempt query |
	attempt := self attempt: #stock:count: with: { 'widget'. 1 } token: 't1'.
	self
		assert: (TesseraFalsifier refutationsOf: { { 'statement'. statement } } refusing: #() do: [ :bytes |
			self ask: home to: #submit: with: (TesseraAttempt key: attempt key binding: attempt binding statement: bytes attempt: 1) ])
		equals: ''.
	query := TesseraTce encode: (TesseraRecords
		queryReceiver: (TesseraQualifiedReference timeline: 1 oid: (TesseraOids oidOfHome: configuration home serial: 1))
		operation: (TesseraRecords sendOperation: #count)
		arguments: { 'widget'. 1.5. #(1 2) }
		declared: #()).
	self
		assert: (TesseraFalsifier refutationsOf: { { 'query'. query } } refusing: #() do: [ :bytes | self ask: home to: #query: with: bytes ])
		equals: ''
]

{ #category : #tests }
TesseraHomeTest >> testARefusedTurnIsRefusedWhateverItsCleanupDoes [
	"R5.7: an effect inside a turn ends the attempt, NotAdmitted(LimitExceeded(instructionSet)), nothing recorded. An ensure: block of the application that fails while the turn ends, is refused itself or leaves by a ^ changes nothing about it, in a request as in a query, and the home goes on."
	#(#fail #refuse #leave #enqueue #nothing) do: [ :each | | before refused answer |
		before := self entries.
		refused := self submit: #readClockThen: with: { each } token: 't-' , each.
		self assert: refused kind = #notAdmitted description: each.
		self assert: refused text equals: #'LimitExceeded(instructionSet)'.
		self assert: self entries equals: before.
		self assert: (self lookUp: #readClockThen: with: { each } token: 't-' , each) kind equals: #unrecorded.
		answer := self query: #readClockThen: with: { each }.
		self assert: answer kind = #unavailable description: 'a query, ' , each.
		self assert: answer text equals: #'LimitExceeded(instructionSet)' ].
	self assert: (self submit: #stock:count: with: { 'widget'. 1 } token: 't1') isCommitted.
	self assert: (self query: #sold with: #()) result equals: 0
]

{ #category : #tests }
TesseraHomeTest >> testAnExceptionThatIsNoErrorIsTheApplicationsFailure [
	"An exception that no handler of the application takes is its failure, recorded as a rejection (R5.3), an Error or not; so is a Warning that has left a transaction inside the turn. A query answers it."
	| plain left |
	plain := self submit: #signalPlain with: #() token: 't1'.
	self assert: plain isRejected.
	self assert: plain detail equals: #(#signal #Exception 'no carrier') asArray.
	self assert: (self submit: #signalPlain with: #() token: 't1') receipt equals: plain receipt.
	self assert: (self query: #signalPlain with: #()) detail equals: #(#signal #Exception 'no carrier') asArray.
	left := self submit: #passWarningOutOfAChild with: #() token: 't2'.
	self assert: left isRejected.
	self assert: left detail equals: #(#signal #Warning 'few left') asArray.
	self assert: (self query: #sold with: #()) result equals: 0
]

{ #category : #tests }
TesseraHomeTest >> testAWarningThatAHandlerHandsOnGoesOn [
	"As outside a transaction: the value of a Warning's default action, nil, is that of its signal after pass, and of outer in the handler; the turn commits."
	self assert: (self submit: #passWarning: with: { #pass } token: 't1') result equals: { nil. 1 }.
	self assert: (self submit: #passWarning: with: { #outer } token: 't2') result equals: { #afterOuter. 2 }.
	self assert: (self query: #sold with: #()) result equals: 2
]

{ #category : #tests }
TesseraHomeTest >> testAnArrayLiteralIsAnInstruction [
	"Edition MT-3, section 7: a literal stands wherever a value may, in an instruction too, by itself and in an Array."
	self assert: (self submit: #tell: with: { #(#ship 'widget' 1.5) } token: 't1') result equals: 1.
	self assert: (self submit: #tell: with: { { #ship. #('widget' #(1 nil)) } } token: 't2') result equals: 1.
	self assert: (self ask: home to: #outboxItems) size equals: 2
]

{ #category : #tests }
TesseraHomeTest >> testAnArrayIsFoundAsAKeyByTheNextTurn [
	"The entry of a turn installs a Dictionary before the Arrays that are its keys. Every key is found by the next turn, one stored again replaces its entry, and a home rebuilt from its log holds the same."
	| replica |
	self assert: (self submit: #keepTariffs with: #() token: 't1') result equals: 6.
	self assert: (self query: #tariff:for: with: { 'widget'. 1 }) result equals: 6.
	self assert: (self query: #tariff:for: with: { 'gizmo'. 2 }) result equals: 10.
	self assert: (self query: #tariff:for: with: { 'gizmo'. 3 }) result equals: #none.
	self assert: (self submit: #tariff:for:is: with: { 'gizmo'. 2. 9 } token: 't2') result equals: 6.
	self assert: (self query: #tariff:for: with: { 'gizmo'. 2 }) result equals: 9.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
	self
		assert: (self ask: replica to: #query: with: (TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: #tariff:for:) arguments: { 'gizmo'. 2 } declared: #()))) result
		equals: 9
]

{ #category : #tests }
TesseraHomeTest >> testNothingStaysOfWhatAHashDoes [
	"Where an entry is applied the home asks a key for its hash, and the transaction that applies it commits. A hash that wrote there changed the key, at each replica by itself, and the home that asked. And in one of the temporaries on the stack that it can write, the counter of a loop, it left an object that the home sent something after the transaction, where nothing is refused: in a node that could sign with the node's key. Here each such place is tried, in turn and with one more than there are."
	1 to: 9 do: [ :place | | replica |
		self reopenWithClasses: #(#TesseraHostileKeyFixture).
		(SystemData list: '') do: [ :each | each key = 'planted' ifTrue: [ SystemData delete: 'planted' ] ].
		self assert: (self submit: #keepKeyThatHarmsAt: with: { place } token: 't1') result equals: 'kept'.
		self assert: (self submit: #keepNew: with: { 0 } token: 't2') isCommitted.
		self assert: (self query: #askedOfTheKey with: #()) result equals: 0.
		replica := TesseraHome spawnWith: configuration log: log.
		self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
		self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
		self assert: ((SystemData list: '') anySatisfy: [ :each | each key = 'planted' ]) not description: 'the plant at ' , place printString , ' was sent something' ]
]

{ #category : #tests }
TesseraHomeTest >> testNothingStaysOfWhatAHashDoesInACopy [
	"So it is where a turn copies a Set, but for the one time that the turn asks each key itself, from its second copy on, which is the turn's own doing."
	self reopenWithClasses: #(#TesseraHostileKeyFixture).
	self assert: (self submit: #copyKeyThatHarmsAt: with: { 100 } token: 't1') result equals: 0
]

{ #category : #tests }
TesseraHomeTest >> testATurnHearsTheErrorOfACopiedKeysHash [
	"By its class and its words, as it signalled it, though the home asked for the hash."
	self reopenWithClasses: #(#TesseraCostlyKeyFixture).
	self assert: (self submit: #hearOfACopiedKeyThatDoes: with: { #fail } token: 't1') result equals: 'TesseraFailureFixture no hash today'
]

{ #category : #tests }
TesseraHomeTest >> testAKeyWhoseHashDoesNotEndStopsNoHome [
	"An entry that a turn committed can be applied, whatever the turn made of a key after it had placed it: the home answers the turn and goes on, finds the other keys, and is rebuilt from its log and with the same state."
	| replica |
	self assert: (self submit: #keepAKeyOfItself with: #() token: 't1') result equals: 2.
	self assert: (self query: #tariff:for: with: { 'widget'. 1 }) result equals: 2.
	self assert: (self submit: #tariff:for:is: with: { 'widget'. 2. 3 } token: 't2') result equals: 3.
	self assert: (self query: #tariff:for: with: { 'widget'. 2 }) result equals: 3.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recover) equals: (self ask: home to: #revision).
	self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest)
]

{ #category : #tests }
TesseraHomeTest >> testWhatADefaultActionSignalsIsTheTurns [
	"The default action of a Warning that no handler takes runs inside the turn while the signal lasts, so that it may resume it or choose a restart: an Error in it is the application's to handle, and else its failure; an effect in it is refused, also where a handler of the application would take any other error of it."
	| refused |
	{ 'answer' -> #answered. 'warn and answer' -> #answered. 'resume' -> 5. 'choose' -> 6. 'enqueue' -> 1 } do: [ :each |
		self assert: (self submit: #warn:handling: with: { each key. false } token: 'a-' , each key) result equals: each value ].
	#('fail' 'warn') do: [ :each | | failed |
		failed := self submit: #warn:handling: with: { each. false } token: 't-' , each.
		self assert: failed isRejected description: each.
		self assert: failed detail equals: #(#signal #Error 'the default action failed') asArray.
		self assert: (self submit: #warn:handling: with: { each. true } token: 'h-' , each) result equals: #handled ].
	refused := self submit: #warn:handling: with: { 'read the clock'. false } token: 't2'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(instructionSet)'
]

{ #category : #tests }
TesseraHomeTest >> testNoCodeOfTheTurnRunsPastWhatTheTurnRefuses [
	"§1.1.2 ('no handler in a turn catches the rejection'), F-34.3-893: a violation of §1.1.3 and an effect in a query end the evaluation where they were asked for. A handler of the application around them that reads the clock, which no turn may, would end the attempt otherwise."
	| refused |
	self assert: (self submit: #stock:count: with: { 'widget'. 1 } token: 't1') isCommitted.
	self assert: (self submit: #publishItem: with: { 'widget' } token: 't2') isRejected.
	refused := self submit: #readingTheClockAfter:with: with: { #publishItem:. { 'widget' } } token: 't3'.
	self assert: refused isRejected description: refused printString.
	self assert: (self query: #tell: with: { 'few left' }) kind equals: #mutationRequiresRequest.
	self assert: (self query: #catching:with: with: { #tell:. { 'few left' } }) kind equals: #mutationRequiresRequest.
	self assert: (self query: #readingTheClockAfter:with: with: { #tell:. { 'few left' } }) kind equals: #mutationRequiresRequest
]

{ #category : #tests }
TesseraHomeTest >> testAViolationInADiscardedChildEndsTheTurn [
	"§1.1.2, §1.1.4; F-34.3-893: the rejection stands also where the violation happened in a child transaction (Transaction atomicNested:) that an error of the application then discards. The discard took the record of the violation back, and the turn committed."
	| rejected |
	self assert: (self submit: #stock:count: with: { 'widget'. 1 } token: 't1') isCommitted.
	rejected := self submit: #inAChild:with: with: { #publishItem:. { 'widget' } } token: 't2'.
	self assert: rejected isRejected description: rejected printString.
	self assert: (self query: #sold with: #()) result equals: 0.
	self assert: (self query: #inAChild:with: with: { #tell:. { 'few left' } }) kind equals: #mutationRequiresRequest
]

{ #category : #tests }
TesseraHomeTest >> testAnObjectHasItsIdentityHashFromTheStart [
	"§1.1.1 ('== and identityHash are invariant'), edition 18 R5.4 row 22, F-34.3-894: an object's identityHash is its OID's in the turn that makes it, before it is published, at the home afterwards, and at a replica that is rebuilt from the log; a copy's is its own."
	| hash copied frozen replica |
	hash := (self submit: #keepNew: with: { 'a' } token: 't1') result.
	copied := (self submit: #keepCopyOf:under:by: with: { 'a'. 'b'. #copy } token: 't2') result.
	frozen := (self submit: #keepCopyOf:under:by: with: { 'a'. 'c'. #deeplyImmutableCopy } token: 't3') result.
	self assert: (Set withAll: { hash. copied. frozen }) size equals: 3.
	replica := TesseraHome spawnWith: configuration log: log.
	self ask: replica to: #recover.
	{ { 'a'. hash }. { 'b'. copied }. { 'c'. frozen } } do: [ :pair |
		self assert: (self query: #hashOf: with: { pair first }) result equals: pair last.
		self assert: (self ask: replica query: #hashOf: at: (TesseraOids serialOf: rootRef oid) with: { pair first }) result equals: pair last ]
]

{ #category : #tests }
TesseraHomeTest >> testAnOidThatATurnTookIsNotGivenOutAgain [
	"§1.1.1 ('Burned allocations remain burned'): the OIDs of objects that a turn makes and drops are not given out again, however the turn ends — by a commit, a rejection, a refusal, or the end at the bound on its work or on its heap, which rolls everything back —, whether the turn's own code made them or a child transaction that was discarded, nor within a turn after such a child. An identityHash is the OID's last bytes, so it shows the serial."
	| var last around |
	last := (self submit: #keepNew: with: { 0 } token: 'k0') result.
	#(#make:then: #makeInAChild:then:) do: [ :how |
		#(nil #violate #readTheClock #startAFuture #spin #runOutOfMemory) do: [ :way | | next token |
			token := how , way printString.
			self submit: how with: { 5. way } token: 'm' , token.
			next := (self submit: #keepNew: with: { 1 } token: 'k' , token) result.
			self assert: next = (last + 6) description: token , ': ' , (next - last) printString.
			last := next ] ].
	around := (self submit: #hashesAroundADiscardedChild with: #() token: 'd1') result.
	self assert: around first = (last + 1) printString.
	self assert: around last = (last + 2) printString
]

{ #category : #tests }
TesseraHomeTest >> testATurnThatRunsOutOfMemoryBurnsItsBlock [
	"§1.1.1: where the bound on what a turn allocates lies above what the heap has, the kernel ends the process of a turn that runs out of memory, and nothing tells what the turn took. The home goes on, records nothing of the turn, and gives out no ID of the block that it had: the next object has the first OID of a further block, and the next effect that block's first effect ID."
	self openWith: (configuration withPrivateHeap: (1 bitShift: 42)).
	self assert: (self submit: #keepNew: with: { 0 } token: 'k0') result < TesseraProfile oidBlock.
	self submit: #tellUnder: with: { #none } token: 'e0'.
	#(#make:then: #makeInAChild:then:) doWithIndex: [ :how :i |
		self should: [ self submit: how with: { 5. #runOutOfMemory } token: 'm' , how ] raise: ResourceExhausted.
		self assert: (self lookUp: how with: { 5. #runOutOfMemory } token: 'm' , how) kind equals: #unrecorded.
		self assert: (self submit: #keepNew: with: { i } token: 'k' , how) result equals: TesseraProfile oidBlock * i + 1.
		self assert: (self submit: #tellUnder: with: { #none } token: 'e' , how) isCommitted.
		self assert: (TesseraOids serialOf: (self ask: home to: #outboxItems) last first) equals: TesseraProfile effectIdBlock * i + 1 ]
]

{ #category : #tests }
TesseraHomeTest >> testATurnMakesAtMostTheBoundsObjects [
	"Appendix A, 'Private allocation': at most 10,000 objects a turn, counted for remote objects, each of which takes an OID (profile difference 11), here scaled to 20; one more is NotAdmitted, whatever handler is around it, and nothing is recorded."
	| refused |
	self assert: configuration privateObjects equals: 10000.
	configuration := configuration withPrivateObjects: 20.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open.
	self assert: (self submit: #make:then: with: { 20. nil } token: 't1') isCommitted.
	refused := self submit: #catching:with: with: { #make:then:. { 21. nil } } token: 't2'.
	self assert: refused kind equals: #notAdmitted.
	self assert: refused text equals: #'LimitExceeded(privateAllocation)'.
	self assert: (self submit: #keepNew: with: { 'a' } token: 't3') isCommitted
]

{ #category : #tests }
TesseraHomeTest >> testNoHandlerKeepsAnInstructionOrAFreezingFromTheTurn [
	"§1.2, §1.1.3; F-34.3-893: enqueue: and the three primitives ask the turn directly and signal nothing, so whatever an application has around them, the instruction is recorded and the graph frozen. A handler of Exception or of Notification took the signal by which they asked before: the turn committed without the instruction, or with the graph mutable, and nobody learned of it."
	#(#none #exception #notification #set #resuming #ensure #curtailed) doWithIndex: [ :way :i | | told frozen |
		told := self submit: #tellUnder: with: { way } token: 't' , way.
		self assert: told isCommitted description: way , ': ' , told printString.
		self assert: told result = (way = #ensure ifTrue: [ #caught ] ifFalse: [ 1 ]) description: way , ': ' , told result printString.
		self assert: (self ask: home to: #outboxItems) size = i description: way , ': the instruction is lost'.
		frozen := self submit: #freezeUnder: with: { way } token: 'f' , way.
		self assert: frozen isCommitted description: way , ': ' , frozen printString.
		self assert: (frozen result first: 2) = #(true true) asArray description: way , ': ' , frozen result printString.
		self assert: frozen result last = (way = #ensure ifTrue: [ #caught ] ifFalse: [ true ]) description: way , ': ' , frozen result printString ]
]

{ #category : #tests }
TesseraHomeTest >> testAQueryThatTakesItsRefusalStopsAllTheSame [
	"§1.1.4: a query that attempts to enqueue or to freeze 'stops with MutationRequiresRequest', whatever handler of the application takes the refusal, as one that stores into a published object does."
	#(#none #exception #set #resuming #ensure #curtailed) do: [ :way |
		#(#tellUnder: #freezeUnder:) do: [ :selector |
			self assert: (self query: selector with: { way }) kind = #mutationRequiresRequest description: selector , way ] ].
	self assert: (self ask: home to: #outboxItems) isEmpty
]

{ #category : #tests }
TesseraHomeTest >> testATransactionInsideATurnReachesTheTurn [
	"Transaction atomicNested: in a turn: what its block enqueues and freezes is the turn's once the block has returned, and is discarded with the block's changes where an error leaves it."
	| kept discarded |
	kept := self submit: #inChild:with:leaving: with: { #tellUnder:. { #none }. false } token: 'k'.
	self assert: kept isCommitted description: kept printString.
	self assert: kept result equals: 1.
	self assert: (self submit: #inChild:with:leaving: with: { #freezeUnder:. { #exception }. false } token: 'f') result equals: #(true true true) asArray.
	discarded := self submit: #inChild:with:leaving: with: { #tellUnder:. { #none }. true } token: 'd'.
	self assert: discarded isCommitted description: discarded printString.
	self assert: discarded result equals: #discarded.
	self assert: (self ask: home to: #outboxItems) size equals: 1
]

{ #category : #tests }
TesseraHomeTest >> testADefaultActionAfterAHandlerHandedItsWarningOn [
	"As testWhatADefaultActionSignalsIsTheTurns, with a handler of the application that hands the Warning on by pass or outer first."
	#(#pass #outer) do: [ :way | | failed |
		{ 'answer' -> #answered. 'warn and answer' -> #answered. 'resume' -> 5. 'choose' -> 6. 'enqueue' -> 1 } do: [ :each |
			self assert: (self submit: #pass:warn: with: { way. each key } token: way , each key) result equals: each value ].
		failed := self submit: #pass:warn: with: { way. 'fail' } token: way , 'fail'.
		self assert: failed isRejected.
		self assert: failed detail equals: #(#signal #Error 'the default action failed') asArray.
		#('fail' 'warn') do: [ :each |
			self assert: (self submit: #catching:with: with: { #pass:warn:. { way. each } } token: 'c' , way , each) result equals: #caught ] ]
]

{ #category : #tests }
TesseraHomeTest >> testADefaultActionThatLeavesTheTurnIsTheApplicationsFailure [
	"A default action that returns or retries as only a handler may: no value of its own takes the place of the turn's outcome. The request is recorded as rejected, a query answers the failure, and the home goes on; so too where a handler handed the Warning on."
	#('return' 'retry using') do: [ :each |
		{ #warn:handling: -> { each. false }. #pass:warn: -> { #pass. each }. #pass:warn: -> { #outer. each } } doWithIndex: [ :send :i | | rejected |
			rejected := self submit: send key with: send value token: each , i printString.
			self assert: rejected isRejected description: each , i printString.
			self assert: (rejected detail first: 2) equals: #(#signal #CannotReturn) asArray.
			self assert: (self submit: #stock:count: with: { 'widget'. i } token: 's' , each , i printString) isCommitted ] ].
	self assert: (self query: #sold with: #()) result equals: 0
]

{ #category : #tests }
TesseraHomeTest >> testAnExceptionThatIsNoErrorOfADefaultActionFindsTheApplicationsHandler [
	"One that is neither an Error nor a Warning, as testADefaultActionAfterAHandlerHandedItsWarningOn has an Error."
	#(#pass #outer) do: [ :way | | rejected |
		self assert: (self submit: #catchingAny:with: with: { #pass:warn:. { way. 'signal no error' } } token: 'c' , way) result equals: #caught.
		rejected := self submit: #pass:warn: with: { way. 'signal no error' } token: 'n' , way.
		self assert: rejected isRejected.
		self assert: rejected detail equals: #(#signal #Exception 'no carrier') asArray ]
]

{ #category : #'tests - nesting' }
TesseraHomeTest >> testABindingNestedToTheBoundIsAcceptedAndOneDeeperIsMalformed [
	"§7.2 L2195, 'Too deep a value' (TESSERA v1.6's fourteenth draft): a request whose binding nests 4,096 levels by itself, one more than its records allow (§1.3 L578), is malformed and creates no request record, as a status lookup with it is; one of 4,095 commits, and a replica rebuilt from the log answers its retry."
	| before over exact replica retry |
	before := self entries.
	over := TesseraAttempt key: (self keyOf: 't1' caller: caller session: session) binding: (self rawBindingOf: #sizeOf: nested: 2047 around: 7) statement: statement attempt: 1.
	self assert: (self ask: home to: #submit: with: over) kind equals: #malformed.
	self assert: (self ask: home to: #lookUp: with: over) kind equals: #malformed.
	self assert: self entries = before description: 'no record of a malformed request'.
	exact := TesseraAttempt key: (self keyOf: 't1' caller: caller session: session) binding: (self rawBindingOf: #sizeOf: nested: 2046 around: { 2. #[97] }) statement: statement attempt: 1.
	self assert: (self ask: home to: #submit: with: exact) isCommitted.
	replica := TesseraHome spawnWith: configuration log: log.
	self ask: replica to: #recover.
	retry := self ask: replica to: #submit: with: exact.
	self assert: retry isCommitted.
	self assert: retry value equals: 1
]

{ #category : #helpers }
TesseraHomeTest >> rawBindingOf: aSelector nested: anInteger around: aStructure [
	"The bytes of a BIND whose one argument is aStructure in anInteger Arrays, 2 + 2 * anInteger levels deep and aStructure's own, built without a check."
	^ TesseraTce encode: {
		11.
		TesseraValues structureOf: rootRef.
		TesseraRecords sendOperation: aSelector.
		{ (1 to: anInteger) inject: aStructure into: [ :inner :i | { 5. { inner } } ] }.
		#() asArray.
		#() asArray }
]

{ #category : #'tests - nesting' }
TesseraHomeTest >> testAResultNestedToTheBoundCommitsAndOneDeeperIsNotAdmitted [
	"§7.2 L2195, §1.3 L578: a result of 4,096 levels, far within the result bound, ends the attempt NotAdmitted(LimitExceeded(nesting)) with nothing recorded, and a strict query for it Unavailable; one of 4,095 commits, its receipt comes back from a replica rebuilt from the log and from one that starts at a checkpoint, which holds the outcome, and a query answers it, its observation in the log. A result is a RES around nested tuples of two levels each."
	| before over exact read checkpoint fromLog fromCheckpoint |
	before := self entries.
	over := self submit: #nest:around: with: { 2047. 'a' } token: 't1'.
	self assert: over isRefusedForNesting: #notAdmitted.
	self assert: self entries = before description: 'nothing is recorded'.
	self assert: (self lookUp: #nest:around: with: { 2047. 'a' } token: 't1') kind equals: #unrecorded.
	exact := self submit: #nest:around: with: { 2047. 7 } token: 't2'.
	self assert: exact isCommitted.
	self assert: exact outcome size < TesseraProfile resultBound.
	read := self query: #nest:around: with: { 2047. 7 }.
	self assert: read kind equals: #read.
	self assert: (self query: #nest:around: with: { 2047. 'a' }) isRefusedForNesting: #unavailable.
	checkpoint := self ask: home to: #checkpointBytes.
	fromLog := TesseraHome spawnWith: configuration log: log.
	self ask: fromLog to: #recover.
	fromCheckpoint := TesseraHome spawnWith: configuration log: log.
	self ask: fromCheckpoint to: #recoverFrom: with: checkpoint.
	{ fromLog. fromCheckpoint } do: [ :replica | self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest) ].
	{ fromLog. fromCheckpoint } do: [ :replica | | retry |
		retry := self ask: replica to: #submit: with: (self attempt: #nest:around: with: { 2047. 7 } token: 't2').
		self assert: retry receipt equals: exact receipt.
		self assert: retry outcome equals: exact outcome ]
]

{ #category : #helpers }
TesseraHomeTest >> assert: aResponse isRefusedForNesting: aKind [
	self assert: aResponse kind equals: aKind.
	self assert: aResponse text equals: #'LimitExceeded(nesting)'
]

{ #category : #'tests - nesting' }
TesseraHomeTest >> testAnInstructionAndAnObjectAreBoundedAsAResultIs [
	"§7.2 L2195, §1.3 L578: an instruction of 4,094 levels that a turn would enqueue, and an object version of 4,097 that it would write, end the attempt as a result does; an instruction of 4,093, which JREG holds three levels down, and an object version of 4,096 commit. The journal's registration of the instruction is encoded within the bound, a snapshot answers the object, and a replica rebuilt from the log or from a checkpoint has the same state."
	| item checkpoint fromLog fromCheckpoint snapshot |
	self assert: (self submit: #enqueue:around: with: { 2047. 7 } token: 't1') isRefusedForNesting: #notAdmitted.
	self assert: (self submit: #enqueue:around: with: { 2046. 'a' } token: 't2') isCommitted.
	item := TesseraTce decode: (self ask: home to: #outboxItems) first last.
	self assert: (TesseraTce encode: (TesseraRecords journalRegistrationOf: { item })) notEmpty.
	self assert: (self submit: #keepLiterals:around: with: { 2047. 'a' } token: 't3') isRefusedForNesting: #notAdmitted.
	self assert: (self submit: #keepLiterals:around: with: { 2047. 7 } token: 't4') isCommitted.
	snapshot := self query: TesseraRecords snapshotSelector with: #().
	self assert: snapshot kind equals: #read.
	self assert: ((TesseraRecords checkSnapshot: (TesseraTce decode: snapshot value)) at: 5) notEmpty.
	checkpoint := self ask: home to: #checkpointBytes.
	fromLog := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: fromLog to: #recover) equals: (self ask: home to: #revision).
	fromCheckpoint := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: fromCheckpoint to: #recoverFrom: with: checkpoint) equals: (self ask: home to: #revision).
	{ fromLog. fromCheckpoint } do: [ :replica | self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest) ]
]

{ #category : #'tests - nesting' }
TesseraHomeTest >> testAQueryNestsAsDeepAsItsOwnEncodingMay [
	"§1.3 L578: no record holds a query, so it nests 4,096 levels; one level more is malformed."
	| exact |
	exact := TesseraTce encode: { 12. TesseraValues structureOf: rootRef. TesseraRecords sendOperation: #sizeOf:. { (1 to: 2047) inject: 7 into: [ :inner :i | { 5. { inner } } ] }. #() asArray }.
	self assert: (self ask: home to: #query: with: exact) value equals: 1.
	self assert: (exact copyFrom: exact size - 1 to: exact size) = #[7 16r80] description: 'the 7 inmost, then no declared dependency'.
	self assert: (self ask: home to: #query: with: (exact copyFrom: 1 to: exact size - 2) , (TesseraTce encode: { 2. #[97] }) , #[16r80]) kind equals: #malformed
]

{ #category : #'tests - records' }
TesseraHomeTest >> testWhatWasWrittenBeforeVersion7IsRead [
	"A log and a checkpoint written before version 7 of the profile hold object versions, observations and outcomes as structures where they hold canonical bytes since (TesseraHomeEntries recordOf:): a replica of today rebuilds the same state from either."
	| older fromLog checkpoint content fromCheckpoint |
	self submit: #stock:count: with: { 'widget'. 5 } token: 't1'.
	self submit: #ship:of: with: { 1. 'widget' } token: 't2'.
	self query: #countOf: with: { 'widget' }.
	older := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera older log'; arguments: 'group-1' utf8Encoded ])) reference.
	self assert: (self ask: older to: #beginTerm) equals: (self ask: log to: #entriesFrom: with: 1) last term.
	(self ask: log to: #entriesFrom: with: 1) do: [ :each | | entry |
		entry := TesseraTce decode: each payload.
		entry first = 64 ifTrue: [ entry at: 5 put: (TesseraHomeEntries versionsOf: entry) ].
		entry first = 65 ifTrue: [ entry at: 4 put: (TesseraHomeEntries versionsOf: entry) ].
		entry first = 66 ifTrue: [ entry at: 2 put: (TesseraHomeEntries recordOf: (entry at: 2)) ].
		(older request: #propose:home:payload: withArguments: { each type. each home. TesseraTce encode: entry } asReadOnlyCopy) observation value ].
	fromLog := TesseraHome spawnWith: configuration log: older.
	self assert: (self ask: fromLog to: #recover) equals: (self ask: home to: #revision).
	checkpoint := self ask: home to: #checkpointBytes.
	content := TesseraTce decode: checkpoint.
	content at: 11 put: ((content at: 11) collect: [ :each | { each first. each at: 2. TesseraHomeEntries recordOf: (each at: 3). each at: 4. each at: 5 } ]).
	fromCheckpoint := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: fromCheckpoint to: #recoverFrom: with: (TesseraTce encode: content)) equals: (self ask: home to: #revision).
	{ fromLog. fromCheckpoint } do: [ :replica |
		self assert: (self ask: replica to: #stateDigest) equals: (self ask: home to: #stateDigest).
		self assert: (self ask: replica to: #checkpointBytes) equals: checkpoint ]
]

{ #category : #'tests - nesting' }
TesseraHomeTest >> testAnArrayThatHoldsItselfEndsTheAttemptAlone [
	"An Array that holds itself nests without end. As a turn's result, as a query's, and as an instruction it passes the bound; until TESSERA v1.6's thirteenth draft the home encoded it for ever, after the turn's work bound had ended, and answered nobody again. The home serves the next request."
	self assert: (self submit: #arrayThatHoldsItself with: #() token: 't1') isRefusedForNesting: #notAdmitted.
	self assert: (self query: #arrayThatHoldsItself with: #()) isRefusedForNesting: #unavailable.
	self assert: (self submit: #enqueueAnArrayThatHoldsItself with: #() token: 't2') isRefusedForNesting: #notAdmitted.
	self assert: (self submit: #stock:count: with: { 'widget'. 1 } token: 't3') isCommitted
]

{ #category : #'tests - nesting' }
TesseraHomeTest >> testAnIntegerBeyondTheEncodingEndsTheAttempt [
	"§1.3 L578 has one name for both bounds of the encoding: a result of 2^4096 passes it, 2^4095 commits."
	self assert: (self submit: #twoToThe: with: { 4096 } token: 't1') isRefusedForNesting: #notAdmitted.
	self assert: (self submit: #twoToThe: with: { 4095 } token: 't2') value equals: (1 bitShift: 4095)
]

{ #category : #'tests - nesting' }
TesseraHomeTest >> testWhatIsHeldManyTimesIsBoundedBeforeItIsWritten [
	"§1.3: a value that holds the same Array twice, forty levels deep, or the same 60,000 bytes ten thousand times, is small in memory and would take 2^40 elements, or 600 MB, to write. As a result, a query's and an instruction it ends the attempt by the bound that it passes, nothing recorded, and the home serves the next request."
	self assert: (self submit: #doubled: with: { 40 } token: 't1') isRefused: 'resultBytes' as: #notAdmitted.
	self assert: (self submit: #bytes:times: with: { 60000. 10000 } token: 't2') isRefused: 'resultBytes' as: #notAdmitted.
	self assert: (self query: #doubled: with: { 40 }) isRefused: 'resultBytes' as: #unavailable.
	self assert: (self submit: #enqueueDoubled: with: { 40 } token: 't3') isRefused: 'effectBytes' as: #notAdmitted.
	self assert: (self submit: #doubled: with: { 5 } token: 't4') isCommitted
]

{ #category : #'tests - nesting' }
TesseraHomeTest >> testAFieldThatHoldsAValueManyTimesIsBoundedByTheTransition [
	"The same in a field, where array literals stand as values: the attempt ends by the transition bound, once some 960 KiB were counted, and the home serves the next request."
	self assert: (self submit: #keepDoubled: with: { 40 } token: 't1') isRefused: 'transitionBytes' as: #notAdmitted.
	self assert: (self submit: #keepDoubled: with: { 5 } token: 't2') isCommitted
]

{ #category : #helpers }
TesseraHomeTest >> assert: aResponse isRefused: aName as: aKind [
	self assert: aResponse kind equals: aKind.
	self assert: aResponse text equals: ('LimitExceeded(' , aName , ')') asSymbol
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> replicas [
	"{ name. replica } of the home, which went on running, of a replica rebuilt from its log, and of one recovered from its checkpoint: all applied the same committed entries."
	| rebuilt recovered |
	rebuilt := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: rebuilt to: #recover) equals: (self ask: home to: #revision).
	recovered := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: recovered to: #recoverFrom: with: (self ask: home to: #checkpointBytes)) equals: (self ask: home to: #revision).
	{ rebuilt. recovered } do: [ :each | self assert: (self ask: each to: #stateDigest) equals: (self ask: home to: #stateDigest) ].
	^ { { 'the home'. home }. { 'rebuilt from the log'. rebuilt }. { 'recovered from a checkpoint'. recovered } }
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> assertReplicasAnswer: aValue to: aSelector with: someArguments [
	"Each of the replicas answers a strict query with aValue; what each answered otherwise is told."
	| answers |
	answers := self replicas collect: [ :pair | | response |
		response := self ask: pair last query: aSelector with: someArguments.
		{ pair first. response kind = #read ifTrue: [ response result ] ifFalse: [ { response kind. response text } ] } ].
	self assert: (answers allSatisfy: [ :each | each last = aValue ]) description: answers printString
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> reopenWithClasses: someNames [
	"Replace the test's home by one over a fresh log whose configuration names someNames beside the shop's classes."
	configuration := self configurationOfHome: (self ask: authority to: #createHome) classes: #(#TesseraShopFixture #TesseraItemFixture) , someNames.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAKeyTakenOutChangedAndPutBackIsFoundAtEveryReplica [
	"A turn takes a key out of a Dictionary, changes it and puts it back, as one must who wants to change a key. The turn finds it. The Dictionary holds the same objects as before, so that its version is the same; the entry has it all the same (TesseraHome placedAnew)."
	self assert: (self submit: #keepTariffs with: #() token: 't1') result equals: 6.
	self assert: (self submit: #renameTariff:for:to: with: { 'gizmo'. 2. 3 } token: 't2') result equals: 10.
	self assertReplicasAnswer: 10 to: #tariff:for: with: { 'gizmo'. 3 }
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAKeyThatWasLeftChangedIsFoundAfterRehash [
	"A turn changes a key and leaves it where it is, as one should not. A later turn sends rehash to the Dictionary, and does nothing else: every replica finds the key."
	self assert: (self submit: #openTariffs with: #() token: 't0') isCommitted.
	self assert: (self submit: #tariff:for:is: with: { 'gizmo'. 2. 10 } token: 't1') isCommitted.
	self assert: (self submit: #bendTariff:for:to: with: { 'gizmo'. 2. 3 } token: 't2') isCommitted.
	self assert: (self submit: #rehashTariffs with: #() token: 't3') result equals: 1.
	self assertReplicasAnswer: 10 to: #tariff:for: with: { 'gizmo'. 3 }
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAKeyWhoseArrayIsChangedIsFoundAtEveryReplica [
	"A key has the hash of its class's own, which reads an Array that it holds. The key is taken out, the Array changes, and the key is put back: neither the key nor the Dictionary has another version."
	self reopenWithClasses: #(#TesseraCrateFixture).
	self assert: (self submit: #keepTariffOfCrateWith:is: with: { { 1. 2 }. 7 } token: 't1') result equals: 7.
	self assert: (self submit: #changeCrateWith:first: with: { { 1. 2 }. 9 } token: 't2') result equals: 7.
	self assertReplicasAnswer: 7 to: #tariffOfCrateWith: with: { { 9. 2 } }
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAKeyChangedAndRehashedIsFoundAtEveryReplica [
	"The same by rehash, the kernel's own way to place changed keys anew."
	self assert: (self submit: #keepTariffs with: #() token: 't1') result equals: 6.
	self assert: (self submit: #renameTariffAndRehash:for:to: with: { 'gizmo'. 2. 3 } token: 't2') result equals: 10.
	self assertReplicasAnswer: 10 to: #tariff:for: with: { 'gizmo'. 3 }
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAKeyPutBackIsReplacedAndNotDoubled [
	"What follows from it for the state that is committed: the next turn stores under the changed key, and replaces its price."
	self assert: (self submit: #keepTariffs with: #() token: 't1') result equals: 6.
	self assert: (self submit: #renameTariff:for:to: with: { 'gizmo'. 2. 3 } token: 't2') result equals: 10.
	self assert: (self submit: #tariff:for:is: with: { 'gizmo'. 3. 11 } token: 't3') result = 6 description: 'the home holds the key twice'.
	self assertReplicasAnswer: 6 to: #countOfTariffs with: #()
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> answersWithoutATermOf: aReplica serials: aCount [
	"What callers can observe of aReplica while it leads nothing, as { what. the answer }: its reports, stale reads, and for each OID up to aCount a stale read of three selectors and a supplier's answers to fetches of three limits."
	| answers read |
	answers := OrderedCollection new.
	#(#outboxItems #outboxStates #outboxBacklog #ledger #inclusion #retirementReport #coverageReport #rootReference) do: [ :each |
		answers add: { each. (self ask: aReplica to: each) printString } ].
	read := [ :oid :selector :arguments | | response |
		response := (aReplica
			request: #readStale:minimum:
			with: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: oid) operation: (TesseraRecords sendOperation: selector) arguments: arguments declared: #()))
			with: nil) observation value.
		{ response kind. response outcome. response revision. response references } printString ].
	#(#labels #sold #isPriceListImmutable #priceListEntries) do: [ :each | answers add: { each. read value: rootRef oid value: each value: #() } ].
	1 to: aCount do: [ :serial | | oid |
		oid := TesseraOids oidOfHome: configuration home serial: serial.
		answers add: { { #isKept. serial }. read value: rootRef oid value: #isKept: value: { TesseraQualifiedReference timeline: 1 oid: oid } }.
		#(#size #label #tesseraSnapshot) do: [ :each | answers add: { { each. serial }. read value: oid value: each value: #() } ].
		#(0 200 100000) do: [ :limit | | bundle |
			bundle := self ask: aReplica to: #answerFetch: with: { oid. limit. 0 } asReadOnlyCopy.
			answers add: { { #fetch. serial. limit }. { bundle kind. bundle items. bundle members. bundle omitted. bundle revision } printString } ] ].
	^ answers asArray
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> answersAsLeaderOf: aReplica tokens: someTokens [
	"What callers are answered by aReplica as the leader, to a lookup and to a retry of each of someTokens, { a token. its selector. its arguments }."
	| answers |
	answers := OrderedCollection new.
	#(#lookUp: #submit:) do: [ :operation |
		someTokens do: [ :each | | response |
			response := self ask: aReplica to: operation with: (self attempt: (each at: 2) with: (each at: 3) token: each first).
			answers add: { { operation. each first }. { response kind. response text. response outcome. response receipt. response references. response receipt ifNotNil: [ response revision ] } printString } ] ].
	^ answers asArray
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testEveryReplicaAnswersAlike [
	"The home, a replica rebuilt from its log, and one recovered from a checkpoint in the middle of it answer alike whatever a caller can ask: reports, stale reads, fetches, lookups, retries, conflicts. Among the entries are a rejection, an effect, a frozen graph, a closed session, and a reference to an OID under which an object is published after the checkpoint was cut."
	| before after bytes tokens last ghost replicas var answers |
	before := {
		{ 'a1'. #stock:count:. { 'widget'. 5 } }. { 'a2'. #reserve:of:. { 2. 'widget' } }. { 'a3'. #reserve:of:. { 9. 'widget' } }.
		{ 'a4'. #ship:of:. { 1. 'widget' } }. { 'a5'. #publishCatalogue:of:. { 3. 8 } }. { 'a6'. #publishPriceListPart:of:. { 3. 40 } }. { 'a7'. #item:. { 'widget' } } }.
	before do: [ :each | self submit: (each at: 2) with: (each at: 3) token: each first ].
	last := (self submit: #keepNew: with: { 'last' } token: 'b1') result.
	ghost := TesseraQualifiedReference timeline: 1 oid: (TesseraOids oidOfHome: configuration home serial: last + 2).
	self assert: (self submit: #keep:in: with: { ghost. #set } token: 'b2') isCommitted.
	bytes := self ask: home to: #checkpointBytes.
	after := { { 'c1'. #keepNew:. { 'ghost' } }. { 'c2'. #ship:of:. { 1. 'widget' } }. { 'c3'. #publishPriceListPart:of:. { 2. 10 } }. { 'c4'. #item:. { 'ghost' } } }.
	after do: [ :each | self assert: (self submit: (each at: 2) with: (each at: 3) token: each first) isCommitted description: each printString ].
	self assert: (self submit: #item: with: { 'ghost' } token: 'c4') result oid equals: ghost oid.
	self assert: (self ask: home to: #closeSession: with: (TesseraSessionClose session: session requester: caller statement: nil)) kind equals: #closed.
	tokens := before , after , { { 'a1'. #stock:count:. { 'widget'. 6 } }. { 'never'. #sold. #() } }.
	replicas := { home. TesseraHome spawnWith: configuration log: log. TesseraHome spawnWith: configuration log: log }.
	self ask: (replicas at: 2) to: #recover.
	self ask: (replicas at: 3) to: #recoverFrom: with: bytes.
	answers := replicas collect: [ :each | self answersWithoutATermOf: each serials: last + 8 ].
	answers := answers , (replicas collect: [ :each | self answersAsLeaderOf: each tokens: tokens ]).
	#(#(1 2) #(1 3) #(4 5) #(4 6)) do: [ :pair |
		(answers at: pair first) with: (answers at: pair last) do: [ :one :another | self assert: one = another description: pair printString , ': ' , one printString , ' and ' , another printString ] ].
	self assert: ((answers at: 1) detect: [ :each | each first = { #isKept. last + 2 } ]) last = ((answers at: 3) detect: [ :each | each first = { #isKept. last + 2 } ]) last
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAFrozenDictionaryMayBeRehashed [
	"A deeply immutable Dictionary, which a turn sends rehash, and from which one takes a key out and puts it back: it is what it was, so that this is no store into an immutable object (difference 10 of the profile). Nor is it in the entry, since none of its keys can have changed."
	self assert: (self submit: #keepFrozenTariffs with: #() token: 't0') isCommitted.
	#(#rehashTariffs #reenterATariff) do: [ :each | | response |
		response := self submit: each with: #() token: each asString.
		self assert: response isCommitted description: response printString.
		self assert: (TesseraHomeEntries versionsOf: (TesseraTce decode: (self ask: log to: #entriesFrom: with: 1) last payload)) isEmpty ].
	self assertReplicasAnswer: 1 to: #tariff:for: with: { 1. 0 }
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testADictionaryIsLoggedWhereAKeyWasPlacedAndNotForTheSameValue [
	"How many versions of objects the entries of three turns hold: one that stores under each key the price that it has already has none; rehash moves nothing here and has the Dictionary, which every replica fills again; one that raises the prices has it as well."
	self assert: (self submit: #keepTariffs with: #() token: 't0') isCommitted.
	self assert: (self query: #tariff:for: with: { 'gizmo'. 2 }) result equals: 10.
	self assert: ({ { #raiseTariffsBy:. #(0) }. { #rehashTariffs. #() }. { #raiseTariffsBy:. #(1) } } collect: [ :each |
		self assert: (self submit: each first with: each last token: each printString) isCommitted.
		(TesseraHomeEntries versionsOf: (TesseraTce decode: (self ask: log to: #entriesFrom: with: 1) last payload)) size ]) asArray equals: #(0 1 1) asArray
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAHashThatLooksUpInARegisterIsTheSameAtARecoveredReplica [
	"A class of the home defines a hash that looks something up in a Dictionary whose keys have a hash of their class's own. Each of the three entries installs one of the two Dictionaries, a checkpoint both at once, the one that asks first, since it was published first."
	| prices |
	self reopenWithClasses: #(#TesseraCrateFixture #TesseraShelfFixture #TesseraRankedFixture).
	self assert: (self submit: #openRanking with: #() token: 't1') isCommitted.
	self assert: (self submit: #rankCrates: with: { 20 } token: 't2') isCommitted.
	self assert: (self submit: #priceRanks: with: { 20 } token: 't3') isCommitted.
	prices := self replicas collect: [ :pair |
		{ pair first. ((1 to: 20) select: [ :i | (self ask: pair last query: #priceOfRank: with: { i }) result ~= (i * 10) ]) size } ].
	self assert: (prices allSatisfy: [ :each | each last = 0 ]) description: 'prices not found of 20: ' , prices printString
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAHashThatLooksUpWhatOneTurnPublished [
	"The same Dictionaries, all in one turn: is what the turn found found after it."
	| prices |
	self reopenWithClasses: #(#TesseraCrateFixture #TesseraShelfFixture #TesseraRankedFixture).
	self assert: (self submit: #rankAndPrice: with: { 20 } token: 't1') result equals: 20.
	prices := self replicas collect: [ :pair |
		{ pair first. ((1 to: 20) select: [ :i | (self ask: pair last query: #priceOfRank: with: { i }) result ~= (i * 10) ]) size } ].
	self assert: (prices allSatisfy: [ :each | each last = 0 ]) description: 'prices not found of 20: ' , prices printString
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testADictionaryThatWasLargeIsWalkedInTheSameWorkAtEveryReplica [
	"A Dictionary of 3,200 counts is emptied and begun again: with one count left, seven walks over it cost what one count costs, at every replica."
	0 to: 3 do: [ :i | | answer |
		answer := self submit: #tally:to: with: { i * 800 + 1. i * 800 + 800 } token: 'a' , i printString.
		self assert: answer isCommitted description: answer printString ].
	self assert: (self submit: #clearTallies with: #() token: 't3') result equals: 1.
	self assertReplicasAnswer: #(0 1 0 0 0 0 0) asArray to: #talliesByWeekday with: #()
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAKeyThatLooksUpInItsOwnDictionaryIsFound [
	"In one Dictionary stand crates with their ranks, and an alias, equal by the rank of one of the crates, which it looks up there. A turn stores one more crate, so that the entry has this Dictionary alone: the alias is found at every replica."
	1 to: 6 do: [ :i |
		self reopenWithClasses: #(#TesseraCrateFixture #TesseraShelfFixture #TesseraRankedFixture).
		self assert: (self submit: #openAliasOf: with: { 'rank ' , i printString } token: 'open') result equals: #alias.
		self assert: (self submit: #rankOneMore: with: { i } token: 'more') result equals: #alias.
		self assertReplicasAnswer: #alias to: #alias with: #() ]
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testACopyFindsAKeyWhoseLookUpSignalsAtFirst [
	"A key whose hash looks its rank up with at:, and signals where there is none. A deeply immutable copy places it before or after the Dictionary with the ranks: it is found, and the request is no rejection."
	1 to: 6 do: [ :i |
		self reopenWithClasses: #(#TesseraCrateFixture #TesseraShelfFixture #TesseraRankedFixture #TesseraStrictlyRankedFixture).
		self assert: (self submit: #openStrictly: with: { 'rank ' , i printString } token: 'open') isCommitted.
		self assert: (self submit: #strictPriceOfACopy with: #() token: 'copy') result equals: #price.
		self assertReplicasAnswer: #price to: #strictPrice with: #() ]
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testAKeyWhoseLookUpFindsSomethingElseIsPlacedByIt [
	"prices is keyed by an object whose hash looks its rank up in ranks. One turn takes the key of ranks out, changes it and puts it back, so that the look-up finds a rank where it found none, and does the same with the key of prices. The turn finds the price; so does every replica, whichever of the two is filled first."
	self reopenWithClasses: #(#TesseraCrateFixture #TesseraShelfFixture #TesseraRankedFixture).
	1 to: 4 do: [ :i |
		self assert: (self submit: #openRankOf: with: { i } token: 'a' , i printString) isCommitted.
		self assert: (self submit: #moveRank with: #() token: 'b' , i printString) result equals: #price ].
	self assertReplicasAnswer: #price to: #priceOfMovedRank with: #()
]

{ #category : #tests }
TesseraHomeTest >> testAHomeOnALogOfItsOwnGoesOnAfterALostTurn [
	"A home over the one replica's log takes the turn that its warden gives it (TesseraHomeWarden) and ends it: were that a failure of its own, the warden would give it another one, and so on for ever."
	self ask: home to: #goOnAfterALostTurn.
	home send: #noSuchMessage.
	self assert: (self submit: #keepTariffs with: #() token: 't0') isCommitted
]

{ #category : #'tests - rebuilt replicas' }
TesseraHomeTest >> testStirredKeysAreFoundAlikeAtEveryReplica [
	"Sixteen homes with two Dictionaries and two Sets, whose keys share what their hashes read. Two to seven turns change keys at random, as tessera/docs/modelling.md asks for it (TesseraKeyStirrer): then the home, one rebuilt from its log and one recovered from its checkpoint find what the last turn found. Of 300 such homes 191 did not before placedAnew."
	| var differ |
	differ := OrderedCollection new.
	1 to: 16 do: [ :seed | | var turn answers |
		self reopenWithClasses: #(#TesseraCrateFixture #TesseraShelfFixture).
		self assert: (self submit: #openStirred with: #() token: 'open') isCommitted.
		turn := nil.
		1 to: seed \\ 6 + 2 do: [ :i |
			turn := self submit: #stir:seed: with: { 5. seed * 100 + i } token: 'turn ' , i printString.
			self assert: turn isCommitted ].
		answers := self replicas collect: [ :pair | (self ask: pair last query: #stirredAnswers with: #()) result ].
		(answers allSatisfy: [ :each | each = turn result ]) ifFalse: [ differ add: seed ] ].
	self assert: differ isEmpty description: 'a replica finds something else than the turn after the seeds ' , differ asArray printString
]

{ #category : #tests }
TesseraHomeTest >> testManyFieldsTakeAHomeNoLongerThanTheyMust [
	"Some 300,000 fields published by one request, which is within every bound (§1.1.3, §1.3). What a home does for each field is not counted in the turn's work, so nothing but its own thrift limits it: until 2027-01-01 each field was asked for its class's superclasses at every pass, and this request took more steps than a test may take. A later request is not charged for them."
	| published later |
	published := self submit: #publish:arraysOf: with: #(800 376) token: 't1'.
	self assert: published isCommitted description: published printString.
	later := self submit: #publish:arraysOf: with: #(1 1) token: 't2'.
	self assert: later isCommitted
]
