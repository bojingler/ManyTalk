"Staging of declared dependencies on a simulated group of three with two homes (TESSERA §1.2 rules 3 to 8; TM5's slice 5b, T49, T50), the shop fixture of Tessera-Homes-Tests at the root of both: setUp opens the case's home, then a second (second, its root secondRoot, a stand-in of it secondTarget), as TesseraSeveralHomesTest does. Slice 5b2, the supplier: a stager's fetch reaches a replica of the fetched object's home through the world (TesseraWorld fetch:node:home:at:replyTo:) — a follower answers it from its applied state —, the replica's machine signs the answer (a statement of type 14 that verifies for its credential as a replica of the group, edition 16 R9.3), and the history, which records what callers sent and received, notes none of it; only a replica of the object's own home supplies it, another home's replica on the same voter declining. The supplier's answers themselves are TesseraSupplierTest's. Slice 5b3, staging at the leader: a request at the second home (atSecond:with:reading:testing:token:, submitToSecond:, deliverToSecond:) that declares the first home's catalogue for reading is staged — fetched from the leader's own replica of the first home, verified, its members staged — and admitted; a mutable object declared for reading and an object declared for testing alone are staged as facts; an OID under which nothing is published ends the attempt NotAdmitted(UnstagedDependency) until the observations of publication (slice 5e); more attempts than staging places all wait their turn and are admitted; and a turn that reads a staged object is refused NotAdmitted(UnstagedDependency), recording nothing, until the evaluation on what was staged (slice 5b4)."
Class {
	#name : #TesseraStagingTest,
	#superclass : #TesseraGroupCase,
	#instVars : [ 'second', 'secondRoot', 'secondTarget' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraStagingTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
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
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { anAttempt. #submit:. self leader. second home. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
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
TesseraStagingTest >> testAnOidWithNothingPublishedIsAnUnstagedDependency [
	"§1.2 rules 3 and 5: an OID of the first home under which nothing is published is answered so by the supplier, which stages nothing and decides nothing; until the observations of publication of TM5's slice 5e, the attempt ends NotAdmitted(UnstagedDependency), which records nothing, and the key runs afterwards under another binding."
	| unpublished refused later |
	unpublished := TesseraOids oidOfHome: configuration home serial: configuration highSerial.
	refused := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 2 } reading: { self standInOf: unpublished } testing: #() token: 'u1').
	self assert: (refused notNil and: [ refused kind = #notAdmitted ]) description: 'not refused: ' , refused printString.
	self assert: refused text equals: #UnstagedDependency.
	later := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 2 } reading: #() testing: #() token: 'u1').
	self assert: (later notNil and: [ later isCommitted ]) description: 'the refusal recorded something against the key'
]

{ #category : #tests }
TesseraStagingTest >> testMoreStagingsThanPlacesAreAllServed [
	"§1.2 rule 8, 'Staging places' (conformance case: start more concurrent attempts with declared dependencies than the home has staging places): six attempts arrive at once at a home of four places; the first four stage at once, the others wait at their positions for a place, and none is refused for want of room — each is staged and admitted."
	| catalogue queues |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	self assert: TesseraProfile stagingPlaces equals: 4.
	queues := (1 to: 6) collect: [ :i |
		self deliverToSecond: (self atSecond: #stock:count: with: { 'item' , i printString. i } reading: { self standInOf: catalogue } testing: #() token: 'p' , i printString) ].
	self runFor: 6000.
	1 to: 6 do: [ :i | | response |
		response := self responseOn: (queues at: i).
		self assert: (response notNil and: [ response isCommitted ]) description: 'attempt ' , i printString , ': ' , response printString.
		self assert: response result equals: i ]
]

{ #category : #tests }
TesseraStagingTest >> testATurnThatReadsAStagedObjectIsRefusedUntilSlice5b4 [
	"Until TM5's slice 5b4 lets a turn read what was staged: a turn that sends to the declared and staged catalogue is refused NotAdmitted(UnstagedDependency), which records nothing, and never recorded Rejected(UndeclaredRead), which its declaration contradicts; the key then runs under another binding."
	| catalogue refused later |
	catalogue := self publish: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self runFor: 1000.
	refused := self submitToSecond: (self atSecond: #labelOf: with: { self standInOf: catalogue } reading: { self standInOf: catalogue } testing: #() token: 'r1').
	self assert: (refused notNil and: [ refused kind = #notAdmitted ]) description: 'not refused: ' , refused printString.
	self assert: refused text equals: #UnstagedDependency.
	later := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 4 } reading: #() testing: #() token: 'r1').
	self assert: (later notNil and: [ later isCommitted ]) description: 'the refusal recorded something against the key'
]
