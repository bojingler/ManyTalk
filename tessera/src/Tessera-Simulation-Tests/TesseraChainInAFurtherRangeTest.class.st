"A chain behind a lagging replica, its repeat with an OID of B whose range is in neither A's cache nor its state (TESSERA §7.2 L2285; §1.2 rule 5, 'An OID that no home holds', L440; TESSERA v1.6, slice 5m), on the ground of TesseraLaggingReplicaCase with the chain of TesseraChainBehindALaggingReplicaTest. As a gate run may, the case shrinks the authority's ranges to 24 OIDs and 12 effect IDs (prepare:) and every home's blocks to 2 OIDs and 1 effect ID (configure:), as TesseraFurtherRangeTest does, and B spends its first reservation on fillers before the chain is published (spendFirstRangeOfB), so that B's links come from a further range: the deployment's directory records each home's first reservation only, and A holds no record of that range until a lookup names it. The key at A declares M_1 alone and sums the labels along the chain; it may await the authority once and B once, and no more: the lookup of M_1 names B and the range, which A's leader caches (TesseraRangeCache) and by which the further members of B on the chain are routed without a lookup, and B's answer serves the whole chain."
Class {
	#name : #TesseraChainInAFurtherRangeTest,
	#superclass : #TesseraLaggingReplicaCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraChainInAFurtherRangeTest >> prepare: anAuthority [
	"Ranges of 24 OIDs and 12 effect IDs (Appendix A: a gate run MAY use smaller ranges, no smaller than one turn may allocate, and MUST report them), so that B's fillers spend its first reservation."
	(anAuthority request: #rangeSizes: with: #(24 12)) observation value.
	^ anAuthority
]

{ #category : #running }
TesseraChainInAFurtherRangeTest >> configure: aConfiguration [
	"Blocks of 2 OIDs and 1 effect ID, a turn allocating at most 1 of each, for every home of the case (TesseraGroupCase newHomeConfigurationInGroup: configures A's and C's too): a home asks for a further range once fewer than 8 OIDs or 4 effect IDs remain."
	^ aConfiguration withBlocksOf: 2 effects: 1 reserving: 1 and: 1
]

{ #category : #running }
TesseraChainInAFurtherRangeTest >> secondDeadlineMicros [
	"A's staging deadline: one second, so that B's entries, slowAckTicks late, are slower than it (§7.2 L2285), as in TesseraChainBehindALaggingReplicaTest."
	^ 1000000
]

{ #category : #running }
TesseraChainInAFurtherRangeTest >> slowAckTicks [
	"How late B's followers acknowledge its entries once the chain is published: 2,500 ticks, two and a half of A's deadlines (#slowAcks)."
	^ 2500
]

{ #category : #helpers }
TesseraChainInAFurtherRangeTest >> spendFirstRangeOfB [
	"Publish fillers at B, links labelled 0 that hold nothing, until one is published past B's first reservation (its configuration's highSerial), so that what B publishes next comes from a further range, which B reserved before its first was spent (§1.1.1; TM4's slice 4f5). Answers the serial of the last filler."
	1 to: 40 do: [ :k | | filler serial |
		filler := self publishAtB: #publishLink:holding: with: { 0. nil } reading: #() token: 'f' , k printString.
		serial := TesseraOids serialOf: filler oid.
		serial > configuration highSerial ifTrue: [ ^ serial ] ].
	self assert: false description: 'B published nothing past its first reservation'.
	^ nil
]

{ #category : #helpers }
TesseraChainInAFurtherRangeTest >> lookupsAnswered [
	"How many lookups the authority has answered in the run (TesseraWorld lookupLog)."
	^ (self ask: #lookupLog) count: [ :each | (each at: 2) = #lookupAnswered ]
]

{ #category : #tests }
TesseraChainInAFurtherRangeTest >> testAChainInARangeNoRecordHoldsAwaitsTheAuthorityOnceAndTheFirstHomeOnce [
	"§7.2 L2285, 'A chain behind a lagging replica', its repeat: 'Repeat with an OID of B whose range is in neither A's cache nor its state: the attempt may await the authority once and B once, and no more' (§1.2 rule 5, 'An OID that no home holds', L440, L441; TESSERA v1.6, slice 5m). B spends its first reservation on fillers, so that the chain's links of B, M_1 to M_8, all lie in the further range the last filler reached, which the directory does not record; B's lagging replica lags the chain and B's entries are slower than A's deadline, as in TesseraChainBehindALaggingReplicaTest. The key at A declares M_1 alone and sums the labels along the chain: the authority answers one lookup from the key's staging on, which names B and the range, A's leader routes M_2 to M_8 by the range it cached, A sends B one request for an observation, and the key commits 120."
	| var link links past size serials leader mark key replies response |
	past := self spendFirstRangeOfB.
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
	Transcript show: 'a chain in a further range, L2285''s repeat: B''s links at serials ' , serials printString , ' (first reservation ' , size printString , ' OIDs); the authority answered ' , (self lookupsAnswered - mark) printString , ' lookup and B was awaited once (' , self requestsToB size printString , ' request); committed ' , response result printString; cr
]
