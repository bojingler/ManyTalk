"Closing sessions on a simulated group of three (TESSERA §1.5 'Closing a session', 'Session lifetime', 'Evidence for closing a session at a home'; §1.4 rule 4; §7.3 step 2; TM4's slice 4d). The identity authority closes a session when its T_session ends on the authority's own clock and not before, and the home closes it on that certification alone — it runs no timer of its own, and a session it cannot verify stays open there however long the run lasts. A closure holds across a change of leader and a restart from a copy: a key of the session that never ran answers ClosedSession to a lookup and to an attempt, never runs, and a completed key keeps its exact result, committed or rejected. A gate run's scaled value, reported here: T_session 60 seconds (Appendix A's least), on the authority's clock, which the test reads from the world's time."
Class {
	#name : #TesseraSessionLifetimeTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraSessionLifetimeTest >> authorityClock [
	"The identity authority's clock, read from the world's time, in microseconds."
	^ self now * 1000
]

{ #category : #helpers }
TesseraSessionLifetimeTest >> lookUpSale: aToken session: aSession attempt: anInteger [
	^ self lookUp: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: anInteger) at: self leader
]

{ #category : #helpers }
TesseraSessionLifetimeTest >> sell: aToken session: aSession attempt: anInteger at: aNode [
	^ self submit: (self attempt: #sellOneFor: with: { aToken } token: aToken session: aSession attempt: anInteger) at: aNode
]

{ #category : #tests }
TesseraSessionLifetimeTest >> testAClosureHoldsAcrossALeaderChangeAndARestartFromACopy [
	"A caller closes its own recorded session at the leader (its session record is the evidence); the next leader answers ClosedSession for a key that never ran and the recorded result for one that did; a replica restored from a checkpoint taken after the closure holds it too."
	| done closed old follower gap retry late |
	done := self submit: (self attempt: #replenish: with: #(3) token: 'deploy' session: alice attempt: 1) at: self leader.
	self assert: done isCommitted.
	closed := self close: (TesseraSessionClose session: alice session requester: alice caller statement: nil) at: self leader.
	self assert: closed kind equals: #closed.
	old := self leader.
	self fault: { #crash. old } asReadOnlyCopy.
	self runFor: 5000.
	gap := self lookUpSale: 'order-1' session: alice attempt: 1.
	self assert: gap kind equals: #closedSession.
	retry := self submit: (self attempt: #replenish: with: #(3) token: 'deploy' session: alice attempt: 2) at: self leader.
	self assert: retry receipt equals: done receipt.
	late := self sell: 'order-2' session: alice attempt: 1 at: self leader.
	self assert: late kind equals: #closedSession.
	self fault: { #restart. old } asReadOnlyCopy.
	self runFor: 3000.
	self checkpointAt: self leader.
	self runFor: 3000.
	follower := #(1 2 3) detect: [ :each | each ~= self leader ].
	self fault: { #crash. follower } asReadOnlyCopy.
	self runFor: 500.
	self fault: { #restart. follower } asReadOnlyCopy.
	self runFor: 3000.
	self assert: ((self ask: #log) anySatisfy: [ :each | (each includes: #restored) and: [ (each at: 2) = follower ] ]) description: 'the restarted replica loaded its copy'.
	self assert: self digests asSet size equals: 1.
	self assert: (self lookUpSale: 'order-1' session: alice attempt: 2) kind equals: #closedSession
]

{ #category : #tests }
TesseraSessionLifetimeTest >> testAnExpiredSessionClosesOnTheAuthoritysCertificationAndNotBefore [
	"L2411–2415 without the floor (the trust layer's, TM7): yves's session, which the home has never seen and cannot verify without its statement, stays open there for as long as the authority certifies nothing — the home closes nothing on a timer of its own, here for twice T_session of the world's time —; the authority closes it when T_session has ended on its clock, not before (alice's and bob's sessions, issued earlier, end with it); on that certification, relayed to the leader, the home closes it, and a key of it that never ran answers ClosedSession on every replica's state."
	| issued yves refused open early expired mine closed gap |
	(authority request: #sessionLifetime: with: 60000000) observation value.
	issued := self authorityClock.
	(authority request: #closeExpiredAt: with: issued) observation value.
	yves := TesseraSession issuedBy: authority to: 'yves' utf8Encoded.
	refused := self close: (TesseraSessionClose session: yves session requester: yves caller statement: nil) at: self leader.
	self assert: refused text equals: #SessionUnverified.
	self runFor: 120000.
	open := self lookUpSale: 'order-1' session: yves attempt: 1.
	self assert: open kind = #unrecorded description: 'no timer of the home closes a session'.
	early := (authority request: #closeExpiredAt: with: issued + 59999999) observation value.
	self assert: (early noneSatisfy: [ :each | yves session between: each first and: each last ]) description: 'not closed at the authority before T_session'.
	expired := (authority request: #closeExpiredAt: with: self authorityClock) observation value.
	self assert: (expired anySatisfy: [ :each | yves session between: each first and: each last ]).
	mine := (authority request: #certificationOf: with: yves session) observation value.
	closed := self close: (TesseraSessionClose session: yves session requester: nil statement: mine) at: self leader.
	self assert: closed kind equals: #closed.
	gap := self lookUpSale: 'order-1' session: yves attempt: 2.
	self assert: gap kind equals: #closedSession.
	self runFor: 2000.
	self assert: self digests asSet size equals: 1
]

{ #category : #tests }
TesseraSessionLifetimeTest >> testGapTokensAnswerClosedSessionAndCompletedTokensTheirResults [
	"§7.3 step 2: a session with a committed and a rejected token and a gap between them is closed on the authority's certification; the gap token answers ClosedSession, to a lookup and to an attempt, and never runs; each completed token answers its exact result with its receipt. The run's history carries the close, its entry and the answers."
	| replenished sold refused certification gap late count lines |
	replenished := self submit: (self attempt: #replenish: with: #(1) token: 'b1' session: bob attempt: 1) at: self leader.
	self assert: replenished isCommitted.
	sold := self sell: 'b2' session: bob attempt: 1 at: self leader.
	self assert: sold isCommitted.
	refused := self sell: 'b4' session: bob attempt: 1 at: self leader.
	self assert: refused isRejected.
	certification := (authority request: #closeSession:requestedBy: with: bob session with: bob caller) observation value.
	self assert: (self close: (TesseraSessionClose session: bob session requester: nil statement: certification) at: self leader) kind equals: #closed.
	self assert: (self lookUp: (self attempt: #replenish: with: #(1) token: 'b1' session: bob attempt: 2) at: self leader) receipt equals: replenished receipt.
	self assert: (self lookUpSale: 'b2' session: bob attempt: 2) receipt equals: sold receipt.
	self assert: (self sell: 'b4' session: bob attempt: 2 at: self leader) receipt equals: refused receipt.
	gap := self lookUpSale: 'b3' session: bob attempt: 1.
	self assert: gap kind equals: #closedSession.
	late := self submit: (self attempt: #replenish: with: #(5) token: 'b3' session: bob attempt: 2) at: self leader.
	self assert: late kind equals: #closedSession.
	count := self queryAt: self leader selector: #count with: #().
	self assert: count result equals: 0.
	self assert: self digests asSet size equals: 1.
	lines := self historyLines.
	self assert: (lines anySatisfy: [ :each | each includesSubstring: '"op":"close"' ]).
	self assert: (lines anySatisfy: [ :each | each includesSubstring: '"kind":"closedSession"' ]).
	self assert: (lines anySatisfy: [ :each | each includesSubstring: '"type":"sessionControl"' ])
]
