"Staging of declared dependencies on a simulated group of three with two homes (TESSERA §1.2 rules 3 to 8; TM5's slice 5b, T49, T50), the shop fixture of Tessera-Homes-Tests at the root of both: setUp opens the case's home, then a second (second, its root secondRoot, a stand-in of it secondTarget), as TesseraSeveralHomesTest does. Slice 5b2, the supplier: a stager's fetch reaches a replica of the fetched object's home through the world (TesseraWorld fetch:node:home:at:replyTo:) — a follower answers it from its applied state —, the replica's machine signs the answer (a statement of type 14 that verifies for its credential as a replica of the group, edition 18 R9.3), and the history, which records what callers sent and received, notes none of it; only a replica of the object's own home supplies it, another home's replica on the same voter declining. The supplier's answers themselves are TesseraSupplierTest's. Slice 5b3, staging at the leader: a request at the second home (atSecond:with:reading:testing:token:, submitToSecond:, deliverToSecond:) that declares the first home's catalogue for reading is staged — fetched from the leader's own replica of the first home, verified, its members staged — and admitted; a mutable object declared for reading and an object declared for testing alone are staged as facts; an OID under which nothing is published ends the attempt NotAdmitted(UnstagedDependency) until the observations of publication (slice 5e); and more attempts than staging places all wait their turn and are admitted. Slice 5b3b, the bound and the deadline, at a further home whose configuration scales them (openStager:, at:send:with:reading:testing:token:, deliver:toHome:): a verified size past a bound of 512 bytes is refused NotAdmitted(LimitExceeded(stagedBytes)); a deadline shorter than a fetch's way there and back ends the staging NotAdmitted(UnstagedDependency), answered once, its late reply discarded; and with the leader's replica of the first home silenced (the world's fault #silenceSupplier), an attempt holds the one staging place only until its deadline, an attempt that declares nothing is served behind it at once, and the attempt that waited for the place is then staged and admitted. Slice 5b4, the turn reads what was staged (publishCatalogue, assert:rejects:): a turn that reads the declared catalogue reads its staged copy and what it reaches, and an entry it answers is the first home's live reference; a read of the first home's mutable root declared for reading is Rejected(CrossHomeTransaction), a read of the catalogue declared for testing alone or not at all Rejected(UndeclaredRead), each naming the object, and a retry answers the same; the flag test is answered from what was staged; an entry kept in a field is its stored reference, which a later turn reads where its request declares the catalogue; a store into the staged catalogue is Rejected(ImmutabilityViolation); and a frozen graph that holds an object of another home takes its flag from what was staged."
Class {
	#name : #TesseraStagingTest,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'second', 'secondRoot', 'secondTarget' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraStagingTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture #TesseraCrateFixture)
]

