"Strict queries with declared dependencies on a simulated group of three with two homes (TESSERA §2.3, 'Queries that read across homes'; §1.1.4; §7.2 L2329–L2333; TM5's slice 5h1), the shop fixture of Tessera-Homes-Tests at the root of both. setUp opens a second home whose staging deadline is 500 ms; a catalogue of the first home is kept by reference in a field of the second home's root (TesseraShopFixture keep:), so that a query at the second home reaches it along a path its own state chooses, as a request's turn may (§1.2 rule 7). A query declares its dependencies as a request does (edition 18 R6, QUERY's fifth element) and is staged in the same way, at its query key's attempt in the attempt queue (§6.2): what it declares for reading is read from its staged copy; it fails, once a NoOp has committed in the observation's place, with UndeclaredRead, CrossHomeQuery (REJ reason 3, as a turn's CrossHomeTransaction), NotYetPublished or ObjectGone where a turn would be recorded so, and stops with MutationRequiresRequest where it would store, into a staged copy too; where its dependencies cannot be staged, or do not fit, it is answered Unavailable(UnstagedDependency) or Unavailable(LimitExceeded(stagedBytes)) at once, which logs nothing. A world query carries no classes for the stand-ins among its arguments, so these queries name the catalogue through the home's field, not as an argument."
Class {
	#name : #TesseraDeclaredQueryTest,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'second', 'secondTarget' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraDeclaredQueryTest >> askSecond: aSelector with: someArguments reading: someReads testing: someTests [
	"A strict query of aSelector at the second home's root, declaring someReads for reading and someTests for testing alone, delivered to its leader's replica, the world run for a while: the response its caller received, or nil."
	| replies |
	replies := self deliverQuery: (self queryOf: aSelector with: someArguments reading: someReads testing: someTests at: secondTarget) to: second.
	self runFor: 3000.
	^ self responseOn: replies
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> assert: aResponse failsWith: aRejection [
	"aResponse is a query's failure aRejection, a REJ as TesseraRecords makes it, compared by its canonical bytes (R7; §1.1.4)."
	self assert: (aResponse notNil and: [ aResponse kind = #queryFailed ]) description: 'did not fail: ' , aResponse printString.
	self assert: aResponse outcome = (TesseraTce encode: aRejection) description: 'another failure: ' , aResponse outcomeRecord printString
]

{ #category : #running }
TesseraDeclaredQueryTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> deliverQuery: someBytes to: aConfiguration [
	"Have the strict query someBytes delivered now to the leader's replica of aConfiguration's home, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { someBytes. #query:. self leader. aConfiguration home. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> keep: anObject at: aConfiguration target: aRoot [
	"Keep anObject, a stand-in of the first home's object, in the field of aRoot that the queries read (TesseraShopFixture keep:), and stock two widgets there; the requests declare nothing (§7.2 L2240)."
	self submit: #keep: with: { anObject } at: aConfiguration target: aRoot token: 'keep'.
	self submit: #stock:count: with: { 'widget'. 2 } at: aConfiguration target: aRoot token: 'stock'
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> keepCatalogue [
	"The first home's catalogue (publishCatalogue), kept at the second home's root beside two widgets: its stand-in."
	| catalogue |
	catalogue := self publishCatalogue.
	self keep: catalogue at: second target: secondTarget.
	^ catalogue
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> noOpsAt: aConfiguration [
	"How many NoOp entries the committed log holds for aConfiguration's home."
	^ ((self ask: #committedLog) select: [ :each | each home = aConfiguration home and: [ each type = #noOp ] ]) size
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> publishCatalogue [
	"The first home's catalogue of three entries of eight bytes (TesseraShopFixture publishCatalogue:of:), published and applied at every replica: a stand-in of it."
	| response |
	response := self submit: #publishCatalogue:of: with: #(3 8) at: configuration target: target token: 'catalogue'.
	self runFor: 1000.
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: response result oid timeline: 1
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> queryOf: aSelector with: someArguments reading: someReads testing: someTests at: aRoot [
	"The canonical bytes of a strict query of aSelector at aRoot that declares someReads for reading and someTests for testing alone (edition 18 R6, QUERY; §2.3, 'Queries that read across homes')."
	^ TesseraTce encode: (TesseraRecords
		queryReceiver: aRoot
		operation: (TesseraRecords sendOperation: aSelector)
		arguments: someArguments
		declared: (Tessera declaredReading: someReads testing: someTests))
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> readsAt: aConfiguration [
	"How many observations of strict reads (OBS of kind 2, R8) the committed log holds for aConfiguration's home; observations of publication, of log type publicationObservation since TESSERA v1.6's slice 5o, are not counted."
	^ ((self ask: #committedLog) select: [ :each | each home = aConfiguration home and: [ each type = #strictObservation ] ]) size
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> referenceOf: aStandIn [
	"The qualified reference of aStandIn's object."
	^ TesseraQualifiedReference timeline: aStandIn timeline oid: aStandIn oid
]

{ #category : #running }
TesseraDeclaredQueryTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraDeclaredQueryTest >> setUp [
	| opened |
	super setUp.
	second := self newHomeConfiguration withStagedBytes: TesseraProfile gateStagedBytes places: 2 deadline: 500 * 1000.
	opened := self openHome: second.
	secondTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: opened oid timeline: 1
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> submit: aSelector with: someArguments at: aConfiguration target: aRoot token: aToken [
	"Alice's first attempt of aSelector at aRoot, the root of aConfiguration's home, declaring nothing, delivered to the leader's replica of that home, the world run for a while: its response, committed."
	| replies response |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: {
		Tessera attemptOn: aRoot reading: #() testing: #() requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: 1.
		#submit:. self leader. aConfiguration home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	response := self responseOn: replies.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	^ response
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testADeclaredQueryReturnsItsResultAndLogsOneObservation [
	"§7.2 L2329–L2330 (§2.3, 'Queries that read across homes'; TM5's slice 5h1): a strict query at the second home that declares the kept catalogue for reading is staged as a request is — its leader fetches the catalogue's closure from the first home — and then evaluated on the staged copy: it returns the sum of the entries' labels beside the home's own count of widgets, and the log gains one observation."
	| catalogue reads read |
	catalogue := self keepCatalogue.
	reads := self readsAt: second.
	read := self askSecond: #keptLabelsAnd: with: { 'widget' } reading: { catalogue } testing: #().
	self assert: (read notNil and: [ read kind = #read ]) description: 'not read: ' , read printString.
	self assert: #(6 2) asArray equals: read value.
	self assert: reads + 1 equals: (self readsAt: second)
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testWithoutTheDeclarationTheQueryFailsUndeclaredReadAfterANoOp [
	"§7.2 L2331 (§1.1.4; §2.3, 'A failure is ordered as a result is'): the same query declaring nothing fails with UndeclaredRead, naming the first object it reached, the catalogue; it logs no observation, and it is answered once a NoOp has committed in the observation's place."
	| catalogue reads noOps failed |
	catalogue := self keepCatalogue.
	reads := self readsAt: second.
	noOps := self noOpsAt: second.
	failed := self askSecond: #keptLabelsAnd: with: { 'widget' } reading: #() testing: #().
	self assert: failed failsWith: (TesseraRecords undeclaredRead: (self referenceOf: catalogue)).
	self assert: reads equals: (self readsAt: second).
	self assert: noOps + 1 equals: (self noOpsAt: second)
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testWithItsSupplierSilentTheQueryIsUnavailable [
	"§7.2 L2332 (§2.3, 'Queries that read across homes': 'A query whose declared dependencies cannot be staged returns Unavailable(UnstagedDependency)'): with the leader's replica of the first home silenced, the declared query is answered Unavailable(UnstagedDependency) once its staging ends, and logs nothing; once the supplier answers again, a new invocation is staged and read."
	| catalogue reads noOps silent read |
	catalogue := self keepCatalogue.
	reads := self readsAt: second.
	noOps := self noOpsAt: second.
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	self runFor: 10.
	silent := self askSecond: #keptLabelsAnd: with: { 'widget' } reading: { catalogue } testing: #().
	self assert: (silent notNil and: [ silent kind = #unavailable ]) description: 'not unavailable: ' , silent printString.
	self assert: #UnstagedDependency equals: silent text.
	self assert: reads equals: (self readsAt: second).
	self assert: noOps equals: (self noOpsAt: second).
	self fault: { #answerFetches. self leader. configuration home } asReadOnlyCopy.
	read := self askSecond: #keptLabelsAnd: with: { 'widget' } reading: { catalogue } testing: #().
	self assert: (read notNil and: [ read kind = #read ]) description: 'not read once the supplier answered: ' , read printString.
	self assert: #(6 2) asArray equals: read value
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testAChangeBetweenTwoInvocationsShowsInTheSecond [
	"§7.2 L2333 (§2.3: a strict read is ordered at its observation's position): between two invocations of the declared query a transition changes the count it returns; the second shows the change, and it was read at a revision after the transition's, the first before it."
	| catalogue first stocked later at |
	catalogue := self keepCatalogue.
	first := self askSecond: #keptLabelsAnd: with: { 'widget' } reading: { catalogue } testing: #().
	self assert: #(6 2) asArray equals: first value.
	stocked := self submit: #stock:count: with: { 'widget'. 3 } at: second target: secondTarget token: 'restock'.
	at := stocked receiptRecord at: 4.
	later := self askSecond: #keptLabelsAnd: with: { 'widget' } reading: { catalogue } testing: #().
	self assert: (later notNil and: [ later kind = #read ]) description: 'not read: ' , later printString.
	self assert: #(6 5) asArray equals: later value.
	self assert: first revision < at description: 'the first read was ordered after the transition'.
	self assert: later revision > at description: 'the second read was ordered before the transition'
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testAQueryThatReachesADeclaredMutableObjectFailsCrossHomeQuery [
	"§1.1.4 ('A query that reaches a mutable object of another home that it declared, for reading or for testing alone, fails with CrossHomeQuery'), §7.2 L2235–L2236: the first home's mutable root, kept at the second home, declared for reading and then for testing alone, is staged as that fact; a query that reads its count fails with CrossHomeQuery naming it — REJ reason 3, the reason a turn would be recorded with — after a NoOp, and logs no observation."
	| reads failed tested |
	self keep: target at: second target: secondTarget.
	reads := self readsAt: second.
	failed := self askSecond: #countOfKept: with: { 'widget' } reading: { target } testing: #().
	self assert: failed failsWith: (TesseraRecords crossHomeTransaction: (self referenceOf: target)).
	tested := self askSecond: #countOfKept: with: { 'widget' } reading: #() testing: { target }.
	self assert: tested failsWith: (TesseraRecords crossHomeTransaction: (self referenceOf: target)).
	self assert: reads equals: (self readsAt: second)
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testAFlagTestIsAnsweredFromWhatWasStaged [
	"§1.1.3 ('The flag test reads no state') and §1.1.4: a query's isDeeplyImmutable of the kept catalogue, declared for testing alone, is answered true from the fact staged; declaring nothing it fails with UndeclaredRead; and a query that reads the catalogue, declared for testing alone, fails with UndeclaredRead too (§1.1.4: 'or reads a deeply immutable one that it declared for testing alone')."
	| catalogue tested undeclared read |
	catalogue := self keepCatalogue.
	tested := self askSecond: #isKeptImmutable with: #() reading: #() testing: { catalogue }.
	self assert: (tested notNil and: [ tested kind = #read ]) description: 'not read: ' , tested printString.
	self assert: true equals: tested value.
	undeclared := self askSecond: #isKeptImmutable with: #() reading: #() testing: #().
	self assert: undeclared failsWith: (TesseraRecords undeclaredRead: (self referenceOf: catalogue)).
	read := self askSecond: #keptLabelsAnd: with: { 'widget' } reading: #() testing: { catalogue }.
	self assert: read failsWith: (TesseraRecords undeclaredRead: (self referenceOf: catalogue))
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testAQueryThatStoresIntoItsStagedCopyStops [
	"§1.1.4 ('If its evaluation attempts to mutate state … it stops with MutationRequiresRequest'), R5.6: a query that stores into its staged copy of the catalogue, which is deeply immutable, stops with MutationRequiresRequest once a NoOp has committed, and logs no observation."
	self assertStops: #relabelKept
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testAQueryThatStoresIntoAStagedArrayStops [
	"As testAQueryThatStoresIntoItsStagedCopyStops, for a store into the copy of the Array that the catalogue holds."
	self assertStops: #emptyFirstOfKept
]

{ #category : #running }
TesseraDeclaredQueryTest >> isOutsideTheFormat [
	"emptyFirstOfKept, which stores into a staged Array, is no operation of shop-2."
	^ testSelector = #testAQueryThatStoresIntoAStagedArrayStops
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> assertStops: aSelector [
	"The query aSelector, which stores into what was staged for it, stops with MutationRequiresRequest, and a NoOp has committed, no observation."
	| catalogue reads noOps refused |
	catalogue := self keepCatalogue.
	reads := self readsAt: second.
	noOps := self noOpsAt: second.
	refused := self askSecond: aSelector with: #() reading: { catalogue } testing: #().
	self assert: (refused notNil and: [ refused kind = #mutationRequiresRequest ]) description: 'did not stop: ' , refused printString.
	self assert: reads equals: (self readsAt: second).
	self assert: noOps + 1 equals: (self noOpsAt: second)
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testAClosureThatDoesNotFitIsUnavailableLimitExceeded [
	"§2.3 ('One whose declared dependencies do not fit … returns Unavailable(LimitExceeded(bound))'), §1.2 rule 6: at a further home whose staged-byte bound is 512 bytes, which the catalogue's closure passes, a query that declares the kept catalogue for reading is answered Unavailable(LimitExceeded(stagedBytes)) on the supplier's verified statement of its size, and logs nothing; one that declares nothing fails as before."
	| catalogue stager root opened reads noOps replies refused undeclared |
	catalogue := self publishCatalogue.
	stager := self newHomeConfiguration withStagedBytes: 512 places: 2 deadline: 500 * 1000.
	opened := self openHome: stager.
	root := RemoteStandIn for: (Smalltalk at: self rootClass) oid: opened oid timeline: 1.
	self keep: catalogue at: stager target: root.
	reads := self readsAt: stager.
	noOps := self noOpsAt: stager.
	replies := self deliverQuery: (self queryOf: #keptLabelsAnd: with: { 'widget' } reading: { catalogue } testing: #() at: root) to: stager.
	self runFor: 3000.
	refused := self responseOn: replies.
	self assert: (refused notNil and: [ refused kind = #unavailable ]) description: 'not unavailable: ' , refused printString.
	self assert: #'LimitExceeded(stagedBytes)' equals: refused text.
	self assert: reads equals: (self readsAt: stager).
	self assert: noOps equals: (self noOpsAt: stager).
	undeclared := self deliverQuery: (self queryOf: #keptLabelsAnd: with: { 'widget' } reading: #() testing: #() at: root) to: stager.
	self runFor: 3000.
	self assert: (self responseOn: undeclared) failsWith: (TesseraRecords undeclaredRead: (self referenceOf: catalogue))
]

{ #category : #tests }
TesseraDeclaredQueryTest >> testAStaleReadThatDeclaresDependenciesIsMalformed [
	"§2.3, 'Stale reads', 'Only its home': 'A stale read declares no cross-home dependency and stages nothing.' A stale read in the form of a query that declares the kept catalogue is answered malformed by a follower's replica of the second home, and one that declares nothing and reaches the catalogue fails with UndeclaredRead, as a strict query that did not declare it does."
	| catalogue follower declared undeclared |
	catalogue := self keepCatalogue.
	follower := #(1 2 3) detect: [ :each | each ~= self leader ].
	declared := self readStale: (self queryOf: #keptLabelsAnd: with: { 'widget' } reading: { catalogue } testing: #() at: secondTarget) at: follower.
	self assert: (declared notNil and: [ declared kind = #malformed ]) description: 'not malformed: ' , declared printString.
	undeclared := self readStale: (self queryOf: #keptLabelsAnd: with: { 'widget' } reading: #() testing: #() at: secondTarget) at: follower.
	self assert: undeclared failsWith: (TesseraRecords undeclaredRead: (self referenceOf: catalogue))
]

{ #category : #helpers }
TesseraDeclaredQueryTest >> readStale: someBytes at: aNode [
	"A stale read of the query someBytes, with no minimum position, delivered to aNode's replica of the second home, the world run for a while: the response its caller received, or nil (§2.3, 'Stale reads')."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { { someBytes. nil } asReadOnlyCopy. #readStale:. aNode. second home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 1000.
	^ self responseOn: replies
]
