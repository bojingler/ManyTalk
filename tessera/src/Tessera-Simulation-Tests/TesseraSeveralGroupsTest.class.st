"Several groups in one simulated world (TM5's slice 5c; T50, a gate configuration beyond P0-default-22's one group): two groups of three voters on the same three machines (groupCount), the shop fixture of Tessera-Homes-Tests at the root of a home in each. setUp opens the case's home in the first group, then a second (second, its root secondRoot, a stand-in of it secondTarget) in the second group, whose staging deadline is one second, so that a staging that nothing answers ends within a run of the cases. The cases: each group elects its own leader and runs its own homes, which the static directory places; a staging at the second group's home reaches the first group's replicas, whose machines sign as replicas of either group; a staging from a group that does not answer ends at its deadline unstaged while the staging home's group goes on committing, a restarted group's replicas answer that nothing is published until its leader has committed an entry of its term, and then the key commits (the ground of §7.2's cases of a group that does not answer, L2248, which TM5's slice 5d runs); and a home of a group the world does not host is not opened."
Class {
	#name : #TesseraSeveralGroupsTest,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'second', 'secondRoot', 'secondTarget' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraSeveralGroupsTest >> atSecond: aSelector with: someArguments reading: someReads token: aToken attempt: anInteger [
	"Alice's attempt anInteger of aSelector at the second home's root, its binding declaring someReads for reading (§1.2 rule 2)."
	^ Tessera attemptOn: secondTarget reading: someReads testing: #() requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: anInteger
]

{ #category : #running }
TesseraSeveralGroupsTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
]

