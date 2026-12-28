"Lookups at the identity authority (TESSERA §1.2 rule 5, 'An OID that no home holds'; §7.2 L2286–L2302; TM5's slice 5e4a), and a rise of the floor during a wait or before an evaluation (§1.2 rule 5, 'Verification records', 'Records of answers'; §7.2 L2291, L2294, L2296, L2324; TM5's slice 5e4b), on the ground of TesseraSeveralGroupsCase — two groups on three machines, the case's home in the first, a second home (A) in the second.

An OID that no home holds is one whose key names a home the identity authority has issued (createHome) and reserved no range to, and which the deployment's directory does not place (unheldOid): the leader of A, finding no home its port places for the key, looks the OID up at the case's authority as soon as its attempt's staging begins (TesseraHome noteLookupsFor:), the world carrying the lookup with the authority's traffic (TesseraWorldLeases lookUp:token:replica:incarnation:); an answer of no range is staged as a fact, and a send to the object or a test of its flag is Rejected(NotYetPublished) naming the OID, A and the revision at which the turn is recorded. The world's faults { #withholdLookups. aBoolean } (the authority cannot be reached) and { #lookupAnsweredBy. node } (a machine not in the role of identity authority answers) make the cases of L2287's second bullet, L2295, and the repeats of L2298 and L2301; the range reserved afterwards, and the home opened under it (homeConfigurationOf:inGroup:), makes L2287's third and fourth bullets and L2292's answered late.

