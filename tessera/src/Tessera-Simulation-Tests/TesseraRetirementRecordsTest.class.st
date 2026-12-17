"The session-retirement records of a home while sessions keep closing (TESSERA §1.5 'Records above a pin stay bounded', L871; §7.3 steps 7 and 9, L2528, L2529; TM6's slice 6d): its closures not yet compacted, its markers, its retired ranges and its certified coverage. Above a pin — alice's and bob's sessions, issued in setUp and left open at the authority —, sessions are opened, used, closed at the authority and at the home round after round; the home asks for certification past its count, closes the certified runs, and compacts the run as each session's delay passes, so that the retired range's upper end advances throughout and the records do not grow with the number of sessions retired. With checkpoint storage withheld on two voters (§7.3 'Checkpoints withheld', L2541 to L2544; slice 6d2a) nothing is compacted and the records grow, and once the storage is back they come back within the bound. A gate run's scaled values, reported here: T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds, a request for certification at least every 120 seconds and at once past 3 sessions closed outside coverage (Appendix A L3318: 6 hours and 1,024; decision T64); Raft timing × 10 (timing), since under the port's default the heartbeats were most of the events of a span of minutes."
Class {
	#name : #TesseraRetirementRecordsTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraRetirementRecordsTest >> closeAtTheAuthority: aSession [
	^ (authority request: #closeSession:requestedBy: with: aSession session with: aSession caller) observation value
]

{ #category : #running }
TesseraRetirementRecordsTest >> configure: aConfiguration [
	^ (((aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000) withCertificationEvery: 120000000 count: 3)
]

{ #category : #helpers }
TesseraRetirementRecordsTest >> contentAt: aNode [
	^ TesseraTce decode: ((self homeOf: aNode) request: #checkpointBytes) observation value
]

{ #category : #helpers }
TesseraRetirementRecordsTest >> highestRetired [
	"The upper end of the leader's highest retired range, 0 before any."
	| ranges |
	ranges := (self contentAt: self leader) at: 28.
	^ ranges isEmpty ifTrue: [ 0 ] ifFalse: [ ranges last last ]
]

{ #category : #helpers }
TesseraRetirementRecordsTest >> issue: aName [
	"A session the identity authority issues to aName's caller."
	^ TesseraSession issuedBy: authority to: aName utf8Encoded
]

{ #category : #helpers }
TesseraRetirementRecordsTest >> lookUpSale: aToken session: aSession [
	^ self lookUp: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: 2) at: self leader
]

{ #category : #helpers }
TesseraRetirementRecordsTest >> retirementRecords [
	"The leader's session-retirement records (§1.5 L871): its closures not yet compacted — each session closed alone, each range closure —, its markers, the runs of its retired ranges and the runs of its certified coverage."
	| content |
	content := self contentAt: self leader.
	^ (content at: 19) size + (content at: 26) size + (content at: 21) size + (content at: 28) size + (content at: 27) size
]

{ #category : #tests }
TesseraRetirementRecordsTest >> testTheRecordsStayBoundedWhileAnExpandingRunRetires [
	"§7.3 steps 7 and 9 (L2528, L2529), §1.5 L871: five rounds of four sessions, 30 seconds apart, each closed at the authority and at the home by its caller — the first and the last after a sale under them, the others unseen until their close. The home asks past its count and closes the certified runs; from the second round on, the retired range's upper end advances at every round (by the four sessions whose delay passed), and the records stay at the sessions of the last delay and a few more (asserted: at most 8, and no more after the fifth round than after the second), however many have retired. Once every delay has passed, one retired range holds them all and nothing else is left: no closure, no marker, no coverage. The first and last sessions' tokens answer SessionRetired(HadAdmissions), the others' SessionRetired(NoAdmissions). About 250 simulated seconds, within a test's step budget under every executor leg."
	| sessions ends counts |
	sessions := OrderedCollection new.
	ends := OrderedCollection new.
	counts := OrderedCollection new.
	1 to: 5 do: [ :round | | batch |
		batch := (1 to: 4) collect: [ :each | self issue: 'r' , round printString , '-' , each printString ].
		batch doWithIndex: [ :each :i |
			self closeAtTheAuthority: each.
			self closeAtTheHome: each selling: ((round = 1 and: [ i = 1 ]) or: [ round = 5 and: [ i = 4 ] ]) ].
		sessions addAll: batch.
		self runFor: 30000.
		counts add: self retirementRecords.
		ends add: self highestRetired ].
	self assert: (ends at: 2) > 0 description: 'the first round retires once its delay passes'.
	self assert: ((2 to: 4) allSatisfy: [ :each | (ends at: each + 1) > (ends at: each) ]) description: 'the upper end advances throughout'.
	self assert: (counts allSatisfy: [ :each | each <= 8 ]) description: 'the records stay bounded'.
	self assert: counts last <= (counts at: 2) description: 'the records do not grow with the sessions retired'.
	self runFor: 100000.
	self assert: ((self contentAt: self leader) at: 28) equals: { { sessions first session. sessions last session } }.
	self assert: self retirementRecords = 1 description: 'one retired range and nothing else'.
	self assert: (self lookUpSale: 'late-1' session: sessions first) disposition equals: #HadAdmissions.
	self assert: (self lookUpSale: 'late-2' session: (sessions at: 10)) disposition equals: #NoAdmissions.
	self assert: (self lookUpSale: 'late-3' session: sessions last) disposition equals: #HadAdmissions.
	self assert: self digests asSet size equals: 1
]

{ #category : #helpers }
TesseraRetirementRecordsTest >> closeAtTheHome: aSession selling: aBoolean [
	"aSession closed at the home at its caller's request, with its statement of issuance; where aBoolean, after a sale under it, recorded as rejected (no stock: an admission all the same), so that the home records it."
	aBoolean ifTrue: [ | sale |
		sale := self submit: (self attempt: #sellOneFor: with: { 'sale-' , aSession session printString } token: 'sale-' , aSession session printString session: aSession attempt: 1) at: self leader.
		self assert: (sale isCommitted or: [ sale isRejected ]) ].
	self assert: (self close: aSession closeRequest at: self leader) kind equals: #closed
]

{ #category : #tests }
TesseraRetirementRecordsTest >> testTheRecordsComeBackWithinTheBoundOnceCheckpointsAreGivenBack [
	"§7.3 'Checkpoints withheld' (L2541, L2542, L2544; TM6's slice 6d2a): checkpoint storage withheld on the two followers, so that no manifest qualifies, for three rounds of four sessions, each round's requests followed by 30 seconds — 135 simulated seconds, longer than the inclusion lag bound (12.8 s) and T_retire (60 s) together —, each session closed at the authority and at the home, the first of each round after a sale, the group committing throughout. Meanwhile no session is compacted, whatever the timer shows, no further prefix is dropped, and the records grow round on round. Once the storage is back, the leader's next checkpoint qualifies within the inclusion lag bound of that moment (the first sale's lag at most the time from the withholding to the return and the bound), each closure waits its whole delay from that inclusion and nothing sooner, and the records come back within §1.5's bound: one retired range holds every session, and nothing else is left."
	| others sessions counts basesBefore lags withheld back |
	others := (#(1 2 3) reject: [ :each | each = self leader ]) asReadOnlyCopy.
	others do: [ :each | self fault: { #withhold. each. true } asReadOnlyCopy ].
	withheld := self now.
	basesBefore := self bases collect: [ :each | each first: 2 ].
	sessions := OrderedCollection new.
	counts := OrderedCollection new.
	1 to: 3 do: [ :round | | batch |
		batch := (1 to: 4) collect: [ :each | self issue: 'w' , round printString , '-' , each printString ].
		batch doWithIndex: [ :each :i |
			self closeAtTheAuthority: each.
			self closeAtTheHome: each selling: i = 1 ].
		sessions addAll: batch.
		self runFor: 30000.
		counts add: self retirementRecords.
		self assert: self highestRetired equals: 0 ].
	self assert: (counts at: 3) > (counts at: 1) description: 'the records grow while no manifest qualifies'.
	self assert: (self inclusions allSatisfy: [ :each | each last isNil ]) description: 'no manifest qualifies'.
	self assert: (self bases collect: [ :each | each first: 2 ]) equals: basesBefore.
	others do: [ :each | self fault: { #withhold. each. false } asReadOnlyCopy ].
	back := self now.
	self runFor: 30000.
	self assert: self highestRetired = 0 description: 'each closure waits its whole delay from its inclusion'.
	self runFor: 120000.
	self assert: ((self contentAt: self leader) at: 28) equals: { { sessions first session. sessions last session } }.
	self assert: self retirementRecords = 1 description: 'the records back within the bound: one retired range and nothing else'.
	self assert: (self lookUpSale: 'late-1' session: sessions first) disposition equals: #HadAdmissions.
	self assert: (self lookUpSale: 'late-2' session: (sessions at: 2)) disposition equals: #NoAdmissions.
	lags := self ask: #inclusionLags.
	self assert: (lags at: 2) = 3 description: 'each sale''s inclusion was measured'.
	self assert: lags first <= (back - withheld + 12800) description: 'included within the bound of the storage''s return'.
	self assert: self digests asSet size equals: 1
]

{ #category : #running }
TesseraRetirementRecordsTest >> timing [
	"Raft × 10: elections after 1.5 to 3 seconds, heartbeats every half second. These cases span minutes, and under the port's default the heartbeats are most of the events: some 140 a simulated second, which put the expanding run within a thousandth of a test's step budget (TM6's slice 6d2a)."
	^ #(1500 3000 500 64)
]

{ #category : #running }
TesseraRetirementRecordsTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 20000
]