{ #category : #helpers }
TesseraSeveralGroupsTest >> fetch: anOid at: aNode home: aHome [
	"A stager's fetch of anOid from aNode's replica of aHome, through the world; the supplier's answer, or nil where none came back."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #fetch:node:home:at:replyTo: withArguments: { { anOid. TesseraProfile gateStagedBytes. 0 } asReadOnlyCopy. aNode. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 1000.
	^ self responseOn: replies
]

{ #category : #running }
TesseraSeveralGroupsTest >> groupCount [
	"Two groups on the three machines (T50)."
	^ 2
]

{ #category : #helpers }
TesseraSeveralGroupsTest >> publishCatalogue [
	"The first home's catalogue of three entries of eight bytes (TesseraShopFixture publishCatalogue:of:), committed in the first group and applied at its replicas: a stand-in of it."
	| response |
	response := self submit: (self attempt: #publishCatalogue:of: with: #(3 8) token: 'catalogue' session: alice attempt: 1) at: self leader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self runFor: 1000.
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: response result oid timeline: 1
]

{ #category : #helpers }
TesseraSeveralGroupsTest >> replicaOf: aHome on: aNode [
	"aNode's replica of aHome, or nil where the voter runs none."
	^ (world request: #homeOf:home: with: aNode with: aHome) observation value
]

{ #category : #running }
TesseraSeveralGroupsTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraSeveralGroupsTest >> setUp [
	super setUp.
	second := (self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: 1000000.
	secondRoot := self openHome: second.
	secondTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: secondRoot oid timeline: 1
]

{ #category : #helpers }
TesseraSeveralGroupsTest >> submitToSecond: anAttempt [
	"anAttempt delivered to the second group's leader's replica of the second home, the world run for a while; the response its caller received, or nil."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { anAttempt. #submit:. self leaderOfGroup: 2. second home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 3000.
	^ self responseOn: replies
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testAGroupThatDoesNotAnswerLeavesTheStagingUnstaged [
	"§1.2 rules 4 and 6 across groups (T50; TM5's slice 5c; the ground of §7.2's cases of a group that does not answer, L2248): with every voter of the first group down, a request at the second group's home that declares the first home's catalogue ends at its staging deadline as NotAdmitted(UnstagedDependency), with no evaluation, while the second group goes on committing what declares nothing. Restarted, the first group elects a leader, but its replicas apply nothing until that leader commits an entry of its term (§2.1: a home's leader becomes ready at the first delivery that needs it), so they answer the fetch that nothing is published, and the retry is refused again; once a request at the first home has made its leader ready, the next retry under the same key stages the catalogue and commits."
	| catalogue refused other early served retry |
	catalogue := self publishCatalogue.
	#(1 2 3) do: [ :each | self fault: { #crash. each } asReadOnlyCopy ].
	refused := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } token: 'g3' attempt: 1).
	self assert: (refused notNil and: [ refused kind = #notAdmitted ]) description: 'not refused: ' , refused printString.
	self assert: refused text equals: #UnstagedDependency.
	other := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 2 } reading: #() token: 'g4' attempt: 1).
	self assert: (other notNil and: [ other isCommitted ]) description: 'the second group stopped: ' , other printString.
	#(1 2 3) do: [ :each | self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: 3000.
	early := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } token: 'g3' attempt: 2).
	self assert: (early notNil and: [ early kind = #notAdmitted and: [ early text = #UnstagedDependency ] ]) description: 'staged from replicas that applied nothing: ' , early printString.
	served := self submit: (self attempt: #stock:count: with: { 'gadget'. 1 } token: 'b1' session: bob attempt: 1) at: self leader.
	self assert: (served notNil and: [ served isCommitted ]) description: 'the first group did not serve: ' , served printString.
	self runFor: 1000.
	retry := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } token: 'g3' attempt: 3).
	self assert: (retry notNil and: [ retry isCommitted ]) description: 'the retry did not commit: ' , retry printString.
	self assert: retry result equals: 6
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testAHomeOfAGroupTheWorldDoesNotHostIsNotOpened [
	"§1.1.2 (TM5's slice 5c): a home whose configuration names a group the world does not host is not opened, and the directory does not record it."
	self assert: (self openHome: (self newHomeConfigurationInGroup: 'group-sim-3' utf8Encoded)) equals: #otherGroup.
	self assert: (self ask: #directory) size equals: 2
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testAStagingReachesTheReplicasOfAnotherGroup [
	"§1.2 rules 3 to 5 across groups (T50; TM5's slice 5c): a request at the second group's home that declares the first home's catalogue for reading is staged from the first group's replica on the stager's machine, verified as a statement of the first group, and its turn reads the staged copy. A machine signs as a replica of each group whose voter it runs, with one credential: a fetch from its first-group voter is a statement of group 1, one from its second-group voter of group 2, and both verify under that credential."
	| catalogue sum machine fact bundle credential floor |
	catalogue := self publishCatalogue.
	sum := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } token: 'g2' attempt: 1).
	self assert: (sum notNil and: [ sum isCommitted ]) description: 'not committed: ' , sum printString.
	self assert: sum result equals: 6.
	machine := (self leaderOfGroup: 2) - 3.
	bundle := self fetch: catalogue oid at: machine home: configuration home.
	fact := self fetch: secondRoot oid at: machine + 3 home: second home.
	self assert: (TesseraStatement fromSigned: bundle statement) subject equals: { 1. configuration home. 1 }.
	self assert: (TesseraStatement fromSigned: fact statement) subject equals: { 1. second home. 2 }.
	credential := (world request: #supplierCredentialOf:home: withArguments: { machine. configuration home } asReadOnlyCopy) observation value.
	self assert: credential identity equals: (world request: #supplierCredentialOf:home: withArguments: { machine + 3. second home } asReadOnlyCopy) observation value identity.
	floor := TesseraFloor fromSigned: configuration floor.
	self assert: ((TesseraStatement fromSigned: bundle statement) verifiedWith: TesseraOpenSuite open signer: credential floor: floor roleKind: 1) position equals: bundle revision.
	self assert: ((TesseraStatement fromSigned: fact statement) verifiedWith: TesseraOpenSuite open signer: credential floor: floor roleKind: 1) position equals: fact revision
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testEachGroupRunsItsOwnHomesUnderItsOwnLeader [
	"T50 (TM5's slice 5c): two groups of three on the same three machines elect a leader each, among their own voters; the static directory places each home in the group its configuration names (§1.1.2's second step), only the voters of that group run a replica of it, and a request at the second group's home commits there."
	| names entries response |
	names := self ask: #groupNames.
	self assert: names size equals: 2.
	self assert: (#(1 2 3) includes: (self leaderOfGroup: 1)).
	self assert: (#(4 5 6) includes: (self leaderOfGroup: 2)).
	entries := self ask: #directory.
	self assert: entries size equals: 2.
	self assert: (entries first at: 1) equals: configuration home.
	self assert: (entries first at: 2) equals: names first.
	self assert: (entries last at: 1) equals: second home.
	self assert: (entries last at: 2) equals: names last.
	self assert: (self replicaOf: second home on: 1) isNil.
	self assert: (self replicaOf: second home on: 4) notNil.
	self assert: (self replicaOf: configuration home on: 4) isNil.
	response := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 2 } reading: #() token: 'g1' attempt: 1).
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testARequestWhoseChannelClosesGoesToTheNextLeader [
	"§2.3 'One request at a time from a staging home'; §1.2 rule 5, 'When the observation cannot be had' (TM5's slice 5e2): the second home's attempt awaits the first home, whose group's leader, cut off from its group, cannot commit an observation; when that leader's voter crashes, the request's channel closes (or the leader redirects it), the stager sends the request again, and the first group's next leader answers it, the OID of the earlier term's block now spent: the key is recorded Rejected(ObjectGone) at that leader's observation."
	| unused standIn old others replies var waited response log |
	unused := self unusedOidOf: configuration home.
	standIn := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: unused timeline: 1.
	old := self leader.
	others := #(1 2 3 4 5 6) reject: [ :each | each = old ].
	self fault: { #partition. { { old } asReadOnlyCopy. others asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { self atSecond: #labelOf: with: { standIn } reading: { standIn } token: 'c1' attempt: 1. #submit:. self leaderOfGroup: 2. second home. self now. replies reference } asReadOnlyCopy) observation value.
	waited := 0.
	[ ((self ask: #observationLog) noneSatisfy: [ :each | (each at: 2) = #request ]) and: [ waited < 500 ] ] whileTrue: [
		self runFor: 1.
		waited := waited + 1 ].
	self runFor: 20.
	self fault: { #crash. old } asReadOnlyCopy.
	self fault: { #heal } asReadOnlyCopy.
	self runFor: 4000.
	response := self responseOn: replies.
	self assert: response isRecordedAs: (self unpublished: #ObjectGone oid: unused home: configuration home position: (self publicationRevisionsOf: configuration home) last).
	log := self ask: #observationLog.
	self assert: 2 <= (log count: [ :each | (each at: 2) = #request ]) description: 'the request was not sent again: ' , log printString.
	self assert: 1 <= ((((world request: #homeOf:home: with: (self leaderOfGroup: 2) with: second home) observation value) request: #requesterReport) observation value at: 3)
]