A rise of the floor: { #renew. node } gives a machine a credential of the next epoch (#authority: the authority's, for its lookup answers), and { #raiseFloor. identities } hands every replica the issuer's next floor, revoking those credential identities, read from A's leader's records of its answers (answerRecordsAtA, L2296) or from the world (supplierCredentialOf:home:). A refused answer is dropped and asked for again, in a place or parked (L2294; holdsAtA, #answerDropped), and an attempt that staged a member under a refused credential ends UnstagedDependency before its evaluation, its retry staging again (L2324). Where the authority's first credential is revoked its statements of issuance are refused too, so Alice's session is recorded at A first (recordSessionAtA). L2291, which ADR-T01 B.4 turns into the own home's case, runs twice: an OID whose key names A is A's, never looked up, and decided by A's state at the slot, before and after the turn that publishes it (ownStateFirstPublishingFirst:)."
Class {
	#name : #TesseraLookupTest,
	#superclass : #TesseraSeveralGroupsCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraLookupTest >> atSecond: aSelector with: someArguments reading: someReads testing: someTests token: aToken attempt: anInteger [
	"Alice's attempt anInteger of aSelector at the second home's root (A), its binding declaring someReads for reading and someTests for testing (§1.2 rule 2)."
	^ Tessera attemptOn: secondTarget reading: someReads testing: someTests requestId: (alice requestId: aToken) send: aSelector withArguments: someArguments attempt: anInteger
]

{ #category : #helpers }
TesseraLookupTest >> homeConfigurationOf: aHome inGroup: aGroupName [
	"The configuration of aHome, issued earlier with no range (unheldHome), once the authority has reserved its first ranges now, to be opened in the group named (newHomeConfigurationInGroup:, for a home issued before)."
	| facts |
	(authority request: #reserveOidsFor:incarnation: with: aHome with: 1) observation value.
	(authority request: #reserveEffectIdsFor:incarnation: with: aHome with: 1) observation value.
	facts := (authority request: #factsOfHome: with: aHome) observation value.
	^ self configure: (TesseraHomeConfiguration
		home: (facts at: 3)
		timeline: (facts at: 2)
		group: aGroupName
		root: self rootClass
		classes: self classNames
		serials: (facts at: 4)
		effects: (facts at: 5)
		manifest: (TesseraSha384 digestOf: facts first)
		credential: (facts at: 6)
		floor: (facts at: 7))
]

{ #category : #helpers }
TesseraLookupTest >> lookupsAnswered [
	"How many lookups the authority has answered in the run (TesseraWorld lookupLog)."
	^ (self ask: #lookupLog) count: [ :each | (each at: 2) = #lookupAnswered ]
]

{ #category : #helpers }
TesseraLookupTest >> oidOf: aHome serial: aSerial [
	"A stand-in of the OID of aHome's key and aSerial, in timeline 1."
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (TesseraOids oidOfHome: aHome serial: aSerial) timeline: 1
]

{ #category : #helpers }
TesseraLookupTest >> supplierOfFirstHome [
	"The voter of the first group on the machine of the second group's leader, which a staging at A fetches the first home's objects from first (TesseraWorld machineOf:)."
	^ (world request: #machineOf: with: (self leaderOfGroup: 2)) observation value
]

{ #category : #helpers }
TesseraLookupTest >> unheldHome [
	"A home ID the identity authority issues now and reserves no range to, which the deployment's directory does not place (§1.2 rule 5, 'An OID that no home holds')."
	^ (authority request: #createHome) observation value
]

{ #category : #tests }
TesseraLookupTest >> testAnOidThatNoHomeHoldsIsNotYetPublishedAtTheTurnsHome [
	"§7.2 L2287, first bullet; §1.2 rule 5, 'An OID that no home holds', 'The decision' (TM5's slice 5e4a): at A, a key declares an OID that no reserved range holds — its key names a home the authority issued and reserved no range to — and sends to it. A's leader looks it up at once, the authority finds it in no reserved range, and the key is recorded Rejected(NotYetPublished) naming the OID, A and the revision of A's state the evaluation read (readRevisionOf:; L456; TESSERA v1.6, slice 5m); its retry answers the same rejection. A key that tests the object's flag is rejected so too, and one that declares it and does not send to it commits. No attempt ends with UnstagedDependency, and each attempt is looked up once."
	| unheld sent retry tested quiet |
	unheld := self oidOf: self unheldHome serial: 1.
	sent := self submitToSecond: (self atSecond: #labelOf: with: { unheld } reading: { unheld } testing: #() token: 'n1' attempt: 1).
	self assert: sent isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: sent)).
	retry := self submitToSecond: (self atSecond: #labelOf: with: { unheld } reading: { unheld } testing: #() token: 'n1' attempt: 2).
	self assert: retry isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: sent)).
	tested := self submitToSecond: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'n2' attempt: 1).
	self assert: tested isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: tested)).
	quiet := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 1 } reading: { unheld } testing: #() token: 'n3' attempt: 1).
	self assert: (quiet notNil and: [ quiet isCommitted ]) description: 'the key that does not send to it: ' , quiet printString.
	self assert: 3 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testAnAttemptAwaitingItsLookupWaitsWhileTheAuthorityCannotBeReached [
	"§7.2 L2287, second bullet; §1.2 rule 5, 'The lookup', 'While the authority cannot be reached' (TM5's slice 5e4a): the authority answers no lookup (the world's #withholdLookups) while a key at A awaits one. Past its deadline the attempt holds no place — its hold given up #awaitingPublication — and waits at its position, unanswered; once the authority answers, it takes a place again and is decided, Rejected(NotYetPublished) at the revision its evaluation read (readRevisionOf:), on the one lookup."
	| unheld queued response |
	unheld := self oidOf: self unheldHome serial: 1.
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	queued := self deliver: (self atSecond: #labelOf: with: { unheld } reading: { unheld } testing: #() token: 'w1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 3000.
	self assert: (self responseOn: queued) isNil description: 'answered while the authority could not be reached'.
	self assert: #(#awaitingPublication) asArray equals: ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray.
	self assert: 0 equals: self lookupsAnswered.
	self fault: { #withholdLookups. false } asReadOnlyCopy.
	self runFor: 1000.
	response := self responseOn: queued.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: response)).
	self assert: #(#awaitingPublication #staged) asArray equals: ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray.
	self assert: 1 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testARangeReservedLaterLeavesTheFirstKeyDecided [
	"§7.2 L2287, third and fourth bullets; §1.2 rule 5, 'The fact' (TM5's slice 5e4a): a key at A tests the flag of an OID that no home holds and is recorded Rejected(NotYetPublished), at the revision its evaluation read (readRevisionOf:). Then the authority reserves the range to that home, B, which opens in the first group, its root published under the OID. The first key's retry still answers the rejection. A new key at A, sent once the caller has seen the publication, routes the OID by the record of B's first reservation, which the deployment's directory holds from B's opening (TesseraDirectory rangeOf:; TESSERA v1.6, slice 5m), stages the object from B and follows §1.1.4: the flag test of a mutable object answers false, and nothing is recorded Rejected(NotYetPublished). The new key makes no lookup."
	| home unheld first opened retry fresh |
	home := self unheldHome.
	unheld := self oidOf: home serial: 1.
	first := self submitToSecond: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'r1' attempt: 1).
	self assert: first isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: first)).
	opened := self openHome: (self homeConfigurationOf: home inGroup: ((self ask: #groupNames) at: 1)).
	self assert: unheld oid equals: opened oid.
	retry := self submitToSecond: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'r1' attempt: 2).
	self assert: retry isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: first)).
	fresh := self submitToSecond: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'r2' attempt: 1).
	self assert: (fresh notNil and: [ fresh isCommitted ]) description: 'the new key: ' , fresh printString.
	self assert: false equals: fresh result.
	self assert: 1 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testALookupAnsweredLateIsKeptAndStagedAgain [
	"§7.2 L2292, 'Answered late'; §1.2 rule 5, 'Not a fetch, and not bounded by the deadline': an answer 'of an observation, or of a lookup, that arrived in that pass' (TM5's slice 5e4a): home B is issued and its range reserved, but not yet open, so that A's directory does not place it, and a key at A that declares an object of B for reading — the catalogue B publishes once it opens, a deeply immutable object whose bytes a supplier sends, at serial 3 of B's range — awaits its lookup while the authority answers none. B opens and publishes the catalogue meanwhile. The lookup is answered just before the attempt's deadline, naming B, and the fetch from B that follows is slower than what is left of it (the supplier on the stager's machine, #slowSupplier, slow for that answer alone). The attempt is not refused UnstagedDependency: it gives up its place keeping the answer (#answerKept), is staged again under a new deadline and commits, with no second lookup."
	| home configurationOfB late rootOfB supplier t0 queued replies published response |
	home := self unheldHome.
	configurationOfB := self homeConfigurationOf: home inGroup: ((self ask: #groupNames) at: 1).
	late := self oidOf: home serial: 9. "the root and its Dictionary, six shelves, and then the catalogue that holds them"
	rootOfB := RemoteStandIn for: (Smalltalk at: self rootClass) oid: (TesseraOids oidOfHome: home serial: 1) timeline: 1.
	supplier := self supplierOfFirstHome.
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	self fault: { #slowSupplier. supplier. home. 5000. 0 } asReadOnlyCopy.
	t0 := self now.
	queued := self deliver: (self atSecond: #stock:count: with: { 'widget'. 1 } reading: { late } testing: #() token: 'a1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 50.
	world send: #openHome:replyTo: withArguments: { configurationOfB. (SharedQueue new: 4) reference } asReadOnlyCopy.
	self runFor: 250.
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { Tessera attemptOn: rootOfB reading: #() testing: #() requestId: (alice requestId: 'bc') send: #publishCatalogue:of: withArguments: #(3 8) attempt: 1. #submit:. self leader. home. self now. replies reference } asReadOnlyCopy) observation value.
	self runFor: t0 + 850 - self now.
	published := self responseOn: replies.
	self assert: (published notNil and: [ published isCommitted ]) description: 'B did not publish its catalogue: ' , published printString.
	self assert: late oid equals: published result oid.
	self assert: (self responseOn: queued) isNil description: 'decided before its lookup was answered'.
	self fault: { #withholdLookups. false } asReadOnlyCopy.
	self runFor: 60.
	self fault: { #slowSupplier. supplier. home. 0. 0 } asReadOnlyCopy.
	self runFor: 3000.
	response := self responseOn: queued.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: #(#answerKept #staged) asArray equals: ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray.
	self assert: 1 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testALookupIsSentWhenTheStagingBeginsNotBehindAFetch [
	"§7.2 L2293, 'Looked up at once'; §1.2 rule 5, 'The lookup': 'It waits for no fetch first' (TM5's slice 5e4a): a key at A declares the first home's catalogue, whose supplier on the stager's machine is held back (#slowSupplier, 600 ticks), and an OID that no home holds. The lookup is sent when the staging begins and answered while the fetch from the held-back supplier is still out; the key commits once the supplier answers. A leader that looked up only once every fetch of the pass was answered would have made no lookup by then."
	| catalogue unheld queued response |
	catalogue := self publishCatalogue.
	unheld := self oidOf: self unheldHome serial: 1.
	self fault: { #slowSupplier. self supplierOfFirstHome. configuration home. 600. 0 } asReadOnlyCopy.
	queued := self deliver: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue. unheld } testing: #() token: 'o1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 300.
	self assert: 1 equals: self lookupsAnswered.
	self assert: (self responseOn: queued) isNil description: 'decided before the held-back supplier answered'.
	self runFor: 2000.
	response := self responseOn: queued.
	self assert: (response notNil and: [ response isCommitted ]) description: 'not committed: ' , response printString.
	self assert: 6 equals: response result
]

{ #category : #tests }
TesseraLookupTest >> testOnlyTheAuthorityAnswersALookup [
	"§7.2 L2295; §1.2 rule 5, 'Records of answers': 'An answer from any other machine is refused, and no fact is staged from it' (TM5's slice 5e4a): the machine of the first group's voter 1, a replica of each group but not in the role of identity authority, answers A's lookups in the authority's place (#lookupAnsweredBy) under its own machine credential. Each answer is refused and the lookup asked again; the key is not decided, though answers come, and gives up its place at its deadline. Once the authority answers again, the key is decided on its answer, Rejected(NotYetPublished) at the revision its evaluation read (readRevisionOf:)."
	| unheld queued response |
	unheld := self oidOf: self unheldHome serial: 1.
	self fault: { #lookupAnsweredBy. 1 } asReadOnlyCopy.
	queued := self deliver: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'm1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 1200.
	self assert: self lookupsAnswered > 1 description: 'the answer of another machine was not asked for again'.
	self assert: (self responseOn: queued) isNil description: 'decided on the answer of a machine not in the role of identity authority'.
	self assert: #(#awaitingPublication) asArray equals: ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray.
	self fault: { #lookupAnsweredBy. nil } asReadOnlyCopy.
	self runFor: 200.
	response := self responseOn: queued.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: response))
]

{ #category : #tests }
TesseraLookupTest >> testAQueueFullOfAttemptsAwaitingLookupsGivesWay [
	"§7.2 L2299, the repeat of L2297–L2298 with lookups; §6.2, 'A full queue' (TM5's slice 5e4a): the authority answers no lookup. At a home of the second group whose attempt queue has five positions, five keys each declare a distinct OID that no home holds, and each gives up its place at its deadline to await its lookup. A request that declares nothing, a strict read, a status lookup and a request that declares the first home's catalogue are each given a position and decided, none refused QueueFull; for each, the awaiting attempt with the latest position ends NotAdmitted(QueueFull), and the earlier ones keep their positions."
	| catalogue unheld full root target waiting plain read lookup declaring ended held |
	catalogue := self publishCatalogue.
	unheld := self unheldHome.
	full := ((self newHomeConfigurationInGroup: ((self ask: #groupNames) at: 2)) withStagedBytes: TesseraProfile gateStagedBytes places: 5 deadline: 1000000) withQueueOf: 5 groupsOf: 4.
	root := self openHome: full.
	target := RemoteStandIn for: (Smalltalk at: self rootClass) oid: root oid timeline: 1.
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	waiting := (1 to: 5) collect: [ :i | | each |
		each := self oidOf: unheld serial: i.
		self deliver: (Tessera attemptOn: target reading: { each } testing: #() requestId: (alice requestId: 'w' , i printString) send: #labelOf: withArguments: { each } attempt: 1) toSecondGroupHome: full home ].
	self runFor: 1500.
	self assert: 5 equals: ((self askSecondGroupHome: full home selector: #placeHolds) count: [ :each | (each at: 6) = #awaitingPublication ]).
	self assert: (waiting allSatisfy: [ :each | (self responseOn: each) isNil ]) description: 'an awaiting attempt was answered before the queue filled'.
	plain := self deliver: (Tessera attemptOn: target reading: #() testing: #() requestId: (alice requestId: 'n1') send: #stock:count: withArguments: { 'widget'. 1 } attempt: 1) toSecondGroupHome: full home.
	read := self deliver: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: root oid) operation: (TesseraRecords sendOperation: #countOf:) arguments: #('widget') declared: #())) operation: #query: toSecondGroupHome: full home.
	lookup := self deliver: (Tessera attemptOn: target reading: #() testing: #() requestId: (alice requestId: 'l1') send: #stock:count: withArguments: { 'widget'. 1 } attempt: 1) operation: #lookUp: toSecondGroupHome: full home.
	declaring := self deliver: (Tessera attemptOn: target reading: { catalogue } testing: #() requestId: (alice requestId: 'd1') send: #sumOfLabelsIn: withArguments: { catalogue } attempt: 1) toSecondGroupHome: full home.
	self runFor: 2000.
	{ plain. read. lookup. declaring } with: #('declaring nothing' 'the strict read' 'the lookup' 'declaring the first home''s object') do: [ :each :name | | response |
		response := self responseOn: each.
		self assert: response notNil description: name , ' was not decided'.
		self deny: (response kind = #notAdmitted or: [ response kind = #unavailable ]) description: name , ' was refused: ' , response printString ].
	ended := (waiting collect: [ :each | self responseOn: each ]) asArray.
	held := ended indexOf: (ended detect: [ :each | each notNil ] ifNone: [ nil ]).
	self assert: held > 1 description: 'no awaiting attempt gave way, or the earliest did'.
	(ended copyFrom: held to: 5) do: [ :each |
		self assert: (each notNil and: [ each kind = #notAdmitted ]) description: 'an attempt later than one that gave way did not: ' , each printString.
		self assert: each text equals: #QueueFull ].
	(ended copyFrom: 1 to: held - 1) do: [ :each | self assert: each isNil description: 'an earlier awaiting attempt lost its position: ' , each printString ].
	self assert: 0 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testASessionThatClosesDuringALookupEndsTheAttempt [
	"§7.2 L2302, the repeat of L2300–L2301 with an OID that no home holds; §6.2, 'When a session closes'; §1.2 rule 5, 'While the authority cannot be reached': 'until its session closes at the turn's home' (TM5's slice 5e4a): the authority answers no lookup, and a key K of Bob's session at A declares an OID that no home holds, so that K awaits its lookup, gives up its place at its deadline and waits at its position; a retry joins it. The session is closed at A on the authority's certification: K and the retry are answered ClosedSession, a retry after the closure too, while the authority still answers no lookup."
	| unheld key first joined certification closed late |
	unheld := self oidOf: self unheldHome serial: 1.
	key := [ :attempt | Tessera attemptOn: secondTarget reading: { unheld } testing: #() requestId: (bob requestId: 'k1') send: #labelOf: withArguments: { unheld } attempt: attempt ].
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	first := self deliver: (key value: 1) toSecondGroupHome: second home.
	self runFor: 1500.
	self assert: ((self askSecondGroupHome: second home selector: #placeHolds) anySatisfy: [ :each | (each at: 6) = #awaitingPublication ]) description: 'K did not come to await its lookup'.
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
	self assert: 0 equals: self lookupsAnswered
]

{ #category : #helpers }
TesseraLookupTest >> recordSessionAtA [
	"Commit a request of Alice at A, so that A records her session (§1.4): a floor that revokes the authority's first credential refuses its statements of issuance too (§6.5.5), and an attempt of a session A has recorded needs none (TM5's slice 5e4b)."
	| response |
	response := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 1 } reading: #() testing: #() token: 's0' attempt: 1).
	self assert: (response notNil and: [ response isCommitted ]) description: 'Alice''s first request at A did not commit: ' , response printString
]

{ #category : #helpers }
TesseraLookupTest >> answerRecordsAtA [
	"The records of the answers A's leader received, { token. home or #authority. credential identity. epoch. position } each (TesseraHome answerRecords; §7.2 L2296; TM5's slice 5e4b)."
	^ self askSecondGroupHome: second home selector: #answerRecords
]

{ #category : #helpers }
TesseraLookupTest >> holdsAtA [
	"The outcomes of the holds of a staging place A's leader gave up, in order (TesseraHome placeHolds)."
	^ ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray
]

{ #category : #helpers }
TesseraLookupTest >> unusedOfFirstHome [
	"A stand-in of an OID of the first home under which nothing is published (unusedOidOf:)."
	^ RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (self unusedOidOf: configuration home) timeline: 1
]

{ #category : #helpers }
TesseraLookupTest >> publishMarkedAtA [
	"One turn at A publishes a deeply immutable shelf and sets the flag A's root holds in the same commit (TesseraShopFixture publishMarkedShelf; §7.2 L2291): its response, committed."
	| response |
	response := self submitToSecond: (self atSecond: #publishMarkedShelf with: #() reading: #() testing: #() token: 'm0' attempt: 1).
	self assert: (response notNil and: [ response isCommitted ]) description: 'the marked shelf was not published: ' , response printString.
	^ response
]

{ #category : #tests }
TesseraLookupTest >> testAnAnswerTheFloorRefusesInAPlaceIsDroppedAndAskedForAgain [
	"§7.2 L2294, 'The floor, during a wait', and L2296, the report of the records of answers; §1.2 rule 5, 'When the floor refuses one' (TM5's slice 5e4b): at A, key f1 declares the first home's catalogue, whose supplier on the stager's machine is held back, and an OID that no home holds, whose lookup the authority answers; key f2 declares an OID of the first home under which nothing is published, whose observation the first home's leader answers, and another OID that no home holds, whose lookup is withheld. Each holds its place with its answer kept, and the leader's records give the credential and epoch of each answer, and the observation's revision. The authority's machine and the first home's leader's machine renew their credentials, and the floor rises to revoke the two credentials the answers came under. Each answer is dropped and each attempt gives up its place at once (#answerDropped), and neither ends nor is evaluated; the observation is asked for again and answered under the renewed credential, and once the lookups are answered, under the authority's renewed credential, each key is decided on the new answers, Rejected(NotYetPublished), f1's at the revision its evaluation read (readRevisionOf:). Alice's session is recorded at A first (recordSessionAtA)."
	| catalogue unheld otherUnheld unused one two records afterRise responseOne responseTwo |
	self recordSessionAtA.
	catalogue := self publishCatalogue.
	unheld := self oidOf: self unheldHome serial: 1.
	otherUnheld := self oidOf: self unheldHome serial: 1.
	unused := self unusedOfFirstHome.
	self fault: { #slowSupplier. self supplierOfFirstHome. configuration home. 600. 0 } asReadOnlyCopy.
	one := self deliver: (self atSecond: #isImmutable: with: { unheld } reading: { catalogue } testing: { unheld } token: 'f1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 100.
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	two := self deliver: (self atSecond: #isImmutable: with: { unused } reading: #() testing: { unused. otherUnheld } token: 'f2' attempt: 1) toSecondGroupHome: second home.
	self runFor: 150.
	records := self answerRecordsAtA.
	self assert: { #authority. configuration home } equals: (records collect: [ :each | each at: 2 ]) asArray.
	self assert: #(1 1) asArray equals: (records collect: [ :each | each at: 4 ]) asArray.
	self assert: (records first at: 5) isNil description: 'a lookup gave a position'.
	self assert: (self publicationRevisionsOf: configuration home) last equals: (records last at: 5).
	self assert: ((self responseOn: one) isNil and: [ (self responseOn: two) isNil ]) description: 'decided before the floor rose'.
	self fault: #(#renew #authority) asReadOnlyCopy.
	self fault: { #renew. self leader } asReadOnlyCopy.
	self raiseFloorRevoking: (records collect: [ :each | each at: 3 ]).
	self runFor: 150.
	self assert: ((self responseOn: one) isNil and: [ (self responseOn: two) isNil ]) description: 'an attempt ended, or was evaluated, on a dropped answer'.
	self assert: #(#answerDropped #answerDropped) asArray equals: self holdsAtA.
	afterRise := self answerRecordsAtA.
	self assert: 3 equals: afterRise size.
	self assert: { configuration home. 2 } equals: { afterRise last at: 2. afterRise last at: 4 }.
	self fault: { #slowSupplier. self supplierOfFirstHome. configuration home. 0. 0 } asReadOnlyCopy.
	self fault: { #withholdLookups. false } asReadOnlyCopy.
	self runFor: 2000.
	responseOne := self responseOn: one.
	self assert: responseOne isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: responseOne)).
	responseTwo := self responseOn: two.
	self assert: responseTwo isRecordedAs: (self unpublished: #NotYetPublished oid: unused oid home: configuration home position: (self publicationRevisionsOf: configuration home) last).
	self assert: { #authority. 2 } equals: { self answerRecordsAtA last at: 2. self answerRecordsAtA last at: 4 }.
	self assert: #(#answerDropped #answerDropped #staged #staged) asArray equals: self holdsAtA
]

{ #category : #tests }
TesseraLookupTest >> testAnAnswerTheFloorRefusesWhileParkedIsDroppedAndAskedForAgain [
	"§7.2 L2294, 'Repeat while each attempt is parked, holding no place'; §1.2 rule 5, 'When the floor refuses one' (TM5's slice 5e4b): the first home's followers acknowledge 2,500 ticks late, so that its observation outlasts the staging deadline. At A, a key declares an OID that no home holds and an OID of the first home under which nothing is published: the authority answers its lookup at once, and at its deadline it gives up its place to await the observation (#awaitingPublication), keeping the lookup's answer. The floor rises past the authority's first credential while lookups are withheld: the answer is dropped and the lookup asked for again, held. Once the observation is answered, the floor rises past the first home's leader's machine's credential: that answer is dropped too and asked for again, and answered under the renewed credential, the key parked throughout and undecided. Once the lookup is answered, under the authority's renewed credential, the key is staged again and decided on the new answers, at the revision its evaluation read (readRevisionOf:)."
	| unheld unused leader followers waiting var records response |
	self recordSessionAtA.
	unheld := self oidOf: self unheldHome serial: 1.
	unused := self unusedOfFirstHome.
	leader := self leader.
	followers := #(1 2 3) reject: [ :each | each = leader ].
	followers do: [ :each | self fault: { #slowAcks. each. 2500 } asReadOnlyCopy ].
	waiting := self deliver: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld. unused } token: 'p1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 1500.
	self assert: #(#awaitingPublication) asArray equals: self holdsAtA.
	records := self answerRecordsAtA.
	self assert: 1 equals: records size.
	self assert: #authority equals: (records first at: 2).
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	self fault: #(#renew #authority) asReadOnlyCopy.
	self raiseFloorRevoking: { records first at: 3 }.
	self runFor: 50.
	self assert: #(2 1 0) asArray equals: (self askSecondGroupHome: second home selector: #lookupReport).
	followers do: [ :each | self fault: { #slowAcks. each. 0 } asReadOnlyCopy ].
	self runFor: 3000.
	records := self answerRecordsAtA.
	self assert: { configuration home. 1 } equals: { records last at: 2. records last at: 4 }.
	self assert: (self responseOn: waiting) isNil description: 'decided while its lookup was asked for again'.
	self fault: { #renew. leader } asReadOnlyCopy.
	self raiseFloorRevoking: { records last at: 3 }.
	self runFor: 200.
	records := self answerRecordsAtA.
	self assert: 3 equals: records size.
	self assert: { configuration home. 2 } equals: { records last at: 2. records last at: 4 }.
	self assert: (self responseOn: waiting) isNil description: 'decided while its lookup was withheld'.
	self fault: { #withholdLookups. false } asReadOnlyCopy.
	self runFor: 1000.
	response := self responseOn: waiting.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: (self readRevisionOf: response)).
	self assert: { #authority. 2 } equals: { self answerRecordsAtA last at: 2. self answerRecordsAtA last at: 4 }.
	self assert: #(2 2 0) asArray equals: (self askSecondGroupHome: second home selector: #requesterReport).
	self assert: #(#awaitingPublication #staged) asArray equals: self holdsAtA
]

{ #category : #tests }
TesseraLookupTest >> testAStagedMemberTheFloorRefusesEndsTheAttemptAndItsRetryStagesAgain [
	"§7.2 L2324, 'Rotation between staging and evaluation', as a rise of the floor; §1.2 rule 5, 'Verification records': 'A staged entry whose record names a credential that the leader's floor now refuses is dropped … An attempt that had staged it and has not yet been evaluated ends as rule 3 states' (TM5's slice 5e4b): key r0 at A commits on the first home's catalogue. Key r1 declares the catalogue and an OID that no home holds, whose lookup is withheld, so that it waits with the catalogue staged. The supplier's machine renews its credential and the floor rises past the one the catalogue was staged under: r1 ends NotAdmitted(UnstagedDependency), unevaluated, and records nothing; its retry stages the catalogue again under the renewed credential and commits once the lookup is answered, and a retry of r0 answers r0's receipt again."
	| catalogue earlier unheld supplier identity queued ended retry response again |
	self recordSessionAtA.
	catalogue := self publishCatalogue.
	earlier := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } testing: #() token: 'r0' attempt: 1).
	self assert: (earlier notNil and: [ earlier isCommitted ]) description: 'r0 did not commit: ' , earlier printString.
	unheld := self oidOf: self unheldHome serial: 1.
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	queued := self deliver: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } testing: { unheld } token: 'r1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 200.
	self assert: (self responseOn: queued) isNil description: 'decided while its lookup was withheld'.
	supplier := self supplierOfFirstHome.
	identity := (world request: #supplierCredentialOf:home: with: supplier with: configuration home) observation value identity.
	self fault: { #renew. supplier } asReadOnlyCopy.
	self raiseFloorRevoking: { identity }.
	self runFor: 50.
	ended := self responseOn: queued.
	self assert: (ended notNil and: [ ended kind = #notAdmitted ]) description: 'not refused: ' , ended printString.
	self assert: ended text equals: #UnstagedDependency.
	retry := self deliver: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } testing: { unheld } token: 'r1' attempt: 2) toSecondGroupHome: second home.
	self fault: { #withholdLookups. false } asReadOnlyCopy.
	self runFor: 2000.
	response := self responseOn: retry.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the retry did not commit: ' , response printString.
	self assert: 6 equals: response result.
	again := self submitToSecond: (self atSecond: #sumOfLabelsIn: with: { catalogue } reading: { catalogue } testing: #() token: 'r0' attempt: 2).
	self assert: (again notNil and: [ again isCommitted ]) description: 'r0''s retry: ' , again printString.
	self assert: earlier result equals: again result.
	self assert: earlier revision equals: again revision
]

{ #category : #helpers }
TesseraLookupTest >> ownStateFirstPublishingFirst: aBoolean [
	"§7.2 L2291, 'The home's own state first', one run (TM5's slice 5e4b): key K at A declares for testing X, the OID A gives out next — of A's key, so of A's range: ADR-T01 B.4, finding 10 —, and the first home's catalogue for reading, whose supplier is held back, so that K waits in its staging; K tests X only if the flag A's root holds is set (TesseraShopFixture testIfMarked:). One turn at A publishes a deeply immutable shelf under X and sets the flag in the same commit (publishMarkedAtA), while K waits where aBoolean, after K is decided otherwise. Answers K's response, once the published shelf is checked to be X and no lookup, observation or fetch of X is shown to have been made (the authority's lookupLog, A's leader's reports, the world's fetchLog)."
	| catalogue learned marked queued var published response |
	catalogue := self publishCatalogue.
	learned := self submitToSecond: (self atSecond: #publishShelfHolding: with: #(7) reading: #() testing: #() token: 'l0' attempt: 1).
	self assert: (learned notNil and: [ learned isCommitted ]) description: 'the shelf A gave out first was not published: ' , learned printString.
	marked := RemoteStandIn for: (Smalltalk at: #TesseraShelfFixture) oid: (TesseraOids oidOfHome: second home serial: (TesseraOids serialOf: learned result oid) + 1) timeline: 1.
	self fault: { #slowSupplier. self supplierOfFirstHome. configuration home. 600. 0 } asReadOnlyCopy.
	queued := self deliver: (self atSecond: #testIfMarked: with: { marked } reading: { catalogue } testing: { marked } token: 'k1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 100.
	self assert: (self responseOn: queued) isNil description: 'K did not wait in its staging'.
	published := nil.
	aBoolean ifTrue: [ published := self publishMarkedAtA ].
	self fault: { #slowSupplier. self supplierOfFirstHome. configuration home. 0. 0 } asReadOnlyCopy.
	self runFor: 1500.
	response := self responseOn: queued.
	aBoolean ifFalse: [ published := self publishMarkedAtA ].
	self assert: marked oid equals: published result oid.
	self assert: 0 equals: self lookupsAnswered.
	self assert: #(0 0 0) asArray equals: (self askSecondGroupHome: second home selector: #requesterReport).
	self assert: #(0 0 0) asArray equals: (self askSecondGroupHome: second home selector: #lookupReport).
	self assert: ((self ask: #fetchLog) anySatisfy: [ :each | (each at: 2) = #fetch and: [ (each at: 5) = marked oid ] ]) not description: 'X was fetched'.
	^ response
]

{ #category : #tests }
TesseraLookupTest >> testTheOwnStateDecidesAKeySerializedBeforeThePublication [
	"§7.2 L2291, 'The home's own state first', the run in which K is serialized before the turn that publishes X (ownStateFirstPublishingFirst:; TM5's slice 5e4b): K commits without testing X — the flag A's root holds is not yet set —, and is not recorded as Rejected(NotYetPublished)."
	| response |
	response := self ownStateFirstPublishingFirst: false.
	self assert: (response notNil and: [ response isCommitted ]) description: 'K did not commit: ' , response printString.
	self assert: #notMarked equals: response result
]

{ #category : #tests }
TesseraLookupTest >> testTheOwnStateDecidesAKeySerializedAfterThePublication [
	"§7.2 L2291, 'The home's own state first', the run in which K is serialized after the turn that publishes X (ownStateFirstPublishingFirst:; TM5's slice 5e4b): K tests X on A's own object, deeply immutable, from A's state at the slot, waiting for no other machine, and commits; it is not recorded as Rejected(NotYetPublished)."
	| response |
	response := self ownStateFirstPublishingFirst: true.
	self assert: (response notNil and: [ response isCommitted ]) description: 'K did not commit: ' , response printString.
	self assert: true equals: response result
]

{ #category : #helpers }
TesseraLookupTest >> raiseFloorRevoking: someIdentities [
	"The world's fault { #raiseFloor. identities }: the issuer signs the next floor, revoking the credential identities someIdentities names, and hands it to every replica that is up (TesseraWorld raiseFloor:; TM5's slice 5e4b). The identities cross to the world as a read-only Array."
	self fault: { #raiseFloor. someIdentities asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #helpers }
TesseraLookupTest >> readRevisionOf: aResponse [
	"The revision of A's applied state that the evaluation of aResponse's turn read: one below the revision the turn is recorded at, since nothing is appended at A while it is evaluated on this ground (TesseraHome nextRevision). A Rejected(NotYetPublished) for an OID in no reserved range names it (§1.2 rule 5, 'The decision', L456; §7.2 L2287; TESSERA v1.6, slice 5m)."
	^ aResponse revision - 1
]

{ #category : #tests }
TesseraLookupTest >> testAnOidUnderAPlacedHomesKeyOutsideItsReservationsIsNotYetPublishedAtTheTurnsHome [
	"§1.2 rule 5, 'An OID that no home holds', L453 and 'The decision', L456; ADR-T01 finding 10, answered: an OID's bits do not name its home (TESSERA v1.6, slice 5m): a key at A declares an OID whose key names the first home, placed by the directory, but whose serial lies in no range reserved to it, and sends to it. No record A's leader holds places it, so it is looked up; the authority finds it in no reserved range, and the key is recorded Rejected(NotYetPublished) naming the OID, A — the turn's own home, not the home its key names — and the revision of A's state its evaluation read (readRevisionOf:). Until slice 5m the port fetched it from the first home by its key, and the rejection named that home."
	| outside sent |
	outside := self oidOf: configuration home serial: (2 raisedTo: 40).
	sent := self submitToSecond: (self atSecond: #labelOf: with: { outside } reading: { outside } testing: #() token: 'k1' attempt: 1).
	self assert: sent isRecordedAs: (self unpublished: #NotYetPublished oid: outside oid home: second home position: (self readRevisionOf: sent)).
	self assert: 1 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testAnOidOfARangeNoRecordHoldsIsLookedUpAtOnceAndAwaitsItsHome [
	"§7.2 L2293, 'Looked up at once', its repeat; §1.2 rule 5, 'An OID that no home holds', L453 (TESSERA v1.6, slice 5m): a home B opens in the first group, and the authority then reserves B a further range, which the deployment's directory does not record — it holds each home's first reservation — and neither A's cache nor its state holds. A key at A declares the first home's catalogue, whose supplier on the stager's machine is held back, and an OID of that further range under which nothing is published, and sends to it. The lookup is sent when the staging begins and names B with the range; while the supplier is still held back, the attempt fetches the OID from B — the catalogue's fetch left it a share of the bound (TesseraStaging readsInWorkUpTo:) — and awaits B. Once the supplier answers, the key is recorded Rejected(NotYetPublished) naming the OID and B, at the revision of B's observation. A second key that sends to another OID of the range routes it by the range A's leader cached from the answer (TesseraRangeCache): no second lookup is made, and B's observation decides it. The run's history carries the further range as the authority's reservation event (the format's version 6), so that the checker written apart finds the OIDs B's (slice tessera-checker-gaps)."
	| catalogue home further oid other queued response followUp |
	catalogue := self publishCatalogue.
	home := self unheldHome.
	self openHome: (self homeConfigurationOf: home inGroup: ((self ask: #groupNames) at: 1)).
	further := self reserve: #oids number: 2 for: home.
	oid := self oidOf: home serial: further first.
	other := self oidOf: home serial: further first + 1.
	self fault: { #slowSupplier. self supplierOfFirstHome. configuration home. 600. 0 } asReadOnlyCopy.
	queued := self deliver: (self atSecond: #labelOf: with: { oid } reading: { catalogue. oid } testing: #() token: 'o2' attempt: 1) toSecondGroupHome: second home.
	self runFor: 300.
	self assert: 1 equals: self lookupsAnswered.
	self assert: (self responseOn: queued) isNil description: 'decided before the held-back supplier answered'.
	self assert: (self askSecondGroupHome: second home selector: #requesterReport) first >= 1 description: 'B was not awaited while the supplier was held back'.
	self runFor: 2000.
	response := self responseOn: queued.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: oid oid home: home position: (self publicationRevisionsOf: home) last).
	followUp := self submitToSecond: (self atSecond: #labelOf: with: { other } reading: { other } testing: #() token: 'o3' attempt: 1).
	self assert: followUp isRecordedAs: (self unpublished: #NotYetPublished oid: other oid home: home position: (self publicationRevisionsOf: home) last).
	self assert: 1 equals: self lookupsAnswered.
	self assert: (self askSecondGroupHome: second home selector: #requesterReport) first >= 2 description: 'B was not asked for the second key'.
	self assert: (self historyLines anySatisfy: [ :each | each includesSubstring: '"kind":"reservation","home":' , home printString , ',"what":"oids","number":2,"range":[' , further first printString , ',' , further last printString , ']' ]) description: 'the further range is in no reservation event'
]

{ #category : #running }
TesseraLookupTest >> timing [
	"Cases of mine slow every acknowledgment by seconds, and the group's leader must stay (patientTiming)."
	^ self patientTiming
]
