"Staging of declared dependencies on a simulated group of three with two homes (TESSERA §1.2 rules 4 to 8; TM5's slice 5b, T49, T50), the shop fixture of Tessera-Homes-Tests at the root of both: setUp opens the case's home, then a second (second, its root secondRoot, a stand-in of it secondTarget), as TesseraSeveralHomesTest does. Slice 5b2, the supplier: a stager's fetch reaches a replica of the fetched object's home through the world (TesseraWorld fetch:node:home:at:replyTo:) — a follower answers it from its applied state —, the replica's machine signs the answer (a statement of type 14 that verifies for its credential as a replica of the group, edition 16 R9.3), and the history, which records what callers sent and received, notes none of it; only a replica of the object's own home supplies it, another home's replica on the same voter declining. The supplier's answers themselves are TesseraSupplierTest's."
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
