"Deliveries of a query key that join its attempt in progress, and which of them one evaluation serves (TESSERA §6.2, 'One attempt of a key in staging and admission', 'What an evaluation of a query serves', 'What remains of a group'; §7.2 L2331–L2342; TM5's slice 5h2), on the ground of TesseraStagingCase: the case's home B supplies, and each test opens a stager A whose root keeps objects of B (keep:at:) that its strict queries declare (queryOf:with:reading:testing:at:, deliverQuery:to:). A delivery of the query key that arrives while the key's attempt stages joins it and starts no staging of its own. The evaluation serves a member only where every fact it relied on that could have changed — a fact that nothing is yet published under an OID, which it used, or which decided whether the binding fits because the OID is declared for reading — was requested after the member arrived; the others stay, the key's next attempt, staged afresh. X is the OID B gives out next (nextOidOf:), so that B can publish under it while A still stages a second dependency, one whose fetches the world holds (#holdFetchesOf)."
Class {
	#name : #TesseraJoinedQueryTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraJoinedQueryTest >> assert: aResponse failsWith: aRejection [
	"aResponse is a query's failure aRejection, a REJ as TesseraRecords makes it, compared by its canonical bytes (R7; §1.1.4)."
	self assert: (aResponse notNil and: [ aResponse kind = #queryFailed ]) description: 'did not fail: ' , aResponse printString.
	self assert: aResponse outcome = (TesseraTce encode: aRejection) description: 'another failure: ' , aResponse outcomeRecord printString
]

{ #category : #helpers }
TesseraJoinedQueryTest >> assert: aResponse reads: aValue [
	"aResponse is a strict read whose result is aValue."
	self assert: (aResponse notNil and: [ aResponse kind = #read ]) description: 'not read: ' , aResponse printString , ' ' , (aResponse ifNotNil: [ :r | r outcomeRecord printString ]) printString.
	self assert: aValue equals: aResponse value
]

{ #category : #helpers }
TesseraJoinedQueryTest >> deliverQuery: someBytes to: aStager [
	"Have the strict query someBytes delivered now to the leader's replica of aStager's home, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { someBytes. #query:. self leader. aStager first home. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraJoinedQueryTest >> keep: anObject at: aStager [
	"Keep anObject — a stand-in of B's, or an Array of them — in the field of aStager's root that the queries read (TesseraShopFixture keep:), and stock two widgets there; the requests declare nothing, since they send nothing to it (§7.2 L2225)."
	self submit: #keep: with: { anObject } at: aStager token: 'keep'.
	self submit: #stock:count: with: { 'widget'. 2 } at: aStager token: 'stock'
]

{ #category : #helpers }
TesseraJoinedQueryTest >> nextOidOf: aHome [
	"The OID aHome's leader gives out next: the one after the highest serial its latest completion records, which published objects (TesseraAwaitingTest lastSerialOf:); its next publication's root takes it."
	| transition highest |
	transition := ((self ask: #committedLog) select: [ :each | each home = aHome and: [ each type = #mutationCompletion ] ]) last.
	highest := (((TesseraTce decode: transition payload) at: 5) asArray collect: [ :each | TesseraOids serialOf: (TesseraObjectVersions oidOf: each) ]) inject: 0 into: [ :max :each | max max: each ].
	^ TesseraOids oidOfHome: aHome serial: highest + 1
]

{ #category : #helpers }
TesseraJoinedQueryTest >> noOpsAt: aStager [
	"How many NoOp entries the committed log holds for aStager's home."
	^ ((self ask: #committedLog) select: [ :each | each home = aStager first home and: [ each type = #noOp ] ]) size
]

{ #category : #helpers }
TesseraJoinedQueryTest >> notYetPublished: anOid [
	"The failure NotYetPublished naming anOid, B and the revision of the one observation of publication B's log holds (R7; §1.2 rule 5, 'The decision')."
	| revisions |
	revisions := self publicationRevisionsOf: configuration home.
	self assert: 1 equals: revisions size.
	^ TesseraRecords notYetPublished: (TesseraQualifiedReference timeline: 1 oid: anOid) home: configuration home position: revisions first
]

{ #category : #helpers }
TesseraJoinedQueryTest >> queryOf: aSelector with: someArguments reading: someReads testing: someTests at: aStager [
	"The canonical bytes of a strict query of aSelector at aStager's root that declares someReads for reading and someTests for testing alone (edition 16 R6, QUERY; §2.3, 'Queries that read across homes'). Two deliveries of it are of one query key."
	^ TesseraTce encode: (TesseraRecords
		queryReceiver: aStager last
		operation: (TesseraRecords sendOperation: aSelector)
		arguments: someArguments
		declared: (Tessera declaredReading: someReads testing: someTests))
]

{ #category : #helpers }
TesseraJoinedQueryTest >> readsAt: aStager [
	"How many observations of strict reads (OBS of kind 2, R8) the committed log holds for aStager's home; observations of publication (record 77) are not counted."
	^ ((self ask: #committedLog) select: [ :each | each home = aStager first home and: [ each type = #strictObservation and: [ (TesseraTce decode: each payload) first ~= 77 ] ] ]) size
]

{ #category : #helpers }
TesseraJoinedQueryTest >> responseOn: someReplies after: someTicks [
	"Run the world for someTicks, then the response on someReplies, or nil."
	self runFor: someTicks.
	^ self responseOn: someReplies
]

{ #category : #helpers }
TesseraJoinedQueryTest >> runUntilAnswered: aStager [
	"Run the world until aStager's leader has received the answer of a request for observations of publication (TesseraHome requesterReport, { sent. answered. closed }), at most three seconds."
	| var waited |
	waited := 0.
	[ ((self at: aStager ask: #requesterReport) at: 2) < 1 and: [ waited < 3000 ] ] whileTrue: [
		self runFor: 1.
		waited := waited + 1 ].
	self assert: ((self at: aStager ask: #requesterReport) at: 2) >= 1 description: 'no observation answered'
]

{ #category : #helpers }
TesseraJoinedQueryTest >> runUntilSent: aStager [
	"Run the world until aStager's leader has sent a request for observations of publication (TesseraHome requesterReport, { sent. answered. closed }), at most three seconds."
	| var waited |
	waited := 0.
	[ (self at: aStager ask: #requesterReport) first < 1 and: [ waited < 3000 ] ] whileTrue: [
		self runFor: 1.
		waited := waited + 1 ].
	self assert: (self at: aStager ask: #requesterReport) first >= 1 description: 'no observation requested'
]

{ #category : #helpers }
TesseraJoinedQueryTest >> submit: aSelector with: someArguments at: aStager token: aToken [
	"Alice's first attempt of aSelector at aStager's root, declaring nothing, the world run for three seconds: its response, committed."
	| response |
	response := self responseOn: (self at: aStager send: aSelector with: someArguments reading: #() testing: #() token: aToken attempt: 1) after: 3000.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	^ response
]

{ #category : #helpers }
TesseraJoinedQueryTest >> waitingStager [
	"A stager of the gate's staged-byte bound and four places whose staging deadline, twenty seconds, outlasts a publication at B while a fetch is held."
	^ self openStager: [ :each | each withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: 20000 * 1000 ]
]

{ #category : #tests }
TesseraJoinedQueryTest >> testTwoDeliveriesWhileTheKeyStagesShareOneStagingAndOneObservation [
	"§7.2 L2331, 'Two deliveries while the key stages' (§6.2, 'One attempt of a key in staging and admission'): one strict query, delivered twice at the same moment, declares and reads two objects of B, a holder and the catalogue it holds (keepHolderAt:), nothing staged before. The second delivery joins the first's attempt and starts no staging: the stager's places record one hold. The attempt ends in a result, the log gains one observation, and both deliveries are answered from it."
	| stager declared query reads one two first second |
	stager := self stager: self places: 4.
	declared := self keepHolderAt: stager.
	reads := self readsAt: stager.
	query := self queryOf: #sumOfKept with: #() reading: declared testing: #() at: stager.
	one := self deliverQuery: query to: stager.
	two := self deliverQuery: query to: stager.
	self runFor: 3000.
	first := self responseOn: one.
	second := self responseOn: two.
	self assert: first reads: 6.
	self assert: second reads: 6.
	self assert: first revision equals: second revision.
	self assert: reads + 1 equals: (self readsAt: stager).
	self assert: 1 equals: (self at: stager ask: #placeHolds) size
]

{ #category : #tests }
TesseraJoinedQueryTest >> testTwoDeliveriesWithTheSupplierSilentAreAnsweredAlike [
	"§7.2 L2331, 'Two deliveries while the key stages': 'If it ends with Unavailable, both are answered alike.' With B's leader's replica silenced, the attempt of the two deliveries ends unevaluated, Unavailable(UnstagedDependency), and both are answered so; the log gains no observation."
	| stager declared query reads one two |
	stager := self stager: self places: 4.
	declared := self keepHolderAt: stager.
	reads := self readsAt: stager.
	query := self queryOf: #sumOfKept with: #() reading: declared testing: #() at: stager.
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	self runFor: 10.
	one := self deliverQuery: query to: stager.
	two := self deliverQuery: query to: stager.
	self runFor: 3000.
	{ self responseOn: one. self responseOn: two } do: [ :each |
		self assert: (each notNil and: [ each kind = #unavailable ]) description: 'not unavailable: ' , each printString.
		self assert: #UnstagedDependency equals: each text ].
	self assert: reads equals: (self readsAt: stager)
]

{ #category : #tests }
TesseraJoinedQueryTest >> testTwoDeliveriesOfOneRequestAreStagedOnceAndCommitOnce [
	"§7.2 L2331, 'Two deliveries while the key stages': 'Repeat with two fresh deliveries of one mutating request: the key is staged once and runs once, and both are answered Committed with one receipt.'"
	| stager declared one two first second |
	stager := self stager: self places: 4.
	declared := self keepHolderAt: stager.
	one := self at: stager send: #sumOfKept with: #() reading: declared testing: #() token: 'twice' attempt: 1.
	two := self at: stager send: #sumOfKept with: #() reading: declared testing: #() token: 'twice' attempt: 1.
	self runFor: 3000.
	first := self responseOn: one.
	second := self responseOn: two.
	{ first. second } do: [ :each |
		self assert: (each notNil and: [ each isCommitted ]) description: 'not committed: ' , each printString.
		self assert: 6 equals: each result ].
	self assert: first receipt = second receipt description: 'two receipts'.
	self assert: 1 equals: (self at: stager ask: #placeHolds) size
]

{ #category : #tests }
TesseraJoinedQueryTest >> testAJoinedQueryAfterAPublicationIsAnsweredByTheNextAttempt [
	"§7.2 L2332–L2335, 'A joined query after a publication' (§6.2, 'What an evaluation of a query serves', 'What remains of a group'): Q1 asks whether X, kept at the stager's root, is deeply immutable, declaring for testing alone X and a catalogue of a third home whose fetches are held (heldSupplier). B's observation finds nothing published under X, and the stager receives the answer while Q1 still stages the catalogue; then B publishes a deeply immutable catalogue under X, and Q2, the identical query, joins Q1. Released, Q1 fails NotYetPublished naming X, B and the observation's revision, after a NoOp; Q2 is not answered from Q1's evaluation, which used a fact requested before Q2 arrived, but by the key's next attempt, staged afresh: true. The log gains one observation, Q2's."
	| stager held x query reads noOps one two |
	stager := self waitingStager.
	held := self heldSupplier.
	self publish: #publishCatalogue:of: with: #(1 8) token: 'b'.
	x := self nextOidOf: configuration home.
	self keep: (self standInOf: x) at: stager.
	reads := self readsAt: stager.
	noOps := self noOpsAt: stager.
	query := self queryOf: #isKeptImmutable with: #() reading: #() testing: { self standInOf: x. self standInOf: held } at: stager.
	one := self deliverQuery: query to: stager.
	self runUntilAnswered: stager.
	self assert: x equals: (self publish: #publishCatalogue:of: with: #(1 8) token: 'x').
	two := self deliverQuery: query to: stager.
	self runFor: 10.
	self fault: { #releaseFetchesOf. held } asReadOnlyCopy.
	self runFor: 3000.
	self assert: (self responseOn: one) failsWith: (self notYetPublished: x).
	self assert: (self responseOn: two) reads: true.
	self assert: reads + 1 equals: (self readsAt: stager).
	self assert: noOps + 1 equals: (self noOpsAt: stager)
]

{ #category : #tests }
TesseraJoinedQueryTest >> testAJoinedQueryReceivedBeforeTheRequestIsServedByTheOneEvaluation [
	"§7.2 L2336: 'Repeat with Q2 delivered before A sends the request for X's observation, which then finds X published: one evaluation must answer both deliveries with true, and the log must gain one strict observation.' The world holds B's observations back while B publishes under X."
	| stager held x query reads one two first second |
	stager := self waitingStager.
	held := self publish: #publishCatalogue:of: with: #(1 8) token: 'y'.
	x := self nextOidOf: configuration home.
	self keep: (self standInOf: x) at: stager.
	reads := self readsAt: stager.
	query := self queryOf: #isKeptImmutable with: #() reading: #() testing: { self standInOf: x. self standInOf: held } at: stager.
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	one := self deliverQuery: query to: stager.
	two := self deliverQuery: query to: stager.
	self runUntilSent: stager.
	self assert: x equals: (self publish: #publishCatalogue:of: with: #(1 8) token: 'x').
	self fault: { #releaseObservations. configuration home } asReadOnlyCopy.
	self runFor: 3000.
	first := self responseOn: one.
	second := self responseOn: two.
	self assert: first reads: true.
	self assert: second reads: true.
	self assert: first revision equals: second revision.
	self assert: reads + 1 equals: (self readsAt: stager)
]

{ #category : #tests }
TesseraJoinedQueryTest >> testJoinedQueriesWhileNothingIsPublishedShareTheFailure [
	"§7.2 L2336: 'Repeat with X not yet published when both deliveries have arrived and the request is sent: one evaluation must answer both with the failure, and the log must gain one NoOp and no observation.'"
	| stager held x query reads noOps one two |
	stager := self waitingStager.
	held := self publish: #publishCatalogue:of: with: #(1 8) token: 'y'.
	x := self nextOidOf: configuration home.
	self keep: (self standInOf: x) at: stager.
	reads := self readsAt: stager.
	noOps := self noOpsAt: stager.
	query := self queryOf: #isKeptImmutable with: #() reading: #() testing: { self standInOf: x. self standInOf: held } at: stager.
	one := self deliverQuery: query to: stager.
	two := self deliverQuery: query to: stager.
	self runFor: 3000.
	self assert: (self responseOn: one) failsWith: (self notYetPublished: x).
	self assert: (self responseOn: two) failsWith: (self notYetPublished: x).
	self assert: reads equals: (self readsAt: stager).
	self assert: noOps + 1 equals: (self noOpsAt: stager)
]

{ #category : #tests }
TesseraJoinedQueryTest >> testARetryJoinedAfterAPublicationIsAnsweredFromTheOneCompletion [
	"§7.2 L2336: 'Repeat with a mutating request that tests X in place of Q1, and its retry in place of Q2: the retry must be answered from the key's one completion, which may be Rejected(NotYetPublished).' (§6.2: 'A mutating member is answered from the completion, whatever the facts on which the completion rests.')"
	| stager held x tests one two first second |
	stager := self waitingStager.
	held := self heldSupplier.
	self publish: #publishCatalogue:of: with: #(1 8) token: 'b'.
	x := self nextOidOf: configuration home.
	self keep: (self standInOf: x) at: stager.
	tests := { self standInOf: x. self standInOf: held }.
	one := self at: stager send: #isKeptImmutable with: #() reading: #() testing: tests token: 'tested' attempt: 1.
	self runUntilAnswered: stager.
	self assert: x equals: (self publish: #publishCatalogue:of: with: #(1 8) token: 'x').
	two := self at: stager send: #isKeptImmutable with: #() reading: #() testing: tests token: 'tested' attempt: 2.
	self runFor: 10.
	self fault: { #releaseFetchesOf. held } asReadOnlyCopy.
	self runFor: 3000.
	first := self responseOn: one.
	second := self responseOn: two.
	self assert: first isRecordedAs: (self notYetPublished: x).
	self assert: second isRecordedAs: (self notYetPublished: x).
	self assert: first receipt = second receipt description: 'two receipts'
]

{ #category : #tests }
TesseraJoinedQueryTest >> testAJoinedQueryThatNoLongerFitsIsAnsweredByTheNextAttempt [
	"§7.2 L2338–L2341, 'A joined query that no longer fits' (§6.2: 'Or its admission rests on it'): at a stager whose staged-byte bound is 512 bytes, Q1 declares X for reading and a held catalogue of a third home for testing alone (heldSupplier), and returns a count of its own root. The fact that nothing is published under X is staged at one fact charge; then B publishes under X a small deeply immutable shelf holding a catalogue larger than the bound, and Q2 joins Q1. Q1 returns the count, though its evaluation never consulted X; Q2 is answered by the key's next attempt, staged afresh, Unavailable(LimitExceeded(stagedBytes)). The log gains one observation, Q1's."
	| narrow large held x query reads one two refused |
	narrow := self openStager: [ :each | each withStagedBytes: 512 places: 4 deadline: 20000 * 1000 ].
	held := self heldSupplier.
	large := self publish: #publishCatalogue:of: with: #(3 8) token: 'c'.
	x := self nextOidOf: configuration home.
	self keep: (self standInOf: x) at: narrow.
	reads := self readsAt: narrow.
	query := self queryOf: #countOf: with: { 'widget' } reading: { self standInOf: x } testing: { self standInOf: held } at: narrow.
	one := self deliverQuery: query to: narrow.
	self runUntilAnswered: narrow.
	self assert: x equals: (self publish: #publishShelfHolding: with: { self standInOf: large } token: 'x').
	two := self deliverQuery: query to: narrow.
	self runFor: 10.
	self fault: { #releaseFetchesOf. held } asReadOnlyCopy.
	self runFor: 3000.
	self assert: (self responseOn: one) reads: 2.
	refused := self responseOn: two.
	self assert: (refused notNil and: [ refused kind = #unavailable ]) description: 'not unavailable: ' , refused printString.
	self assert: #'LimitExceeded(stagedBytes)' equals: refused text.
	self assert: reads + 1 equals: (self readsAt: narrow)
]

{ #category : #tests }
TesseraJoinedQueryTest >> testAJoinedQueryThatDeclaresTheObjectForTestingAloneIsServedByTheOneEvaluation [
	"§7.2 L2341: 'Repeat with X declared for testing alone and never tested: its fact counts one fact charge either way, and one evaluation must answer both deliveries with the constant.'"
	| narrow large held x query reads one two first second |
	narrow := self openStager: [ :each | each withStagedBytes: 512 places: 4 deadline: 20000 * 1000 ].
	held := self heldSupplier.
	large := self publish: #publishCatalogue:of: with: #(3 8) token: 'c'.
	x := self nextOidOf: configuration home.
	self keep: (self standInOf: x) at: narrow.
	reads := self readsAt: narrow.
	query := self queryOf: #countOf: with: { 'widget' } reading: #() testing: { self standInOf: x. self standInOf: held } at: narrow.
	one := self deliverQuery: query to: narrow.
	self runUntilAnswered: narrow.
	self assert: x equals: (self publish: #publishShelfHolding: with: { self standInOf: large } token: 'x').
	two := self deliverQuery: query to: narrow.
	self runFor: 10.
	self fault: { #releaseFetchesOf. held } asReadOnlyCopy.
	self runFor: 3000.
	first := self responseOn: one.
	second := self responseOn: two.
	self assert: first reads: 2.
	self assert: second reads: 2.
	self assert: first revision equals: second revision.
	self assert: reads + 1 equals: (self readsAt: narrow)
]

{ #category : #helpers }
TesseraJoinedQueryTest >> heldSupplier [
	"A catalogue of a third home, C, whose fetches the world holds (#holdFetchesOf) until a test releases them (#releaseFetchesOf): the second dependency that a query still stages while the observation of X at B is answered — B's own objects would be fetched first, since a staging awaits a home only once it knows of nothing more to fetch from it (§1.2 rule 5). Its OID."
	| supplier oid |
	supplier := self openStager: [ :each | each ].
	oid := (self submit: #publishCatalogue:of: with: #(1 8) at: supplier token: 'held') result oid.
	self runFor: 1000.
	self fault: { #holdFetchesOf. oid } asReadOnlyCopy.
	^ oid
]

{ #category : #helpers }
TesseraJoinedQueryTest >> keepHolderAt: aStager [
	"A catalogue of B of three entries and a holder of B that holds it (TesseraShopFixture publishShelfHolding:), the holder kept at aStager's root (keep:at:): stand-ins of both, { holder. catalogue }, which a query that sums the catalogue's labels through the holder reads (TesseraShopFixture sumOfKept, 6)."
	| catalogue holder |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'a'.
	holder := self publish: #publishShelfHolding: with: { self standInOf: catalogue } token: 'h'.
	self keep: (self standInOf: holder) at: aStager.
	^ { self standInOf: holder. self standInOf: catalogue }
]
