"The ground the tests of several groups in one simulated world stand on (TM5's slice 5c; T50, a gate configuration beyond P0-default-22's one group), abstract, with no tests of its own, so that each case runs once (TesseraSeveralGroupsTest, TesseraLookupTest, TesseraObservationLoadTest, TesseraObservationRoundsTest): two groups of three voters on the same three machines (groupCount), the shop fixture of Tessera-Homes-Tests at the root of a home in each. setUp opens the case's home in the first group, then a second (second, its root secondRoot, a stand-in of it secondTarget) in the second group, whose staging deadline is one second (secondDeadlineMicros, which a case under load scales) and whose configuration a case may scale further (scaleSecond:, as TesseraObservationRoundsTest scales its queue and k), so that a staging that nothing answers ends within a run of the cases. The helpers publish the first home's catalogue (publishCatalogue), fetch from a replica of a home (fetch:at:home:, replicaOf:on:), submit or deliver at the second group's homes (atSecond:with:reading:token:attempt:, submitToSecond:, deliver:toSecondGroupHome:, deliver:operation:toSecondGroupHome:), ask the second group's leader's replica of a home for a report or a record (askSecondGroupHome:selector:), have the first group lose its quorum keeping one supplier (loseFirstGroupsQuorumKeepingTheSupplierOf:), give stand-ins of OIDs of the first home under which nothing is published (unpublishedOfB:, the top of its leader's latest allocation block), and check a key's Rejected(NotYetPublished) naming one of them (assertNotYetPublished:oid:)."
Class {
	#name : #TesseraSeveralGroupsCase,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'second', 'secondRoot', 'secondTarget' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraSeveralGroupsCase >> askSecondGroupHome: aHome selector: aSelector [
	"aSelector asked of the second group's leader's replica of aHome, a home of that group (a report or a record, TesseraHome placeHolds or requesterReport)."
	^ (((world request: #homeOf:home: with: (self leaderOfGroup: 2) with: aHome) observation value) request: aSelector) observation value
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> atSecond: aSelector with: someArguments reading: someReads token: aToken attempt: anInteger [
	"Alice's attempt anInteger of aSelector at the second home's root, its binding declaring someReads for reading (§1.2 rule 2)."
	^ Tessera attemptOn: secondTarget reading: someReads testing: #() requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: anInteger
]

{ #category : #running }
TesseraSeveralGroupsCase >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> deliver: aRequest operation: anOperation toSecondGroupHome: aHome [
	"Have aRequest delivered now as anOperation (#submit:, #query:, #lookUp:, #closeSession:) to the second group's leader's replica of aHome, a home of that group, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { aRequest. anOperation. self leaderOfGroup: 2. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> deliver: anAttempt toSecondGroupHome: aHome [
	"Have anAttempt delivered now to the second group's leader's replica of aHome, a home of that group, without running the world; answers the queue its response comes back on (responseOn:)."
	^ self deliver: anAttempt operation: #submit: toSecondGroupHome: aHome
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> fetch: anOid at: aNode home: aHome [
	"A stager's fetch of anOid from aNode's replica of aHome, through the world; the supplier's answer, or nil where none came back."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #fetch:node:home:at:replyTo: withArguments: { { anOid. TesseraProfile gateStagedBytes. 0 } asReadOnlyCopy. aNode. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 1000.
	^ self responseOn: replies
]

{ #category : #running }
TesseraSeveralGroupsCase >> groupCount [
	"Two groups on the three machines (T50)."
	^ 2
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> loseFirstGroupsQuorumKeepingTheSupplierOf: aNode [
	"The first group loses its quorum (§7.2 L2282, L2285: 'B lose its quorum while one follower of B still answers fetches'): two of its three voters crash, and the one left is the voter on the machine of aNode, a voter of the second group, so that a staging at aNode's replicas fetches from it first (TesseraWorld fetch:home:token:supplier:replica:incarnation:). Answers the voter left."
	| kept |
	kept := (world request: #machineOf: with: aNode) observation value.
	(#(1 2 3) reject: [ :each | each = kept ]) do: [ :each | self fault: { #crash. each } asReadOnlyCopy ].
	^ kept
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> publishCatalogue [
	"The first home's catalogue of three entries of eight bytes (TesseraShopFixture publishCatalogue:of:), committed in the first group and applied at its replicas: a stand-in of it."
	| response |
	response := self submit: (self attempt: #publishCatalogue:of: with: #(3 8) token: 'catalogue' session: alice attempt: 1) at: self leader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self runFor: 1000.
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: response result oid timeline: 1
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> replicaOf: aHome on: aNode [
	"aNode's replica of aHome, or nil where the voter runs none."
	^ (world request: #homeOf:home: with: aNode with: aHome) observation value
]

{ #category : #running }
TesseraSeveralGroupsCase >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraSeveralGroupsCase >> setUp [
	super setUp.
	second := self scaleSecond: ((self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: self secondDeadlineMicros).
	secondRoot := self openHome: second.
	secondTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: secondRoot oid timeline: 1
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> submitToSecond: anAttempt [
	"anAttempt delivered to the second group's leader's replica of the second home, the world run for a while; the response its caller received, or nil."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { anAttempt. #submit:. self leaderOfGroup: 2. second home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	^ self responseOn: replies
]

{ #category : #running }
TesseraSeveralGroupsCase >> secondDeadlineMicros [
	"The second home's staging deadline: one second, so that a staging that nothing answers ends within a run of the cases; a case under load scales it, and reports it (TesseraObservationLoadTest)."
	^ 1000000
]

{ #category : #running }
TesseraSeveralGroupsCase >> scaleSecond: aConfiguration [
	"The second home's configuration as a case scales it further, which it reports (TesseraObservationRoundsTest: its queue's positions and k); unchanged here."
	^ aConfiguration
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> unpublishedOfB: aCount [
	"aCount stand-ins of OIDs of B, the first home, under which nothing is published: the top serials of its leader's latest allocation block, which no turn of the run takes (§1.1.1; TesseraObservationLoadTest, TesseraObservationRoundsTest)."
	| blocks last |
	blocks := (((self ask: #committedLog) select: [ :each | each home = configuration home ]) collect: [ :each | TesseraTce decode: each payload ]) select: [ :each | each first = 68 ].
	last := blocks last at: 5.
	^ (0 to: aCount - 1) collect: [ :each | RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (TesseraOids oidOfHome: configuration home serial: last - each) timeline: 1 ]
]

{ #category : #helpers }
TesseraSeveralGroupsCase >> assertNotYetPublished: aResponse oid: anOid [
	"aResponse records Rejected(NotYetPublished) naming anOid, B — the first home — and the revision of one of B's observations (§1.2 rule 5; R7): a first attempt's outcome, never NotAdmitted(UnstagedDependency)."
	| revisions |
	self assert: (aResponse notNil and: [ aResponse isRejected ]) description: 'not rejected: ' , aResponse printString.
	revisions := self publicationRevisionsOf: configuration home.
	self assert: (revisions anySatisfy: [ :each | aResponse outcome = (TesseraTce encode: (self unpublished: #NotYetPublished oid: anOid home: configuration home position: each)) ]) description: 'another rejection: ' , aResponse outcomeRecord printString
]
