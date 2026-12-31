"Tessera-Requests against TESSERA §1.1.4 and §1.4 and ADR-T01 D, one image: each test reserves its own timeline, opens shops (TesseraShopFixture roots) at homes the identity authority creates, registers their routes, and works on them as a caller does, through stand-ins and the façade Tessera."
Class {
	#name : #TesseraRequestsTest,
	#superclass : #TestCase,
	#instVars : [ 'timeline', 'authority', 'root', 'session' ],
	#category : 'Tessera-Requests-Tests'
}

{ #category : #helpers }
TesseraRequestsTest >> on: aShop request: aToken send: aSelector with: someArguments [
	^ Tessera atomicOn: aShop requestId: (session requestId: aToken) send: aSelector withArguments: someArguments
]

{ #category : #helpers }
TesseraRequestsTest >> openShop [
	"A new home with a shop as its root, its route registered; answers the shop's stand-in."
	^ self openShopWith: #(#TesseraShopFixture #TesseraItemFixture)
]

{ #category : #helpers }
TesseraRequestsTest >> openShopWith: someClassNames [
	"openShop for a home with these classes, the shop's among them."
	| homeId configuration log home reference |
	homeId := (authority request: #createHome) observation value.
	configuration := TesseraHomeConfiguration
		home: homeId
		timeline: timeline
		group: 'group-1' utf8Encoded
		root: #TesseraShopFixture
		classes: someClassNames
		serials: (authority request: #reserveOidsFor:incarnation: with: homeId with: 1) observation value
		manifest: (TesseraSha384 digestOf: 'tessera-requests-test' utf8Encoded)
		credential: (authority request: #credentialBytes) observation value
		floor: (authority request: #floorBytes) observation value.
	log := (Actor spawn: TesseraLocalLog with: (ActorSpec build: [ :spec | spec name: 'tessera log'; arguments: 'group-1' utf8Encoded ])) reference.
	home := TesseraHome spawnWith: configuration log: log.
	reference := (home request: #open) observation value.
	TesseraRouter register: home timeline: timeline home: homeId.
	^ RemoteStandIn for: TesseraShopFixture oid: reference oid timeline: timeline
]

{ #category : #running }
TesseraRequestsTest >> setUp [
	timeline := TesseraRouter reserveTimeline.
	authority := (Actor spawn: TesseraAuthority with: (ActorSpec build: [ :spec | spec name: 'tessera authority'; arguments: 'deployment-requests' utf8Encoded ])) reference.
	root := self openShop.
	session := TesseraSession issuedBy: authority to: 'caller-A' utf8Encoded
]

{ #category : #tests }
TesseraRequestsTest >> testInsideATransactionNothingIsSentToAHome [
	"Foundation §1.12, F-34.3-890: a message that the stand-in passes on fails as an undeclared read, also where no home could be reached, and a keyed request before its effect. The home has not seen the request: its id serves another one afterwards."
	| nowhere twin id |
	nowhere := RemoteStandIn for: TesseraShopFixture oid: #[9 9 9 9 9 9 9 9 9 9 9 9 9 9 9 9] timeline: timeline.
	twin := RemoteStandIn for: TesseraShopFixture oid: root oid timeline: timeline.
	id := session requestId: 'r1'.
	self should: [ nowhere sold ] raise: TesseraUnavailable.
	{ root. nowhere } do: [ :each |
		self assert: (Transaction atomic: [ [ each sold. #sent ] on: TesseraUndeclaredRead do: [ :e | e return: #refused ] ]) equals: #refused.
		self assert: (Transaction atomic: [ [ each bump. #sent ] on: TesseraUndeclaredRead do: [ :e | e return: #refused ] ]) equals: #refused ].
	self
		assert: (Transaction atomic: [
			[ Tessera atomicOn: root requestId: id send: #stock:count: withArguments: { 'widget'. 6 }. #sent ]
				on: TransactionEffectError
				do: [ :e | e return: #refused ] ])
		equals: #refused.
	self
		assert: (Transaction atomic: [ { root == twin. root ~~ twin. root class == TesseraShopFixture. root = 3. 3 = root. root identityHash = twin identityHash } ]) asArray
		equals: { true. false. true. false. false. true }.
	self assert: (Tessera atomicOn: root requestId: id send: #stock:count: withArguments: { 'widget'. 5 }) equals: 5.
	self assert: root sold equals: 0
]

{ #category : #tests }
TesseraRequestsTest >> testAMutatingSendOutsideARequestIsRefused [
	"Foundation §1.12, F-34.3-891; TESSERA §1.1.4: bump adds one to the count sold."
	self should: [ root bump ] raise: TesseraMutationRequiresRequest.
	self assert: root sold equals: 0
]

{ #category : #tests }
TesseraRequestsTest >> testARecordedRejectionIsSignalledAgainOnRetry [
	| first again |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 1 }.
	first := [ self on: root request: 'r2' send: #reserve:of: with: { 2. 'widget' } ] on: TesseraRejected do: [ :e | e return: { e reason. e detail } ].
	self assert: first equals: { 1. #(#signal #Error 'not enough widget') asArray }.
	self on: root request: 'r3' send: #stock:count: with: { 'widget'. 5 }.
	again := [ self on: root request: 'r2' send: #reserve:of: with: { 2. 'widget' } ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: again = 1 description: 'a recorded rejection is permanent (§1.4)'.
	self assert: (root countOf: 'widget') equals: 6
]

{ #category : #tests }
TesseraRequestsTest >> testARequestRunsOnceUnderItsKey [
	self assert: (self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }) equals: 5.
	self assert: (self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }) = 5 description: 'the retry answers the recorded result; it does not run again'.
	self assert: (root countOf: 'widget') equals: 5.
	self should: [ self on: root request: 'r1' send: #stock:count: with: { 'widget'. 6 } ] raise: TesseraRequestIdConflict.
	self assert: (self on: root request: 'r2' send: #stock:count: with: { 'widget'. 5 }) equals: 10
]

{ #category : #tests }
TesseraRequestsTest >> testAResultIsAStandInOfItsClass [
	| item |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	item := self on: root request: 'r2' send: #item: with: { 'widget' }.
	self assert: item class equals: TesseraItemFixture.
	self assert: item isRemote.
	self assert: item count equals: 5.
	self assert: item label equals: 'widget'.
	self assert: item == (root item: 'widget') description: 'a query answers a stand-in of the same object'.
	self deny: item == root
]

{ #category : #tests }
TesseraRequestsTest >> testASendInsideATurnToAnotherHomeIsRecordedAsUndeclaredRead [
	| other reason queried |
	other := self openShop.
	self on: other request: 'r1' send: #stock:count: with: { 'widget'. 4 }.
	self assert: (other countOf: 'widget') equals: 4.
	reason := [ self on: root request: 'r2' send: #countAt:of: with: { other. 'widget' } ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: reason = 9 description: 'Rejected(UndeclaredRead), R7 reason 9'.
	queried := [ root countAt: other of: 'widget' ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: queried = 9 description: 'a query that sends to another home fails the same way'
]

{ #category : #tests }
TesseraRequestsTest >> testEqualityInsideATurnReadsNoOtherHome [
	"Foundation §1.12: = between stand-ins compares identity, so a turn reads nothing of the other home, which it did not declare, and is not rejected (§1.2 rule 7). Its own home's object is no stand-in there, and equals none."
	| shop other same item |
	shop := root.
	other := self openShop.
	same := RemoteStandIn for: TesseraShopFixture oid: other oid timeline: timeline.
	self on: other request: 'r1' send: #stock:count: with: { 'widget'. 4 }.
	item := other item: 'widget'.
	self
		assert: (Tessera atomicOn: shop requestId: (session requestId: 'e1') do: [ { other = same. other = item. other ~= same. other = shop. shop = other } ]) asArray
		equals: { true. false. false. false. false }.
	self assert: (Transaction atomic: [ { other = same. other = item. other ~= item } ]) asArray equals: { true. false. true }
]

{ #category : #tests }
TesseraRequestsTest >> testObjectsEqualAtTheirHomeDifferThroughTheirStandIns [
	"Foundation §1.12, F-34.3-895: the = and hash of a class, a crate's by its contents, decide within the home alone. Outside, two stand-ins are equal where they name one object."
	| shop one another |
	shop := self openShopWith: #(#TesseraShopFixture #TesseraItemFixture #TesseraShelfFixture #TesseraCrateFixture).
	self assert: (self on: shop request: 'r1' send: #keepTwoCrates with: {  }) asArray equals: { true. 1 }.
	one := shop crateAt: 1.
	another := shop crateAt: 2.
	self assert: one contents equals: another contents.
	self assert: (one = another) == false.
	self assert: (one ~= another) == true.
	self assert: (Set with: one with: another) size equals: 2.
	self assert: one = (shop crateAt: 1) description: 'another stand-in of the same crate'.
	self assert: one hash equals: (shop crateAt: 1) hash
]

{ #category : #tests }
TesseraRequestsTest >> testASendToAStandInIsAStrictQuery [
	self assert: (self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }) equals: 5.
	self assert: (root countOf: 'widget') equals: 5.
	self assert: root sold equals: 0.
	self assert: root labels equals: #('widget') asArray
]

{ #category : #tests }
TesseraRequestsTest >> testAStandInArgumentIsTheResidentAtItsHome [
	| item |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	item := root item: 'widget'.
	self assert: (root countOfItem: item) equals: 5.
	self on: root request: 'r2' send: #reserve:of: with: { 2. 'widget' }.
	self assert: (root countOfItem: item) equals: 3
]

{ #category : #tests }
TesseraRequestsTest >> testAStandInIsOfItsObjectsClassAndAnswersItsProtocolLocally [
	self assert: root class equals: TesseraShopFixture.
	self assert: root isRemote.
	self assert: (root isKindOf: TesseraObject).
	self assert: (root isKindOf: RemoteObject).
	self assert: root == (RemoteStandIn for: TesseraShopFixture oid: root oid timeline: timeline) description: 'identity is the OID and the timeline (ADR-T01 D.4)'.
	self assert: root timeline equals: timeline
]

{ #category : #helpers }
TesseraRequestsTest >> on: aShop request: aToken stock: aLabel count: anInteger [
	"A request in the block form whose block, one of this method, captures aShop, aLabel and anInteger: the same block, so the same binding, for the same inputs at every call."
	^ Tessera atomicOn: aShop requestId: (session requestId: aToken) do: [ aShop stock: aLabel count: anInteger ]
]

{ #category : #helpers }
TesseraRequestsTest >> twoBlocksCapturing: aValue [
	"Two clean blocks of one method, its first and its second, capturing aValue."
	^ { [ aValue ]. [ aValue printString ] }
]

{ #category : #tests }
TesseraRequestsTest >> testTheCodeIdentityNamesTheBlocksCode [
	"Decision T22: a block's code identity is H(TCE([67, className, isMeta, selector, disassembly, blockIndex])), one for every closure of one block, another for another block; its locator finds the code, which the home takes only under that identity."
	| blocks one again other method |
	blocks := self twoBlocksCapturing: 7.
	one := TesseraCode requestBlockOf: blocks first.
	again := TesseraCode requestBlockOf: (self twoBlocksCapturing: 7) first.
	other := TesseraCode requestBlockOf: (blocks at: 2).
	method := self class compiledMethodAt: #twoBlocksCapturing:.
	self assert: one first codeIdentity = (TesseraRecords digestOf: { 67. 'TesseraRequestsTest' utf8Encoded. false. 'twoBlocksCapturing:' utf8Encoded. method disassembly utf8Encoded. 1 }) description: 'H of the record 67'.
	self assert: one first = again first description: 'one block with the same inputs: one value of kind 9'.
	self deny: one first codeIdentity = other first codeIdentity description: 'another block of the method, another identity'.
	self assert: one first inputs equals: #(7) asArray.
	self assert: (one at: 2) equals: { one first codeIdentity. #TesseraRequestsTest. false. #twoBlocksCapturing:. 1 }.
	self assert: (TesseraCode blockFor: one first tesseraStructure locators: { one at: 2 }) equals: { method. 1 }.
	self assert: (TesseraCode blockFor: one first tesseraStructure locators: { other at: 2 }) isNil description: 'a locator of another identity finds nothing'.
	self assert: (TesseraCode blockFor: other first tesseraStructure locators: { { other first codeIdentity. #TesseraRequestsTest. false. #twoBlocksCapturing:. 1 } }) isNil description: 'a locator naming another block is not taken'
]

{ #category : #tests }
TesseraRequestsTest >> testABlockRequestRunsOnceUnderItsKey [
	"TESSERA §1.2, §1.4; edition 18 R6's operation [2, block]: the block runs at its receiver's home once under its key, the stand-in it captures resolved to the resident there; the same block with the same inputs under the key answers the recorded result; other inputs, or the send form, under the key are another binding."
	self assert: (self on: root request: 'b1' stock: 'widget' count: 5) equals: 5.
	self assert: (self on: root request: 'b1' stock: 'widget' count: 5) = 5 description: 'the retry answers the recorded result; it does not run again'.
	self assert: (root countOf: 'widget') equals: 5.
	self should: [ self on: root request: 'b1' stock: 'widget' count: 6 ] raise: TesseraRequestIdConflict.
	self should: [ self on: root request: 'b1' send: #stock:count: with: { 'widget'. 5 } ] raise: TesseraRequestIdConflict.
	self assert: (self on: root request: 'b2' stock: 'widget' count: 1) equals: 6
]

{ #category : #tests }
TesseraRequestsTest >> testABlockThatCannotShipIsRefusedBeforeItIsSent [
	"A block that is not clean (hood item H10: here self, and a non-local return) signals CleanBlockError, one that captures an object that is no value TesseraEncodingError, at the caller: nothing is sent, and the key stays free."
	| notes shop |
	notes := OrderedCollection new.
	shop := root.
	self should: [ Tessera atomicOn: shop requestId: (session requestId: 'b1') do: [ self assert: true ] ] raise: CleanBlockError.
	self should: [ Tessera atomicOn: shop requestId: (session requestId: 'b1') do: [ ^ shop ] ] raise: CleanBlockError.
	self should: [ Tessera atomicOn: shop requestId: (session requestId: 'b1') do: [ notes size ] ] raise: TesseraEncodingError.
	self assert: (self on: shop request: 'b1' stock: 'widget' count: 2) = 2 description: 'nothing was recorded under the key'
]

{ #category : #tests }
TesseraRequestsTest >> testABlockWhoseCodeTheHomeCannotFindIsMalformed [
	"Decision T22: an attempt whose block the home cannot find from its locators, or whose locator names a clean block of another identity, is malformed and creates no request record (§1.4); the same request with its locator then commits under the key."
	| shop parts identity missing wrong |
	shop := root.
	parts := Tessera blockRequestOn: shop provided: #() do: [ shop stock: 'widget' count: 3 ].
	missing := TesseraRouter submit: (Tessera attemptOn: shop requestId: (session requestId: 'b1') request: { parts first. parts at: 2. #() } attempt: 1) toHomeOf: shop.
	self assert: missing kind equals: #malformed.
	identity := (parts at: 3) first first.
	wrong := TesseraRouter submit: (Tessera attemptOn: shop requestId: (session requestId: 'b1') request: { parts first. parts at: 2. { { identity. #TesseraRequestsTest. false. #twoBlocksCapturing:. 1 } } } attempt: 1) toHomeOf: shop.
	self assert: wrong kind equals: #malformed.
	self assert: (Tessera deliver: parts on: shop requestId: (session requestId: 'b1') attempt: 1) equals: 3.
	self assert: (root countOf: 'widget') equals: 3
]

{ #category : #tests }
TesseraRequestsTest >> testPreconditionsAreEvaluatedBeforeTheOperation [
	"Edition 18 R6, R7; decision T22: each precondition is evaluated in order against the home's state before the operation; the first that does not answer true records the request as rejected with reason 2 and its index from 0, one that fails as an application failure; the operation then does not run."
	| shop done refused failed |
	shop := root.
	self on: shop request: 'p0' stock: 'widget' count: 2.
	done := Tessera atomicOn: shop requestId: (session requestId: 'p1') provided: { [ (shop countOf: 'widget') > 0 ]. [ true ] } do: [ shop reserve: 1 of: 'widget' ].
	self assert: done equals: 1.
	refused := [ Tessera atomicOn: shop requestId: (session requestId: 'p2') provided: { [ true ]. [ (shop countOf: 'widget') > 5 ] } do: [ shop reserve: 1 of: 'widget' ] ] on: TesseraRejected do: [ :e | e return: { e reason. e detail } ].
	self assert: refused equals: #(2 1) asArray.
	failed := [ Tessera atomicOn: shop requestId: (session requestId: 'p3') provided: { [ shop noSuchQuery ] } do: [ shop reserve: 1 of: 'widget' ] ] on: TesseraRejected do: [ :e | e return: { e reason. e detail } ].
	self assert: failed equals: { 1. #(#doesNotUnderstand #noSuchQuery) asArray }.
	self assert: (shop countOf: 'widget') equals: 1
]

{ #category : #tests }
TesseraRequestsTest >> testACapturedStandInOfAnotherHomeIsAnUndeclaredRead [
	"A stand-in a block captures of another home's object arrives as a stand-in of its class; a send to it inside the turn is Rejected(UndeclaredRead), R7 reason 9 (§1.2, rule 7), as for an argument."
	| shop other reason |
	shop := root.
	other := self openShop.
	self on: other request: 'r1' send: #stock:count: with: { 'widget'. 4 }.
	reason := [ Tessera atomicOn: shop requestId: (session requestId: 'b1') do: [ other countOf: 'widget' ] ] on: TesseraRejected do: [ :e | e return: e reason ].
	self assert: reason = 9 description: 'Rejected(UndeclaredRead), R7 reason 9'
]

{ #category : #helpers }
TesseraRequestsTest >> itemAfter: anItem by: anInteger [
	"A stand-in of the home's OID that comes anInteger after anItem's, under which nothing need be published."
	^ RemoteStandIn for: TesseraItemFixture oid: (TesseraOids oidOfHome: (TesseraOids homeOf: anItem oid) serial: (TesseraOids serialOf: anItem oid) + anInteger) timeline: timeline
]

{ #category : #tests }
TesseraRequestsTest >> testAReferenceToAnUnpublishedObjectOfItsOwnHomeIsKept [
	"§1.1.2 ('Holding a reference is legal also where nothing is published under its OID … in the turn's own home as in another'; §7.2, 'A reference under which nothing is published'): a turn stores a reference to an OID of its own home that nobody has given out, and commits; a send to it is Rejected(NotYetPublished); and the home goes on. It answered nobody again, since no replica could apply the entry: any caller could end a home so, with an argument that names an OID it made up."
	| item ghost |
	item := self on: root request: 'i1' send: #publishNew:count: with: { 'catalog'. 3 }.
	ghost := self itemAfter: item by: 5000.
	#(#field #array #set) do: [ :kind |
		self assert: (self on: root request: 'k' , kind send: #keep:in: with: { ghost. kind }) description: kind.
		self assert: root sold = 0 description: kind ].
	self assert: (self on: root request: 'k' send: #keep: with: { ghost }).
	self assert: ([ self on: root request: 'l' send: #labelOfKept with: #() ] on: TesseraRejected do: [ :e | e return: e reason ]) equals: 10.
	self assert: (self on: root request: 's' send: #stock:count: with: { 'widget'. 2 }) equals: 2.
	self should: [ root deepCopy ] raise: DeepCopyRefused.
	self assert: (root level1Copy isKept: ghost) equals: { true }
]

{ #category : #tests }
TesseraRequestsTest >> testAFieldsReferenceIsEveryOtherOfItsObject [
	"§1.1.1 ('Within a timeline, == and identityHash are invariant'), F-34.3-899: a reference to an object of another home that a turn stores is == and = to any other reference to it, one that the turn makes anew among them, with the same identityHash, in that turn, in every later one and in a query, held in a field or in a collection. A field held a value of its own once its entry was applied, and compared different from then on."
	| other again same |
	other := self openShop.
	again := RemoteStandIn for: TesseraShopFixture oid: other oid timeline: timeline.
	same := (1 to: 7) collect: [ :i | true ].
	#(#field #array #set) do: [ :kind |
		self assert: (self on: root request: 'k' , kind send: #keepComparing:in: with: { other. kind }) asArray = (same , same) asArray description: 'in the turn, ' , kind.
		self assert: (self on: root request: 'l' , kind send: #comparing: with: { again }) asArray = same asArray description: 'in a later turn, ' , kind.
		self assert: (root comparing: again) asArray = same asArray description: 'in a query, ' , kind.
		self deny: ((root comparing: root) copyFrom: 1 to: 4) asArray = (same copyFrom: 1 to: 4) asArray description: 'another object, ' , kind ]
]

{ #category : #tests }
TesseraRequestsTest >> testAValueArrivesIdenticalOrIsRefused [
	"A value that crosses to or from a home, or that a home keeps, arrives == to the one that was sent, never as an equal one of another class, scale or sign; one that has no form in edition MT-4 is refused before anything is sent. Each goes through a query, a request, a field and back."
	{ 0. -1. SmallInteger maxVal. SmallInteger maxVal + 1. 1 bitShift: 100. (1 bitShift: 100) negated.
		0.0. -0.0. 1.5. 1.0. 5.0e-324. 1.0e300. 1.0e308 * 10. 0.0 / 0.0.
		$a. Character value: 16r1F600. #abc. #at:put:. 'abc'. ''. 'Zürich'. #[]. #[1 2]. #(1 (2 $a #b 'c' 1.5) nil true). nil. true. false } withIndexDo: [ :value :i |
			self assert: (root returning: value) == value description: 'a query, ' , value printString.
			self assert: (self on: root request: 'v' , i printString send: #keepAndReturn: with: { value }) == value description: 'a request, ' , value printString.
			self assert: root large == value description: 'a field, ' , value printString ].
	{ 1 / 3. 1.50s2. 3s0. 1 to: 5. 1 -> 2. 1 @ 2. TesseraPairFixture first: 1 second: 2 } withIndexDo: [ :value :i |
		self should: [ root returning: value ] raise: TesseraEncodingError.
		self should: [ self on: root request: 'r' , i printString send: #keepAndReturn: with: { value } ] raise: TesseraEncodingError ].
	self assert: root large == false description: 'nothing was sent'
]

{ #category : #tests }
TesseraRequestsTest >> testAStandInHasTheIdentityHashOfTheTurnThatMadeItsObject [
	"§1.1.1, F-34.3-894: the identityHash that the turn saw which made the object is its stand-in's."
	| hash |
	hash := self on: root request: 'n1' send: #keepNew: with: { 'a' }.
	self assert: (root item: 'a') identityHash equals: hash
]

{ #category : #tests }
TesseraRequestsTest >> testAReferenceThatATurnMakesToItsOwnObjectIsTheObject [
	"§1.1.1, F-34.3-899: in the code of a turn, or of a query, a reference made to an object of its own home is that object; made anywhere else, or on another timeline, it is a stand-in."
	self assert: (self on: root request: 'r1' send: #refersToItself:timeline: with: { root oid. timeline }).
	self assert: (root refersToItself: root oid timeline: timeline).
	self deny: (self on: root request: 'r2' send: #refersToItself:timeline: with: { root oid. timeline + 1 }).
	self assert: (RemoteStandIn for: TesseraShopFixture oid: root oid timeline: timeline) isRemote
]

{ #category : #tests }
TesseraRequestsTest >> testAReferenceKeptBeforeItsObjectIsPublishedIsTheObject [
	"§1.1.1: once an object is published under the OID that a field holds, the field holds that object, as it does at a replica that is rebuilt then: == and a Set's includes: find it. The fields that hold such an OID are filled again."
	#(#field #array #set) doWithIndex: [ :kind :i | | last item |
		last := self on: root request: 'a' , kind send: #publishNew:count: with: { 'last'. i }.
		self assert: (self on: root request: 'k' , kind send: #keep:in: with: { self itemAfter: last by: (kind = #field ifTrue: [ 1 ] ifFalse: [ 2 ]). kind }).
		item := self on: root request: 'b' , kind send: #publishNew:count: with: { 'new'. i }.
		self assert: item == (self itemAfter: last by: (kind = #field ifTrue: [ 1 ] ifFalse: [ 2 ])) description: 'the case names the OID given out next, ' , kind.
		self assert: ((self on: root request: 'c' , kind send: #isKept: with: { item }) allSatisfy: [ :each | each ]) description: kind ]
]

{ #category : #tests }
TesseraRequestsTest >> testAValueIsAsImmutableAsWhatItHolds [
	"§1.1.3 ('if … every object it references is deeply immutable'): a value counts as deeply immutable only where every identity object that it holds, in its fields or in those of a value it holds, is one. The flag test answered true for every value, in a turn and outside. publishDeeplyImmutable sent to a value freezes what it holds, or is refused as it is for the mutable object held; a value that holds one is not copied."
	| mutable immutable |
	self on: root request: 's1' send: #stock:count: with: { 'widget'. 5 }.
	mutable := root item: 'widget'.
	immutable := self on: root request: 's2' send: #publishNew:count: with: { 'catalog'. 3 }.
	self assert: #(1 #(1 2)) isDeeplyImmutable.
	self assert: (TesseraPairFixture first: 1 second: 'two') isDeeplyImmutable.
	self assert: (TesseraPairFixture first: 1 second: immutable) isDeeplyImmutable.
	self deny: (TesseraPairFixture first: 1 second: mutable) isDeeplyImmutable.
	self deny: (TesseraPairFixture first: (TesseraPairFixture first: mutable second: 1) second: immutable) isDeeplyImmutable.
	self deny: (TesseraPairFixture first: OrderedCollection new second: 2) isDeeplyImmutable.
	self assert: (self on: root request: 'r1' send: #testPairsWith: with: { 'widget' }) equals: #(false false false true true) asArray.
	self assert: (self on: root request: 'r2' send: #publishPairWith:new: with: { 'gadget'. true }).
	self assert: (self rejectionOf: [ self on: root request: 'r3' send: #publishPairWith:new: with: { 'widget'. false } ]) equals: { 4. self referenceOf: mutable }.
	self assert: (self rejectionOf: [ self on: root request: 'r4' send: #copyPairWith: with: { 'widget' } ]) first equals: 1.
	self assert: 5 publishDeeplyImmutable equals: 5.
	self should: [ (TesseraPairFixture first: 1 second: mutable) publishDeeplyImmutable ] raise: TesseraMutationRequiresRequest
]

{ #category : #tests }
TesseraRequestsTest >> testAnArrayCrossesAsACopy [
	"Foundation §1.12, F-34.3-903: an Array arrives as a copy, and one that stands in two places as two. As an argument it is read-only in the turn, with every Array in it: a store is refused there and then. As an answer it is the sender's to change. Neither changes the one that was sent, nor what the home keeps."
	| sent var answer twice |
	sent := { 1. { 2 } }.
	{ [ :selector :arguments | root perform: selector withArguments: arguments ].
		[ :selector :arguments | self on: root request: 'r' , selector , arguments size printString , arguments first printString send: selector with: arguments ] } do: [ :way |
			self assert: (way value: #storeInto: value: { sent }) equals: { #refused. 1 }.
			self assert: (way value: #storeInto: value: { sent at: 2 }) equals: { #refused. 2 }.
			self deny: (way value: #isOne:and: value: { sent. sent }).
			answer := way value: #returning: value: { sent }.
			self deny: answer == sent.
			self assert: answer equals: sent ].
	answer := self on: root request: 'k1' send: #keepAndReturn: with: { sent }.
	answer at: 1 put: 7.
	(answer at: 2) at: 1 put: 8.
	self assert: root large equals: { 1. { 2 } }.
	sent at: 1 put: 6.
	self assert: root large equals: { 1. { 2 } }.
	root large at: 1 put: 7.
	self assert: root large equals: { 1. { 2 } }.
	self assert: (self on: root request: 'k2' send: #storeIntoLarge with: {  }) equals: { 9. { 2 } }.
	self assert: { sent. answer } equals: { { 6. { 2 } }. { 7. { 8 } } }.
	twice := root oneArrayTwice.
	self deny: twice first == (twice at: 2).
	self assert: twice equals: { { 1 }. { 1 } }
]

{ #category : #tests }
TesseraRequestsTest >> testAnArrayThatHoldsItselfIsRefused [
	"Foundation §1.12, F-34.3-903: an Array that holds itself, at any depth, is refused as an argument before anything is sent, so the request's id serves another one, and in place of the answer (TesseraHomeTest >> testAnArrayThatHoldsItselfEndsTheAttemptAlone has the home's side)."
	| direct deeper |
	direct := Array new: 1.
	direct at: 1 put: direct.
	deeper := Array new: 1.
	deeper at: 1 put: { 1. { deeper } }.
	{ direct. deeper } withIndexDo: [ :array :i |
		self should: [ root returning: array ] raise: TesseraEncodingBoundError.
		self should: [ self on: root request: 'a' , i printString send: #returning: with: { array } ] raise: TesseraEncodingBoundError ].
	self should: [ root arrayThatHoldsItself ] raise: TesseraUnavailable.
	self should: [ self on: root request: 'b1' send: #arrayThatHoldsItself with: {  } ] raise: TesseraUnavailable.
	self assert: (self on: root request: 'a1' send: #returning: with: { 1 }) equals: 1
]

{ #category : #tests }
TesseraRequestsTest >> testWhatBecomesOfARequestWhoseAnswerMayNotCross [
	"Foundation §1.12: 'Where the answer of the block may not cross, nothing that the block changed is kept. The request is recorded as rejected, except where the answer passes a bound of the home, such as the one on nesting: then nothing is recorded under its key (TESSERA §1.3).' A collection is refused for what it is, and the same key gets the same refusal. An answer that nests too deep, and an Array that holds itself, which nests without end, leave the key to another request."
	| shop |
	shop := root.
	2 timesRepeat: [
		self assert: (self rejectionOf: [
			Tessera atomicOn: shop requestId: (session requestId: 'a') do: [ shop bump. OrderedCollection with: 1 ] ]) equals: { 1. { #resultNotAValue. #OrderedCollection } }.
		self assert: root sold equals: 0 ].
	self should: [ self on: root request: 'a' send: #bump with: {  } ] raise: TesseraRequestIdConflict.
	{ [ shop bump. shop nest: 2048 around: 1 ]. [ shop bump. shop arrayThatHoldsItself ] } withIndexDo: [ :block :i | | token |
		token := 'b' , i printString.
		2 timesRepeat: [
			self
				assert: ([ Tessera atomicOn: shop requestId: (session requestId: token) do: block ] on: TesseraUnavailable do: [ :e | e return: e messageText ])
				equals: 'not admitted: LimitExceeded(nesting)'.
			self assert: root sold equals: i - 1 ].
		self on: root request: token send: #bump with: {  }.
		self assert: root sold equals: i ]
]

{ #category : #tests }
TesseraRequestsTest >> testHowDeepAnArrayMayNestInEachDirection [
	"Foundation §1.12: an Array that 'nests deeper than the encoding of a home allows' is refused. An Array takes two levels of the encoding (edition 18 R2, a tuple), and what holds it takes some more (§1.3): the result one, so that 2,047 Arrays are its 4,095 levels; the binding more for an argument, and more again for what a block has captured. One Array more is refused, on the way there before anything is sent, so that the key serves another request."
	| shop depthOf nested |
	shop := root.
	depthOf := [ :array | | var depth var inner |
		depth := 0.
		inner := array.
		[ inner isArray ] whileTrue: [ depth := depth + 1. inner := inner first ].
		depth ].
	nested := [ :depth | (1 to: depth) inject: 1 into: [ :inner :i | { inner } ] ].
	self assert: (depthOf value: (self on: root request: 'a' send: #nest:around: with: { 2047. 1 })) equals: 2047.
	self should: [ self on: root request: 'b' send: #nest:around: with: { 2048. 1 } ] raise: TesseraUnavailable.
	self assert: (self on: root request: 'c' send: #sizeOf: with: { nested value: 2046 }) equals: 1.
	self should: [ self on: root request: 'd' send: #sizeOf: with: { nested value: 2047 } ] raise: TesseraEncodingBoundError.
	{ 2045. 2046 } withIndexDo: [ :depth :i | | captured block |
		captured := nested value: depth.
		block := [ shop sizeOf: captured ].
		i = 1
			ifTrue: [ self assert: (Tessera atomicOn: shop requestId: (session requestId: 'e') do: block) equals: 1 ]
			ifFalse: [ self should: [ Tessera atomicOn: shop requestId: (session requestId: 'f') do: block ] raise: TesseraEncodingBoundError ] ].
	#('b' 'd' 'f') do: [ :token | self assert: (self on: root request: token send: #sizeOf: with: { { 1. 2 } }) equals: 2 ]
]

{ #category : #tests }
TesseraRequestsTest >> testAReferenceInAnArrayArrivesAsItsObject [
	"§1.1.4, edition 18 R2 (kinds 5 and 7): a live reference in a tuple is one as it is by itself. In an Array among a request's arguments, however deep, or among the values that its block captures, it is the object of the turn's home, or a stand-in of another home's object; it arrived as a TesseraQualifiedReference, a value that understands none of the object's messages."
	| widget gadget other pairs |
	self on: root request: 's1' send: #stock:count: with: { 'widget'. 5 }.
	self on: root request: 's2' send: #stock:count: with: { 'gadget'. 1 }.
	widget := root item: 'widget'.
	gadget := root item: 'gadget'.
	other := self openShop.
	pairs := { { widget. 2 }. { gadget. 3 } }.
	self assert: (self on: root request: 'r1' send: #restockAll: with: { pairs }) equals: #('widget' 'gadget') asArray.
	self assert: { widget count. gadget count } equals: #(7 4) asArray.
	self assert: (Tessera atomicOn: root requestId: (session requestId: 'r2') do: [ (pairs at: 2) first restock: 1; count ]) equals: 5.
	self assert: (self rejectionOf: [ self on: root request: 'r3' send: #restockAll: with: { { { other. 1 } } } ]) equals: { 9. self referenceOf: other }.
	self assert: (self rejectionOf: [ root restockAll: { { other. 1 } } ]) equals: { 9. self referenceOf: other }
]

{ #category : #tests }
TesseraRequestsTest >> testNoHandlerKeepsAnUndeclaredReadFromTheTurn [
	"§1.1.4, §1.2 rule 7, §1.1.2 ('no handler in a turn catches the rejection'); F-34.3-893: a send to an object of another home that the request did not declare is recorded Rejected(UndeclaredRead) before any code of the application can react, and changes nothing, whatever the application has around it; a query fails with that reason. A handler of Exception or of Notification took the signal by which the send asked the turn before, and the turn committed with the handler's value."
	| other undeclared |
	other := self openShop.
	undeclared := { 9. self referenceOf: other }.
	#(#none #exception #notification #set #resuming #ensure #curtailed) do: [ :way |
		self assert: (self rejectionOf: [ self on: root request: 'r' , way send: #addSoldOf:under: with: { other. way } ]) = undeclared description: 'a turn, ' , way.
		self assert: (self rejectionOf: [ root soldOf: other under: way ]) = undeclared description: 'a query, ' , way ].
	self assert: (self rejectionOf: [ self on: root request: 'child' send: #soldOf:inAChildUnder: with: { other. #exception } ]) = undeclared description: 'in a transaction inside the turn'.
	self assert: root sold equals: 0
]

{ #category : #running }
TesseraRequestsTest >> tearDown [
	"Drop the routes of this test's timeline, so that its homes' actors can be reclaimed."
	timeline ifNotNil: [ :each | TesseraRouter unregisterTimeline: each ]
]

{ #category : #tests }
TesseraRequestsTest >> testDroppingATimelinesRoutesLeavesTheOthers [
	"A route holds its home's actor strongly (ADR-023 C.2), so a deployment drops its routes when it is done: TesseraRouter unregisterTimeline: drops those of one timeline and no other's, after which that timeline's stand-ins reach no home."
	| otherTimeline |
	self openShop.
	self assert: (TesseraRouter homesOfTimeline: timeline) size equals: 2.
	self assert: (TesseraRouter routedTimelines includes: timeline).
	otherTimeline := TesseraRouter reserveTimeline.
	TesseraRouter register: authority timeline: otherTimeline home: 7.
	self assert: (TesseraRouter unregisterTimeline: timeline) equals: 2.
	self assert: (TesseraRouter homesOfTimeline: timeline) isEmpty.
	self deny: (TesseraRouter routedTimelines includes: timeline).
	self assert: (TesseraRouter homesOfTimeline: otherTimeline) equals: #(7) asArray.
	self should: [ root countOf: 'widget' ] raise: TesseraUnavailable.
	self should: [ self on: root request: 'r' send: #bump with: #() ] raise: TesseraUnavailable.
	self should: [ Tessera closeSession: session at: root ] raise: TesseraUnavailable.
	self should: [ root deepCopy ] raise: DeepCopyRefused.
	self assert: (TesseraRouter unregisterTimeline: otherTimeline) equals: 1
]

{ #category : #helpers }
TesseraRequestsTest >> rejectionOf: aBlock [
	"{ reason. detail } of the TesseraRejected aBlock signals, or #none."
	^ [ aBlock value. #none ] on: TesseraRejected do: [ :e | e return: { e reason. e detail } ]
]

{ #category : #helpers }
TesseraRequestsTest >> referenceOf: aStandIn [
	^ TesseraQualifiedReference timeline: aStandIn timeline oid: aStandIn oid
]

{ #category : #tests }
TesseraRequestsTest >> testPublishDeeplyImmutableFreezesAndPublishes [
	"TESSERA §1.1.3, §7.2's object-model cases: a temporary published deeply immutable is published with the turn and carries the flag — the flag test answers true inside a turn and as a strict query, publishDeeplyImmutable answers it unchanged —, and a later store into it is Rejected(ImmutabilityViolation) naming it, every retry the same, the object unchanged."
	| item |
	item := self on: root request: 'i1' send: #publishNew:count: with: { 'catalog'. 3 }.
	self assert: (item isKindOf: TesseraItemFixture) description: 'a live reference, a stand-in of its class'.
	self assert: item isDeeplyImmutable description: 'the flag test, a strict query of its home'.
	self assert: item count equals: 3.
	self assert: (self on: root request: 'i2' send: #isImmutable: with: { item }) description: 'and inside a turn'.
	self assert: (self on: root request: 'i3' send: #republish: with: { item }) == item description: 'a deeply immutable receiver is answered unchanged'.
	self assert: (self rejectionOf: [ self on: root request: 'i4' send: #restock:by: with: { item. 1 } ]) equals: { 4. self referenceOf: item }.
	self assert: (self rejectionOf: [ self on: root request: 'i4' send: #restock:by: with: { item. 1 } ]) equals: { 4. self referenceOf: item }.
	self assert: item count equals: 3
]

{ #category : #tests }
TesseraRequestsTest >> testWhatBreaksImmutabilityAbortsTheTurn [
	"TESSERA §1.1.3, §7.2's object-model cases, one home: a store into a frozen temporary (null), publishDeeplyImmutable sent to a published mutable object (no in-place conversion, naming it), and a frozen graph that references a published mutable object (naming that one) are each Rejected(ImmutabilityViolation) and publish nothing; so is a violation the application catches. The flag test of a mutable object answers false, and its turn commits."
	| widget |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	widget := root item: 'widget'.
	self assert: (self rejectionOf: [ self on: root request: 'r2' send: #publishNewThenRestock: with: { 'catalog' } ]) equals: #(4 nil) asArray.
	self assert: (self rejectionOf: [ self on: root request: 'r3' send: #publishItem: with: { 'widget' } ]) equals: { 4. self referenceOf: widget }.
	self assert: (self rejectionOf: [ self on: root request: 'r3' send: #publishItem: with: { 'widget' } ]) equals: { 4. self referenceOf: widget }.
	self assert: (self rejectionOf: [ self on: root request: 'r4' send: #publishPairWith: with: { 'widget' } ]) equals: { 4. self referenceOf: widget }.
	self assert: (self rejectionOf: [ self on: root request: 'r5' send: #publishItemCatching: with: { 'widget' } ]) equals: { 4. self referenceOf: widget }.
	self deny: (self on: root request: 'r6' send: #isItemImmutable: with: { 'widget' }).
	self deny: widget isDeeplyImmutable.
	self assert: (self on: root request: 'r7' send: #restock:by: with: { widget. 1 }) equals: 6
]

{ #category : #tests }
TesseraRequestsTest >> testAStoreIntoAnyFrozenCollectionAbortsTheTurn [
	"TESSERA §1.1.3, 'Freezing happens at the send'; F-34.3-896: a store into a temporary that the turn froze is Rejected(ImmutabilityViolation), null, whatever the kernel's collection — a plain Array, alone, copied, in another Array or held by an object, was compared with itself and its new content published under the flag. A store that the turn undoes before it ends is not found (the port's profile, difference 10)."
	| missed |
	missed := #(#array #copiedArray #innerArray #heldArray #orderedCollection #set #dictionary #byteBuffer) reject: [ :kind |
		(self rejectionOf: [ self on: root request: kind asString send: #storeIntoFrozen: with: { kind } ]) = #(4 nil) asArray ].
	self assert: missed isEmpty description: 'a store was not found in a frozen ' , missed printString.
	self assert: (self on: root request: 'undone' send: #storeIntoFrozen: with: { #undone }) equals: #undone
]

{ #category : #tests }
TesseraRequestsTest >> testDeeplyImmutableCopy [
	"TESSERA §1.1.3, §7.2's object-model cases: deeplyImmutableCopy yields new objects under new OIDs, shares the parts already deeply immutable, is published with the flag, and does not change when the original is later mutated."
	| widget catalog copy shared |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	widget := root item: 'widget'.
	copy := self on: root request: 'r2' send: #copyOf: with: { 'widget' }.
	self deny: copy oid = widget oid description: 'a new OID'.
	self assert: copy isDeeplyImmutable.
	self assert: copy count equals: 5.
	self on: root request: 'r3' send: #restock:by: with: { widget. 4 }.
	self assert: widget count equals: 9.
	self assert: copy count = 5 description: 'the copy is a value as of its turn'.
	catalog := self on: root request: 'r4' send: #publishNew:count: with: { 'catalog'. 1 }.
	shared := self on: root request: 'r5' send: #copyOfPair:with: with: { catalog. 'widget' }.
	self assert: shared equals: #(true false true true 9) asArray
]

{ #category : #tests }
TesseraRequestsTest >> testThePublishingPrimitivesNeedATurn [
	"TESSERA §1.1.3, 'Context': outside a turn the two publishing primitives stop with MutationRequiresRequest — sent to a stand-in, as a strict query of its home; sent to an object of no home, at once — while the flag test is a query; a value is deeply immutable as it is."
	| widget |
	self on: root request: 'r1' send: #stock:count: with: { 'widget'. 5 }.
	widget := root item: 'widget'.
	self should: [ widget publishDeeplyImmutable ] raise: TesseraMutationRequiresRequest.
	self should: [ widget deeplyImmutableCopy ] raise: TesseraMutationRequiresRequest.
	self should: [ OrderedCollection new publishDeeplyImmutable ] raise: TesseraMutationRequiresRequest.
	self deny: OrderedCollection new isDeeplyImmutable.
	self assert: 3 isDeeplyImmutable.
	self assert: 'text' publishDeeplyImmutable equals: 'text'.
	self deny: (self on: root request: 'r2' send: #isItemImmutable: with: { 'widget' })
]

{ #category : #tests }
TesseraRequestsTest >> testTheFacadeSignalsASessionsAnswers [
	"§1.4 rules 1 and 4 through the façade: ClosedSession signals TesseraSessionClosed naming the session; SessionRetired signals TesseraSessionRetired with the disposition, NoDisposition where the home holds none."
	| closed retired dropped |
	closed := [ Tessera answerOf: (TesseraResponse closedSession: 1002 revision: 7) ] on: TesseraSessionClosed do: [ :e | e return: e messageText ].
	self assert: (closed includesSubstring: '1002').
	retired := [ Tessera answerOf: (TesseraResponse sessionRetired: #HadAdmissions revision: 9) ] on: TesseraSessionRetired do: [ :e | e return: e messageText ].
	self assert: retired equals: 'HadAdmissions'.
	dropped := [ Tessera answerOf: (TesseraResponse sessionRetired: nil revision: 9) ] on: TesseraSessionRetired do: [ :e | e return: e messageText ].
	self assert: dropped equals: 'NoDisposition'
]

{ #category : #tests }
TesseraRequestsTest >> testTheFacadeSignalsAChangeThatARestorationLost [
	"T93: an answer with LATE beside it is no ordinary success. TesseraChangeLost names the lineage that carried the request out and has its result, which a handler may take; for a retired one no result is known any more. A rejection found late lacks no change and is a rejection."
	| late committed lost retired rejected |
	late := TesseraTce encode: (TesseraRecords lateKey: { 10. 1. 7. 'alice' utf8Encoded. 1001. 'B' utf8Encoded } lineage: 1 record: #[1] serving: 2 revision: 9).
	committed := (TesseraResponse committed: (TesseraTce encode: (TesseraRecords result: 41)) receipt: #[1] revision: 3) from: 1 serving: 2 late: late.
	lost := [ Tessera answerOf: committed ] on: TesseraChangeLost do: [ :e | e return: { e lineage. e hasResult. e result. e late } ].
	self assert: lost equals: { 1. true. 41. late }.
	self assert: ([ Tessera answerOf: committed ] on: TesseraChangeLost do: [ :e | e resume: nil ]) equals: 41.
	retired := [ Tessera answerOf: ((TesseraResponse retired: #WasCommitted revision: 9) from: 1 serving: 2 late: late) ] on: TesseraChangeLost do: [ :e | e return: e hasResult ].
	self assert: retired equals: false.
	rejected := [ Tessera answerOf: ((TesseraResponse rejected: #[1] receipt: #[2] revision: 3) from: 1 serving: 2 late: late) ] on: TesseraRejected do: [ :e | e return: #rejected ].
	self assert: rejected equals: #rejected.
	self assert: (Tessera answerOf: ((TesseraResponse committed: (TesseraTce encode: (TesseraRecords result: 41)) receipt: #[1] revision: 3) from: 1 serving: 2 late: nil)) equals: 41
]

{ #category : #tests }
TesseraRequestsTest >> testAPreconditionPastTheWorkBoundIsNotAdmitted [
	"A precondition is part of the turn's work (TesseraProfile turnWork; hood item H3): one that never ends is stopped at the bound, the request is NotAdmitted(LimitExceeded(turnWork)), which the façade does not send again (TesseraUnavailable), and the operation never runs."
	| shop text |
	shop := root.
	self on: shop request: 'p0' stock: 'widget' count: 2.
	text := [ Tessera atomicOn: shop requestId: (session requestId: 'p1') provided: { [ shop spin > 0 ] } do: [ shop reserve: 1 of: 'widget' ] ] on: TesseraUnavailable do: [ :e | e return: e messageText ].
	self assert: text = 'not admitted: LimitExceeded(turnWork)' description: text.
	self assert: (shop countOf: 'widget') equals: 2
]

{ #category : #tests }
TesseraRequestsTest >> testARequestDeclaresObjectsOfItsOwnHome [
	"TESSERA §1.2 rule 2 (TM5's slice 5b1): a request declares a deeply immutable object of its own home for reading and its root for its flag alone. A declaration of the turn's own home stages nothing and costs nothing, so the request runs as one that declares nothing, and the turn reads the declared object. A retry under the key answers the recorded result; one with other declarations, or none, is a RequestIdConflict, since two bindings that differ in their declarations alone differ (edition 18 BIND-09). The block form declares as the send form does."
	| catalog |
	catalog := self on: root request: 'c1' send: #publishNew:count: with: { 'catalog'. 3 }.
	self assert: (Tessera atomicOn: root reading: { catalog } testing: { root } requestId: (session requestId: 'd1') send: #stock:count: withArguments: { 'widget'. 5 }) equals: 5.
	self assert: (Tessera atomicOn: root reading: { catalog } testing: { root } requestId: (session requestId: 'd1') send: #stock:count: withArguments: { 'widget'. 5 }) = 5 description: 'the retry answers the recorded result'.
	self assert: (root countOf: 'widget') equals: 5.
	self should: [ Tessera atomicOn: root reading: #() testing: { root } requestId: (session requestId: 'd1') send: #stock:count: withArguments: { 'widget'. 5 } ] raise: TesseraRequestIdConflict.
	self should: [ self on: root request: 'd1' send: #stock:count: with: { 'widget'. 5 } ] raise: TesseraRequestIdConflict.
	self assert: (Tessera atomicOn: root reading: { catalog } testing: #() requestId: (session requestId: 'd2') send: #isImmutable: withArguments: { catalog }) description: 'the turn reads the declared object'.
	self assert: (Tessera atomicOn: root reading: { catalog } testing: { root } requestId: (session requestId: 'd3') do: [ 7 ]) equals: 7
]

{ #category : #tests }
TesseraRequestsTest >> testADeclarationOfAnotherHomesObjectIsNotYetStaged [
	"TESSERA §1.2 rule 3 on TM1's one-replica logs, whose port reaches no replica of another home to fetch from (TesseraLocalLogPort fetch:home:token:; TM5's slice 5b3 stages declared dependencies on a simulated group, TesseraStagingTest): a request that declares another home's object, for reading or for testing, is answered NotAdmitted(UnstagedDependency) and never evaluated, so the façade signals TesseraUnavailable once its deliveries run out. A refusal is never recorded against the key (§1.4), so the key runs afterwards under another binding."
	| other foreign read tested |
	other := self openShop.
	foreign := self on: other request: 'c1' send: #publishNew:count: with: { 'catalog'. 3 }.
	read := [ Tessera atomicOn: root reading: { foreign } testing: #() requestId: (session requestId: 'x1') send: #stock:count: withArguments: { 'widget'. 2 }. nil ] on: TesseraUnavailable do: [ :e | e return: e messageText ].
	self assert: (read notNil and: [ read includesSubstring: 'UnstagedDependency' ]) description: 'a declaration for reading'.
	tested := [ Tessera atomicOn: root reading: #() testing: { other } requestId: (session requestId: 'x1') send: #stock:count: withArguments: { 'widget'. 2 }. nil ] on: TesseraUnavailable do: [ :e | e return: e messageText ].
	self assert: (tested notNil and: [ tested includesSubstring: 'UnstagedDependency' ]) description: 'a declaration for testing'.
	self assert: (self on: root request: 'x1' send: #stock:count: with: { 'widget'. 2 }) = 2 description: 'the refusals recorded nothing against the key'.
	self assert: (root countOf: 'widget') equals: 2
]

{ #category : #tests }
TesseraRequestsTest >> testTheOidsOfTheLargestBindingFitInOneRequestForObservations [
	"§2.3, 'What a request names': 'The OIDs that an attempt declares always fit, because they are references that its binding declares, within the same bound' (§1.2 rule 2; TM5's slice 5e5b). The smallest binding — a unary send without arguments — that declares k + 1 objects of another home, k being TesseraProfile observationOids, is past the binding bound, for reading and for testing alike, so no binding within the bound declares more OIDs than one request for observations names. The most that one declares, found by halving, is reported: 370 at 22 bytes a declaration, more than the 254 that k at §2.3's 32 bytes a reference would have been, which the test asserts, since that is why k counts bare OIDs."
	| target declares var low var high |
	target := RemoteStandIn for: TesseraShopFixture oid: (TesseraOids oidOfHome: 5 serial: 1) timeline: 1.
	declares := [ :count :reading | | standIns |
		standIns := (1 to: count) collect: [ :each | RemoteStandIn for: TesseraShelfFixture oid: (TesseraOids oidOfHome: 7 serial: each) timeline: 1 ].
		[ Tessera sendRequestOn: target send: #size withArguments: #() declared: (reading
				ifTrue: [ Tessera declaredReading: standIns testing: #() ]
				ifFalse: [ Tessera declaredReading: #() testing: standIns ]).
			true ]
			on: TesseraEncodingError
			do: [ :e | e return: false ] ].
	self deny: (declares value: TesseraProfile observationOids + 1 value: true).
	self deny: (declares value: TesseraProfile observationOids + 1 value: false).
	low := 1.
	high := TesseraProfile observationOids + 1.
	[ high - low > 1 ] whileTrue: [ | middle |
		middle := low + high // 2.
		(declares value: middle value: true)
			ifTrue: [ low := middle ]
			ifFalse: [ high := middle ] ].
	self assert: (declares value: low value: false) description: 'a binding that declares ' , low printString , ' objects for testing is past the bound'.
	self assert: low > (TesseraProfile bindingBound - 64 // 32) description: 'the largest binding declares ' , low printString , ' OIDs, no more than k at 32 bytes a reference'.
	Transcript show: 'the largest binding declares ' , low printString , ' objects of another home; one request for observations names ' , TesseraProfile observationOids printString; cr
]

{ #category : #tests }
TesseraRequestsTest >> testADeepCopyFindsItsKeysThatAreObjects [
	"A copy of an object that holds a Set and a Dictionary, whose members and keys are objects: the copies are placed by what they hold (TesseraHashedFill)."
	| bags |
	self on: root request: 'r1' send: #keepBags with: #().
	bags := root deepCopy bags.
	self assert: bags first size equals: 1.
	self assert: (bags first includes: bags first asArray first).
	self assert: (bags last at: { 1. 2 } ifAbsent: [ #none ]) equals: 7
]

{ #category : #tests }
TesseraRequestsTest >> testOnlyTheClassesNamedCross [
	"tessera/docs/modelling.md: exactly these classes and not their subclasses. An instance of a subclass of Array, and a value that says of itself that it is nil, a String, an Array and so on, arrived as the plain object of that kind, and stayed in a field as one. They are refused: as an argument before anything is sent, alone or inside an Array, by a query and by a keyed request, whose id serves another request afterwards; as a result and in a field at the home."
	TesseraShopFixture claims do: [ :claim | | one id |
		one := TesseraShopFixture one: claim.
		id := 'r-' , claim.
		self should: [ root returning: one ] raise: TesseraEncodingError.
		self should: [ root returning: { 1. one } ] raise: TesseraEncodingError.
		self should: [ self on: root request: id send: #keepAndReturn: with: { one } ] raise: TesseraEncodingError.
		self assert: (self on: root request: id send: #keepAndReturn: with: { 7 }) equals: 7.
		self assert: ([ root answerOne: claim ] on: TesseraRejected do: [ :e | e return: e detail ]) equals: { #resultNotAValue. claim = #subclass ifTrue: [ #TesseraRowFixture ] ifFalse: [ #TesseraLabelFixture ] }.
		self should: [ self on: root request: 'a-' , claim send: #answerOne: with: { claim } ] raise: TesseraRejected.
		self should: [ self on: root request: 'k-' , claim send: #keepOne: with: { claim } ] raise: TesseraRejected.
		self assert: root large equals: 7 ].
	self assert: (root returning: { 1. 'a'. #b. $c. #(2 3). #[4]. 1.5. { nil. true } }) equals: { 1. 'a'. #b. $c. #(2 3). #[4]. 1.5. { nil. true } }.
	self assert: (root returning: { 1 bitShift: 100. false }) equals: { 1 bitShift: 100. false }.
	self assert: (root returning: root) == root
]

{ #category : #'tests - values' }
TesseraRequestsTest >> testAnObjectIsPublishedAsWhatItIs [
	"A remote object whose class overrides class, or whose class's own side overrides name: published, answered as a stand-in and changed as an object of its class, whatever it says of it."
	| shop |
	shop := self openShopWith: #(#TesseraShopFixture #TesseraItemFixture #TesseraMaskFixture).
	#(#none #class #classNumber #classNil #classFails) do: [ :claim | | mask |
		mask := self on: shop request: 'mask-' , claim send: #keepMask: with: { claim }.
		self assert: (Behavior nameOf: (Behavior classOf: shop large)) equals: (Behavior nameOf: (Behavior classOf: mask)).
		self assert: (self on: mask request: 'wear-' , claim send: #wear with: #()) equals: 1.
		self assert: (self on: mask request: 'wear again-' , claim send: #wear with: #()) equals: 2 ]
]

{ #category : #'tests - values' }
TesseraRequestsTest >> testAFailureIsRecordedAsWhatItIs [
	"An application's error whose class overrides class, messageText or asString: the request is rejected and recorded, by its class's name and with a text, or with none where it has none."
	#(#(#none 'broken') #(#classNumber 'broken') #(#classNil 'broken') #(#classFails 'broken') #(#textNumber '5') #(#textOdd '') #(#textFails '')) do: [ :pair | | first |
		first := [ self on: root request: 'f-' , pair first send: #failWith: with: { pair first } ] on: TesseraRejected do: [ :e | e return: e detail ].
		self assert: first equals: { #signal. #TesseraFailureFixture. pair last }.
		self should: [ self on: root request: 'f-' , pair first send: #failWith: with: { pair first } ] raise: TesseraRejected ]
]

{ #category : #'review-tm9d' }
TesseraRequestsTest >> testARetiredRejectionFoundLateLacksNoChange [
	"The result of a rejection found late was discarded meanwhile: RetiredRequest(WasRejected) with LATE. Nothing was carried out, and no change is missing (the approved formats, 5)."
	| late answer |
	late := TesseraTce encode: (TesseraRecords lateKey: { 10. 1. 7. 'alice' utf8Encoded. 1001. 'B' utf8Encoded } lineage: 1 record: #[1] serving: 2 revision: 9).
	answer := [ Tessera answerOf: ((TesseraResponse retired: #WasRejected revision: 9) from: 1 serving: 2 late: late) ] on: Error do: [ :e | e return: { e class name asString. e messageText } ].
	self assert: answer first equals: 'TesseraRequestRetired'
]

{ #category : #'review-tm9d' }
TesseraRequestsTest >> lostOutOfATransaction: aResponse [
	^ [ Transaction atomic: [ Tessera answerOf: aResponse ] ] on: Error, TransactionFailure do: [ :e | e return: { e class name asString. e messageText } ]
]

{ #category : #'review-tm9d' }
TesseraRequestsTest >> testALostChangeLeavesATransaction [
	"The class has an escape schema, so that it can leave a transaction: with a result, and for a retired request, which has none."
	| late |
	late := TesseraTce encode: (TesseraRecords lateKey: { 10. 1. 7. 'alice' utf8Encoded. 1001. 'B' utf8Encoded } lineage: 1 record: #[1] serving: 2 revision: 9).
	self assert: (self lostOutOfATransaction: ((TesseraResponse committed: (TesseraTce encode: (TesseraRecords result: 41)) receipt: #[1] revision: 3) from: 1 serving: 2 late: late)) first equals: 'TesseraChangeLost'.
	self assert: (self lostOutOfATransaction: ((TesseraResponse retired: #WasCommitted revision: 9) from: 1 serving: 2 late: late)) first equals: 'TesseraChangeLost'
]
