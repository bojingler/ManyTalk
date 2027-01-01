"A home restored from a backup (TESSERA §6.4.3, 'The session fence'; §6.4.4; TM9's slice 9c): what it answers before its fence is installed, before its recovered baseline and after it. One home over the one-replica log. The backup is what the log holds when the old lineage is fenced: what that lineage admitted later is a key, or a session, that the home never sees. The authority is the real one, told to restore, which no profile lets one do yet."
Class {
	#name : #TesseraHomeUnderAFenceTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'log', 'home', 'configuration', 'rootRef', 'alice', 'bob', 'carol', 'dave', 'fence', 'lineage', 'before' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #running }
TesseraHomeUnderAFenceTest >> setUp [
	"Lineage 1: home 1 open, alice's t1 stocked five widgets and bob's t1 was rejected. The backup is taken. carol gets a session that the home never sees, lineage 2 takes the place of lineage 1, and dave gets a session in it. home is a replica of the backup's state that serves lineage 2, its fence not installed."
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-1' utf8Encoded ])) reference.
	self tell: #restores: with: { true }.
	self tell: #restoredBy:bodiesGivenUpBy: with: { #('operator'). #() }.
	self tell: #ensureGenesisHomes: with: { 2 }.
	lineage := 1.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	configuration := self configurationOf: 1 oids: (self tell: #rangesOf: with: { 1 }) first effects: (self tell: #rangesOf: with: { 1 }) last.
	home := TesseraHome spawnWith: configuration log: log.
	before := configuration.
	rootRef := self ask: #open.
	alice := self sessionOf: 'alice'.
	bob := self sessionOf: 'bob'.
	self assert: (self submit: #stock:count: with: { 'widget'. 5 } token: 't1' as: alice) isCommitted.
	self assert: (self submit: #reserve:of: with: { 9. 'widget' } token: 't1' as: bob) kind equals: #rejected.
	self restoreGroup: 1 into: 2.
	dave := self sessionOf: 'dave'
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> tell: aSelector with: someArguments [
	^ (authority request: aSelector withArguments: (self shared: someArguments)) observation value
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> ask: aSelector [
	^ (home request: aSelector) observation value
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> ask: aSelector with: someArguments [
	^ (home request: aSelector withArguments: (self shared: someArguments)) observation value
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> shared: aStructure [
	"aStructure read-only at every level, as it has to be to cross to an actor."
	^ aStructure isArray ifTrue: [ (aStructure collect: [ :each | self shared: each ]) asArray asReadOnlyCopy ] ifFalse: [ aStructure ]
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> configurationOf: aHome oids: aRange effects: anotherRange [
	^ (TesseraHomeConfiguration
		home: aHome
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture)
		serials: aRange
		effects: anotherRange
		manifest: (TesseraSha384 digestOf: 'tessera-homes-test' utf8Encoded)
		credential: (self tell: #credentialBytes with: #())
		floor: (self tell: #floorBytes with: #())) inLineage: lineage
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> sessionOf: aName [
	"{ the caller. the statement of issuance. the session's ID }, from the authority."
	| statement |
	statement := self tell: #issueSessionTo: with: { aName utf8Encoded }.
	^ { aName utf8Encoded. statement. (TesseraStatement fromSigned: statement) body first }
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> key: aToken as: aSession [
	^ TesseraTce encode: (TesseraRecords keyTimeline: 1 home: configuration home caller: aSession first session: aSession last token: aToken utf8Encoded)
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> attempt: aSelector with: someArguments token: aToken as: aSession [
	^ TesseraAttempt
		key: (self key: aToken as: aSession)
		binding: (TesseraTce encode: (TesseraRecords bindingReceiver: rootRef operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments preconditions: #() declared: (TesseraRecords declared: #())))
		statement: (aSession at: 2)
		attempt: 1
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> submit: aSelector with: someArguments token: aToken as: aSession [
	^ self ask: #submit: with: { self attempt: aSelector with: someArguments token: aToken as: aSession }
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> stock: aToken as: aSession [
	^ self submit: #stock:count: with: { 'widget'. 5 } token: aToken as: aSession
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> lookUp: aToken as: aSession [
	^ self ask: #lookUp: with: { self attempt: #stock:count: with: { 'widget'. 5 } token: aToken as: aSession }
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> count [
	"A strict read of the widgets."
	^ self ask: #query: with: { self query }
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> query [
	^ TesseraTce encode: (TesseraRecords queryReceiver: rootRef operation: (TesseraRecords sendOperation: #countOf:) arguments: { 'widget' } declared: #())
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> close: aSession [
	^ self ask: #closeSession: with: { TesseraSessionClose session: aSession last requester: aSession first statement: (aSession at: 2) }
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> entries [
	^ (log request: #committedIndex) observation value
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> restoreGroup: aGroup into: aLineage [
	"Back up the present lineage, whose group is aGroup, let carol have a session after that, and fence it for aLineage; home is then a replica of what the log holds, which serves aLineage."
	| suite credential backup digest machine |
	suite := TesseraOpenSuite open.
	machine := lineage = 1 ifTrue: [ 'node-1' utf8Encoded ] ifFalse: [ 'r' utf8Encoded , aGroup printString utf8Encoded ].
	credential := suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: lineage epoch: 1 machine: machine roles: { TesseraTrustRecords replicaOfGroup: aGroup } publicKey: machine)
		key: TesseraTrustSuite issuerKeyName.
	digest := TesseraSha384 digestOf: 'a copy' utf8Encoded.
	backup := TesseraBackupRecord suite: 0 profile: TesseraProfile channelProfile deployment: 'deployment-1' utf8Encoded lineage: lineage group: aGroup base: { 0. 0 } position: { self entries. 1 } homes: { { 1. 1. self entries. 1. digest }. { 2. 1. self entries. 1. digest } } entriesDigest: digest.
	self tell: #registerBackup:statement:credential: with: {
		backup bytes.
		suite signRecord: (TesseraTrustRecords statementSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: lineage type: 11 signer: (TesseraCredential fromSigned: credential) identity subject: { nil. nil. aGroup } fence: { 7. lineage } body: backup digest) key: 'its'.
		credential }.
	carol := self sessionOf: 'carol'.
	self tell: #reserveLineageFor:groups:caller:key: with: { lineage. { { aGroup + 1. { 'r' utf8Encoded , (aGroup + 1) printString utf8Encoded }. backup digest } }. 'operator' utf8Encoded. { 1. aLineage } }.
	fence := self tell: #fenceLineage:caller:key: with: { lineage. 'operator' utf8Encoded. { 2. aLineage } }.
	lineage := aLineage.
	self tell: #ensureGenesisHomes: with: { 2 }.
	configuration := self configurationOf: 1 oids: (self tell: #rangesOf: with: { 1 }) first effects: (self tell: #rangesOf: with: { 1 }) last.
	home := TesseraHome spawnWith: configuration log: log.
	self ask: #recover
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> sayWhatIsLost [
	"No old voter of any lineage is kept, without which no new machine begins."
	((self tell: #standingOfLineages with: #()) at: 10) do: [ :each |
		(each at: 2) do: [ :row | self tell: #keep:of:in:as:digest:caller:key: with: { row at: 2. row first. each first. 0. nil. 'operator' utf8Encoded. { 5. each first. row at: 2 } } ] ]
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> inService [
	"The authority's statement that the present lineage is in service: its one machine confirms its storage first."
	| machine storage |
	machine := 'r' utf8Encoded , lineage printString utf8Encoded.
	storage := ByteArray withAll: ((1 to: 16) collect: [ :i | lineage ]) asArray.
	self sayWhatIsLost.
	self tell: #confirmBackupTo:in:storage: with: { machine. lineage. storage }.
	self tell: #showStorage:of:in: with: { storage. machine. lineage }.
	^ self tell: #declareBaselineOf:accepting:caller:key: with: { lineage. #(). 'operator' utf8Encoded. { 3. lineage } }
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> serve [
	"The fence installed and the baseline declared."
	self ask: #installFence: with: { fence }.
	self ask: #declareBaseline: with: { self inService }
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> evidence [
	^ TesseraSha384 digestOf: 'the old lineage''s log through its fence' utf8Encoded
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> refusalOf: aBlock [
	^ [ aBlock value. nil ] on: TesseraTrustRefused do: [ :e | e return: e messageText ]
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testNothingIsAnsweredBeforeTheFenceIsInstalled [
	"§7.6 L2688: with the installation left out, nothing that the restored state holds comes out, diagnostic reads included, and nothing is committed."
	| before |
	before := self entries.
	{ alice. bob. carol. dave } do: [ :each |
		self assert: (self stock: 't1' as: each) kind equals: #outcomeUnknown.
		self assert: (self stock: 'new' as: each) kind equals: #outcomeUnknown.
		self assert: (self lookUp: 't1' as: each) kind equals: #outcomeUnknown.
		self assert: (self close: each) kind equals: #outcomeUnknown ].
	self assert: { self count kind. self count text } equals: { #unavailable. #Unreconciled }.
	self assert: (self ask: #readStale:minimum: with: { self query. nil }) text equals: #Unreconciled.
	self assert: (self ask: #answerFetch: with: { { rootRef oid. 1000. 0 } }) kind equals: #declined.
	self assert: self entries equals: before
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testBeforeTheBaselineOnlyDiagnosticReadsGoOn [
	"The table of T94. A key under a session above the fence cannot have been admitted before, so it may come back later; one under an older session may have, and even the answer that the restored state holds is kept back."
	| before stale |
	self ask: #installFence: with: { fence }.
	before := self entries.
	{ alice. bob. carol } do: [ :each |
		self assert: (self stock: 't1' as: each) kind equals: #outcomeUnknown.
		self assert: (self stock: 'new' as: each) kind equals: #outcomeUnknown.
		self assert: (self close: each) kind equals: #outcomeUnknown ].
	{ self stock: 't1' as: dave. self close: dave } do: [ :each | self assert: { each kind. each text } equals: { #notAdmitted. #Unreconciled } ].
	{ alice. carol. dave } do: [ :each | self assert: (self lookUp: 't1' as: each) kind equals: #outcomeUnknown ].
	self assert: self count text equals: #Unreconciled.
	stale := self ask: #readStale:minimum: with: { self query. nil }.
	self assert: { stale kind. stale result. stale lineageRead } equals: { #stale. 5. 2 }.
	self assert: (self ask: #readStale:minimum: with: { self query. { 1. 1. 1 } }) kind = #noCachedValue description: 'a revision of the old lineage means nothing here'.
	self assert: (self ask: #answerFetch: with: { { rootRef oid. 1000. 0 } }) kind equals: #declined.
	self assert: self entries equals: before
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAfterTheBaselineAnOldKeyIsKnownOrUnknownAndNeverRuns [
	"§6.4.4; §7.6 L2679 to L2682: what the image shows keeps its force; an unfamiliar key under a session of the old lineage, seen here or not, is OutcomeUnknown and commits nothing; new work goes on under a new session."
	| before |
	self serve.
	before := self entries.
	{ alice. bob. carol } do: [ :each |
		self assert: (self stock: 'new' as: each) kind equals: #outcomeUnknown.
		self assert: (self lookUp: 'new' as: each) kind equals: #outcomeUnknown ].
	self assert: self entries equals: before.
	self assert: (self stock: 't1' as: alice) isCommitted.
	self assert: (self lookUp: 't1' as: bob) kind equals: #requestIdConflict.
	self assert: self count result equals: 5.
	self assert: (self submit: #reserve:of: with: { 2. 'widget' } token: 't1' as: dave) isCommitted.
	self assert: self count result equals: 3.
	self assert: (self lookUp: 'never' as: dave) kind equals: #unrecorded.
	self assert: (self close: alice) kind equals: #closed.
	self assert: (self close: dave) kind equals: #closed.
	self assert: (self lookUp: 'never' as: dave) kind equals: #closedSession.
	self assert: (self lookUp: 'never' as: alice) kind equals: #outcomeUnknown
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAProofForOneKeySettlesThatKeyAlone [
	"§6.4.4; §7.6 L2694."
	self serve.
	self ask: #proveNotAdmitted:issuedIn:evidence: with: { self key: 'lost' as: carol. 1. self evidence }.
	self assert: (self lookUp: 'lost' as: carol) kind equals: #closedSession.
	self assert: (self stock: 'lost' as: carol) kind equals: #closedSession.
	self assert: (self lookUp: 'other' as: carol) kind equals: #outcomeUnknown.
	self assert: ((self refusalOf: [ self ask: #proveNotAdmitted:issuedIn:evidence: with: { self key: 't1' as: alice. 1. self evidence } ]) beginsWith: 'that key was admitted').
	self assert: ((self refusalOf: [ self ask: #proveNotAdmitted:issuedIn:evidence: with: { self key: 'x' as: carol. 2. self evidence } ]) endsWith: 'its log proves nothing about it').
	self assert: ((self refusalOf: [ self ask: #proveNotAdmitted:issuedIn:evidence: with: { self key: 'x' as: dave. 2. self evidence } ]) endsWith: 'its log proves nothing about it')
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testASettledSessionAnswersAsAClosedOne [
	"Reconciliation may go on before the baseline and after it: with the proof for its sessions the table is complete, and every other key of theirs was never admitted."
	self ask: #installFence: with: { fence }.
	self ask: #settle:issuedIn:evidence: with: { { { alice last. alice last } }. 1. self evidence }.
	self assert: (self lookUp: 'new' as: alice) kind = #outcomeUnknown description: 'before the baseline every lookup is'.
	self ask: #declareBaseline: with: { self inService }.
	self assert: (self lookUp: 'new' as: alice) kind equals: #closedSession.
	self assert: (self stock: 'new' as: alice) kind equals: #closedSession.
	self assert: (self stock: 't1' as: alice) isCommitted.
	self assert: (self lookUp: 'new' as: bob) kind equals: #outcomeUnknown.
	self assert: ((self refusalOf: [ self ask: #settle:issuedIn:evidence: with: { { { bob last. dave last } }. 1. self evidence } ]) endsWith: 'its log proves nothing about it')
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testTheFenceIsInstalledFromTheAuthoritysStatementAlone [
	| old other var before |
	before := self entries.
	old := self tell: #issueSessionTo: with: { 'eve' utf8Encoded }.
	self assert: ((self refusalOf: [ self ask: #installFence: with: { old } ]) beginsWith: 'no statement of the fences').
	other := TesseraOpenSuite open signRecord: (TesseraTrustRecords statementSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: 2 type: 4 signer: (TesseraSha384 digestOf: 'another' utf8Encoded) subject: { nil. nil. nil } fence: { 2. 1 } body: { { { 1. 1. 1 } }. 0 }) key: 'another'.
	self assert: ((self refusalOf: [ self ask: #installFence: with: { other } ]) beginsWith: 'no statement of the fences').
	self assert: ((self refusalOf: [ self ask: #declareBaseline: with: { fence } ]) beginsWith: 'the fences are not installed').
	self assert: self entries equals: before.
	self ask: #installFence: with: { fence }.
	before := self entries.
	self ask: #installFence: with: { fence }.
	self assert: self entries equals: before.
	self assert: ((self refusalOf: [ self ask: #declareBaseline: with: { fence } ]) beginsWith: 'the statement does not say that this lineage is in service')
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testTheRestoredHomeAllocatesInItsNewIncarnation [
	"§1.1.1: every OID of the old incarnation under which nothing was published is spent; what is published now lies in the new one's range."
	| range new |
	self serve.
	range := (self tell: #rangesOf: with: { 1 }) first.
	self assert: (self submit: #keepNew: with: { 'gadget' } token: 'i1' as: dave) isCommitted.
	new := (self submit: #item: with: { 'gadget' } token: 'i2' as: dave) result.
	self assert: ((TesseraOids serialOf: new oid) between: range first and: range last).
	self assert: (self ask: #isSpent: with: { range first - 1 }).
	self assert: (self ask: #isSpent: with: { 1000 }).
	self assert: (self ask: #isSpent: with: { range last }) not
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testEveryReplicaHoldsWhatWasInstalled [
	"A replica that applies the log, and one that begins with a checkpoint cut after the restoration, hold the same state and answer alike; a checkpoint of the first lineage has no element more than before."
	| bytes digest var replica |
	self serve.
	self ask: #proveNotAdmitted:issuedIn:evidence: with: { self key: 'lost' as: carol. 1. self evidence }.
	self ask: #settle:issuedIn:evidence: with: { { { bob last. bob last } }. 1. self evidence }.
	bytes := self ask: #checkpointBytes.
	digest := self ask: #stateDigest.
	self assert: (TesseraTce decode: bytes) size equals: 29.
	#(#recover #recoverFrom:) do: [ :each |
		replica := TesseraHome spawnWith: configuration log: log.
		(each = #recover ifTrue: [ replica request: each ] ifFalse: [ replica request: each with: bytes ]) observation value.
		self assert: (replica request: #stateDigest) observation value equals: digest ].
	home := replica.
	self assert: (self lookUp: 'lost' as: carol) kind equals: #closedSession.
	self assert: (self lookUp: 'other' as: carol) kind equals: #outcomeUnknown.
	self assert: (self lookUp: 'other' as: bob) kind equals: #closedSession
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testRestoringOnceMore [
	"§6.4.4, 'Restoring more than once'; §7.6 L2695 to L2700. Lineage 2 settled alice's session and nothing of carol's. Lineage 3 is restored from it: what lineage 2 settled of lineage 1 stays, carol's keys stay unknown however complete lineage 2's log is, and dave's, issued in lineage 2, are now incomplete too."
	| first |
	self serve.
	first := carol.
	self ask: #settle:issuedIn:evidence: with: { { { alice last. alice last } }. 1. self evidence }.
	self ask: #proveNotAdmitted:issuedIn:evidence: with: { self key: 'lost' as: first. 1. self evidence }.
	self assert: (self submit: #reserve:of: with: { 2. 'widget' } token: 't1' as: dave) isCommitted.
	self restoreGroup: 2 into: 3.
	self assert: (self lookUp: 'new' as: alice) kind equals: #outcomeUnknown.
	self assert: (self stock: 'new' as: dave) kind = #outcomeUnknown description: 'above the fence that the image knows, and lineage 2 may have admitted it all the same'.
	self serve.
	self assert: (self ask: #lineage) equals: 3.
	self assert: self count result equals: 3.
	self assert: (self lookUp: 'new' as: alice) kind equals: #closedSession.
	self assert: (self lookUp: 'lost' as: first) kind equals: #closedSession.
	self assert: (self lookUp: 'other' as: first) kind equals: #outcomeUnknown.
	self assert: (self lookUp: 'new' as: dave) kind equals: #outcomeUnknown.
	self assert: (self submit: #reserve:of: with: { 2. 'widget' } token: 't1' as: dave) isCommitted.
	self assert: ((self refusalOf: [ self ask: #settle:issuedIn:evidence: with: { { { first last. first last } }. 2. self evidence } ]) endsWith: 'its log proves nothing about it').
	self ask: #settle:issuedIn:evidence: with: { { { dave last. dave last } }. 2. self evidence }.
	self assert: (self lookUp: 'new' as: dave) kind equals: #closedSession
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAHomeThatBeginsInTheNewLineage [
	"§7.6 L2705: it did not exist before, so that its table is complete for every session of an earlier lineage: a key under one was never admitted there."
	self beginHome: 3.
	self should: [ self ask: #open ] raise: TesseraEncodingError.
	self assert: (self ask: #openIfLeading) isNil.
	self ask: #installFence: with: { fence }.
	rootRef := self ask: #open.
	self ask: #declareBaseline: with: { self inService }.
	self assert: (self stock: 't1' as: alice) kind equals: #closedSession.
	self assert: (self lookUp: 't1' as: carol) kind equals: #closedSession.
	self assert: (self stock: 't1' as: dave) isCommitted
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> replicaUnder: aConfiguration after: someEntries [
	"A replica of aConfiguration's home in this process, to which someEntries were applied, term 1: its state alone is looked at, and what it answers is kept in its answered."
	| replica |
	replica := TesseraHome newActorBehaviour: { aConfiguration. TesseraPlacingLog new }.
	someEntries doWithIndex: [ :each :i | replica apply: (TesseraTce encode: each) at: { i. 1 } ].
	replica instVarNamed: 'answered' put: Dictionary new.
	^ replica
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> fencedThrough: aSession [
	"SFN of home 1 in lineage 2."
	^ TesseraHomeEntries fenceHome: 1 lineage: 2 fences: { { 1. 1. aSession } } serials: { 5000. 6000 } effects: { 1. 0 } evidence: self evidence isNew: false
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAShedLookupUnderAnIncompleteSessionIsUnknown [
	"§6.4.4; §7.6 L2691: a queue of one position, taken. What is shed under a session above the fence was not admitted; under an older one nobody can say so, whether or not its key is familiar. So it is for a full group."
	| replica deliver reasons |
	replica := self
		replicaUnder: (configuration withQueueOf: 1 groupsOf: 1)
		after: { self fencedThrough: 1010. TesseraHomeEntries baselineHome: 1 lineage: 2 evidence: self evidence }.
	deliver := [ :operation :session :token :delivery |
		replica receive: { self attempt: #stock:count: with: { 'widget'. 5 } token: token as: { 'alice' utf8Encoded. nil. session }. operation. delivery } ].
	deliver value: #submit: value: 1001 value: 'a' value: 1.
	deliver value: #submit: value: 1001 value: 'b' value: 2.
	deliver value: #lookUp: value: 1002 value: 'c' value: 3.
	deliver value: #submit: value: 1001 value: 'a' value: 4.
	deliver value: #submit: value: 1011 value: 'd' value: 5.
	deliver value: #lookUp: value: 1011 value: 'd' value: 6.
	reasons := (replica instVarNamed: 'answered') associations collect: [ :each | { each key. each value kind. each value text } ].
	self assert: ((reasons asArray sorted: [ :a :b | a first <= b first ]) asArray) equals: {
		{ 2. #outcomeUnknown. nil }.
		{ 3. #outcomeUnknown. nil }.
		{ 4. #outcomeUnknown. nil }.
		{ 5. #notAdmitted. #QueueFull }.
		{ 6. #notAdmitted. #QueueFull } }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testWhatIsShedOnceItsSessionIsSettled [
	"§7.6 L2692 and L2694: with the queue taken, an attempt under a session whose table is complete was not admitted, and one under a session of which a single key was proved is unknown, for that key too. A later lookup answers what is recorded."
	| replica deliver reasons |
	replica := self
		replicaUnder: (configuration withQueueOf: 1 groupsOf: 1)
		after: {
			self fencedThrough: 1010.
			TesseraHomeEntries baselineHome: 1 lineage: 2 evidence: self evidence.
			TesseraHomeEntries reconciledHome: 1 lineage: 2 kind: 2 issuer: 1 content: { { 1001. 1001 } } evidence: self evidence.
			TesseraHomeEntries reconciledHome: 1 lineage: 2 kind: 1 issuer: 1 content: (TesseraTce decode: (self key: 'k' as: { 'alice' utf8Encoded. nil. 1002 })) evidence: self evidence }.
	deliver := [ :operation :session :token :delivery |
		replica receive: { self attempt: #stock:count: with: { 'widget'. 5 } token: token as: { 'alice' utf8Encoded. nil. session }. operation. delivery } ].
	deliver value: #submit: value: 1003 value: 'a' value: 1.
	deliver value: #submit: value: 1001 value: 't1' value: 2.
	deliver value: #lookUp: value: 1001 value: 't1' value: 3.
	deliver value: #submit: value: 1002 value: 'k' value: 4.
	reasons := (replica instVarNamed: 'answered') associations collect: [ :each | { each key. each value kind. each value text } ].
	self assert: ((reasons asArray sorted: [ :a :b | a first <= b first ]) asArray) equals: { { 2. #notAdmitted. #QueueFull }. { 3. #notAdmitted. #QueueFull }. { 4. #outcomeUnknown. nil } }.
	self serve.
	self ask: #settle:issuedIn:evidence: with: { { { alice last. alice last } }. 1. self evidence }.
	self assert: (self lookUp: 't1' as: alice) isCommitted
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testTheOpenSessionsAreTold [
	"What a home does not know everything about: not a session that was compacted before the backup, nor one that was settled since."
	| var replica |
	replica := self replicaUnder: configuration after: {
		TesseraHomeEntries rangeCloseHome: 1 low: 1001 high: 1010 evidence: self evidence.
		TesseraHomeEntries retiredRangeHome: 1 low: 1001 high: 1004 admitted: #() }.
	self assert: replica openRuns isEmpty.
	replica := self replicaUnder: configuration after: {
		TesseraHomeEntries rangeCloseHome: 1 low: 1001 high: 1010 evidence: self evidence.
		TesseraHomeEntries retiredRangeHome: 1 low: 1001 high: 1004 admitted: #().
		self fencedThrough: 1010.
		TesseraHomeEntries reconciledHome: 1 lineage: 2 kind: 2 issuer: 1 content: { { 1. 1000 }. { 1007. 1007 } } evidence: self evidence }.
	self assert: (replica openRuns collect: [ :each | each asArray ]) asArray equals: { { 1005. 1006 }. { 1008. 1010 } }.
	self assert: ((TesseraHome first: 2 of: { { 1. 3 }. { 5. 5 }. { 7. 7 }. { 9. 20 } }) collect: [ :each | each asArray ]) asArray equals: { { 1. 3 }. { 5. 20 } }.
	self assert: (TesseraHome first: 2 of: { { 1. 3 }. { 5. 5 } }) equals: { { 1. 3 }. { 5. 5 } }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAKeyWithoutEvidenceIsNeverObserved [
	"§7.6 L2702: an old key of which nothing is known is unknown at every attempt, and the log gains no observation for it. Work under a new session commits meanwhile. With a proof for the key the next lookup is observed; the key beside it stays as it was."
	| before |
	self serve.
	self assert: (self stock: 'first' as: dave) isCommitted.
	before := self entries.
	1 to: 3 do: [ :i |
		self assert: (self lookUp: 'lost' as: carol) kind equals: #outcomeUnknown.
		self assert: (self stock: 'lost' as: carol) kind equals: #outcomeUnknown ].
	self assert: self entries equals: before.
	self assert: (self stock: 'second' as: dave) isCommitted.
	self assert: self entries equals: before + 1.
	self ask: #proveNotAdmitted:issuedIn:evidence: with: { self key: 'lost' as: carol. 1. self evidence }.
	self assert: self entries equals: before + 2.
	self assert: (self lookUp: 'lost' as: carol) kind equals: #closedSession.
	self assert: self entries = (before + 3) description: 'the observation'.
	self assert: (self lookUp: 'beside' as: carol) kind equals: #outcomeUnknown.
	self assert: self entries equals: before + 3
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAnIncompleteSessionPinsTheHorizon [
	"§1.5, condition 5; §7.6 L2706: ten sessions fenced and certified closed, their closure included in a checkpoint and T_retire long past. None is compacted, alone or in a run, until its table is complete, and then those alone that were settled."
	| replica entries |
	entries := {
		self fencedThrough: 1010.
		TesseraHomeEntries baselineHome: 1 lineage: 2 evidence: self evidence.
		TesseraHomeEntries rangeCloseHome: 1 low: 1001 high: 1010 evidence: self evidence.
		TesseraHomeEntries checkpointHome: 1.
		TesseraHomeEntries inclusionHome: 1 cut: 0 sum: #[1] holders: #(1 2) committed: 4 reading: 0.
		TesseraHomeEntries tickHome: 1 committed: 5 reading: 900000000 }.
	replica := self replicaUnder: (configuration withRetirementAfter: 60000000 inclusionLag: 60000000) after: entries.
	self assert: replica retirableRuns isEmpty.
	replica apply: (TesseraTce encode: (TesseraHomeEntries reconciledHome: 1 lineage: 2 kind: 2 issuer: 1 content: { { 1001. 1004 }. { 1007. 1007 } } evidence: self evidence)) at: { 7. 1 }.
	self assert: replica retirableRuns equals: { { 1001. 1004 }. { 1007. 1007 } }.
	replica apply: (TesseraTce encode: (TesseraHomeEntries retiredRangeHome: 1 low: 1001 high: 1004 admitted: #())) at: { 8. 1 }.
	self assert: replica retirableRuns equals: { { 1007. 1007 } }.
	self assert: (replica isIncompleteSession: 1005)
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> statementOf: someFences inService: aNumber [
	"A statement of the fences as the authority would sign it in the present lineage, which TS-0 lets anybody write."
	| signer |
	signer := (TesseraCredential fromSigned: (self tell: #credentialBytes with: #())) identity.
	^ TesseraOpenSuite open
		signRecord: (TesseraTrustRecords statementSuite: 0 deployment: 'deployment-1' utf8Encoded lineage: lineage type: 4 signer: signer subject: { nil. nil. nil } fence: { 2. someFences last last } body: { someFences. aNumber })
		key: 'authority-1'
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testTheFencesFollowFromTheImage [
	"A home takes the fences that hold the lineage of its image and extend those it knows; a baseline is declared after exactly the fences installed; and a home configured for another lineage than its authority's credential takes none."
	| refused |
	refused := [ :fences | self refusalOf: [ self ask: #installFence: with: { self statementOf: fences inService: 0 } ] ].
	self assert: ((refused value: { { 7. 1. 1003 } }) beginsWith: 'the fences do not follow').
	self ask: #installFence: with: { fence }.
	self assert: ((self refusalOf: [ self ask: #declareBaseline: with: { self statementOf: { { 1. 1. 1004 } } inService: 1 } ]) beginsWith: 'the statement does not say').
	self ask: #declareBaseline: with: { self inService }.
	self restoreGroup: 2 into: 3.
	self assert: ((refused value: { { 2. 2. 1004 } }) beginsWith: 'the fences do not follow').
	self assert: ((refused value: { { 1. 1. 1002 }. { 2. 2. 1004 } }) beginsWith: 'the fences do not follow').
	configuration := configuration inLineage: 4.
	home := TesseraHome spawnWith: configuration log: log.
	self ask: #recover.
	self assert: ((refused value: { { 1. 1. 1003 }. { 2. 2. 1004 } }) beginsWith: 'no statement of the fences')
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testWhatTheOldIncarnationReservedIsAbandoned [
	"A further range that the old lineage's leader was given is none of the restored home's: the next one it asks for is the second of its new incarnation."
	| further var replica |
	further := TesseraHomeEntries rangeHome: 1 kind: #oids incarnation: 1 number: 2 range: { 2000. 2999 }.
	replica := self replicaUnder: configuration after: { further }.
	self assert: (replica rangesOf: #oids) size equals: 2.
	replica := self replicaUnder: configuration after: { further. self fencedThrough: 1010 }.
	self assert: (replica rangesOf: #oids) equals: { { configuration lowSerial. configuration highSerial } }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testARestoredHomeDispatchesNothing [
	"The identifier that orders a home's dispatches is not defined across a restoration (§6.4.1), so that nothing leaves a restored outbox; the port asked for it here would not understand."
	| replica |
	replica := self replicaUnder: (configuration withDispatchMode: #nonProduction) after: { self fencedThrough: 1010. TesseraHomeEntries baselineHome: 1 lineage: 2 evidence: self evidence }.
	replica instVarNamed: 'leaderTerm' put: 1.
	replica instVarNamed: 'outbox' put: (Dictionary new at: #[1] put: { #pending. 0. #[2] }; yourself).
	self shouldnt: [ replica dispatchDue ] raise: Error.
	replica instVarNamed: 'recovery' put: nil.
	self should: [ replica dispatchDue ] raise: Error
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAFenceOrABaselineCommittedAgainChangesNothing [
	"A leader that does not know yet that its predecessor's fence, or its baseline, is committed proposes its own: the second entry stands in the log behind requests that the home admitted meanwhile. It takes nothing back, and the revision stays."
	| again before |
	self serve.
	self assert: (self stock: 't1' as: dave) isCommitted.
	before := self ask: #revision.
	again := (((log request: #entriesFrom: with: 1) observation value) select: [ :each | #(106 108) includes: (TesseraTce decode: each payload) first ]) asArray.
	self assert: again size equals: 2.
	again do: [ :each | (log request: #propose:home:payload: withArguments: { #sessionControl. 1. each payload } asReadOnlyCopy) observation value ].
	home := TesseraHome spawnWith: configuration log: log.
	self ask: #recover.
	self assert: (self ask: #revision) equals: before.
	self assert: (self stock: 't2' as: dave) isCommitted.
	self assert: self count result equals: 15.
	self assert: (self stock: 'new' as: alice) kind equals: #outcomeUnknown
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testALeaderWhoseFenceWasItsPredecessorsTakesABlockOfItsOwn [
	"§1.1.1. The leader answered while it was behind its fence. Then the fence that a leader before it had proposed is committed with an entry of another home, and applied. The leader still has to commit a block of its own term before it runs anything."
	| written kinds |
	self assert: (self ask: #ensureReady) isNil.
	self assert: self count text equals: #Unreconciled.
	written := TesseraTce encode: (TesseraHomeEntries
		fenceHome: 1
		lineage: 2
		fences: (TesseraStatement fromSigned: fence) body first
		serials: { configuration lowSerial. configuration highSerial }
		effects: { configuration lowEffect. configuration highEffect }
		evidence: (TesseraSha384 digestOf: fence)
		isNew: false).
	(log request: #propose:home:payload: withArguments: { #sessionControl. 1. written } asReadOnlyCopy) observation value.
	self ask: #applyThrough: with: { self entries }.
	self ask: #declareBaseline: with: { self inService }.
	self assert: (self stock: 't1' as: dave) isCommitted.
	kinds := (((log request: #entriesFrom: with: 1) observation value) collect: [ :each | (TesseraTce decode: each payload) first ]) asArray.
	self assert: (kinds copyFrom: (kinds indexOf: 106) to: kinds size) asArray equals: { 106. 68. 108. 64 }
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> beginHome: aHome [
	"home is the first replica of aHome, which the authority knows in the present lineage, over a log of its own."
	| ranges |
	self tell: #ensureGenesisHomes: with: { aHome }.
	ranges := self tell: #rangesOf: with: { aHome }.
	configuration := self configurationOf: aHome oids: ranges first effects: ranges last.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> startAgain [
	"home is a replica of a group whose every machine started again: its log holds what it held, and its voter knows none of it to be committed until an entry of its own is."
	home := TesseraHome spawnWith: configuration log: (TesseraUndecidedAddress log: log decided: 0).
	self ask: #led
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> passADay: aBoolean [
	"What a leader does by itself once closures were committed: the authority's certification of the closed runs is committed, and where aBoolean says so a checkpoint is cut and included, more than a day is credited, and the compaction is due."
	| token cut |
	self ask: #ensureReady.
	self ask: #askForCertificationAtElection.
	token := (self ask: #certificationReport) last.
	self ask: #certified: with: { { token. (self tell: #closedRunsFrom:limit: with: { 1001. 10 }) first. false } }.
	aBoolean ifFalse: [ ^ self ].
	cut := self entries.
	self ask: #checkpoint.
	self ask: #commit:type: with: { TesseraTce encode: (TesseraHomeEntries inclusionHome: 1 cut: cut sum: #[1] holders: #(1 2) committed: cut + 1 reading: 0). #tick }.
	self ask: #commit:type: with: { TesseraTce encode: (TesseraHomeEntries tickHome: 1 committed: cut + 2 reading: cut * 200000000000). #tick }.
	self ask: #compactDue
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testALeaderBehindItsFenceCommitsNothingElse [
	"Only the fence says which sessions are incomplete. A session that was closed, certified and compacted before it would be taken for complete, and a key that the old lineage ran under it be answered as one that never ran. (Found by an independent reader.)"
	| before |
	before := self entries.
	self passADay: false.
	self ask: #checkpoint.
	self assert: self entries equals: before
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testNoIncompleteSessionIsCompactedOnceTheFenceIsInstalled [
	"§6.4.4: 'A session whose table is incomplete MUST NOT be compacted'."
	self ask: #installFence: with: { fence }.
	self passADay: true.
	self ask: #declareBaseline: with: { self inService }.
	{ alice. carol } do: [ :each | self assert: (self lookUp: 'lost' as: each) kind equals: #outcomeUnknown ]
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAHomeWhoseStateIsLostIsNoNewOne [
	"Home 2 existed in lineage 1 and stands in no backup. The deployment was told so and went on. The home begins empty, and what was admitted at it nobody knows: OutcomeUnknown, where a home that never existed says ClosedSession. The authority gave it its first reservations before, so that these are not its first."
	self beginHome: 2.
	self passADay: false.
	self ask: #installFence: with: { fence }.
	rootRef := self ask: #open.
	self ask: #declareBaseline: with: { self inService }.
	{ alice. carol } do: [ :each | self assert: (self lookUp: 't1' as: each) kind equals: #outcomeUnknown ].
	self assert: (self stock: 't1' as: dave) isCommitted
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testARequestForAnObservationIsSentAgain [
	"Before the fence and before the baseline: the observer is sent back to the group's leader, and asks again."
	| request |
	request := TesseraObservationRequest requester: 7 timeline: 1 oids: { rootRef oid }.
	self assert: (self ask: #alone:operation: with: { request. #observePublication: }) kind equals: #redirect.
	self ask: #installFence: with: { fence }.
	self assert: (self ask: #alone:operation: with: { request. #observePublication: }) kind equals: #redirect
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testNothingComesOutAsTheHomeIsOpened [
	"openIfLeading is what a node asks until it has an answer, and hands to callers as the home's root."
	self assert: (self ask: #openIfLeading) isNil.
	self ask: #installFence: with: { fence }.
	self assert: (self ask: #openIfLeading) oid equals: rootRef oid
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAGroupThatStartsAgainServesAsBefore [
	"Fence, baseline and dave's request are committed, and every machine starts again: the leader does not know that its own fence is committed. An entry of its term settles that, and nobody has to install anything."
	| before baseline |
	self serve.
	baseline := (self ask: #recovery) baseline.
	self assert: (self stock: 't1' as: dave) isCommitted.
	before := self entries.
	self startAgain.
	self assert: (self stock: 't1' as: dave) isCommitted.
	self assert: (self stock: 'new' as: alice) kind equals: #outcomeUnknown.
	self assert: { (self ask: #recovery) baseline. self entries - before } equals: { baseline. 3 }.
	self startAgain.
	self ask: #installFence: with: { fence }.
	self assert: (self stock: 't1' as: dave) isCommitted.
	self assert: (self lookUp: 'lost' as: carol) kind equals: #outcomeUnknown.
	self assert: (self ask: #recovery) baseline equals: baseline
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testOnlyALeaderThatIsReadyAnswersBeforeTheBaseline [
	"NotAdmitted is proof. A replica that has not applied the baseline yet may not have applied dave's request either, which its leader answered; it sends the caller on."
	self ask: #installFence: with: { fence }.
	home := TesseraHome spawnWith: configuration log: (TesseraUndecidedAddress log: log following: self entries).
	self ask: #recover.
	self assert: { (self stock: 't1' as: dave) kind. (self close: dave) kind } equals: { #redirect. #redirect }.
	self assert: (self stock: 't1' as: carol) kind equals: #redirect.
	home := TesseraHome spawnWith: configuration log: log.
	self ask: #recover.
	self assert: { (self stock: 't1' as: dave) kind. (self stock: 't1' as: carol) kind } equals: { #notAdmitted. #outcomeUnknown }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testTheStateDigestCoversWhatTheRestorationLeft [
	"Two replicas that hold other proofs answer callers otherwise."
	| replicas |
	replicas := { { 1001. 1004 }. { 1007. 1007 } } collect: [ :run | self replicaUnder: configuration after: {
		self fencedThrough: 1010.
		TesseraHomeEntries reconciledHome: 1 lineage: 2 kind: 2 issuer: 1 content: { run } evidence: self evidence } ].
	self deny: ((replicas at: 1) isIncompleteSession: 1001) = ((replicas at: 2) isIncompleteSession: 1001).
	self deny: (replicas at: 1) stateDigest = (replicas at: 2) stateDigest
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> replicaOn: aPort [
	"A replica in this process, whose port the test holds."
	| replica |
	replica := TesseraHome newActorBehaviour: { configuration. log }.
	replica instVarNamed: 'log' put: aPort.
	^ replica
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testTheStatementIsFollowedAgainWhereAnEntryWasRefused [
	"The log has no room for the fence, or for the baseline, or the leadership is lost while the entry waits. The machine does not send a statement again that says the lineage is in service: the home keeps it, and tries again after a second."
	| word |
	word := self inService.
	{ TesseraLogExhausted. TesseraLeadershipLost } do: [ :each | | port replica |
		log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
		port := (TesseraUndecidedPort on: log) decided: 0 follows: false; yourself.
		replica := self replicaOn: port.
		port refuseNext: each.
		replica fencesStated: word.
		self assert: { replica isBehindItsFence. port wakes } equals: { true. { { #fences } } }.
		replica wake: #(#fences).
		self deny: replica admitsNothing ]
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testNoFenceIsInstalledOverAStateThatCannotBeRead [
	"The log begins after a prefix, and the checkpoint that stands in for it is not there: the home must not begin empty under a fence."
	| port replica before |
	port := (TesseraUndecidedPort on: log) decided: 0 follows: false; yourself.
	port drop.
	replica := self replicaOn: port.
	before := self entries.
	self assert: (replica installFence: fence) kind equals: #redirect.
	replica fencesStated: fence.
	self assert: { self entries. replica isBehindItsFence } equals: { before. true }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAFollowerKeepsTheStatementAndCommitsNothing [
	"It may lead later, and follows the statement then."
	| port replica before |
	before := self entries.
	port := (TesseraUndecidedPort on: log) decided: before follows: true; yourself.
	replica := self replicaOn: port.
	replica recover.
	replica fencesStated: fence.
	self assert: { replica leadsBehindItsFence. self entries. port wakes isEmpty } equals: { false. before. true }.
	port decided: before follows: false.
	replica led.
	self deny: replica isBehindItsFence
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> findingOf: aSelector with: someArguments token: aToken as: aSession [
	"What the old lineage's log would show of a request that it completed after the backup, as TesseraReconciliation latesOf:since: has it: the home of lineage 1 runs it, over a log of its own."
	| old content digest row receipt items |
	old := TesseraHome spawnWith: before log: (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	(old request: #open) observation value.
	(old request: #submit: with: (self attempt: #stock:count: with: { 'widget'. 5 } token: 'before' as: alice)) observation value.
	(old request: #submit: with: (self attempt: aSelector with: someArguments token: aToken as: aSession)) observation value.
	content := TesseraTce decode: (old request: #checkpointBytes) observation value.
	digest := TesseraRecords digestOf: (TesseraTce decode: (self key: aToken as: aSession)).
	row := (content at: 11) detect: [ :each | each first = digest ].
	receipt := TesseraTce decode: (row at: 5).
	items := (receipt last collect: [ :each | { each last. ((content at: 13) detect: [ :item | item first = each last ]) at: 3 } ]) asArray.
	^ self shared: { self key: aToken as: aSession. row at: 2. row at: 3. row at: 5. items. (self attempt: aSelector with: someArguments token: aToken as: aSession) binding }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAFindingHoldsItsEffectsAndWaitsForAPerson [
	"T93. The order that lineage 1 made and the backup does not know: the answer is that of then, no widget is gone, and the outbox knows no shipment. The effect is held on the deployment's list until somebody has decided; the answer does not change with that."
	| finding var report answer |
	self serve.
	finding := self findingOf: #ship:of: with: { 2. 'widget' } token: 'order' as: carol.
	self ask: #recordLate:issuedIn:evidence: with: { finding. 1. self evidence }.
	answer := self submit: #ship:of: with: { 2. 'widget' } token: 'order' as: carol.
	self assert: { answer isCommitted. answer isLate. answer receipt } equals: { true. true. finding at: 4 }.
	self assert: self count result equals: 5.
	self assert: (self ask: #outboxItems) isEmpty.
	report := self ask: #lateReport.
	self assert: { report size. (report first at: 4) size. ((report first at: 4) first) first. report first last } equals: { 1. 1. (finding at: 5) first first. finding last }.
	self assert: (self submit: #ship:of: with: { 3. 'widget' } token: 'order' as: carol) kind equals: #requestIdConflict.
	self assert: (self stock: 'new' as: carol) kind = #outcomeUnknown description: 'the finding is evidence for its key alone'.
	self ask: #decideLate:evidence: with: { finding first. self evidence }.
	self assert: (self ask: #lateReport) isEmpty.
	self assert: (self lookUp: 'order' as: carol) kind equals: #requestIdConflict.
	self assert: (self submit: #ship:of: with: { 2. 'widget' } token: 'order' as: carol) isLate.
	report := self entries.
	self ask: #decideLate:evidence: with: { finding first. self evidence }.
	self assert: self entries = report description: 'decided once'.
	self assert: ((self refusalOf: [ self ask: #decideLate:evidence: with: { self key: 'new' as: carol. self evidence } ]) includesSubstring: 'no finding').
	home := TesseraHome spawnWith: configuration log: log.
	self ask: #recover.
	self assert: (self submit: #ship:of: with: { 2. 'widget' } token: 'order' as: carol) isLate
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAFindingThatContradictsAProofIsRefused [
	"One of the two is wrong, and the home cannot tell which: nothing is recorded, and the deployment has to be told."
	| finding written |
	self serve.
	finding := self findingOf: #stock:count: with: { 'widget'. 5 } token: 'lost' as: carol.
	self ask: #proveNotAdmitted:issuedIn:evidence: with: { self key: 'lost' as: carol. 1. self evidence }.
	written := self entries.
	self assert: ((self refusalOf: [ self ask: #recordLate:issuedIn:evidence: with: { finding. 1. self evidence } ]) includesSubstring: 'holds proof').
	self ask: #settle:issuedIn:evidence: with: { { { carol last. carol last } }. 1. self evidence }.
	self assert: ((self refusalOf: [ self ask: #recordLate:issuedIn:evidence: with: { finding. 1. self evidence } ]) includesSubstring: 'holds proof').
	self assert: self entries equals: written + 1.
	self assert: ((self refusalOf: [ self ask: #recordLate:issuedIn:evidence: with: { finding. 2. self evidence } ]) includesSubstring: 'was not issued in lineage 2').
	self ask: #recordLate:issuedIn:evidence: with: { { self key: 't1' as: alice. finding at: 2. finding at: 3. finding at: 4. finding at: 5. nil }. 1. self evidence }.
	self assert: (self stock: 't1' as: alice) isLate not description: 'the home holds that key, and its change'
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testARejectionFoundLateLacksNoChange [
	"LATE names the lineage that rejected it, and holds the digest of the REJ."
	| finding answer |
	self serve.
	finding := self findingOf: #reserve:of: with: { 9. 'widget' } token: 'too many' as: carol.
	self ask: #recordLate:issuedIn:evidence: with: { finding. 1. self evidence }.
	answer := self submit: #reserve:of: with: { 9. 'widget' } token: 'too many' as: carol.
	self assert: { answer kind. answer isLate. (TesseraTce decode: answer late) at: 4 } equals: { #rejected. true. TesseraSha384 digestOf: answer outcome }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAFindingThatFitsNoEntryIsRefused [
	| finding |
	self serve.
	finding := self findingOf: #stock:count: with: { 'widget'. 5 } token: 'lost' as: carol.
	self assert: ((self refusalOf: [ self ask: #recordLate:issuedIn:evidence: with: { { finding first. finding at: 2. finding at: 3. ByteArray new: TesseraProfile entryBound. #(). nil }. 1. self evidence } ]) includesSubstring: 'fits no entry')
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testLateStaysWithTheRetirementAndThroughAnotherRestoration [
	"The result is kept until somebody has decided, and may be discarded then: RetiredRequest(WasCommitted) alone would say that the change was made here. A home restored once more keeps the finding, which names the lineage that ran the request."
	| finding first var answer |
	first := carol.
	self serve.
	finding := self findingOf: #stock:count: with: { 'widget'. 5 } token: 'lost' as: first.
	self ask: #recordLate:issuedIn:evidence: with: { finding. 1. self evidence }.
	self passADay: true.
	self ask: #retireDue.
	self assert: (self stock: 'lost' as: first) receipt equals: (finding at: 4).
	self assert: (self stock: 't1' as: alice) kind = #retiredRequest description: 'the day is over for every other result'.
	self assert: { (self ask: #lateReport) size. (self ask: #lateReport) first at: 3 } equals: { 1. finding at: 4 }.
	self ask: #decideLate:evidence: with: { finding first. self evidence }.
	self passADay: true.
	self ask: #retireDue.
	answer := self stock: 'lost' as: first.
	self assert: { answer kind. answer disposition. answer isLate. answer lineages asArray } equals: { #retiredRequest. #WasCommitted. true. { 1. 2 } }.
	self restoreGroup: 2 into: 3.
	self serve.
	answer := self stock: 'lost' as: first.
	self assert: { answer kind. answer isLate. answer lineages asArray } equals: { #retiredRequest. true. { 1. 3 } }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testASessionWithAFindingIsCompactedAsOneThatRan [
	"Not while somebody still has to decide about one of its findings, and then never as a session without admissions, which would be proof that nothing ran."
	| findings listed |
	self serve.
	findings := #('lost' 'lost too') collect: [ :token | self findingOf: #stock:count: with: { 'widget'. 5 } token: token as: carol ].
	self assert: (self ask: #reconcileBy: with: { { 1. { { carol last. carol last } }. #(). self evidence. findings asArray. { self tableOf: carol tokens: #('lost' 'lost too') } } }) first isEmpty.
	self passADay: true.
	self ask: #retireDue.
	listed := ((self ask: #lateList) collect: [ :each | each first ]) asArray.
	self ask: #decideLate:evidence: with: { findings first first. self evidence }.
	self assert: ((self ask: #lateList) collect: [ :each | each first ]) asArray equals: listed.
	self assert: ((self ask: #lateList) select: [ :each | each last isNil ]) size equals: 1.
	self passADay: true.
	self ask: #retireDue.
	self passADay: true.
	self assert: { (self stock: 'lost' as: carol) kind. (self stock: 'lost too' as: carol) kind } equals: { #retiredRequest. #committed }.
	self ask: #decideLate:evidence: with: { findings last first. self evidence }.
	self passADay: true.
	self ask: #retireDue.
	self passADay: true.
	self assert: { (self stock: 'lost' as: carol) kind. (self stock: 'lost too' as: carol) disposition } equals: { #sessionRetired. #HadAdmissions }.
	"The session is gone, and both findings stay on the list, marked as decided; what the old voters show once more is nothing new."
	self ask: #recordLate:issuedIn:evidence: with: { findings first. 1. self evidence }.
	self assert: (self ask: #lateReport) isEmpty.
	self assert: ((self ask: #lateList) collect: [ :each | { (each at: 2). each last last } ]) asArray equals: { { nil. self evidence }. { nil. self evidence } }.
	self assert: (((self ask: #lateList) collect: [ :each | (((TesseraTce decode: each first) at: 2) last) utf8Decoded ]) asArray sorted: [ :a :b | a <= b ]) equals: { 'lost'. 'lost too' }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testADecisionStartsNoDelayBeforeTheResultIsInACheckpoint [
	"§1.5 condition 3: T_retire runs from the verified inclusion."
	| finding |
	self serve.
	finding := self findingOf: #stock:count: with: { 'widget'. 5 } token: 'lost' as: carol.
	self ask: #recordLate:issuedIn:evidence: with: { finding. 1. self evidence }.
	self ask: #decideLate:evidence: with: { finding first. self evidence }.
	{ 0. 200000000000 } do: [ :reading |
		self ask: #commit:type: with: { TesseraTce encode: (TesseraHomeEntries tickHome: 1 committed: self entries reading: reading). #tick } ].
	self assert: (self ask: #retireDue) equals: 0.
	self assert: (self stock: 'lost' as: carol) kind equals: #committed
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAFindingThatWasDecidedStaysMarked [
	"Finding 54 (T107): what the decision alone needed goes, the finding stays, with the digest of the reason."
	| var recovery decided |
	recovery := TesseraRecovery fromTce: { 2. { { 1. 1. 9 } }. 1. #(). #(). nil. #() }.
	recovery := ((recovery finding: #[1] session: 5 late: #[7] items: { { #[3]. #[4] } } binding: #[8]) finding: #[2] session: 6 late: #[7] items: #() binding: nil) deciding: #[1] at: 12 because: #[9].
	decided := { #[1]. 5. #[7]. #() asArray. 12. nil. #[9] }.
	self assert: (recovery lateOf: #[1]) asArray equals: decided.
	self assert: (recovery lateOf: #[2]) asArray equals: { #[2]. 6. #[7]. #() asArray. nil. nil. nil }.
	recovery := recovery settling: (TesseraIdRuns from: 5 to: 5).
	self assert: (TesseraRecovery fromTce: (TesseraTce decode: (TesseraTce encode: recovery tce))) late first asArray equals: decided
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testACheckpointNamesATimelineThatIsNotTheFirst [
	"Finding 52 (T106): a fork keeps its parent's home ID, so its checkpoint says of which timeline it is, and a replica of another one does not begin with it. One of the first timeline is as it was."
	| at fork parent told |
	at := [ :timeline | TesseraHome spawnWith: (TesseraHomeConfiguration
		home: 1 timeline: timeline group: 'group-1' utf8Encoded root: #TesseraShopFixture classes: #(#TesseraShopFixture #TesseraItemFixture) serials: { configuration lowSerial. configuration highSerial } asReadOnlyCopy
		manifest: configuration manifest credential: configuration credential floor: configuration floor) log: log ].
	told := [ :replica | TesseraTce decode: (replica request: #checkpointBytes) observation value ].
	parent := told value: (at value: 1).
	fork := told value: (at value: 2).
	self assert: { parent size. fork size. fork at: 29. fork at: 30 } equals: { 28. 30. nil. 2 }.
	self assert: { TesseraHome timelineOfCheckpoint: parent. TesseraHome timelineOfCheckpoint: fork. TesseraHome lineageOfCheckpoint: parent. TesseraHome lineageOfCheckpoint: fork } equals: { 1. 2. 1. 1 }.
	#(1 2) do: [ :timeline |
		{ parent. fork } with: #(1 2) do: [ :content :its | | taken |
			taken := [ ((at value: timeline) request: #restoreFrom: with: (self shared: content)) observation value. true ] on: Error do: [ :e | e return: false ].
			self assert: taken equals: timeline = its ] ]
]

{ #category : #fixtures }
TesseraHomeUnderAFenceTest >> tableOf: aSession tokens: someTokens [
	^ { aSession last. TesseraHome tableDigestOf: (someTokens collect: [ :each | TesseraRecords digestOf: (TesseraTce decode: (self key: each as: aSession)) ]) }
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAReportAboutAnotherStateLeavesTheSessionsOpen [
	"What the old voters show is complete for the state that they show. A home that began with less would deny what it lacks, and one that holds more shows that they are not all they are taken for: each session is compared, and the others are settled. The home answers which it left open."
	| var runs |
	runs := { { alice last. alice last }. { carol last. carol last } }.
	self serve.
	self assert: (self ask: #reconcileBy: with: { { 1. runs. #(). self evidence. #(). { self tableOf: alice tokens: #('t1'). self tableOf: carol tokens: #('lost') } } }) first equals: { { carol last. carol last } }.
	self assert: (self lookUp: 'new' as: alice) kind equals: #closedSession.
	self assert: (self lookUp: 'lost' as: carol) kind equals: #outcomeUnknown.
	self setUp.
	runs := { { alice last. alice last }. { carol last. carol last } }.
	self serve.
	self assert: (self ask: #reconcileBy: with: { { 1. runs. #(). self evidence. #(). #() } }) first equals: { { alice last. alice last } }.
	self assert: (self lookUp: 'new' as: alice) kind equals: #outcomeUnknown.
	self assert: (self lookUp: 'lost' as: carol) kind equals: #closedSession
]

{ #category : #'review-tm9d' }
TesseraHomeUnderAFenceTest >> wakesAfter: aBlock [
	"The kinds of the wakes that a leader's replica asks for while aBlock works on it."
	| port replica |
	port := (TesseraUndecidedPort on: log) decided: self entries follows: false; yourself.
	replica := self replicaOn: port.
	replica recover.
	aBlock value: replica.
	^ { (port wakes collect: [ :each | each first ]) asArray. replica awaitsInclusion }
]

{ #category : #'review-tm9d' }
TesseraHomeUnderAFenceTest >> testWhatARestorationCommitsAsksForACheckpoint [
	"A completion found late, and the sessions that a fence closes, wait for their verified inclusion as every other (§1.5 L812), from which retirement and compaction run. So the leader cuts a checkpoint within half the bound, as after a request."
	| finding word late fenced ordinary |
	word := self inService.
	finding := self findingOf: #stock:count: with: { 'widget'. 5 } token: 'lost' as: carol.
	fenced := self wakesAfter: [ :replica | replica fencesStated: word ].
	late := self wakesAfter: [ :replica | replica recordLate: finding issuedIn: 1 evidence: self evidence ].
	ordinary := self wakesAfter: [ :replica | replica submit: (self attempt: #stock:count: with: { 'widget'. 5 } token: 'd1' as: dave) ].
	self assert: (ordinary first includes: #checkpoint) & ordinary last description: 'an ordinary request asks for one'.
	self assert: ((late first includes: #checkpoint) and: [ fenced first includes: #checkpoint ]) description: 'fence ' , fenced printString , ', finding ' , late printString , ', ordinary ' , ordinary printString
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAMalformedReportIsRefused [
	"Neither the authority takes it, nor a home that is given it all the same: one that failed over it would give no result, and be handed it again."
	self serve.
	{ { 1. 5. #(). self evidence. #(). #() }. { 1. #(). 5. self evidence. #(). #() }. { 1. #(). #(). self evidence. { 7 }. #() }. { nil. { { 1. 2 } }. #(). self evidence. #(). #() } } do: [ :report | | bytes told |
		bytes := TesseraTce encode: { 1. report }.
		self assert: ([ TesseraLineages orderFrom: bytes. 'an order' ] on: TesseraAuthorityRefused do: [ :e | e return: e messageText ]) equals: 'these bytes are no order for a home'.
		told := [ (TesseraTce decode: (self ask: #carryOut: with: { bytes })) first printString ] on: Error do: [ :e | e return: e class name , ': ' , (e messageText ifNil: [ '' ]) ].
		self assert: told equals: '2' ]
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> carryOutReport: aReport [
	^ [ (TesseraTce decode: (self ask: #carryOut: with: { TesseraTce encode: { 1. aReport } })) first printString ] on: Error do: [ :e | e return: e class name asString ]
]

{ #category : #tests }
TesseraHomeUnderAFenceTest >> testAFindingWithoutAnOutcomeIsNotCommitted [
	"A report of the right form, whose finding has no RES or REJ as its outcome, or whose run ends before it begins (TesseraRecords isReport:). What it does to a replica that reads the log afterwards is the question."
	| written told after |
	self serve.
	self assert: (self carryOutReport: { 1. #(). #(). self evidence. { self findingOf: #ship:of: with: { 2. 'widget' } token: 'order' as: carol }. #() }) = '1' description: 'a real finding with an effect is a report'.
	self assert: (self carryOutReport: { 1. { { 9. 5 } }. #(). self evidence. #(). #() }) ~= 'MessageNotUnderstood'.
	home := TesseraHome spawnWith: configuration log: log.
	self ask: #recover.
	self assert: (self stock: 'before' as: dave) isCommitted description: 'up to here a replica starts on that log and serves'.
	written := self entries.
	told := self carryOutReport: { 1. #(). #(). self evidence. { { self key: 'bad' as: carol. #[1]. #[]. #[]. #(). nil } }. #() }.
	self assert: { told. self entries - written } equals: { '2'. 0 }.
	home := TesseraHome spawnWith: configuration log: log.
	after := [ self ask: #recover. (self stock: 'after' as: dave) kind asString ] on: Error do: [ :e | e return: e class name asString ].
	self assert: after equals: 'committed'
]
