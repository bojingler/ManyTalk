"Compacting closed sessions on a simulated group of three (TESSERA §1.5 'Compacting a closed session', 'The disposition of a compacted session'; §1.4 rule 1; §7.3 steps 1 to 5 and 12 for sessions compacted one by one; TM4's slice 4d): a closed session is compacted to a SessionRetired marker only once T_retire has been credited since the verified inclusion of its closure and every completion of it has retired — an empty session not exempt, and a change of leader making it later, never earlier —; its per-key evidence and session record go, its outbox items stay; every token of a session under which a key completed then answers SessionRetired(HadAdmissions), of one under which none did SessionRetired(NoAdmissions), of an open session nothing changes. The record of a compaction's disposition is dropped once its disposition period has been credited since its anchor — the token then answers SessionRetired with no disposition, never the other one —, and, where keeping it would pass the disposition bound, the oldest record goes first. Markers, retired ranges and records survive a restart from a copy. Since TM6's slice 6d a session closed at the home by its caller, outside certified coverage, is compacted to its own marker as before, and one closed on the authority's certification, which covers it, retires in a retired range (TesseraRetiredRangeTest for ranges proper); the cases here that certify their sessions one by one see each retire in a range of one, with the same dispositions, and the bound's case pins its three sessions apart with open sessions between them, so that each is its own run. A gate run's scaled values, reported here: T_retire 60 seconds, ticks of 6.4 seconds, an inclusion lag bound of 12.8 seconds, a disposition period of 60 seconds (Appendix A's least) and a disposition bound of 7 units (a record of a session with admissions holds 4, of one without 3)."
Class {
	#name : #TesseraSessionCompactionTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraSessionCompactionTest >> certifyClosed: aSession [
	"The authority closes aSession at its caller's request, and its certification is relayed to the leader (§1.5 'On the identity authority's certification')."
	| certification |
	certification := (authority request: #closeSession:requestedBy: with: aSession session with: aSession caller) observation value.
	^ self close: (TesseraSessionClose session: aSession session requester: nil statement: certification) at: self leader
]

{ #category : #running }
TesseraSessionCompactionTest >> configure: aConfiguration [
	^ ((aConfiguration withTicksOf: 6400000 rateBound: 101 / 100) withRetirementAfter: 60000000 inclusionLag: 12800000) withDispositionsFor: 60000000 bound: 7
]

{ #category : #helpers }
TesseraSessionCompactionTest >> contentAt: aNode [
	"The applied state of aNode's replica, as its checkpoint's content (TesseraHome checkpointContent)."
	^ TesseraTce decode: ((self homeOf: aNode) request: #checkpointBytes) observation value
]

{ #category : #helpers }
TesseraSessionCompactionTest >> lookUpSale: aToken session: aSession attempt: anInteger [
	^ self lookUp: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: anInteger) at: self leader
]

{ #category : #helpers }
TesseraSessionCompactionTest >> sell: aToken session: aSession [
	^ self submit: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: 1) at: self leader
]

{ #category : #tests }
TesseraSessionCompactionTest >> testARecordIsDroppedOnceItsPeriodHasPassed [
	"§7.3 step 12: once the disposition period has been credited since its anchor, the record of a compaction is dropped, and a token of its session answers SessionRetired with no disposition — never the other one; the shortest time a record was kept is no less than the period."
	| carol seen late stats |
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self certifyClosed: carol) kind equals: #closed.
	self runFor: 90000.
	seen := self lookUpSale: 'c1' session: carol attempt: 1.
	self assert: seen disposition equals: #NoAdmissions.
	self runFor: 90000.
	late := self lookUpSale: 'c1' session: carol attempt: 2.
	self assert: late kind equals: #sessionRetired.
	self assert: late disposition isNil.
	stats := (self contentAt: self leader) at: 23.
	self assert: (stats at: 2) >= 60000000.
	self assert: stats first equals: 0.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraSessionCompactionTest >> testMarkersAndRecordsSurviveARestartFromACopy [
	"Markers, retired ranges and records are home state (§1.5 'Moves and recovery'): a checkpoint taken after the compaction holds them, a replica restored from it has the others' state, and a later leader answers SessionRetired with the disposition. carol is closed on the authority's certification of her alone, covered, so since TM6's slice 6d she retires in a retired range of one, which the copy carries (CKC position 28), rather than to a marker."
	| carol follower |
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self certifyClosed: carol) kind equals: #closed.
	self runFor: 90000.
	self assert: ((self contentAt: self leader) at: 28) equals: { { carol session. carol session } }.
	self checkpointAt: self leader.
	self runFor: 3000.
	follower := #(1 2 3) detect: [ :each | each ~= self leader ].
	self fault: { #crash. follower } asReadOnlyCopy.
	self runFor: 500.
	self fault: { #restart. follower } asReadOnlyCopy.
	self runFor: 3000.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #restored) and: [ (each at: 2) = follower ] ]) description: 'the restarted replica loaded its copy'.
	self assert: self digests asSet size equals: 1.
	self assert: ((self contentAt: follower) at: 28) equals: { { carol session. carol session } }.
	self fault: { #crash. self leader } asReadOnlyCopy.
	self runFor: 3000.
	self assert: (self lookUpSale: 'c1' session: carol attempt: 1) disposition equals: #NoAdmissions
]

{ #category : #tests }
TesseraSessionCompactionTest >> testNoSessionIsCompactedBeforeItsDelayAcrossALeaderChange [
	"§7.3 step 3: an empty session is not compacted before T_retire has been credited since the inclusion of its closure, here with the leader lost during the delay: the next leader goes on from the closure's baseline with what its own term credits, and compacts it later, never earlier (and its record is looked up before its own period has passed)."
	| carol old late |
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	self assert: (self certifyClosed: carol) kind equals: #closed.
	self runFor: 20000.
	old := self leader.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 30000.
	self assert: (self lookUpSale: 'c1' session: carol attempt: 1) kind equals: #closedSession.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 60000.
	late := self lookUpSale: 'c1' session: carol attempt: 2.
	self assert: late kind equals: #sessionRetired.
	self assert: late disposition equals: #NoAdmissions.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraSessionCompactionTest >> testTheBoundDropsTheOldestRecordFirst [
	"§1.5 'A bound', §7.3 step 12: three sessions with no admissions retired within one period, each its own run — an open session between each two pins them apart (§1.5 'Pinned sessions'; TM6's slice 6d), so that each is its own retired range with a record of 3 units — need 9 units, past the bound of 7: the oldest record is dropped first, its session's tokens answer SessionRetired with no disposition, the two others NoAdmissions."
	| first second third stats |
	first := TesseraSession issuedBy: authority to: 'dave' utf8Encoded.
	TesseraSession issuedBy: authority to: 'pin-1' utf8Encoded.
	second := TesseraSession issuedBy: authority to: 'erin' utf8Encoded.
	TesseraSession issuedBy: authority to: 'pin-2' utf8Encoded.
	third := TesseraSession issuedBy: authority to: 'frank' utf8Encoded.
	{ first. second. third } do: [ :each | self assert: (self certifyClosed: each) kind equals: #closed ].
	self runFor: 85000.
	self assert: (self lookUpSale: 'd1' session: first attempt: 1) disposition isNil.
	self assert: (self lookUpSale: 'e1' session: second attempt: 1) disposition equals: #NoAdmissions.
	self assert: (self lookUpSale: 'f1' session: third attempt: 1) disposition equals: #NoAdmissions.
	stats := (self contentAt: self leader) at: 23.
	self assert: stats first equals: 1.
	self assert: ((self contentAt: self leader) at: 22) size equals: 2.
	self assert: ((self contentAt: self leader) at: 28) equals: { { first session. first session }. { second session. second session }. { third session. third session } }
]

{ #category : #tests }
TesseraSessionCompactionTest >> testClosedSessionsCompactToMarkersWithTheirDispositions [
	"§7.3 steps 1 to 5, one session at a time: B with a committed and a rejected token, a gap, and an outbox item still Pending; C with no completion, never seen at the home; A open. B and C are closed at the home at their callers' request (C's caller with its statement of issuance), outside any certified coverage, so each is compacted alone to its own marker (step 5; since TM6's slice 6d a covered session retires in a range instead, TesseraRetiredRangeTest). Before T_retire since the inclusion of their closures, the gap tokens answer ClosedSession and the completed ones their receipts; after it, every token of B answers SessionRetired(HadAdmissions), of C SessionRetired(NoAdmissions), A's are untouched; B's per-key evidence and session record are reclaimed, its outbox item is still Pending, and every replica holds the same."
	| carol replenished sold refused content |
	carol := TesseraSession issuedBy: authority to: 'carol' utf8Encoded.
	replenished := self submit: (self attempt: #replenish: with: #(1) token: 'b1' session: bob attempt: 1) at: self leader.
	self assert: replenished isCommitted.
	sold := self sell: 'b2' session: bob.
	self assert: sold isCommitted.
	refused := self sell: 'b4' session: bob.
	self assert: refused isRejected.
	self assert: (self close: bob closeRequest at: self leader) kind equals: #closed.
	self assert: (self close: carol closeRequest at: self leader) kind equals: #closed.
	self runFor: 30000.
	self assert: (self lookUpSale: 'b3' session: bob attempt: 1) kind equals: #closedSession.
	self assert: (self lookUpSale: 'c1' session: carol attempt: 1) kind equals: #closedSession.
	self assert: (self lookUpSale: 'b2' session: bob attempt: 2) receipt equals: sold receipt.
	self runFor: 60000.
	#('b1' 'b2' 'b3' 'b4') do: [ :token | | late |
		late := self lookUpSale: token session: bob attempt: 3.
		self assert: late kind equals: #sessionRetired.
		self assert: late disposition equals: #HadAdmissions ].
	self assert: (self lookUpSale: 'c1' session: carol attempt: 2) disposition equals: #NoAdmissions.
	self assert: (self lookUpSale: 'a1' session: alice attempt: 1) kind equals: #unrecorded.
	content := self contentAt: self leader.
	self assert: (content at: 17) isEmpty description: 'the retired keys of B are reclaimed'.
	self assert: ((content at: 12) noneSatisfy: [ :each | each first = bob session ]) description: 'no session record of B'.
	self assert: ((content at: 20) noneSatisfy: [ :each | each first = bob session ]).
	self assert: ((content at: 21) collect: [ :each | each first ]) asArray equals: { bob session. carol session }.
	self assert: (content at: 22) size equals: 2.
	self assert: (content at: 28) isEmpty description: 'no retired range outside certified coverage'.
	self assert: ((content at: 13) collect: [ :each | (each at: 2) utf8Decoded ]) asArray equals: #('pending') asArray.
	self assert: self digests asSet size equals: 1
]
