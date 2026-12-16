"The session-retirement records of a home while sessions keep closing (TESSERA §1.5 'Records above a pin stay bounded', L870; §7.3 steps 7 and 9, L2523, L2524; TM6's slice 6d): its closures not yet compacted, its markers, its retired ranges and its certified coverage. Above a pin — alice's and bob's sessions, issued in setUp and left open at the authority —, sessions are opened, used, closed at the authority and at the home round after round; the home asks for certification past its count, closes the certified runs, and compacts the run as each session's delay passes, so that the retired range's upper end advances throughout and the records do not grow with the number of sessions retired. A gate run's scaled values, reported here: T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds, a request for certification at least every 120 seconds and at once past 3 sessions closed outside coverage (Appendix A L3312: 6 hours and 1,024; decision T64)."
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
	"The leader's session-retirement records (§1.5 L870): its closures not yet compacted — each session closed alone, each range closure —, its markers, the runs of its retired ranges and the runs of its certified coverage."
	| content |
	content := self contentAt: self leader.
	^ (content at: 19) size + (content at: 26) size + (content at: 21) size + (content at: 28) size + (content at: 27) size
]

{ #category : #tests }
TesseraRetirementRecordsTest >> testTheRecordsStayBoundedWhileAnExpandingRunRetires [
	"§7.3 steps 7 and 9 (L2523, L2524), §1.5 L870: five rounds of four sessions, 30 seconds apart, each closed at the authority and at the home by its caller — the first and the last after a sale under them, the others unseen until their close. The home asks past its count and closes the certified runs; from the second round on, the retired range's upper end advances at every round (by the four sessions whose delay passed), and the records stay at the sessions of the last delay and a few more (asserted: at most 8, and no more after the fifth round than after the second), however many have retired. Once every delay has passed, one retired range holds them all and nothing else is left: no closure, no marker, no coverage. The first and last sessions' tokens answer SessionRetired(HadAdmissions), the others' SessionRetired(NoAdmissions). About 250 simulated seconds, within a test's step budget under every executor leg."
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
