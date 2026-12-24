"A home's replica as the supplier of a stager's fetch (TESSERA §1.2 rules 4 and 5; TM5's slice 5b2), on TM1's one home in one image (the ground of TesseraHomeTest: an identity authority, a local log, the shop fixture as root): the answer to a fetch { rootOid. limit. leastRevision } (TesseraHome answerFetch:, a TesseraBundle) — a deeply immutable graph's closure bundle, breadth-first, its items in OID order with the revision that published each and its member's digest; a bundle cut at the limit, listing what it omits; a root that does not fit, or a fetch of limit zero, answered by its size; a mutable root by the fact alone; an OID under which nothing is published; a declined fetch —, a statement of type 14 over the items that verifies for a replica's credential (edition 16 R9.3), and the publications a checkpoint carries. A fetch through a simulated group, signed by the supplier's machine, is TesseraStagingTest's."
Class {
	#name : #TesseraSupplierTest,
	#superclass : #TestCase,
	#instVars : [ 'authority', 'configuration', 'log', 'home', 'rootRef', 'caller', 'statement', 'session' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #helpers }
TesseraSupplierTest >> ask: anActor to: aSelector [
	^ (anActor request: aSelector) observation value
]

{ #category : #helpers }
TesseraSupplierTest >> ask: anActor to: aSelector with: anArgument [
	^ (anActor request: aSelector with: anArgument) observation value
]

{ #category : #helpers }
TesseraSupplierTest >> fetch: anOid limit: aLimit [
	^ self fetch: anOid limit: aLimit at: home
]

{ #category : #helpers }
TesseraSupplierTest >> fetch: anOid limit: aLimit at: aReplica [
	"The supplier's answer to a fetch of anOid, no older than revision 0."
	^ self ask: aReplica to: #answerFetch: with: { anOid. aLimit. 0 } asReadOnlyCopy
]

{ #category : #helpers }
TesseraSupplierTest >> oidsOf: someMembers [
	^ (someMembers collect: [ :each | TesseraObjectVersions oidOf: (TesseraTce decode: each) ]) asArray
]

{ #category : #helpers }
TesseraSupplierTest >> publishCatalogue [
	"A catalogue of three entries of 8 bytes with their leaves, eleven objects deeply immutable (TesseraShopFixture publishCatalogue:of:); answers its OID."
	| response |
	response := self submit: #publishCatalogue:of: with: #(3 8) token: 'catalogue'.
	self assert: response isCommitted.
	^ response result oid
]

{ #category : #helpers }
TesseraSupplierTest >> replicaCredential [
	"A credential of machine node-1 as a replica of group 3 (role [1, 3]), of the authority's deployment, lineage, suite and epoch, under the open suite."
	| issuer |
	issuer := TesseraCredential fromSigned: configuration credential.
	^ TesseraCredential fromSigned: (TesseraOpenSuite open
		signRecord: (TesseraTrustRecords machineCredentialSuite: issuer suiteNumber deployment: issuer deployment lineage: issuer lineage epoch: issuer epoch machine: 'node-1' utf8Encoded roles: { TesseraTrustRecords replicaOfGroup: 3 } publicKey: 'TS-0 node-1' utf8Encoded)
		key: TesseraTrustSuite issuerKeyName)
]

{ #category : #running }
TesseraSupplierTest >> setUp [
	| homeId |
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-homes' utf8Encoded ])) reference.
	homeId := self ask: authority to: #createHome.
	configuration := TesseraHomeConfiguration
		home: homeId
		timeline: 1
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture)
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		effects: (authority request: #reserveEffectIdsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-homes-test' utf8Encoded)
		credential: (self ask: authority to: #credentialBytes)
		floor: (self ask: authority to: #floorBytes).
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	rootRef := self ask: home to: #open.
	caller := 'caller-A' utf8Encoded.
	statement := self ask: authority to: #issueSessionTo: with: caller.
	session := (TesseraStatement fromSigned: statement) body first
]

{ #category : #helpers }
TesseraSupplierTest >> sorted: someOids [
	^ someOids asArray sorted: [ :a :b | (TesseraRecords isBytes: b before: a) not ]
]

{ #category : #helpers }
TesseraSupplierTest >> submit: aSelector with: someArguments token: aToken [
	^ self ask: home to: #submit: with: (TesseraAttempt
		key: (TesseraTce encode: (TesseraRecords keyTimeline: 1 home: configuration home caller: caller session: session token: aToken utf8Encoded))
		binding: (TesseraTce encode: (TesseraRecords bindingReceiver: rootRef operation: (TesseraRecords sendOperation: aSelector) arguments: someArguments preconditions: #() declared: (TesseraRecords declared: #())))
		statement: statement
		attempt: 1)
]

{ #category : #tests }
TesseraSupplierTest >> testABundleCarriesTheClosureBreadthFirst [
	"§1.2 rule 5: the root, then what it reaches breadth-first, complete, nothing omitted — the catalogue's eleven objects in the order a breadth-first walk of their own references gives —; the items in ascending order of OID, each the object sent with the revision of the turn that published it and its member's digest; at the replica's revision, of its home and timeline, not yet signed."
	| catalogue bundle byOid |
	catalogue := self publishCatalogue.
	bundle := self fetch: catalogue limit: TesseraProfile stagedBytes.
	self assert: bundle hasObjects.
	self assert: bundle isComplete.
	self assert: bundle omitted isEmpty.
	self assert: bundle members size equals: 11.
	self assert: (self oidsOf: bundle members) equals: (self breadthFirstFrom: catalogue in: bundle members).
	self assert: (bundle items collect: [ :each | each at: 2 ]) asArray equals: (self sorted: (self oidsOf: bundle members)).
	byOid := Dictionary new.
	bundle members do: [ :each | byOid at: (TesseraObjectVersions oidOf: (TesseraTce decode: each)) put: each ].
	bundle items do: [ :each |
		self assert: each first equals: 1.
		self assert: (each at: 3) equals: (self ask: home to: #revision).
		self assert: (each at: 4) equals: (TesseraSha384 digestOf: (byOid at: (each at: 2))) ].
	self assert: bundle revision equals: (self ask: home to: #revision).
	self assert: bundle home equals: configuration home.
	self assert: bundle timeline equals: 1.
	self assert: bundle stagedBytes equals: (bundle members inject: 0 into: [ :sum :each | sum + each size + 256 ]).
	self assert: bundle statement isNil
]

{ #category : #tests }
TesseraSupplierTest >> testACheckpointCarriesThePublications [
	"The publication of each object is applied state (CKC position 25; TM5's slice 5b2): a replica recovered from a checkpoint taken after a later turn answers the fetch with the same items, each with the revision that published it, not the cut's. Since TM6's slice 6d the content has 28 positions, the range closures, the certified coverage and the retired ranges last (6a had 27)."
	| catalogue published replica content |
	catalogue := self publishCatalogue.
	published := self ask: home to: #revision.
	self assert: (self submit: #stock:count: with: #('widget' 2) token: 'later') isCommitted.
	content := TesseraTce decode: (self ask: home to: #checkpointBytes).
	self assert: content size equals: 28.
	self assert: ((content at: 25) detect: [ :each | each first = catalogue ]) last equals: published.
	replica := TesseraHome spawnWith: configuration log: log.
	self assert: (self ask: replica to: #recoverFrom: with: (self ask: home to: #checkpointBytes)) equals: (self ask: home to: #revision).
	self assert: (self fetch: catalogue limit: TesseraProfile stagedBytes at: replica) items equals: (self fetch: catalogue limit: TesseraProfile stagedBytes) items.
	self assert: ((self fetch: catalogue limit: TesseraProfile stagedBytes at: replica) items collect: [ :each | each at: 3 ]) asSet asArray equals: { published }
]

{ #category : #tests }
TesseraSupplierTest >> testAMutableRootIsAFactAlone [
	"§1.2 'A mutable object': the flag is decided before the size and no byte of a mutable object is sent — one item [2, oid, publishedAt], whatever the limit."
	| bundle |
	bundle := self fetch: rootRef oid limit: TesseraProfile stagedBytes.
	self assert: bundle hasObjects.
	self assert: bundle items size equals: 1.
	self assert: bundle items first first equals: 2.
	self assert: (bundle items first at: 2) equals: rootRef oid.
	self assert: ((bundle items first at: 3) between: 1 and: bundle revision).
	self assert: bundle members isEmpty.
	self deny: bundle isComplete
]

{ #category : #tests }
TesseraSupplierTest >> testARootThatDoesNotFitOrALimitOfZeroIsAnsweredByItsSize [
	"§1.2 'An object that does not fit a fetch': no member, one item [3, oid, publishedAt, size] — how an object declared for testing is staged."
	| catalogue size zero small revision |
	catalogue := self publishCatalogue.
	revision := self ask: home to: #revision.
	size := (self fetch: catalogue limit: TesseraProfile stagedBytes) members first size.
	zero := self fetch: catalogue limit: 0.
	self assert: zero items equals: { { 3. catalogue. revision. size } }.
	self assert: zero members isEmpty.
	self deny: zero isComplete.
	small := self fetch: catalogue limit: size + TesseraProfile factCharge - 1.
	self assert: small items equals: zero items.
	self assert: small members isEmpty
]

{ #category : #tests }
TesseraSupplierTest >> testAnOidWithNothingPublishedAndADeclinedFetch [
	"Nothing published under an OID of the home is answered so, at the replica's revision, with no signed form (R9.3); a fetch the replica cannot answer — an OID of another home, or a least revision it has not reached — is declined."
	| catalogue nothing revision |
	catalogue := self publishCatalogue.
	revision := self ask: home to: #revision.
	nothing := self fetch: (TesseraOids oidOfHome: configuration home serial: configuration highSerial) limit: TesseraProfile stagedBytes.
	self assert: nothing isNothingPublished.
	self assert: nothing revision equals: revision.
	self assert: nothing items isEmpty.
	self should: [ nothing signedBy: self replicaCredential group: 3 suite: TesseraOpenSuite open ] raise: TesseraEncodingError.
	self assert: (self fetch: (TesseraOids oidOfHome: configuration home + 1 serial: 1) limit: TesseraProfile stagedBytes) isDeclined.
	self assert: (self ask: home to: #answerFetch: with: { catalogue. TesseraProfile stagedBytes. revision + 1 } asReadOnlyCopy) isDeclined.
	self assert: (self ask: home to: #answerFetch: with: { catalogue. TesseraProfile stagedBytes. revision } asReadOnlyCopy) hasObjects
]

{ #category : #tests }
TesseraSupplierTest >> testTheLimitCutsTheBundleAndListsWhatItOmits [
	"§1.2 rule 5: the bundle ends where the next object would pass the limit, each member counted at its size plus the fact charge; it is not complete, and it lists every referenced OID it did not send — the entries not reached and the first entry's leaf."
	| catalogue whole limit cut |
	catalogue := self publishCatalogue.
	whole := self fetch: catalogue limit: TesseraProfile stagedBytes.
	limit := (whole members first size) + (whole members at: 2) size + (2 * TesseraProfile factCharge).
	cut := self fetch: catalogue limit: limit.
	self assert: cut hasObjects.
	self deny: cut isComplete.
	self assert: cut members equals: (whole members copyFrom: 1 to: 2).
	self assert: cut omitted equals: (self sorted: (self oidsOf: (whole members copyFrom: 3 to: 5))).
	self assert: (cut items collect: [ :each | each at: 2 ]) asArray equals: (self sorted: (self oidsOf: cut members)).
	self assert: cut stagedBytes equals: limit
]

{ #category : #tests }
TesseraSupplierTest >> testTheStatementCoversTheItems [
	"Edition 16 R9.3, type 14 (TS-STMT-03's form): signed by a replica's credential, subject [timeline, home, group], fence [5, revision], body [count, H(TCE(items))]; it verifies for the role of a replica of that group, its record names the position, and a statement naming another group does not verify for that credential."
	| bundle signed record otherGroup |
	bundle := (self fetch: self publishCatalogue limit: TesseraProfile stagedBytes) signedBy: self replicaCredential group: 3 suite: TesseraOpenSuite open.
	signed := TesseraStatement fromSigned: bundle statement.
	self assert: signed statementType equals: 14.
	self assert: signed subject equals: { 1. configuration home. 3 }.
	self assert: signed fence equals: { 5. bundle revision }.
	self assert: signed body equals: { 11. bundle itemsDigest }.
	self assert: bundle itemsDigest equals: (TesseraSha384 digestOf: (TesseraTce encode: bundle items)).
	record := signed verifiedWith: TesseraOpenSuite open signer: self replicaCredential floor: (TesseraFloor fromSigned: configuration floor) roleKind: 1.
	self assert: record position equals: bundle revision.
	self assert: record timeline equals: 1.
	otherGroup := (self fetch: rootRef oid limit: 0) signedBy: self replicaCredential group: 4 suite: TesseraOpenSuite open.
	self
		should: [ (TesseraStatement fromSigned: otherGroup statement) verifiedWith: TesseraOpenSuite open signer: self replicaCredential floor: (TesseraFloor fromSigned: configuration floor) roleKind: 1 ]
		raise: TesseraTrustRefused
]

{ #category : #helpers }
TesseraSupplierTest >> breadthFirstFrom: aRoot in: someMembers [
	"The OIDs of someMembers in the order a breadth-first walk from aRoot over their own references (TesseraObjectVersions referencesOf:) meets them."
	| versions order waiting |
	versions := Dictionary new.
	someMembers do: [ :each | | version |
		version := TesseraTce decode: each.
		versions at: (TesseraObjectVersions oidOf: version) put: version ].
	order := OrderedCollection new.
	waiting := OrderedCollection with: aRoot.
	[ waiting isEmpty ] whileFalse: [ | oid |
		oid := waiting removeFirst.
		order add: oid.
		(TesseraObjectVersions referencesOf: (versions at: oid)) do: [ :each |
			((order includes: each) or: [ waiting includes: each ]) ifFalse: [ waiting add: each ] ] ].
	^ order asArray
]

{ #category : #tests }
TesseraSupplierTest >> testAMachineThatSignsEachMemberIsServedOneMemberToAReply [
	"§1.2 rule 6, 'Evidence awaiting verification' (TM5's slice 5d1): a fetch for a machine that signs each member separately, one statement to a reply (#eachSigned as its fourth element), is answered with the root alone, not complete, and every OID the root references listed as omitted — the catalogue's contents —, so that the stager fetches them one reply after another."
	| catalogue whole one |
	catalogue := self publishCatalogue.
	whole := self fetch: catalogue limit: TesseraProfile stagedBytes.
	one := self ask: home to: #answerFetch: with: { catalogue. TesseraProfile stagedBytes. 0. #eachSigned } asReadOnlyCopy.
	self assert: one hasObjects.
	self deny: one isComplete.
	self assert: one members equals: (whole members copyFrom: 1 to: 1).
	self assert: one omitted equals: (self sorted: (self oidsOf: (whole members copyFrom: 2 to: 2))).
	self assert: one stagedBytes equals: whole members first size + TesseraProfile factCharge
]

{ #category : #running }
TesseraSupplierTest >> probeOf: anOid answeredBy: anAnswer [
	"Whether the home takes anAnswer as the answer to a probe naming anOid (TesseraHome answersProbe:of:; §1.2 rule 8)."
	^ (home request: #answersProbe:of: with: anAnswer with: anOid) observation value
]

{ #category : #tests }
TesseraSupplierTest >> testOnlyWhatVerifiesAnswersAProbe [
	"§1.2 rule 8, 'Answered or failed' (TM5's slice 5d2): a reply that nothing is published under the probed OID has no signed form and answers the probe by lineage and timeline alone, as received from the supplier itself — of the OID's home, this replica's timeline and recovery lineage; one of another lineage, timeline or home answers none, nor does a declined fetch, an answer with objects whose statement does not verify — the one-replica log knows no group to verify one as —, or anything that is no answer of a supplier."
	| catalogue revision unpublished |
	catalogue := self publishCatalogue.
	revision := self ask: home to: #revision.
	unpublished := TesseraOids oidOfHome: configuration home serial: configuration highSerial.
	self assert: (self probeOf: unpublished answeredBy: (TesseraBundle nothingPublishedAt: revision lineage: 1 timeline: configuration timeline home: configuration home)).
	self assert: (self probeOf: unpublished answeredBy: (self fetch: unpublished limit: 0)).
	self deny: (self probeOf: unpublished answeredBy: (TesseraBundle nothingPublishedAt: revision lineage: 2 timeline: configuration timeline home: configuration home)).
	self deny: (self probeOf: unpublished answeredBy: (TesseraBundle nothingPublishedAt: revision lineage: 1 timeline: configuration timeline + 1 home: configuration home)).
	self deny: (self probeOf: unpublished answeredBy: (TesseraBundle nothingPublishedAt: revision lineage: 1 timeline: configuration timeline home: configuration home + 1)).
	self deny: (self probeOf: unpublished answeredBy: (TesseraBundle declinedAt: revision lineage: 1 timeline: configuration timeline home: configuration home)).
	self deny: (self probeOf: catalogue answeredBy: (self fetch: catalogue limit: 0)).
	self deny: (self probeOf: unpublished answeredBy: #unsupported)
]

{ #category : #helpers }
TesseraSupplierTest >> copyOf: aBundle lineage: aLineage timeline: aTimeline home: aHome revision: aRevision items: someItems members: someMembers [
	"aBundle with these parts in place of its own, under the statement and the credential that it came with."
	^ TesseraBundle basicNew
		setKind: aBundle kind lineage: aLineage timeline: aTimeline home: aHome revision: aRevision items: someItems members: someMembers omitted: aBundle omitted completed: aBundle isComplete statement: aBundle statement;
		setCredential: aBundle credential;
		complete
]

{ #category : #tests }
TesseraSupplierTest >> testARelayedReplyIsJudgedByItsStatement [
	"§7.10, 'A relayed staging reply'; §6.5.5; §1.2 rule 4: the judgement of an answer asks nowhere who delivered it, so that any relay may; under signatures that are checked it is refused where a relay changes an OID, a content digest, a fact, a position of publication, the order or the number of the items, or attaches the statement to other bytes, and where the lineage, the timeline, the home or the revision is not the one that was asked for. Nothing in the port relays one: all homes of a deployment are in one group, and each node runs a replica of each (docs/profile.md, difference 26)."
	| suite credential catalogue bundle stager judges items members signed other first |
	suite := TesseraDigestSuite new.
	credential := TesseraCredential fromSigned: (suite
		signRecord: (TesseraTrustRecords machineCredentialSuite: 1 deployment: 'deployment-homes' utf8Encoded lineage: 1 epoch: 1 machine: 'node-1' utf8Encoded roles: { TesseraTrustRecords replicaOfGroup: 3 } publicKey: (suite publicKeyOf: 'node-1'))
		key: 'issuer').
	other := self publishCatalogue.
	catalogue := (self submit: #publishCatalogue:of: with: #(2 8) token: 'another') result oid.
	signed := [ :its | its signedBy: credential group: 3 suite: suite ].
	bundle := signed value: (self fetch: catalogue limit: TesseraProfile stagedBytes).
	stager := TesseraHome newActorBehaviour: { configuration withSuite: suite issuerKey: (suite publicKeyOf: 'issuer'). TesseraPlacingLog new }.
	judges := [ :its | (stager verifiedBundle: its staging: nil fetch: { catalogue. #read }) notNil ].
	self assert: (judges value: bundle).
	items := bundle items.
	first := items first.
	members := bundle members.
	"What a relay changes, the statement staying as it was."
	{
		{ 1. other. first at: 3. first at: 4 }.
		{ 1. first at: 2. first at: 3. TesseraSha384 digestOf: #[] }.
		{ 2. first at: 2. first at: 3 }.
		{ 1. first at: 2. (first at: 3) - 1. first at: 4 } } do: [ :changed |
			self deny: (judges value: (self with: { changed } , items allButFirst members: members in: bundle)) ].
	self deny: (judges value: (self with: items reversed members: members in: bundle)).
	self deny: (judges value: (self with: items allButLast members: members allButLast in: bundle)).
	self deny: (judges value: (self with: items , { items last } members: members in: bundle)).
	self deny: (judges value: (self with: items members: { members first. members last } , (members copyFrom: 3 to: members size) in: bundle)).
	self deny: (judges value: (self with: items members: (self fetch: other limit: TesseraProfile stagedBytes) members in: bundle)).
	self deny: (judges value: (bundle basicCopyWithStatement: bundle statement credential: nil)).
	self deny: (judges value: (bundle basicCopyWithStatement: (TesseraTce encode: { (TesseraTrustRecords partsOfSigned: bundle statement) first. #[] }) credential: bundle credential)) description: 'the statement without its signature'.
	self assert: (judges value: (bundle basicCopyWithStatement: bundle statement credential: bundle credential)).
	"The home and the revision beside the statement are the statement's; the lineage and the timeline beside it are not read."
	{ { bundle home + 1. bundle revision }. { bundle home. bundle revision + 1 } } do: [ :names | | made |
		made := self copyOf: bundle lineage: 1 timeline: 1 home: names first revision: (names at: 2) items: items members: members.
		self deny: (judges value: made) description: names printString ].
	"A true supplier's statement that names another lineage, timeline or home than was asked, or a revision before the object was published."
	{ { 2. 1. bundle home. bundle revision }. { 1. 2. bundle home. bundle revision }. { 1. 1. bundle home + 1. bundle revision }. { 1. 1. bundle home. (first at: 3) - 1 } } do: [ :names | | made |
		made := self copyOf: bundle lineage: names first timeline: (names at: 2) home: (names at: 3) revision: (names at: 4) items: items members: members.
		self deny: (judges value: (signed value: made)) description: names printString ]
]

{ #category : #helpers }
TesseraSupplierTest >> with: someItems members: someMembers in: aBundle [
	^ self copyOf: aBundle lineage: aBundle lineage timeline: aBundle timeline home: aBundle home revision: aBundle revision items: someItems members: someMembers
]
