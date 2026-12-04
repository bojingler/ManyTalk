"Lookups at the identity authority (TESSERA §1.2 rule 5, 'An OID that no home holds'; §7.2 L2271–L2287; TM5's slice 5e4a), on the ground of TesseraSeveralGroupsTest — two groups on three machines, the case's home in the first, a second home (A) in the second —, whose own tests it does not run again (testSelectors).

An OID that no home holds is one whose key names a home the identity authority has issued (createHome) and reserved no range to, and which the deployment's directory does not place (unheldOid): the leader of A, finding no home its port places for the key, looks the OID up at the case's authority as soon as its attempt's staging begins (TesseraHome noteLookupsFor:), the world carrying the lookup with the authority's traffic (TesseraWorldLeases lookUp:token:replica:incarnation:); an answer of no range is staged as a fact, and a send to the object or a test of its flag is Rejected(NotYetPublished) naming the OID, A and the revision at which the turn is recorded. The world's faults { #withholdLookups. aBoolean } (the authority cannot be reached) and { #lookupAnsweredBy. node } (a machine not in the role of identity authority answers) make the cases of L2272's second bullet, L2280, and the repeats of L2283 and L2286; the range reserved afterwards, and the home opened under it (homeConfigurationOf:inGroup:), makes L2272's third and fourth bullets and L2277's answered late. Not yet (TM5's slice 5e4b): the floor during a wait (L2279), the report of the records (L2281), and L2276, which ADR-T01 B.4 turns into the own home's case: an OID whose key names A is A's, decided by A's state, and never looked up."
Class {
	#name : #TesseraLookupTest,
	#superclass : #TesseraSeveralGroupsTest,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #accessing }
TesseraLookupTest class >> testSelectors [
	"My own tests only: the tests of TesseraSeveralGroupsTest, whose ground I share, run in it."
	^ (self selectors select: [ :each | (each beginsWith: 'test') and: [ each numArgs = 0 ] ]) asArray
]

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
	"§7.2 L2272, first bullet; §1.2 rule 5, 'An OID that no home holds', 'The decision' (TM5's slice 5e4a): at A, a key declares an OID whose key names a home the authority issued and reserved no range to, and sends to it. A's leader looks it up at once, the authority finds it in no reserved range, and the key is recorded Rejected(NotYetPublished) naming the OID, A and the revision at which the turn is recorded; its retry answers the same rejection. A key that tests the object's flag is rejected so too, and one that declares it and does not send to it commits. No attempt ends with UnstagedDependency, and each attempt is looked up once."
	| unheld sent retry tested quiet |
	unheld := self oidOf: self unheldHome serial: 1.
	sent := self submitToSecond: (self atSecond: #labelOf: with: { unheld } reading: { unheld } testing: #() token: 'n1' attempt: 1).
	self assert: sent isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: sent revision).
	retry := self submitToSecond: (self atSecond: #labelOf: with: { unheld } reading: { unheld } testing: #() token: 'n1' attempt: 2).
	self assert: retry isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: sent revision).
	tested := self submitToSecond: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'n2' attempt: 1).
	self assert: tested isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: tested revision).
	quiet := self submitToSecond: (self atSecond: #stock:count: with: { 'widget'. 1 } reading: { unheld } testing: #() token: 'n3' attempt: 1).
	self assert: (quiet notNil and: [ quiet isCommitted ]) description: 'the key that does not send to it: ' , quiet printString.
	self assert: 3 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testAnAttemptAwaitingItsLookupWaitsWhileTheAuthorityCannotBeReached [
	"§7.2 L2272, second bullet; §1.2 rule 5, 'The lookup', 'While the authority cannot be reached' (TM5's slice 5e4a): the authority answers no lookup (the world's #withholdLookups) while a key at A awaits one. Past its deadline the attempt holds no place — its hold given up #awaitingPublication — and waits at its position, unanswered; once the authority answers, it takes a place again and is decided, Rejected(NotYetPublished), on the one lookup."
	| unheld queued response |
	unheld := self oidOf: self unheldHome serial: 1.
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	queued := self deliver: (self atSecond: #labelOf: with: { unheld } reading: { unheld } testing: #() token: 'w1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 3000.
	self assert: (self responseOn: queued) isNil description: 'answered while the authority could not be reached'.
	self assert: #(#awaitingPublication) equals: ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray.
	self assert: 0 equals: self lookupsAnswered.
	self fault: { #withholdLookups. false } asReadOnlyCopy.
	self runFor: 1000.
	response := self responseOn: queued.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: response revision).
	self assert: #(#awaitingPublication #staged) equals: ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray.
	self assert: 1 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testARangeReservedLaterLeavesTheFirstKeyDecided [
	"§7.2 L2272, third and fourth bullets; §1.2 rule 5, 'The fact' (TM5's slice 5e4a): a key at A tests the flag of an OID that no home holds and is recorded Rejected(NotYetPublished). Then the authority reserves the range to that home, B, which opens in the first group, its root published under the OID. The first key's retry still answers the rejection. A new key at A, sent once the caller has seen the publication, finds B placed by the directory — the leader's cache, which places B from its opening (ADR-T01 B.4) —, stages the object from B and follows §1.1.4: the flag test of a mutable object answers false, and nothing is recorded Rejected(NotYetPublished). The new key makes no lookup."
	| home unheld first opened retry fresh |
	home := self unheldHome.
	unheld := self oidOf: home serial: 1.
	first := self submitToSecond: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'r1' attempt: 1).
	self assert: first isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: first revision).
	opened := self openHome: (self homeConfigurationOf: home inGroup: ((self ask: #groupNames) at: 1)).
	self assert: unheld oid equals: opened oid.
	retry := self submitToSecond: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'r1' attempt: 2).
	self assert: retry isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: first revision).
	fresh := self submitToSecond: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'r2' attempt: 1).
	self assert: (fresh notNil and: [ fresh isCommitted ]) description: 'the new key: ' , fresh printString.
	self assert: false equals: fresh result.
	self assert: 1 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testALookupAnsweredLateIsKeptAndStagedAgain [
	"§7.2 L2277, 'Answered late'; §1.2 rule 5, 'Not a fetch, and not bounded by the deadline': an answer 'of an observation, or of a lookup, that arrived in that pass' (TM5's slice 5e4a): home B is issued and its range reserved, but not yet open, so that A's directory does not place it, and a key at A that declares an object of B for reading — the catalogue B publishes once it opens, a deeply immutable object whose bytes a supplier sends, at serial 3 of B's range — awaits its lookup while the authority answers none. B opens and publishes the catalogue meanwhile. The lookup is answered just before the attempt's deadline, naming B, and the fetch from B that follows is slower than what is left of it (the supplier on the stager's machine, #slowSupplier, slow for that answer alone). The attempt is not refused UnstagedDependency: it gives up its place keeping the answer (#answerKept), is staged again under a new deadline and commits, with no second lookup."
	| home configurationOfB late rootOfB supplier t0 queued replies published response |
	home := self unheldHome.
	configurationOfB := self homeConfigurationOf: home inGroup: ((self ask: #groupNames) at: 1).
	late := self oidOf: home serial: 3.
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
	self assert: #(#answerKept #staged) equals: ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray.
	self assert: 1 equals: self lookupsAnswered
]

{ #category : #tests }
TesseraLookupTest >> testALookupIsSentWhenTheStagingBeginsNotBehindAFetch [
	"§7.2 L2278, 'Looked up at once'; §1.2 rule 5, 'The lookup': 'It waits for no fetch first' (TM5's slice 5e4a): a key at A declares the first home's catalogue, whose supplier on the stager's machine is held back (#slowSupplier, 600 ticks), and an OID that no home holds. The lookup is sent when the staging begins and answered while the fetch from the held-back supplier is still out; the key commits once the supplier answers. A leader that looked up only once every fetch of the pass was answered would have made no lookup by then."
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
	"§7.2 L2280; §1.2 rule 5, 'Records of answers': 'An answer from any other machine is refused, and no fact is staged from it' (TM5's slice 5e4a): the machine of the first group's voter 1, a replica of each group but not in the role of identity authority, answers A's lookups in the authority's place (#lookupAnsweredBy) under its own machine credential. Each answer is refused and the lookup asked again; the key is not decided, though answers come, and gives up its place at its deadline. Once the authority answers again, the key is decided on its answer, Rejected(NotYetPublished)."
	| unheld queued response |
	unheld := self oidOf: self unheldHome serial: 1.
	self fault: { #lookupAnsweredBy. 1 } asReadOnlyCopy.
	queued := self deliver: (self atSecond: #isImmutable: with: { unheld } reading: #() testing: { unheld } token: 'm1' attempt: 1) toSecondGroupHome: second home.
	self runFor: 1200.
	self assert: self lookupsAnswered > 1 description: 'the answer of another machine was not asked for again'.
	self assert: (self responseOn: queued) isNil description: 'decided on the answer of a machine not in the role of identity authority'.
	self assert: #(#awaitingPublication) equals: ((self askSecondGroupHome: second home selector: #placeHolds) collect: [ :each | each at: 6 ]) asArray.
	self fault: { #lookupAnsweredBy. nil } asReadOnlyCopy.
	self runFor: 200.
	response := self responseOn: queued.
	self assert: response isRecordedAs: (self unpublished: #NotYetPublished oid: unheld oid home: second home position: response revision)
]

{ #category : #tests }
TesseraLookupTest >> testAQueueFullOfAttemptsAwaitingLookupsGivesWay [
	"§7.2 L2284, the repeat of L2282–L2283 with lookups; §6.2, 'A full queue' (TM5's slice 5e4a): the authority answers no lookup. At a home of the second group whose attempt queue has five positions, five keys each declare a distinct OID that no home holds, and each gives up its place at its deadline to await its lookup. A request that declares nothing, a strict read, a status lookup and a request that declares the first home's catalogue are each given a position and decided, none refused QueueFull; for each, the awaiting attempt with the latest position ends NotAdmitted(QueueFull), and the earlier ones keep their positions."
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
	"§7.2 L2287, the repeat of L2285–L2286 with an OID that no home holds; §6.2, 'When a session closes'; §1.2 rule 5, 'While the authority cannot be reached': 'until its session closes at the turn's home' (TM5's slice 5e4a): the authority answers no lookup, and a key K of Bob's session at A declares an OID that no home holds, so that K awaits its lookup, gives up its place at its deadline and waits at its position; a retry joins it. The session is closed at A on the authority's certification: K and the retry are answered ClosedSession, a retry after the closure too, while the authority still answers no lookup."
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