{ #category : #helpers }
TesseraStagingTest >> fetch: anOid limit: aLimit at: aNode [
	"A stager's fetch of anOid from aNode's replica of the first home (fetch:limit:at:home:)."
	^ self fetch: anOid limit: aLimit at: aNode home: configuration home
]

{ #category : #helpers }
TesseraStagingTest >> follower [
	^ (#(1 2 3) reject: [ :each | each = self leader ]) first
]

{ #category : #helpers }
TesseraStagingTest >> publish: aSelector with: someArguments token: aToken [
	"Alice's request of aSelector at the first home's root, delivered to the leader; answers the OID of the object its result references."
	| response |
	response := self submit: (self attempt: aSelector with: someArguments token: aToken session: alice attempt: 1) at: self leader.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	^ response result oid
]

{ #category : #running }
TesseraStagingTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraStagingTest >> setUp [
	super setUp.
	second := self newHomeConfiguration.
	secondRoot := self openHome: second.
	secondTarget := RemoteStandIn for: (Smalltalk at: self rootClass) oid: secondRoot oid timeline: 1
]

{ #category : #tests }
TesseraStagingTest >> testAFollowerSuppliesABundleItsMachineSigns [
	"§1.2 rules 4 and 5: a follower's replica answers the fetch from its applied state with the catalogue's closure bundle, and its machine signs it — the statement names the replica's lineage, timeline, home and revision and the world's group, and verifies for the machine's credential as a replica of the group under the home's floor (§6.5.5); a fetch is no caller's invocation, and the history records none of it."
	| catalogue follower before bundle signed record |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	follower := self follower.
	before := (self ask: #history) size.
	bundle := self fetch: catalogue limit: TesseraProfile gateStagedBytes at: follower.
	self assert: bundle hasObjects.
	self assert: bundle isComplete.
	self assert: bundle members size equals: 11.
	self assert: bundle home equals: configuration home.
	self assert: (self ask: #history) size equals: before.
	signed := TesseraStatement fromSigned: bundle statement.
	self assert: signed subject equals: { 1. configuration home. 1 }.
	self assert: signed body equals: { 11. bundle itemsDigest }.
	record := signed
		verifiedWith: TesseraOpenSuite open
		signer: (world request: #supplierCredentialOf:home: withArguments: { follower. configuration home } asReadOnlyCopy) observation value
		floor: (TesseraFloor fromSigned: configuration floor)
		roleKind: 1.
	self assert: record position equals: bundle revision.
	self
		should: [ signed
			verifiedWith: TesseraOpenSuite open
			signer: (world request: #supplierCredentialOf:home: withArguments: { self leader. configuration home } asReadOnlyCopy) observation value
			floor: (TesseraFloor fromSigned: configuration floor)
			roleKind: 1 ]
		raise: TesseraTrustRefused
]

{ #category : #helpers }
TesseraStagingTest >> fetch: anOid limit: aLimit at: aNode home: aHome [
	"A stager's fetch of anOid from aNode's replica of aHome, through the world; the supplier's answer, or nil where none came back."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #fetch:node:home:at:replyTo: withArguments: { { anOid. aLimit. 0 } asReadOnlyCopy. aNode. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: 1000.
	^ self responseOn: replies
]

{ #category : #tests }
TesseraStagingTest >> testOnlyTheObjectsHomeSuppliesIt [
	"§1.2 rule 4: the authoritative supplier of an object is a replica of its home. A replica of the first home declines a fetch of the second home's root, though both run on the same voter; the second home's replica answers it, a mutable root, with the fact alone and its machine's signature, the statement naming the second home."
	| leader declined fact |
	leader := self leader.
	declined := self fetch: secondRoot oid limit: TesseraProfile gateStagedBytes at: leader.
	self assert: declined isDeclined.
	self assert: declined statement isNil.
	fact := self fetch: secondRoot oid limit: TesseraProfile gateStagedBytes at: leader home: second home.
	self assert: fact hasObjects.
	self assert: fact items size equals: 1.
	self assert: fact items first first equals: 2.
	self assert: fact members isEmpty.
	self assert: fact home equals: second home.
	self assert: (TesseraStatement fromSigned: fact statement) subject equals: { 1. second home. 1 }
]

{ #category : #helpers }
TesseraStagingTest >> deliverToSecond: anAttempt [
	"Have anAttempt delivered now to the leader's replica of the second home, without running the world; answers the queue its response comes back on (responseOn:)."
	^ self deliver: anAttempt toHome: second home
]

{ #category : #helpers }
TesseraStagingTest >> submitToSecond: anAttempt [
	"anAttempt delivered to the leader's replica of the second home, the world run for a while; the response its caller received, or nil."
	| replies |
	replies := self deliverToSecond: anAttempt.
	self runFor: 3000.
	^ self responseOn: replies
]

{ #category : #helpers }
TesseraStagingTest >> atSecond: aSelector with: someArguments reading: someReads testing: someTests token: aToken [
	"Alice's first attempt of aSelector at the second home's root, its binding declaring someReads for reading and someTests for testing (§1.2 rule 2)."
	^ Tessera attemptOn: secondTarget reading: someReads testing: someTests requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: 1
]

{ #category : #helpers }
TesseraStagingTest >> standInOf: anOid [
	"A stand-in of the first home's shelf of OID anOid."
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: anOid timeline: 1
]

{ #category : #tests }
TesseraStagingTest >> testADeclaredReadIsStagedFromTheObjectsHomeAndAdmitted [
	"§1.2 rules 3 to 5 (TM5's slice 5b3): a request at the second home that declares the first home's catalogue for reading is staged before the slot — its leader fetches the catalogue's closure bundle from its voter's replica of the first home, verifies the statement that replica's machine signed, with the credential that came with it, and stages the eleven members — and is then admitted; its turn reads only its own home."
	| catalogue response |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	response := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 2 } reading: { self standInOf: catalogue } testing: #() token: 's1').
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: response result equals: 2
]

{ #category : #tests }
TesseraStagingTest >> testAMutableObjectAndADeclarationForTestingAreStagedAsFacts [
	"§1.2 rule 5, 'A mutable object' and 'An object that does not fit a fetch': the first home's root, mutable, declared for reading, is staged as the fact that it is mutable, with none of its bytes; the catalogue declared for testing alone is fetched with a limit of zero and staged as its size and flag. Both answer for their declarations, and the request is admitted."
	| catalogue response |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	response := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 3 } reading: { target } testing: { self standInOf: catalogue } token: 's2').
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: response result equals: 3
]

{ #category : #tests }
TesseraStagingTest >> testMoreStagingsThanPlacesAreAllServed [
	"§1.2 rule 8, 'Staging places' (conformance case: start more concurrent attempts with declared dependencies than the home has staging places): six attempts arrive at once at a home of four places; the first four stage at once, the others wait at their positions for a place, and none is refused for want of room — each is staged and admitted."
	| catalogue queues |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	self assert: second stagingPlaces equals: 4.
	queues := (1 to: 6) collect: [ :i |
		self deliverToSecond: (self atSecond: #stock:count: with: { 'item' , i printString. i } reading: { self standInOf: catalogue } testing: #() token: 'p' , i printString) ].
	self runFor: 6000.
	1 to: 6 do: [ :i | | response |
		response := self responseOn: (queues at: i).
		self assert: (response notNil and: [ response isCommitted ]) description: 'attempt ' , i printString , ': ' , response printString.
		self assert: response result equals: i ]
]

{ #category : #helpers }
TesseraStagingTest >> deliver: anAttempt toHome: aHome [
	"Have anAttempt delivered now to the leader's replica of the home aHome, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { anAttempt. #submit:. self leader. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraStagingTest >> openStager: aBlock [
	"A further home that stages, its configuration the case's as aBlock scales it (TesseraHomeConfiguration withStagedBytes:places:deadline:), opened in the group: answers { its configuration. a stand-in of its root }."
	| scaled opened |
	scaled := aBlock value: self newHomeConfiguration.
	opened := self openHome: scaled.
	^ { scaled. RemoteStandIn for: (Smalltalk at: self rootClass) oid: opened oid timeline: 1 }
]

{ #category : #helpers }
TesseraStagingTest >> at: aStager send: aSelector with: someArguments reading: someReads testing: someTests token: aToken [
	"Alice's first attempt of aSelector at the root of aStager ({ configuration. root }, openStager:), its binding declaring someReads for reading and someTests for testing (§1.2 rule 2)."
	^ Tessera attemptOn: aStager last reading: someReads testing: someTests requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: 1
]

{ #category : #tests }
TesseraStagingTest >> testAVerifiedSizePastTheBoundIsRefusedLimitExceeded [
	"§1.2 rule 6, 'The bound' (TM5's slice 5b3b): at a home whose staged-byte bound is 512 bytes, a read of the first home's catalogue, whose closure passes it, is fetched with what the bound has left as its limit; the supplier's verified statement gives the size of an object the declaration covers that does not fit, and the attempt is refused NotAdmitted(LimitExceeded(stagedBytes)), which records nothing — the key then runs under another binding."
	| catalogue closure stager big refused retry later |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	closure := self fetch: catalogue limit: TesseraProfile gateStagedBytes at: self leader.
	self assert: closure isComplete.
	self assert: (closure members inject: 0 into: [ :sum :each | sum + each size + TesseraProfile factCharge ]) > 512.
	stager := self openStager: [ :each | each withStagedBytes: 512 places: 4 deadline: TesseraProfile stagingDeadlineMicros ].
	big := self deliver: (self at: stager send: #stock:count: with: { 'widget'. 2 } reading: { self standInOf: catalogue } testing: #() token: 'big') toHome: stager first home.
	self runFor: 3000.
	refused := self responseOn: big.
	self assert: (refused notNil and: [ refused kind = #notAdmitted ]) description: 'not refused: ' , refused printString.
	self assert: refused text equals: #'LimitExceeded(stagedBytes)'.
	retry := self deliver: (self at: stager send: #stock:count: with: { 'widget'. 2 } reading: #() testing: #() token: 'big') toHome: stager first home.
	self runFor: 3000.
	later := self responseOn: retry.
	self assert: (later notNil and: [ later isCommitted ]) description: 'the refusal recorded something against the key'
]

{ #category : #tests }
TesseraStagingTest >> testAStagingSlowerThanItsDeadlineEndsUnstaged [
	"§1.2 rule 6, 'The staging deadline' and 'Bytes and time are two bounds' (TM5's slice 5b3b): at a home whose staging deadline is one millisecond, shorter than any fetch's way there and back, a read of the first home's catalogue, which fits the bound, ends at the deadline as an unstaged dependency, NotAdmitted(UnstagedDependency) — never LimitExceeded(stagedBytes) for being slow —, answered once; the reply that arrives afterwards is discarded unread, and the key then runs under another binding."
	| catalogue stager slow refused retry later |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	self assert: self delays first >= 1.
	stager := self openStager: [ :each | each withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: 1000 ].
	slow := self deliver: (self at: stager send: #stock:count: with: { 'widget'. 2 } reading: { self standInOf: catalogue } testing: #() token: 'slow') toHome: stager first home.
	self runFor: 3000.
	refused := self responseOn: slow.
	self assert: (refused notNil and: [ refused kind = #notAdmitted ]) description: 'not refused: ' , refused printString.
	self assert: refused text equals: #UnstagedDependency.
	retry := self deliver: (self at: stager send: #stock:count: with: { 'widget'. 2 } reading: #() testing: #() token: 'slow') toHome: stager first home.
	self runFor: 3000.
	later := self responseOn: retry.
	self assert: (later notNil and: [ later isCommitted ]) description: 'the refusal recorded something against the key'.
	self assert: (self responseOn: slow) isNil description: 'the attempt was answered twice'
]

{ #category : #tests }
TesseraStagingTest >> testASilentSupplierHoldsAPlaceOnlyUntilTheDeadline [
	"§1.2 rules 6 and 8, §2.5 claim 2 (TM5's slices 5b3b and 5d2; §7.8's case of a silent supplier): at a home of one staging place and a deadline of 500 ms, with the leader's replica of the first home silenced, an attempt that declares the catalogue takes the place, probes the first home and fetches into silence; an attempt of another key that declares nothing is served at once behind it, and a third that declares the catalogue waits at its position for the place. The supplier answers again before the deadline, but neither the lost fetch nor the lost probe is made again: at the deadline the probe fails, first, and the third attempt, still waiting, is shed on that evidence, NotAdmitted(UnstagedDependency) without a place; the first attempt ends so too, releasing the place. The failure asks for another probe, since the first attempt was still queued, and the supplier answers it: the third key's retry is staged and admitted."
	| catalogue stager silent plain waiting served refused shed retry admitted report |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	stager := self openStager: [ :each | each withStagedBytes: TesseraProfile gateStagedBytes places: 1 deadline: 500 * 1000 ].
	self fault: { #silenceSupplier. self leader. configuration home } asReadOnlyCopy.
	self runFor: 10.
	silent := self deliver: (self at: stager send: #stock:count: with: { 'first'. 1 } reading: { self standInOf: catalogue } testing: #() token: 'quiet1') toHome: stager first home.
	plain := self deliver: (self at: stager send: #stock:count: with: { 'second'. 2 } reading: #() testing: #() token: 'quiet2') toHome: stager first home.
	waiting := self deliver: (self at: stager send: #stock:count: with: { 'third'. 3 } reading: { self standInOf: catalogue } testing: #() token: 'quiet3') toHome: stager first home.
	self runFor: 300.
	served := self responseOn: plain.
	self assert: (served notNil and: [ served isCommitted ]) description: 'an attempt that declares nothing waited behind a staging: ' , served printString.
	self assert: (self responseOn: silent) isNil description: 'answered before its deadline'.
	self assert: (self responseOn: waiting) isNil description: 'staged without a place'.
	self fault: { #answerFetches. self leader. configuration home } asReadOnlyCopy.
	self runFor: 1500.
	refused := self responseOn: silent.
	self assert: (refused notNil and: [ refused kind = #notAdmitted ]) description: 'not refused at its deadline: ' , refused printString.
	self assert: refused text equals: #UnstagedDependency.
	shed := self responseOn: waiting.
	self assert: (shed notNil and: [ shed kind = #notAdmitted ]) description: 'not shed at the failed probe: ' , shed printString.
	self assert: shed text equals: #UnstagedDependency.
	retry := self deliver: (Tessera attemptOn: stager last reading: { self standInOf: catalogue } testing: #() requestId: (alice requestId: 'quiet3') send: #stock:count: withArguments: { 'third'. 3 } attempt: 2) toHome: stager first home.
	self runFor: 1500.
	admitted := self responseOn: retry.
	self assert: (admitted notNil and: [ admitted isCommitted ]) description: 'the retry was not staged once the supplier answered: ' , admitted printString.
	self assert: admitted result equals: 3.
	report := ((world request: #homeOf:home: with: self leader with: stager first home) observation value request: #probeReport) observation value.
	self assert: (report at: 3) equals: 1.
	self assert: (report at: 4) equals: 1
]

{ #category : #helpers }
TesseraStagingTest >> publishCatalogue [
	"The first home's catalogue of three entries of eight bytes (TesseraShopFixture publishCatalogue:of:), published and applied at every replica: a stand-in of it."
	| oid |
	oid := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	^ self standInOf: oid
]

{ #category : #helpers }
TesseraStagingTest >> assert: aResponse rejects: aRejection [
	"aResponse is the recorded rejection aRejection, a REJ as TesseraRecords makes it, compared by its canonical bytes (R7)."
	self assert: (aResponse notNil and: [ aResponse isRejected ]) description: 'not rejected: ' , aResponse printString.
	self assert: aResponse outcome = (TesseraTce encode: aRejection) description: 'another rejection: ' , aResponse outcomeRecord printString
]

{ #category : #tests }
TesseraStagingTest >> testATurnReadsWhatWasStaged [
	"§1.1.4, 'Read from what was staged before admission', and §1.2 rule 7 (TM5's slice 5b4): a turn at the second home that sends to the first home's catalogue, declared for reading, reads its staged copy, and through it the members of its closure — the catalogue's label, the labels of its entries —; an entry answered as the turn's result is the live reference of the first home's object, never a copy."
	| catalogue label sum entry |
	catalogue := self publishCatalogue.
	label := self submitToSecond: (self atSecond: #labelOf: with: { catalogue } reading: { catalogue } testing: #() token: 'r1').
	self assert: (label notNil and: [ label isCommitted ]) description: 'not committed: ' , label printString.
	self assert: label result equals: 'catalogue'.
	sum := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } testing: #() token: 'r2').
	self assert: (sum notNil and: [ sum isCommitted ]) description: 'not committed: ' , sum printString.
	self assert: sum result equals: 6.
	entry := self submitToSecond: (self atSecond: #firstOf: with: { catalogue } reading: { catalogue } testing: #() token: 'r3').
	self assert: (entry notNil and: [ entry isCommitted ]) description: 'not committed: ' , entry printString.
	self assert: (entry result isKindOf: TesseraQualifiedReference) description: 'not a live reference: ' , entry result printString.
	self assert: entry result timeline equals: 1.
	self assert: entry result oid ~= catalogue oid description: 'the catalogue answered for its entry'
]

{ #category : #tests }
TesseraStagingTest >> testADeepCopyInATurnFindsItsKeys [
	"ADR-T01 D.11 inside a turn: a turn at the second home puts a stand-in, the first home's crate that is its argument, into a key of a Dictionary, and copies that with the crate and with a second crate that the first one names in a key. The staged copy of the first crate has the second itself, not a stand-in, since both were staged. Each crate hashes by its contents, a Dictionary with a key of its own. Every key is found in the copy, in whatever order the walk meets the crates."
	| crate oid |
	oid := self publish: #publishCrates with: #() token: 'crates'.
	self runFor: 1000.
	crate := RemoteStandIn for: (Smalltalk at: #TesseraCrateFixture) oid: oid timeline: 1.
	#(false true) do: [ :innerFirst | | found |
		found := self submitToSecond: (self atSecond: #keysOfTheCopyOf:innerFirst: with: { crate. innerFirst } reading: { crate } testing: #() token: 'c' , innerFirst printString).
		self assert: (found notNil and: [ found isCommitted ]) description: 'not committed: ' , found printString.
		self assert: found result asArray equals: { true. false. false. 3. 2. 4 } ]
]

{ #category : #tests }
TesseraStagingTest >> testReadingADeclaredMutableObjectIsCrossHomeTransaction [
	"§1.1.4 and §1.2 rule 7, 'A declared mutable object' (TM5's slice 5b4): the first home's root, mutable, declared for reading, is staged as that fact alone; a turn that sends to it to read a count is recorded Rejected(CrossHomeTransaction), naming it, and a retry of the key answers the same."
	| rejection rejected retried |
	rejection := TesseraRecords crossHomeTransaction: (TesseraQualifiedReference timeline: 1 oid: target oid).
	rejected := self submitToSecond: (self atSecond: #countAt:of: with: { target. 'widget' } reading: { target } testing: #() token: 'm1').
	self assert: rejected rejects: rejection.
	retried := self submitToSecond: (self atSecond: #countAt:of: with: { target. 'widget' } reading: { target } testing: #() token: 'm1').
	self assert: retried rejects: rejection
]

{ #category : #tests }
TesseraStagingTest >> testReadingAnObjectDeclaredForTestingAloneIsUndeclaredRead [
	"§1.1.4 and §1.2 rule 7, 'An object declared for testing alone' (TM5's slice 5b4): the catalogue, deeply immutable, declared for testing alone, is staged as its fact without its bytes; a turn that reads it is recorded Rejected(UndeclaredRead), naming it — a declaration for reading would have staged its bytes —, as is a turn that reads it declaring nothing."
	| catalogue rejection tested undeclared |
	catalogue := self publishCatalogue.
	rejection := TesseraRecords undeclaredRead: (TesseraQualifiedReference timeline: 1 oid: catalogue oid).
	tested := self submitToSecond: (self atSecond: #labelOf: with: { catalogue } reading: #() testing: { catalogue } token: 't1').
	self assert: tested rejects: rejection.
	undeclared := self submitToSecond: (self atSecond: #labelOf: with: { catalogue } reading: #() testing: #() token: 't2').
	self assert: undeclared rejects: rejection
]

{ #category : #tests }
TesseraStagingTest >> testNoCodeOfTheTurnRunsPastAReadThatItRefuses [
	"§1.2 rule 7 ('the turn aborts'), F-34.3-893: a send to an object of another home that the turn may not read ends it there, for a declared mutable object as for one that nothing declares. A handler of the application around the send that reads the clock, which no turn may, would end the attempt otherwise."
	| catalogue crossHome undeclared |
	catalogue := self publishCatalogue.
	crossHome := self submitToSecond: (self atSecond: #readingTheClockAfter:with: with: { #countAt:of:. { target. 'widget' } } reading: { target } testing: #() token: 'm1').
	self assert: crossHome rejects: (TesseraRecords crossHomeTransaction: (TesseraQualifiedReference timeline: 1 oid: target oid)).
	undeclared := self submitToSecond: (self atSecond: #readingTheClockAfter:with: with: { #labelOf:. { catalogue } } reading: #() testing: #() token: 't1').
	self assert: undeclared rejects: (TesseraRecords undeclaredRead: (TesseraQualifiedReference timeline: 1 oid: catalogue oid))
]

{ #category : #tests }
TesseraStagingTest >> testAFlagTestIsAnsweredFromWhatWasStaged [
	"§1.1.3, 'The flag test reads no state' (TM5's slice 5b4): a turn's isDeeplyImmutable of an object of another home is answered from what staging found — true for the catalogue declared for testing alone, false for the first home's mutable root declared for testing, the turn going on —; of an object that nothing declared, it is Rejected(UndeclaredRead)."
	| catalogue immutable mutable undeclared |
	catalogue := self publishCatalogue.
	immutable := self submitToSecond: (self atSecond: #isImmutable: with: { catalogue } reading: #() testing: { catalogue } token: 'f1').
	self assert: (immutable notNil and: [ immutable isCommitted ]) description: 'not committed: ' , immutable printString.
	self assert: immutable result equals: true.
	mutable := self submitToSecond: (self atSecond: #isImmutable: with: { target } reading: #() testing: { target } token: 'f2').
	self assert: (mutable notNil and: [ mutable isCommitted ]) description: 'not committed: ' , mutable printString.
	self assert: mutable result equals: false.
	undeclared := self submitToSecond: (self atSecond: #isImmutable: with: { catalogue } reading: #() testing: #() token: 'f3').
	self assert: undeclared rejects: (TesseraRecords undeclaredRead: (TesseraQualifiedReference timeline: 1 oid: catalogue oid))
]

{ #category : #tests }
TesseraStagingTest >> testLocalStateChoosesTheObjectAndKeepsItsReference [
	"§1.2 rule 7, 'Local state can still choose the object' (TM5's slice 5b4): a turn that keeps the catalogue's first entry, read from the staged catalogue, in a field of its home stores the entry's reference, never a copy; a later turn that reads the field reaches the entry again — admitted where its request declares the catalogue, whose closure holds the entry, and recorded Rejected(UndeclaredRead), naming the entry, where it declares nothing."
	| catalogue entry kept read undeclared |
	catalogue := self publishCatalogue.
	entry := self submitToSecond: (self atSecond: #firstOf: with: { catalogue } reading: { catalogue } testing: #() token: 'k0').
	self assert: (entry notNil and: [ entry isCommitted ]) description: 'not committed: ' , entry printString.
	kept := self submitToSecond: (self atSecond: #keepFirstOf: with: { catalogue } reading: { catalogue } testing: #() token: 'k1').
	self assert: (kept notNil and: [ kept isCommitted ]) description: 'not committed: ' , kept printString.
	read := self submitToSecond: (self atSecond: #labelOfKept with: #() reading: { catalogue } testing: #() token: 'k2').
	self assert: (read notNil and: [ read isCommitted ]) description: 'not committed: ' , read printString.
	self assert: read result equals: 1.
	undeclared := self submitToSecond: (self atSecond: #labelOfKept with: #() reading: #() testing: #() token: 'k3').
	self assert: undeclared rejects: (TesseraRecords undeclaredRead: entry result)
]

{ #category : #tests }
TesseraStagingTest >> testAStoreIntoAStagedObjectIsAnImmutabilityViolation [
	"§1.1.3 and §1.2 rule 5 (TM5's slice 5b4): what was staged is deeply immutable, so a turn that stores into what it read of the catalogue is recorded Rejected(ImmutabilityViolation), naming the catalogue."
	| catalogue rejected |
	catalogue := self publishCatalogue.
	rejected := self submitToSecond: (self atSecond: #relabel: with: { catalogue } reading: { catalogue } testing: #() token: 'w1').
	self assert: rejected rejects: (TesseraRecords immutabilityViolation: (TesseraQualifiedReference timeline: 1 oid: catalogue oid))
]

{ #category : #tests }
TesseraStagingTest >> testAStoreIntoAStagedArrayIsAnImmutabilityViolation [
	"§1.1.3 and §1.2 rule 5: the Array that the staged catalogue holds is as immutable as the catalogue. A turn that stores into it is recorded Rejected(ImmutabilityViolation), naming the Array, an object of the first home that is not the catalogue; it had committed, having read its own store."
	| catalogue rejected reference |
	catalogue := self publishCatalogue.
	rejected := self submitToSecond: (self atSecond: #emptyFirstOf: with: { catalogue } reading: { catalogue } testing: #() token: 'w2').
	self assert: (rejected notNil and: [ rejected isRejected ]) description: 'not rejected: ' , rejected printString.
	self assert: rejected reason equals: 4.
	reference := TesseraValues valueOf: (rejected outcomeRecord at: 3).
	self assert: (TesseraOids homeOf: reference oid) equals: configuration home.
	self deny: reference oid = catalogue oid
]

{ #category : #tests }
TesseraStagingTest >> testAFrozenGraphTakesAReferentsFlagFromWhatWasStaged [
	"§1.1.3, 'The frozen graph must be closed over immutable objects' (TM5's slice 5b4): a turn that publishes a shelf holding an object of another home takes that object's flag from what was staged — the catalogue declared for testing alone may be held, and the shelf is published —; held, the first home's mutable root declared for testing is Rejected(ImmutabilityViolation), naming it, and the catalogue declared by nothing Rejected(UndeclaredRead)."
	| catalogue held mutable undeclared |
	catalogue := self publishCatalogue.
	held := self submitToSecond: (self atSecond: #publishShelfHolding: with: { catalogue } reading: #() testing: { catalogue } token: 'z1').
	self assert: (held notNil and: [ held isCommitted ]) description: 'not committed: ' , held printString.
	self assert: (held result isKindOf: TesseraQualifiedReference) description: 'not a live reference: ' , held result printString.
	mutable := self submitToSecond: (self atSecond: #publishShelfHolding: with: { target } reading: #() testing: { target } token: 'z2').
	self assert: mutable rejects: (TesseraRecords immutabilityViolation: (TesseraQualifiedReference timeline: 1 oid: target oid)).
	undeclared := self submitToSecond: (self atSecond: #publishShelfHolding: with: { catalogue } reading: #() testing: #() token: 'z3').
	self assert: undeclared rejects: (TesseraRecords undeclaredRead: (TesseraQualifiedReference timeline: 1 oid: catalogue oid))
]

{ #category : #tests }
TesseraStagingTest >> testAnOidWithNothingPublishedAwaitsAnObservation [
	"§1.2 rules 3 and 5: an OID of the first home's reservation that it has not given out is answered by the supplier as one under which nothing is published, which decides nothing; the attempt awaits an observation of publication at the first home (TM5's slice 5e2), whose answer is staged as a fact. A turn that does not send to the object commits; one that does is recorded Rejected(NotYetPublished), naming the OID, the first home and the observation's revision."
	| unpublished committed rejected |
	unpublished := TesseraOids oidOfHome: configuration home serial: configuration highSerial.
	committed := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 2 } reading: { self standInOf: unpublished } testing: #() token: 'u1').
	self assert: (committed notNil and: [ committed isCommitted ]) description: 'not committed: ' , committed printString.
	rejected := self submitToSecond: (self atSecond: #labelOf: with: { self standInOf: unpublished } reading: { self standInOf: unpublished } testing: #() token: 'u2').
	self assert: rejected isRecordedAs: (self unpublished: #NotYetPublished oid: unpublished home: configuration home position: (self publicationRevisionsOf: configuration home) last)
]

{ #category : #tests }
TesseraStagingTest >> testTheHistoryOfVersionFiveCarriesTheDependencySets [
	"Slice 5q (TESSERA v1.6 §1.3 L582–583, §2.1 L918, L923): a run written in the history format's version 5 (historyLinesOfVersion:; since slice tessera-checker-gaps a run is written in version 6, which is version 5's with the authority's further reservations), in version 4's layout. A turn at the second home that reads only what was staged from the first home — the catalogue and the members of its closure — has no dependency, since objects of other homes are not in a dependency set; a turn that stocks the second home's shop has the shop among its dependencies, with the version it read; a turn rejected NotYetPublished carries its dependency set too; and the observation of publication at the first home is an entry of type publicationObservation."
	| catalogue sum stocked unpublished rejected lines completion |
	catalogue := self publishCatalogue.
	sum := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } testing: #() token: 'v1').
	self assert: (sum notNil and: [ sum isCommitted ]) description: 'not committed: ' , sum printString.
	stocked := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 2 } reading: #() testing: #() token: 'v2').
	self assert: (stocked notNil and: [ stocked isCommitted ]) description: 'not committed: ' , stocked printString.
	unpublished := TesseraOids oidOfHome: configuration home serial: configuration highSerial.
	rejected := self submitToSecond: (self atSecond: #labelOf: with: { self standInOf: unpublished } reading: { self standInOf: unpublished } testing: #() token: 'v3').
	self assert: (rejected notNil and: [ rejected isRejected ]) description: 'not rejected: ' , rejected printString.
	lines := self historyLinesOfVersion: 5.
	self assert: (lines first includesSubstring: '"version":5').
	self assert: (lines first includesSubstring: '"groups":[{"group":1,"voters":3,"homes":[{"home":').
	completion := [ :token | lines detect: [ :each | (each includesSubstring: '"type":"mutationCompletion"') and: [ each includesSubstring: '"token":"' , token , '"' ] ] ].
	self assert: ((completion value: 'v1') includesSubstring: '"dependencies":[]') description: 'a turn that read only what was staged has no dependency'.
	self assert: ((completion value: 'v2') includesSubstring: '{"oid":"' , (TesseraTce hexOf: secondRoot oid) , '","version":"') description: 'the shop it stocked'.
	self assert: ((completion value: 'v3') includesSubstring: '"dependencies":[') description: 'a rejection carries its dependency set'.
	self assert: (lines anySatisfy: [ :each | (each includesSubstring: '"type":"publicationObservation"') and: [ each includesSubstring: '"record":{"observation":"publication"}' ] ]) description: 'the observation of publication'.
	self deny: (lines anySatisfy: [ :each | (each includesSubstring: '"type":"strictObservation"') and: [ each includesSubstring: '"observation":"publication"' ] ])
]

{ #category : #running }
TesseraStagingTest >> isOutsideTheFormat [
	"Three cases send what is no operation of shop-2: publishCrates and keysOfTheCopyOf:innerFirst:, which show the kernel's deep copy inside a turn; emptyFirstOf:, which stores into a staged Array; and readingTheClockAfter:with:, by whose refusal a handler shows that it ran."
	^ #(#testADeepCopyInATurnFindsItsKeys #testAStoreIntoAStagedArrayIsAnImmutabilityViolation #testNoCodeOfTheTurnRunsPastAReadThatItRefuses) includes: testSelector
]
