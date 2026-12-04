"Several groups in one simulated world (TM5's slice 5c; T50, a gate configuration beyond P0-default-22's one group): two groups of three voters on the same three machines (groupCount), the shop fixture of Tessera-Homes-Tests at the root of a home in each. setUp opens the case's home in the first group, then a second (second, its root secondRoot, a stand-in of it secondTarget) in the second group, whose staging deadline is one second, so that a staging that nothing answers ends within a run of the cases. The cases: each group elects its own leader and runs its own homes, which the static directory places; a staging at the second group's home reaches the first group's replicas, whose machines sign as replicas of either group; a staging from a group that does not answer ends at its deadline unstaged while the staging home's group goes on committing, a restarted group's replicas answer that nothing is published until its leader has committed an entry of its term, and then the key commits (the ground of §7.2's cases of a group that does not answer, L2248, which TM5's slice 5d runs); and a home of a group the world does not host is not opened.

Awaiting the first home (TM5's slices 5e2 to 5e3c): a request for observations whose channel closes goes to the group's next leader; a fetch that a lagging supplier declines goes to another supplier (L2269), and with the answer just before the deadline the attempt gives up its place keeping the answer and is staged again (L2269's repeat). Where the first home's entries are slower than the deadline (the world's #slowAcks) or its group has lost its quorum, an attempt at a home of the second group gives up its place at its deadline and waits at its position: a key behind it that declares the second home's object commits meanwhile (L2302), it takes the first place that frees once the answer comes, within one deadline (L2254), on a full queue the one with the latest position gives way to a delivery the home can serve (L2282–L2283), and a session closed meanwhile ends it, answered ClosedSession by an observation (L2285–L2286). Those cases open homes of the second group of their own (deliver:toSecondGroupHome:, askSecondGroupHome:selector:)."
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
	"§1.2 rules 4 and 6 across groups (T50; TM5's slice 5c; the ground of §7.2's cases of a group that does not answer, L2248): with every voter of the first group down, a request at the second group's home that declares the first home's catalogue ends at its staging deadline as NotAdmitted(UnstagedDependency), with no evaluation, while the second group goes on committing what declares nothing. Restarted, the first group elects a leader, but its replicas apply nothing until that leader commits an entry of its term (§2.1), so they answer the fetch that nothing is published. Since slice 5e2 that decides nothing (§1.2 rule 5; §7.2 L2269: no attempt ends with UnstagedDependency while the home's leader answers): the retry awaits an observation of publication at the first home, whose leader makes itself ready to make it; the answer shows the catalogue published, the fetch made again names its revision, a replica that lags it declines and the next supplier is asked (slice 5e2b), and the retry stages the catalogue and commits. A later request at the first home commits, and a further retry under the same key is answered by the completion."
	| catalogue refused other early report served retry |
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
	self assert: (early notNil and: [ early isCommitted ]) description: 'the retry did not await the first home: ' , early printString.
	self assert: early result equals: 6.
	report := (((world request: #homeOf:home: with: (self leaderOfGroup: 2) with: second home) observation value) request: #requesterReport) observation value.
	self assert: 1 <= report first description: 'no observation was asked: ' , report printString.
	served := self submit: (self attempt: #stock:count: with: { 'gadget'. 1 } token: 'b1' session: bob attempt: 1) at: self leader.
	self assert: (served notNil and: [ served isCommitted ]) description: 'the first group did not serve: ' , served printString.
	self runFor: 1000.
	retry := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } token: 'g3' attempt: 3).
	self assert: (retry notNil and: [ retry isCommitted ]) description: 'the retry was not answered by the completion: ' , retry printString.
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

{ #category : #tests }
TesseraSeveralGroupsTest >> testAFetchALaggingSupplierDeclinesGoesToAnotherSupplier [
	"§7.2 L2269; §1.2 rule 5, 'After an answer shows an OID published' (TM5's slice 5e2b): the first home's catalogue is committed while its group's voter on the stager's machine is cut off, and so lags it. The second home's attempt that declares the catalogue fetches it there first, finds nothing published and awaits the first home; the answer shows it published, and the fetch made again names the answer's revision, which the lagging replica declines, so the next supplier is asked. The key commits, following §1.1.4; the attempt awaits the first home once, and no lagging replica answers the fetch from its state. The fetches for reading are told from the staging's probe, a fetch of limit zero (rule 8), by their limit."
	| machine var lagging others catalogue response suppliers report |
	machine := (self leaderOfGroup: 2) - 1 \\ 3 + 1.
	self leader = machine ifTrue: [
		self fault: { #crash. machine } asReadOnlyCopy.
		self runFor: 3000.
		self fault: { #restart. machine } asReadOnlyCopy.
		self runFor: 3000 ].
	self deny: self leader = machine description: 'the first group''s leader is still on the stager''s machine ' , machine printString.
	lagging := machine.
	others := #(1 2 3 4 5 6) reject: [ :each | each = lagging ].
	self fault: { #partition. { { lagging } asReadOnlyCopy. others asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	catalogue := self publishCatalogue.
	response := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } token: 'l1' attempt: 1).
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: response result equals: 6.
	suppliers := ((self ask: #fetchLog) select: [ :each | (each at: 2) = #fetch and: [ (each at: 5) = catalogue oid and: [ (each at: 6) > 0 ] ] ]) collect: [ :each | (each at: 4) first ].
	self assert: 3 equals: suppliers size.
	self assert: lagging equals: suppliers first.
	self assert: lagging equals: (suppliers at: 2).
	self deny: (suppliers at: 3) = lagging description: 'the lagging replica was asked again: ' , suppliers printString.
	report := (((world request: #homeOf:home: with: (self leaderOfGroup: 2) with: second home) observation value) request: #requesterReport) observation value.
	self assert: #(1 1 0) equals: report
]

{ #category : #helpers }
TesseraSeveralGroupsTest >> deliver: anAttempt toSecondGroupHome: aHome [
	"Have anAttempt delivered now to the second group's leader's replica of aHome, a home of that group, without running the world; answers the queue its response comes back on (responseOn:)."
	^ self deliver: anAttempt operation: #submit: toSecondGroupHome: aHome
]

{ #category : #helpers }
TesseraSeveralGroupsTest >> askSecondGroupHome: aHome selector: aSelector [
	"aSelector asked of the second group's leader's replica of aHome, a home of that group (a report or a record, TesseraHome placeHolds or requesterReport)."
	^ (((world request: #homeOf:home: with: (self leaderOfGroup: 2) with: aHome) observation value) request: aSelector) observation value
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testAnAttemptThatAwaitsSlowEntriesGivesUpItsPlace [
	"§7.2 L2302; §1.2 rule 5, 'Not a fetch, and not bounded by the deadline'; rule 8, 'The wait for a place' (TM5's slice 5e3a): the first home's entries are slower than the staging deadline — its group's followers acknowledge 2,500 ticks late, the world's #slowAcks — while its suppliers answer fetches at once. At a home of the second group with one staging place, a key that declares an OID of the first home under which nothing is published finds it unpublished, awaits the first home, and at its deadline gives up its place and waits at its position, its hold recorded #awaitingPublication. A key queued behind it that declares a small object of the second home takes the place, is staged and commits while the first still waits; the first is recorded Rejected(NotYetPublished) once the answer has arrived, in a pass of its own."
	| published small narrow root target unused leader first second waiting firstResponse secondResponse holds |
	published := self submitToSecond: (self atSecond: #publishCatalogue:of: with: #(1 8) reading: #() token: 'c1' attempt: 1).
	self assert: (published notNil and: [ published isCommitted ]) description: 'not published: ' , published printString.
	small := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: published result oid timeline: 1.
	narrow := (self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 1 deadline: 1000000.
	root := self openHome: narrow.
	target := RemoteStandIn for: (Smalltalk at: self rootClass) oid: root oid timeline: 1.
	unused := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (self unusedOidOf: configuration home) timeline: 1.
	leader := self leader.
	(#(1 2 3) reject: [ :each | each = leader ]) do: [ :each | self fault: { #slowAcks. each. 2500 } asReadOnlyCopy ].
	first := self deliver: (Tessera attemptOn: target reading: { unused } testing: #() requestId: (alice requestId: 'w1') send: #labelOf: withArguments: { unused } attempt: 1) toSecondGroupHome: narrow home.
	self runFor: 1500.
	second := self deliver: (Tessera attemptOn: target reading: { small } testing: #() requestId: (alice requestId: 'w2') send: #sumOfLabelsIn: withArguments: { small } attempt: 1) toSecondGroupHome: narrow home.
	self runFor: 600.
	secondResponse := self responseOn: second.
	self assert: (secondResponse notNil and: [ secondResponse isCommitted ]) description: 'the key behind it waited for the first home: ' , secondResponse printString.
	self assert: 1 equals: secondResponse result.
	waiting := self responseOn: first.
	self assert: waiting isNil description: 'answered before the first home''s observation: ' , waiting printString.
	self runFor: 6000.
	firstResponse := self responseOn: first.
	self assert: firstResponse isRecordedAs: (self unpublished: #NotYetPublished oid: unused oid home: configuration home position: (self publicationRevisionsOf: configuration home) last).
	holds := self askSecondGroupHome: narrow home selector: #placeHolds.
	self assert: 1 equals: (holds count: [ :each | (each at: 6) = #awaitingPublication ]).
	self assert: 3 equals: holds size
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testBackFromAwaitingPublicationTakesTheFirstPlaceThatFrees [
	"§7.2 L2254, 'Back from awaiting publication'; §1.2 rule 5; rule 8, 'The wait for a place' (TM5's slice 5e3a): at a home of the second group with one staging place, the earliest attempt declares an OID of the first home under which nothing is published, and does not send to it; the first home's entries are slower than the deadline (#slowAcks), so the attempt gives up its place at its deadline to await publication. A younger attempt takes the place and fetches from a supplier slower than the deadline (#slowSupplier). Then the first home's entries are fast again, and its observation answers at once. The earliest attempt waits at its position, is given the place when the younger's deadline frees it, stages and commits. Its wait for a place is more than nothing and no more than one staging deadline, though no attempt is ahead of it; the transcript reports the wait and the bound."
	| published slowObject narrow root target unused leader followers earliest younger committed holds staged waited |
	published := self submitToSecond: (self atSecond: #publishCatalogue:of: with: #(3 8) reading: #() token: 'c1' attempt: 1).
	self assert: (published notNil and: [ published isCommitted ]) description: 'not published: ' , published printString.
	slowObject := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: published result oid timeline: 1.
	narrow := (self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 1 deadline: 1000000.
	root := self openHome: narrow.
	target := RemoteStandIn for: (Smalltalk at: self rootClass) oid: root oid timeline: 1.
	unused := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (self unusedOidOf: configuration home) timeline: 1.
	leader := self leader.
	followers := #(1 2 3) reject: [ :each | each = leader ].
	followers do: [ :each | self fault: { #slowAcks. each. 5000 } asReadOnlyCopy ].
	earliest := self deliver: (Tessera attemptOn: target reading: { unused } testing: #() requestId: (alice requestId: 'e1') send: #stock:count: withArguments: { 'widget'. 1 } attempt: 1) toSecondGroupHome: narrow home.
	self runFor: 1100.
	self assert: ((self askSecondGroupHome: narrow home selector: #placeHolds) anySatisfy: [ :each | (each at: 6) = #awaitingPublication ]) description: 'the earliest attempt kept its place past its deadline'.
	self fault: { #slowSupplier. self leaderOfGroup: 2. second home. 5000. 0 } asReadOnlyCopy.
	younger := self deliver: (Tessera attemptOn: target reading: { slowObject } testing: #() requestId: (alice requestId: 'y1') send: #sumOfLabelsIn: withArguments: { slowObject } attempt: 1) toSecondGroupHome: narrow home.
	self runFor: 50.
	followers do: [ :each | self fault: { #slowAcks. each. 0 } asReadOnlyCopy ].
	self runFor: 3000.
	committed := self responseOn: earliest.
	self assert: (committed notNil and: [ committed isCommitted ]) description: 'the earliest attempt did not come back: ' , committed printString.
	self assert: ((self responseOn: younger) ifNil: [ false ] ifNotNil: [ :response | response kind = #notAdmitted ]) description: 'the younger attempt was not ended at its deadline'.
	holds := self askSecondGroupHome: narrow home selector: #placeHolds.
	staged := holds detect: [ :each | (each at: 6) = #staged ].
	waited := (staged at: 3) - (staged at: 2).
	Transcript show: 'back from awaiting publication: given a place after ' , (waited // 1000) printString , ' ms, the bound ' , (narrow stagingDeadline // 1000) printString , ' ms (1 place, the younger pass on a supplier slower than the deadline)'; cr.
	self assert: waited > 0 description: 'no wait: the place was free'.
	self assert: waited <= narrow stagingDeadline description: 'waited past one deadline: ' , waited printString
]

{ #category : #helpers }
TesseraSeveralGroupsTest >> deliver: aRequest operation: anOperation toSecondGroupHome: aHome [
	"Have aRequest delivered now as anOperation (#submit:, #query:, #lookUp:, #closeSession:) to the second group's leader's replica of aHome, a home of that group, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { aRequest. anOperation. self leaderOfGroup: 2. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraSeveralGroupsTest >> loseFirstGroupsQuorumKeepingTheSupplierOf: aNode [
	"The first group loses its quorum (§7.2 L2282, L2285: 'B lose its quorum while one follower of B still answers fetches'): two of its three voters crash, and the one left is the voter on the machine of aNode, a voter of the second group, so that a staging at aNode's replicas fetches from it first (TesseraWorld fetch:home:token:supplier:replica:incarnation:). Answers the voter left."
	| kept |
	kept := (world request: #machineOf: with: aNode) observation value.
	(#(1 2 3) reject: [ :each | each = kept ]) do: [ :each | self fault: { #crash. each } asReadOnlyCopy ].
	^ kept
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testAQueueFullOfAttemptsThatWaitGivesWay [
	"§7.2 L2282–L2283; §6.2, 'A full queue' (TM5's slice 5e3b): the first home loses its quorum while one follower still answers fetches. At a home of the second group whose attempt queue has five positions, five keys each declare a distinct OID of the first home under which nothing is published, and each gives up its place at its deadline to await publication. Then a request that declares nothing, a strict read of the home's own state, a status lookup and a request that declares an object of the second home arrive at once: each is given a position and decided, none refused QueueFull. Each that finds the queue full ends the awaiting attempt with the latest position, NotAdmitted(QueueFull), recording nothing: the attempts ended are the latest ones, and the earliest keeps its position, still unanswered."
	| published small full root target last waiting plain read lookup declaring ended held |
	published := self submitToSecond: (self atSecond: #publishCatalogue:of: with: #(1 8) reading: #() token: 'c1' attempt: 1).
	self assert: (published notNil and: [ published isCommitted ]) description: 'not published: ' , published printString.
	small := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: published result oid timeline: 1.
	full := ((self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 5 deadline: 1000000) withQueueOf: 5 groupsOf: 4.
	root := self openHome: full.
	target := RemoteStandIn for: (Smalltalk at: self rootClass) oid: root oid timeline: 1.
	last := TesseraOids serialOf: (self unusedOidOf: configuration home).
	self loseFirstGroupsQuorumKeepingTheSupplierOf: (self leaderOfGroup: 2).
	waiting := (1 to: 5) collect: [ :i | | unused |
		unused := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (TesseraOids oidOfHome: configuration home serial: last - i + 1) timeline: 1.
		self deliver: (Tessera attemptOn: target reading: { unused } testing: #() requestId: (alice requestId: 'w' , i printString) send: #labelOf: withArguments: { unused } attempt: 1) toSecondGroupHome: full home ].
	self runFor: 1500.
	self assert: 5 equals: ((self askSecondGroupHome: full home selector: #placeHolds) count: [ :each | (each at: 6) = #awaitingPublication ]).
	self assert: (waiting allSatisfy: [ :each | (self responseOn: each) isNil ]) description: 'an awaiting attempt was answered before the queue filled'.
	plain := self deliver: (Tessera attemptOn: target reading: #() testing: #() requestId: (alice requestId: 'n1') send: #stock:count: withArguments: { 'widget'. 1 } attempt: 1) toSecondGroupHome: full home.
	read := self deliver: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: #countOf:) arguments: #('widget') declared: #())) operation: #query: toSecondGroupHome: full home.
	lookup := self deliver: (Tessera attemptOn: target reading: #() testing: #() requestId: (alice requestId: 'l1') send: #stock:count: withArguments: { 'widget'. 1 } attempt: 1) operation: #lookUp: toSecondGroupHome: full home.
	declaring := self deliver: (Tessera attemptOn: target reading: { small } testing: #() requestId: (alice requestId: 'd1') send: #sumOfLabelsIn: withArguments: { small } attempt: 1) toSecondGroupHome: full home.
	self runFor: 2000.
	{ plain. read. lookup. declaring } with: #('declaring nothing' 'the strict read' 'the lookup' 'declaring the second home''s object') do: [ :each :name | | response |
		response := self responseOn: each.
		self assert: response notNil description: name , ' was not decided'.
		self deny: (response kind = #notAdmitted or: [ response kind = #unavailable ]) description: name , ' was refused: ' , response printString ].
	ended := (waiting collect: [ :each | self responseOn: each ]) asArray.
	held := ended indexOf: (ended detect: [ :each | each notNil ] ifNone: [ nil ]).
	self assert: held > 1 description: 'no awaiting attempt gave way, or the earliest did'.
	(ended copyFrom: held to: 5) do: [ :each |
		self assert: (each notNil and: [ each kind = #notAdmitted ]) description: 'an attempt later than one that gave way did not: ' , each printString.
		self assert: each text equals: #QueueFull ].
	(ended copyFrom: 1 to: held - 1) do: [ :each | self assert: each isNil description: 'an earlier awaiting attempt lost its position: ' , each printString ]
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testASessionThatClosesDuringAWaitEndsTheAttempt [
	"§7.2 L2285–L2286; §6.2, 'When a session closes' (TM5's slice 5e3c): a key K of Bob's session at the second home declares an OID of the first home under which nothing is published; the first home loses its quorum while one follower still answers fetches, so K awaits publication, gives up its place at its deadline and waits at its position, and the first home never recovers. A retry of K joins it. Bob's session is closed at the second home, on the identity authority's certification, and Bob keeps retrying K, sending no status lookup. K never runs: once the closure is applied, the waiting attempt and the retry joined to it are answered ClosedSession by an observation at the second home, while the first home still has no leader, and a retry after the closure joins no attempt in progress — it is answered ClosedSession as well."
	| unused key first joined certification closed late |
	unused := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (self unusedOidOf: configuration home) timeline: 1.
	key := [ :attempt | Tessera attemptOn: secondTarget reading: { unused } testing: #() requestId: (bob requestId: 'k1') send: #labelOf: withArguments: { unused } attempt: attempt ].
	self loseFirstGroupsQuorumKeepingTheSupplierOf: (self leaderOfGroup: 2).
	first := self deliver: (key value: 1) toSecondGroupHome: second home.
	self runFor: 1500.
	self assert: ((self askSecondGroupHome: second home selector: #placeHolds) anySatisfy: [ :each | (each at: 6) = #awaitingPublication ]) description: 'K did not come to await publication'.
	joined := self deliver: (key value: 2) toSecondGroupHome: second home.
	self runFor: 100.
	self assert: (self responseOn: first) isNil description: 'K was answered before the closure'.
	certification := (authority request: #closeSession:requestedBy: with: bob session with: bob caller) observation value.
	closed := self deliver: (TesseraSessionClose session: bob session requester: nil statement: certification) operation: #closeSession: toSecondGroupHome: second home.
	self runFor: 1000.
	self assert: (self responseOn: closed) kind equals: #closed.
	self assert: (self responseOn: first) kind equals: #closedSession.
	self assert: (self responseOn: joined) kind equals: #closedSession.
	late := self deliver: (key value: 3) toSecondGroupHome: second home.
	self runFor: 1000.
	self assert: (self responseOn: late) kind equals: #closedSession.
	self assert: (world request: #leadersOfGroup: with: 1) observation value isEmpty description: 'the first home recovered during the wait'
]

{ #category : #tests }
TesseraSeveralGroupsTest >> testAnAnswerJustBeforeTheDeadlineIsKeptAndStagedAgain [
	"§7.2 L2269's repeat; §1.2 rule 5, 'Not a fetch, and not bounded by the deadline' (TM5's slice 5e3a): as in testAFetchALaggingSupplierDeclinesGoesToAnotherSupplier, the catalogue commits while the first group's voter on the stager's machine is cut off. Then the first group's entries take 900 ticks longer (#slowAcks), so that the observation answers just before the staging deadline of 1,000, and the next supplier's answer takes 150 ticks longer (#slowSupplier), too late for the fetch that follows the answer to finish within it. The attempt does not end UnstagedDependency: at its deadline it gives up its place keeping the answer (its hold #answerKept), is staged again under a new deadline, its fetch naming the answer's revision — the lagging replica declines it again —, and commits in that attempt, one observation asked."
	| machine lagging next others catalogue response holds suppliers report |
	machine := (self leaderOfGroup: 2) - 1 \\ 3 + 1.
	self leader = machine ifTrue: [
		self fault: { #crash. machine } asReadOnlyCopy.
		self runFor: 3000.
		self fault: { #restart. machine } asReadOnlyCopy.
		self runFor: 3000 ].
	self deny: self leader = machine description: 'the first group''s leader is still on the stager''s machine ' , machine printString.
	lagging := machine.
	next := machine \\ 3 + 1.
	others := #(1 2 3 4 5 6) reject: [ :each | each = lagging ].
	self fault: { #partition. { { lagging } asReadOnlyCopy. others asReadOnlyCopy } asReadOnlyCopy } asReadOnlyCopy.
	catalogue := self publishCatalogue.
	(#(1 2 3) reject: [ :each | each = self leader ]) do: [ :each | self fault: { #slowAcks. each. 900 } asReadOnlyCopy ].
	self fault: { #slowSupplier. next. configuration home. 150. 0 } asReadOnlyCopy.
	response := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } token: 'l2' attempt: 1).
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed in the attempt: ' , response printString.
	self assert: response result equals: 6.
	holds := self askSecondGroupHome: second home selector: #placeHolds.
	self assert: #(#answerKept #staged) equals: (holds collect: [ :each | each at: 6 ]) asArray.
	suppliers := ((self ask: #fetchLog) select: [ :each | (each at: 2) = #fetch and: [ (each at: 5) = catalogue oid and: [ (each at: 6) > 0 ] ] ]) collect: [ :each | (each at: 4) first ].
	self assert: { lagging. lagging. next. lagging. next } equals: suppliers asArray.
	report := self askSecondGroupHome: second home selector: #requesterReport.
	self assert: 1 equals: report first
]
