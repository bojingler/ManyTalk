"Retired ranges on a simulated group of three (TESSERA §1.5 'The disposition of a compacted session' L857, 'Monotonic IDs, retired ranges, and horizons' L865 to L874, 'Pinned sessions' L875 to L882; §7.3 steps 6, 7 and 11, L2546, L2547, L2551; TM6's slice 6d): the sessions of a certified range compact to one retired range once each has waited T_retire from the verified inclusion of the closure that first covered it, those the home never saw among them; a session open at the authority pins, and the runs on either side of it retire apart and join once it is retired; a range absorbs the markers inside it, whose sessions keep the dispositions of their own records, and its record leaves them out of its run; a run that only absorbs a marker records nothing; the horizon, the range from the deployment's first session, absorbs the coverage, and the home asks for certification above it. alice's and bob's sessions, issued in setUp, are open at the authority unless a case closes them. A gate run's scaled values, reported here: T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds, a disposition period of 600 seconds and a disposition bound of 64 units, so that no record is dropped within a case."
Class {
	#name : #TesseraRetiredRangeTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraRetiredRangeTest >> certify: aLow to: aHigh [
	"The identity authority's certification that the sessions of [aLow, aHigh] are closed there (a statement of type 3), presented to the leader in a request to close aLow by no caller (§1.5 'On the identity authority's certification'): answers the home's response."
	| certification |
	certification := (authority request: #certificationFrom:to: with: aLow with: aHigh) observation value.
	^ self close: (TesseraSessionClose session: aLow requester: nil statement: certification) at: self leader
]

{ #category : #helpers }
TesseraRetiredRangeTest >> closeAtTheAuthority: aSession [
	"aSession closed at the identity authority at its caller's request (§1.5); answers the authority's certification of it."
	^ (authority request: #closeSession:requestedBy: with: aSession session with: aSession caller) observation value
]

{ #category : #running }
TesseraRetiredRangeTest >> configure: aConfiguration [
	^ ((aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000) withDispositionsFor: 600000000 bound: 64
]

{ #category : #helpers }
TesseraRetiredRangeTest >> contentAt: aNode [
	"The applied state of aNode's replica, as its checkpoint's content (TesseraHome checkpointContent)."
	^ TesseraTce decode: ((self homeOf: aNode) request: #checkpointBytes) observation value
]

{ #category : #helpers }
TesseraRetiredRangeTest >> issue: aName [
	"A session the identity authority issues to aName's caller."
	^ TesseraSession issuedBy: authority to: aName utf8Encoded
]

{ #category : #helpers }
TesseraRetiredRangeTest >> lookUpSale: aToken session: aSession attempt: anInteger [
	^ self lookUp: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: anInteger) at: self leader
]

{ #category : #helpers }
TesseraRetiredRangeTest >> retirement [
	"The leader's retired ranges, markers and records of dispositions (TesseraHome retirementReport)."
	^ ((self homeOf: self leader) request: #retirementReport) observation value
]

{ #category : #helpers }
TesseraRetiredRangeTest >> sell: aToken session: aSession [
	^ self submit: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: 1) at: self leader
]

{ #category : #tests }
TesseraRetiredRangeTest >> testAMarkerACertificationCoversIsAbsorbedWithNoRecord [
	"§1.5 L857 and §7.3 L2547: carol, with a sale recorded as rejected (no stock: an admission all the same), is closed by her caller and compacted to her marker; once the authority's certification of her alone covers it, the next compaction absorbs the marker into a retired range whose run is empty, which keeps no record, and her tokens still answer HadAdmissions from her marker's record."
	| carol marked absorbed |
	carol := self issue: 'carol'.
	self assert: (self sell: 'c1' session: carol) isRejected.
	self assert: (self close: carol closeRequest at: self leader) kind equals: #closed.
	self runFor: 90000.
	marked := self retirement.
	self assert: (marked at: 2) equals: { carol session }.
	self assert: (marked at: 3) size equals: 1.
	self closeAtTheAuthority: carol.
	self assert: (self certify: carol session to: carol session) kind equals: #closed.
	self runFor: 30000.
	absorbed := self retirement.
	self assert: (absorbed at: 1) equals: { { carol session. carol session } }.
	self assert: (absorbed at: 2) isEmpty.
	self assert: (absorbed at: 3) size = 1 description: 'a run that retires no session records nothing'.
	self assert: (self lookUpSale: 'c2' session: carol attempt: 1) disposition equals: #HadAdmissions.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraRetiredRangeTest >> testCertifiedRunsRetireAroundAnOpenSessionAbsorbMarkersAndJoin [
	"§7.3 steps 6 and 7 (L2546, L2547): u0, B, u1, D, C and u2 issued in that order; B with a sale recorded as rejected (no stock: an admission all the same) and C with none are closed at the home by their callers and compacted to markers (step 5), u0, u1 and u2 never seen at the home. With A (alice) and D open, the authority refuses a range that holds either; a statement that is no certification is refused at the home. It certifies the runs on either side of D, [u0, u1] and [C, u2]; once their sessions have waited their delay, each compacts to a retired range that absorbs the marker inside it and leaves it out of its run — [u0, u1]'s run is u0 and u1, two sub-runs —, with no admitted session. B's tokens still answer HadAdmissions and C's NoAdmissions from their own records, an unseen session's NoAdmissions; D's are unrecorded. Once D closes at the authority and is certified, after its delay the two ranges join into one whose run is D alone (step 7), and the coverage they absorbed is gone."
	| u0 b u1 d c u2 first second joined |
	u0 := self issue: 'u0'.
	b := self issue: 'b'.
	u1 := self issue: 'u1'.
	d := self issue: 'd'.
	c := self issue: 'c'.
	u2 := self issue: 'u2'.
	self assert: (self sell: 'b1' session: b) isRejected.
	self assert: (self close: b closeRequest at: self leader) kind equals: #closed.
	self assert: (self close: c closeRequest at: self leader) kind equals: #closed.
	self runFor: 90000.
	first := self retirement.
	self assert: (first at: 2) equals: { b session. c session }.
	self assert: (first at: 1) isEmpty.
	{ u0. b. u1. c. u2 } do: [ :each | self closeAtTheAuthority: each ].
	self should: [ (authority request: #certificationFrom:to: with: alice session with: u1 session) observation value ] raise: Error.
	self should: [ (authority request: #certificationFrom:to: with: u0 session with: d session) observation value ] raise: Error.
	self assert: (self close: (TesseraSessionClose session: u0 session requester: nil statement: #[1 2 3]) at: self leader) kind equals: #notAdmitted.
	self assert: (self certify: u0 session to: u1 session) kind equals: #closed.
	self assert: (self certify: c session to: u2 session) kind equals: #closed.
	self runFor: 90000.
	second := self retirement.
	self assert: (second at: 1) equals: { { u0 session. u1 session }. { c session. u2 session } }.
	self assert: (second at: 2) isEmpty description: 'every marker is absorbed by its range'.
	self assert: ((second at: 3) collect: [ :each | each at: 3 ]) asArray equals: { b session. c session. { { u0 session. u0 session }. { u1 session. u1 session } }. { { u2 session. u2 session } } }.
	self assert: (((second at: 3) last: 2) collect: [ :each | each at: 4 ]) asArray equals: { #() asArray. #() asArray }.
	self assert: (self lookUpSale: 'b2' session: b attempt: 1) disposition equals: #HadAdmissions.
	self assert: (self lookUpSale: 'c1' session: c attempt: 1) disposition equals: #NoAdmissions.
	self assert: (self lookUpSale: 'u1' session: u1 attempt: 1) disposition equals: #NoAdmissions.
	self assert: (self lookUpSale: 'd1' session: d attempt: 1) kind equals: #unrecorded.
	self closeAtTheAuthority: d.
	self assert: (self certify: u0 session to: u2 session) kind equals: #closed.
	self runFor: 90000.
	joined := self retirement.
	self assert: (joined at: 1) equals: { { u0 session. u2 session } }.
	self assert: ((joined at: 3) last at: 3) equals: { { d session. d session } }.
	self assert: (joined at: 3) size equals: 5.
	self assert: (self lookUpSale: 'd2' session: d attempt: 1) disposition equals: #NoAdmissions.
	self assert: (self lookUpSale: 'b3' session: b attempt: 1) disposition equals: #HadAdmissions.
	self assert: ((self contentAt: self leader) at: 27) isEmpty description: 'the retired ranges absorb the coverage'.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraRetiredRangeTest >> testTheHorizonAbsorbsTheCoverageAndCertificationIsAskedAboveIt [
	"§1.5 L871 and step 11's end (L2551): with A (alice), bob and carol closed at the authority and certified from the deployment's first session, the leader asks for certification above the coverage; once their delay has passed they retire as the horizon, the range from 1001, which absorbs the coverage, and the leader still asks above it. A token of A looked up for the first time only then answers SessionRetired(NoAdmissions)."
	| carol retired |
	carol := self issue: 'carol'.
	{ alice. bob. carol } do: [ :each | self closeAtTheAuthority: each ].
	self assert: (self certify: alice session to: carol session) kind equals: #closed.
	self assert: ((self homeOf: self leader) request: #certificationLow) observation value equals: carol session + 1.
	self runFor: 90000.
	retired := self retirement.
	self assert: (retired at: 1) equals: { { 1001. carol session } }.
	self assert: ((self contentAt: self leader) at: 27) isEmpty description: 'the horizon absorbs the coverage'.
	self assert: ((self homeOf: self leader) request: #certificationLow) observation value equals: carol session + 1.
	self assert: (self lookUpSale: 'a1' session: alice attempt: 1) disposition equals: #NoAdmissions.
	self assert: self digests asSet size equals: 1
]

{ #category : #running }
TesseraRetiredRangeTest >> timing [
	"Raft × 10: elections after 1.5 to 3 seconds, heartbeats every half second. These cases span minutes, and under the port's default the heartbeats are most of the events: the run around an open session had passed 200 million steps (TM6's slice 6d2a)."
	^ #(1500 3000 500 64)
]

{ #category : #running }
TesseraRetiredRangeTest >> electionTicks [
	"Long enough for a leader under the slower timing."
	^ 20000
]

{ #category : #tests }
TesseraRetiredRangeTest >> testAGroupThatWasRestartedAnswersAsBefore [
	"Every machine of the group stops and starts again, so that each replica begins from its voter's copy: the next leader answers each key as the one before did, whatever became of it — a completion that is not retired, one that is, a session retired in a range, one retired alone, one closed, and a key never used —, and time goes on for all replicas alike."
	| b c d settled recent var before after |
	b := self issue: 'b'.
	c := self issue: 'c'.
	d := self issue: 'd'.
	self assert: (self submit: (self attempt: #replenish: with: #(2) token: 'a0' session: alice attempt: 1) at: self leader) isCommitted.
	self assert: (self sell: 'a1' session: alice) isCommitted.
	self assert: (self sell: 'b1' session: b) isCommitted.
	self assert: (self sell: 'b2' session: b) isRejected.
	self assert: (self close: b closeRequest at: self leader) kind equals: #closed.
	self assert: (self close: c closeRequest at: self leader) kind equals: #closed.
	self runFor: 90000.
	self closeAtTheAuthority: b.
	self assert: (self certify: b session to: b session) kind equals: #closed.
	self runFor: 90000.
	settled := { { 'a1'. alice }. { 'b1'. b }. { 'b2'. b }. { 'b3'. b }. { 'c1'. c } }.
	recent := { { 'd1'. d }. { 'd2'. d }. { 'o1'. bob }. { 'o2'. bob } }.
	before := self answersTo: settled attempt: 2.
	self assert: (self sell: 'o1' session: bob) isRejected.
	self assert: (self sell: 'd1' session: d) isRejected.
	self assert: (self close: d closeRequest at: self leader) kind equals: #closed.
	before := (self answersTo: recent attempt: 2) , before.
	self assert: (before collect: [ :each | each at: 2 ]) asSet size >= 5 description: before printString.
	self checkpointAt: self leader.
	self runFor: 5000.
	#(1 2 3) do: [ :each | self fault: { #crash. each } asReadOnlyCopy ].
	self runFor: 500.
	#(1 2 3) do: [ :each | self fault: { #restart. each } asReadOnlyCopy ].
	self runFor: 10000.
	after := self answersTo: recent , settled attempt: 3.
	before with: after do: [ :one :another | self assert: one = another description: one printString , ' and then ' , another printString ].
	self assert: ((self ask: #log) count: [ :each | each includes: #restored ]) >= 3 description: 'each replica started from its copy'.
	self runFor: 90000.
	self assert: ((self answersTo: { { 'o1'. bob }. { 'd1'. d } } attempt: 4) collect: [ :each | each at: 2 ]) asArray equals: #(#retiredRequest #sessionRetired) asArray.
	self assert: self digests asSet size equals: 1
]

{ #category : #helpers }
TesseraRetiredRangeTest >> answersTo: somePairs attempt: anInteger [
	"What the leader answers a lookup of each of somePairs, { a token. its session }, without the revision of the observation."
	^ (somePairs collect: [ :each | | response |
		response := self lookUpSale: each first session: each last attempt: anInteger.
		{ each first. response kind. response text. response outcome. response receipt } ]) asArray
]
