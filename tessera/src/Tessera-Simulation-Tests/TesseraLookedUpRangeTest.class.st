"Objects of B in a range that only a lookup gives A (TESSERA §1.2 rule 5, 'An OID that no home holds', L445 to L448, 'When the floor refuses one', L457; §7.2 L2275, L2279, L2301; TESSERA v1.6, slice 5m), on the ground of TesseraLaggingReplicaCase. As a gate run may, the case shrinks the authority's ranges to 24 OIDs and 12 effect IDs (prepare:) and every home's blocks to 2 OIDs and 1 effect ID (configure:), as TesseraFurtherRangeTest does, and B spends its first reservation on fillers (spendFirstRangeOfB), so that what B publishes next comes from a further range: the deployment's directory records each home's first reservation only, and A's leader holds no record of that range until a lookup names it (TesseraHome rangeOf:, TesseraRangeCache). The cases: L2301's repeat, a chain behind a lagging replica whose links of B lie in that range, awaiting the authority once and B once (as TesseraChainBehindALaggingReplicaTest, with B's entries slower than A's deadline of one second, slowAckTicks); L2279's third repeat, a floor that refuses the authority's credential while a fetch of the object from B is on its way after B's observation answered, which takes the cached range, so that the object is looked up again and the key decided only after the new lookup names B; and L2275, a key sent once B has published in a range reserved after A's leader cached B's first, which is looked up and not rejected. Questions to A's leader wait until it has no turn that waits for its proposal (askAWhenFree:, as parkedMemoryAtA does)."
Class {
	#name : #TesseraLookedUpRangeTest,
	#superclass : #TesseraLaggingReplicaCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraLookedUpRangeTest >> askAWhenFree: aSelector [
	"A's leader's answer to aSelector, asked once it has no turn that waits for its proposal (TesseraWorld waitsForProposal:, as parkedMemoryAtA asks): a question to it then would wait behind that turn, and the world, which this test runs, would never answer the proposal. The world runs 10 ticks at a time until then, at most 1,000."
	| replica |
	replica := { self leaderOfGroup: 2. second home } asReadOnlyCopy.
	1 to: 100 do: [ :each |
		(world request: #waitsForProposal: with: replica) observation value ifFalse: [ ^ self askSecondGroupHome: second home selector: aSelector ].
		self runFor: 10 ].
	self assert: false description: 'A''s leader waited for a proposal throughout'.
	^ nil
]

{ #category : #helpers }
TesseraLookedUpRangeTest >> cachedRangeAtAHolds: anOid [
	"Whether A's leader's cache of range reservation records holds a range of anOid (TesseraHome cachedRanges)."
	^ (self askAWhenFree: #cachedRanges) anySatisfy: [ :each | (TesseraOids homeOf: anOid) = each first and: [ (TesseraOids serialOf: anOid) between: (each at: 2) and: (each at: 3) ] ]
]

{ #category : #running }
TesseraLookedUpRangeTest >> configure: aConfiguration [
	"Blocks of 2 OIDs and 1 effect ID, a turn allocating at most 1 of each, for every home of the case (TesseraGroupCase newHomeConfigurationInGroup: configures A's and C's too): a home asks for a further range once fewer than 8 OIDs or 4 effect IDs remain."
	^ aConfiguration withBlocksOf: 2 effects: 1 reserving: 1 and: 1
]

{ #category : #helpers }
TesseraLookedUpRangeTest >> lookupsAnswered [
	"How many lookups the authority has answered in the run (TesseraWorld lookupLog)."
	^ (self ask: #lookupLog) count: [ :each | (each at: 2) = #lookupAnswered ]
]

{ #category : #running }
TesseraLookedUpRangeTest >> prepare: anAuthority [
	"Ranges of 24 OIDs and 12 effect IDs (Appendix A: a gate run MAY use smaller ranges, no smaller than one turn may allocate, and MUST report them), so that B's fillers spend its first reservation."
	(anAuthority request: #rangeSizes: with: #(24 12)) observation value.
	^ anAuthority
]

{ #category : #running }
TesseraLookedUpRangeTest >> secondDeadlineMicros [
	"A's staging deadline: one second, so that B's entries, slowAckTicks late, are slower than it in the chain's case (§7.2 L2301), as in TesseraChainBehindALaggingReplicaTest."
	^ 1000000
]

{ #category : #running }
TesseraLookedUpRangeTest >> slowAckTicks [
	"How late B's followers acknowledge its entries once the chain is published: 2,500 ticks, two and a half of A's deadlines (#slowAcks)."
	^ 2500
]

{ #category : #helpers }
TesseraLookedUpRangeTest >> spendFirstRangeOfB [
	"Publish fillers at B, links labelled 0 that hold nothing, until one is published past B's first reservation (its configuration's highSerial), so that what B publishes next comes from a further range, which B reserved before its first was spent (§1.1.1; TM4's slice 4f5). Answers a stand-in of the last filler, the first object of that range."
	1 to: 40 do: [ :k | | filler |
		filler := self publishAtB: #publishLink:holding: with: { 0. nil } reading: #() token: 'f' , k printString.
		(TesseraOids serialOf: filler oid) > configuration highSerial ifTrue: [ ^ filler ] ].
	self assert: false description: 'B published nothing past its first reservation'.
	^ nil
]

{ #category : #tests }
TesseraLookedUpRangeTest >> testAChainInARangeNoRecordHoldsAwaitsTheAuthorityOnceAndTheFirstHomeOnce [
	"§7.2 L2301, 'A chain behind a lagging replica', its repeat: 'Repeat with an OID of B whose range is in neither A's cache nor its state: the attempt may await the authority once and B once, and no more' (§1.2 rule 5, 'An OID that no home holds', L445, L446; TESSERA v1.6, slice 5m). B spends its first reservation on fillers, so that the chain's links of B, M_1 to M_8, all lie in the further range the last filler reached, which the directory does not record; B's lagging replica lags the chain and B's entries are slower than A's deadline, as in TesseraChainBehindALaggingReplicaTest. The key at A declares M_1 alone and sums the labels along the chain: the authority answers one lookup from the key's staging on, which names B and the range, A's leader routes M_2 to M_8 by the range it cached, A sends B one request for an observation, and the key commits 120."
	| var link links past size serials leader mark key replies response |
	past := TesseraOids serialOf: self spendFirstRangeOfB oid.
	self cutOffTheStagersSupplier.
	links := OrderedCollection new.
	link := self publishAtB: #publishLink:holding: with: { 15. nil } reading: #() token: 'm8'.
	links add: link.
	7 to: 1 by: -1 do: [ :k |
		link := self publishAtC: #publishLink:holding: with: { 2 * k. link } reading: { link } token: 'c' , k printString.
		link := self publishAtB: #publishLink:holding: with: { 2 * k - 1. link } reading: { link } token: 'm' , k printString.
		links add: link ].
	size := configuration highSerial - configuration lowSerial + 1.
	serials := (links collect: [ :each | TesseraOids serialOf: each oid ]) asArray.
	self assert: (serials allSatisfy: [ :each | (each - 1) // size = ((past - 1) // size) ]) description: 'B''s links are not all in the further range of serial ' , past printString , ': ' , serials printString.
	leader := self leader.
	(#(1 2 3) reject: [ :each | each = leader ]) do: [ :each | self fault: { #slowAcks. each. self slowAckTicks } asReadOnlyCopy ].
	mark := self lookupsAnswered.
	key := Tessera attemptOn: secondTarget reading: { link } testing: #() requestId: (bob requestId: 'key') send: #sumAlong: withArguments: { link } attempt: 1.
	replies := { self deliver: key toSecondGroupHome: second home }.
	self assert: (self run: [ replies first size > 0 ] within: 30000) description: 'the key was not decided'.
	response := replies first next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the key did not commit: ' , response printString.
	self assert: 120 equals: response result.
	self assert: 1 equals: self lookupsAnswered - mark.
	self assert: 1 equals: self requestsToB size.
	Transcript show: 'a chain in a further range, L2301''s repeat: B''s links at serials ' , serials printString , ' (first reservation ' , size printString , ' OIDs); the authority answered ' , (self lookupsAnswered - mark) printString , ' lookup and B was awaited once (' , self requestsToB size printString , ' request); committed ' , response result printString; cr
]

{ #category : #tests }
TesseraLookedUpRangeTest >> testAFloorThatRefusesALookupTakesItsRangeAndTheOidIsLookedUpAgain [
	"§7.2 L2279, 'The floor, during a wait', its third repeat: 'Repeat with a lookup that names a home B, and raise the floor while a fetch of the OID from B is on its way and after B's observation has answered for it: the leader's cache must no longer give the range, the OID must be looked up again, and the key must be decided only after the new lookup names B' (§1.2 rule 5, 'When the floor refuses one', L457; TESSERA v1.6, slice 5m). A records Bob's session first, so that the floor's rise does not refuse his attempt's statement of issuance (recordBobsSessionAtA). B publishes M in a further range once its lagging replica is cut off, and B's other suppliers answer a fetch with objects 600 ticks late. The key at A declares M: its lookup names B and the range, which A's leader caches; the first fetch finds nothing at the lagging replica, B's observation shows M published, and the fetch that names its revision is on its way. Then lookups are withheld, the authority renews its credential, and the floor rises to refuse the one the lookup's answer came under: the cache no longer holds M's range, and the key is not decided, though the fetch's reply would have come, until the lookups are answered again; then it commits M's label, after a second lookup."
	| m mark key replies records authority response |
	self recordBobsSessionAtA.
	self spendFirstRangeOfB.
	self cutOffTheStagersSupplier.
	m := self publishAtB: #publishLink:holding: with: { 7. nil } reading: #() token: 'm'.
	self assert: (TesseraOids serialOf: m oid) > configuration highSerial description: 'M lies in B''s first reservation'.
	(#(1 2 3) reject: [ :each | each = lagging ]) do: [ :each | self fault: { #slowSupplier. each. configuration home. 600. 0 } asReadOnlyCopy ].
	mark := self lookupsAnswered.
	key := Tessera attemptOn: secondTarget reading: { m } testing: #() requestId: (bob requestId: 'key') send: #labelOf: withArguments: { m } attempt: 1.
	replies := { self deliver: key toSecondGroupHome: second home }.
	self assert: (self run: [ (self ask: #fetchLog) anySatisfy: [ :each | (each at: 2) = #fetch and: [ (each at: 5) = m oid and: [ (each at: 7) > 0 ] ] ] ] within: 5000) description: 'M was not fetched at the revision of B''s answer'.
	self assert: 0 equals: replies first size.
	self assert: 1 equals: self lookupsAnswered - mark.
	self assert: (self cachedRangeAtAHolds: m oid) description: 'A''s leader did not cache M''s range'.
	self fault: { #withholdLookups. true } asReadOnlyCopy.
	self fault: #(#renew #authority) asReadOnlyCopy.
	records := self askAWhenFree: #answerRecords.
	authority := (records detect: [ :each | (each at: 2) = #authority ]) at: 3.
	self fault: { #raiseFloor. { authority } asReadOnlyCopy } asReadOnlyCopy.
	self runFor: 100.
	self deny: (self cachedRangeAtAHolds: m oid) description: 'the range stayed cached'.
	self runFor: 2000.
	self assert: 0 equals: replies first size.
	self fault: { #withholdLookups. false } asReadOnlyCopy.
	self assert: (self run: [ replies first size > 0 ] within: 20000) description: 'the key was not decided once the lookups were answered'.
	response := replies first next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the key did not commit: ' , response printString.
	self assert: 7 equals: response result.
	self assert: 2 equals: self lookupsAnswered - mark.
	self assert: (self cachedRangeAtAHolds: m oid) description: 'the new lookup''s range was not cached'
]

{ #category : #tests }
TesseraLookedUpRangeTest >> testANewKeyAfterAFurtherReservationIsLookedUpAndNotRejected [
	"§7.2 L2275: 'Let A's leader hold a cache of ranges made before the reservation, and let the caller see the publication and then send a new key to A. It must not be recorded as Rejected(NotYetPublished)' (§1.2 rule 5, L445, L447; TESSERA v1.6, slice 5m). A key at A reads an object of B's first reservation, so that A's leader holds B's first range; B then spends that reservation, reserving a further range, and publishes in it, and the caller, having seen that publication, sends a new key to A reading the object: A's cache does not hold its range, so the object is looked up once, and the key commits its label."
	| first one mark past two response |
	first := self publishAtB: #publishLink:holding: with: { 3. nil } reading: #() token: 'first'.
	one := self deliver: (Tessera attemptOn: secondTarget reading: { first } testing: #() requestId: (bob requestId: 'one') send: #labelOf: withArguments: { first } attempt: 1) toSecondGroupHome: second home.
	self assert: (self run: [ one size > 0 ] within: 10000) description: 'the first key was not decided'.
	self assert: 3 equals: one next result.
	self assert: (self cachedRangeAtAHolds: first oid) description: 'A''s leader holds no range of B'.
	mark := self lookupsAnswered.
	past := self spendFirstRangeOfB.
	self deny: (self cachedRangeAtAHolds: past oid) description: 'A''s leader holds the further range already'.
	two := self deliver: (Tessera attemptOn: secondTarget reading: { past } testing: #() requestId: (bob requestId: 'two') send: #labelOf: withArguments: { past } attempt: 1) toSecondGroupHome: second home.
	self assert: (self run: [ two size > 0 ] within: 10000) description: 'the new key was not decided'.
	response := two next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'the new key was not committed: ' , response printString.
	self assert: 0 equals: response result.
	self assert: 1 equals: self lookupsAnswered - mark
]

{ #category : #helpers }
TesseraLookedUpRangeTest >> recordBobsSessionAtA [
	"Commit a request of Bob at A, so that A records his session (§1.4): a floor that revokes the authority's first credential refuses its statements of issuance too (§6.5.5), and an attempt of a session A has recorded needs none (TM5's slice 5e4b; TesseraLookupTest recordSessionAtA)."
	| replies response |
	replies := self deliver: (Tessera attemptOn: secondTarget reading: #() testing: #() requestId: (bob requestId: 's0') send: #stock:count: withArguments: { 'widget'. 1 } attempt: 1) toSecondGroupHome: second home.
	self assert: (self run: [ replies size > 0 ] within: 10000) description: 'Bob''s first request at A was not decided'.
	response := replies next.
	self assert: (response notNil and: [ response isCommitted ]) description: 'Bob''s first request at A did not commit: ' , response printString
]

{ #category : #running }
TesseraLookedUpRangeTest >> timing [
	"Cases of mine slow every acknowledgment by seconds, and the group's leader must stay (patientTiming)."
	^ self patientTiming
]
