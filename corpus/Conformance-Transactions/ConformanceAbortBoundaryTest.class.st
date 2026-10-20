"The abort-boundary rows of §34.3 (spec §17.5, §18.1–18.3 as revised on 2026-10-20; ADR-019 B.7,
H.4, L.1–L.5, Q.1): an ensure: block that signals while the final abort unwinds the attempt
replacing the crossing exception (F-34.3-196); a Warning or Notification that no handler inside
the transaction accepts staying inside — its default action runs there, the transaction goes on
and commits, a Warning's text reaches the Transcript at the commit and not at all after an abort
(F-34.3-229) —; and a Warning an inner handler forwards with pass, outer or signal crossing the
boundary, aborting the transaction and reaching the outside handler as a fresh, non-resumable
reconstruction, whose retry runs a new transaction (F-34.3-230). Skeletons of WS-D5's round 1:
F-34.3-196 skips until WS-X1.1 (export and reconstruction), F-34.3-229 until WS-T1.3 (the
boundary's interception with the Transcript's deferral), F-34.3-230 until both."
Class {
	#name : #ConformanceAbortBoundaryTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceAbortBoundaryTest >> uniqueToken [
	"A text no earlier run wrote to the Transcript: the Transcript keeps the session's recent
	output, which a later seed of the same test would otherwise find."
	^ (Array new: 1) identityHash printString , '-' , self identityHash printString
]

{ #category : #fixtures }
ConformanceAbortBoundaryTest >> forwardWarningWith: forwardBlock [
	"F-34.3-230's scenario: a transaction writes an owned pair, a shared cell and an outer var
	cell, then signals a Warning that an inner handler forwards with forwardBlock the first
	time and resumes the second. The outside on: Warning do: handler records what it receives
	and the state it finds, tries to resume the warning, and retries the protected block once.
	Answers { the transaction's answer. the handler's observations. pair left. the cell. runs }."
	| pair shared var forward var runs observations answer |
	pair := ConformanceTransactionalPair left: #entry right: #entry.
	shared := SharedStorage size: 1 initial: #entry.
	forward := true.
	runs := 0.
	observations := OrderedCollection new.
	answer := [ Transaction atomic: [
			runs := runs + 1.
			pair left: #tentative.
			shared at: 1 put: #tentative.
			[ Warning signal: 'w230' ]
				on: Warning
				do: [ :w | forward ifTrue: [ forwardBlock value: w ] ifFalse: [ w resume: #resumedInside ] ].
			#committed ] ]
		on: Warning
		do: [ :e |
			observations
				add: e class;
				add: e messageText;
				add: pair left;
				add: (shared at: 1);
				add: runs;
				add: ([ e resume: #resumedOutside. #resumed ]
					on: TransactionBoundaryError
					do: [ :b | b return: #boundaryError ]).
			forward := false.
			e retry ].
	^ { answer. observations asArray. pair left. shared at: 1. runs }
]

{ #category : #fixtures }
ConformanceAbortBoundaryTest >> assertForwardedWarning: aResult [
	"The common assertions of F-34.3-230's three forwardings: the forwarded Warning aborted the
	first transaction — the outside handler found the owned pair, the shared cell and the var
	cell at their entry values —, arrived as a fresh Warning with the message text, which cannot
	be resumed (TransactionBoundaryError), and the handler's retry ran a new transaction that
	committed its writes."
	self assert: #committed equals: (aResult at: 1).
	self assert: { Warning. 'w230'. #entry. #entry. 0. #boundaryError } equals: (aResult at: 2).
	self assert: #tentative equals: (aResult at: 3).
	self assert: #tentative equals: (aResult at: 4).
	self assert: 1 equals: (aResult at: 5)
]

{ #category : #tests }
ConformanceAbortBoundaryTest >> testAnExceptionFromAnInScopeEnsureReplacesTheCrossingOne [
	<conforms: 'F-34.3-196'>
	| pair var outerSaw caught |
	"§34.3 '`ensure:` signaling during final-abort unwinding' (§17.5, §18.2 step 2, §8.7's last
	paragraph; ADR-019 B.7, L.2): the body writes owned state and signals E1, an Error; while the
	in-scope unwinding runs the body's ensure: block, that block writes too and signals E2, a
	ConformanceCleanupFailure. E2 reaches the boundary and replaces the transfer: the outside
	handler receives E2 reconstructed — its class and its text, never E1's —, every write is
	discarded, and the outer ensure:, which runs after the rollback, finds the restored state."
	self skip: 'needs WS-X1.1 (ADR-019 R)'.
	pair := ConformanceTransactionalPair left: #entry right: #entry.
	outerSaw := nil.
	caught := [ [ Transaction atomic: [
				pair left: #tentative.
				[ Error signal: 'E1' ]
					ensure: [
						pair right: #cleanup.
						ConformanceCleanupFailure signal: 'E2' ] ] ]
			ensure: [ outerSaw := { pair left. pair right } ] ]
		on: Error
		do: [ :e | e return: { e class. e messageText } ].
	self assert: { ConformanceCleanupFailure. 'E2' } equals: caught.
	self assert: { #entry. #entry } equals: outerSaw.
	self assert: #entry equals: pair left.
	self assert: #entry equals: pair right
]

{ #category : #tests }
ConformanceAbortBoundaryTest >> testAnUnhandledWarningOrNotificationStaysInside [
	<conforms: 'F-34.3-229'>
	| token pair outer var answers |
	"§34.3 'a Warning or Notification that no handler within a transaction accepts running its
	default action within the transaction, which continues, without reaching a handler outside
	it' (§18.1 as revised on 2026-10-20; ADR-019 L.1, H.4): inside Transaction atomic: a Warning
	and a Notification no inner handler accepts end their search at the boundary; their default
	actions run inside the attempt and signal answers nil; the transaction continues and
	commits, and the outer on: Warning do: and on: Notification do: never run. A new Warning
	signalled inside an inner on: ZeroDivide do: handler block is not forwarded and stays inside
	as well. The Warning's default action prints through the Transcript, which defers inside a
	transaction to its commit (H.4): after the commit both texts are there."
	self skip: 'needs WS-T1.3 (ADR-019 R)'.
	token := self uniqueToken.
	pair := ConformanceTransactionalPair left: #entry right: #entry.
	outer := OrderedCollection new.
	answers := nil.
	[ [ answers := Transaction atomic: [
				| first second inHandler |
				first := Warning signal: 'w229 ' , token.
				second := Notification signal: 'n229 ' , token.
				inHandler := [ 1 / 0 ]
					on: ZeroDivide
					do: [ :e | e return: (Warning signal: 'w229 in a handler ' , token) ].
				pair left: #continued.
				{ first. second. inHandler } ] ]
			on: Warning
			do: [ :e | outer add: #warning. e return: nil ] ]
		on: Notification
		do: [ :e | outer add: #notification. e return: nil ].
	self assert: { nil. nil. nil } equals: answers.
	self assert: #continued equals: pair left.
	self assert: outer isEmpty.
	self assert: (Transcript contents includesSubstring: 'Warning: w229 ' , token).
	self assert: (Transcript contents includesSubstring: 'Warning: w229 in a handler ' , token)
]

{ #category : #tests }
ConformanceAbortBoundaryTest >> testAnAbortedTransactionPrintsNoWarning [
	<conforms: 'F-34.3-229'>
	| token var outer seen |
	"§34.3 the same Warning in a transaction that then aborts (§18.1, §30.3; ADR-019 H.4, L.1):
	its default action ran inside the attempt, where the Transcript deferred its text to a
	commit that never comes: the text never appears, and the outer on: Warning do: never runs;
	the Error crosses as usual."
	self skip: 'needs WS-T1.3 (ADR-019 R)'.
	token := self uniqueToken.
	outer := false.
	seen := [ [ Transaction atomic: [
				Warning signal: 'w229 aborted ' , token.
				Error signal: 'abort229' ] ]
			on: Warning
			do: [ :e | outer := true. e return: nil ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: 'abort229' equals: seen.
	self deny: outer.
	self deny: (Transcript contents includesSubstring: 'w229 aborted ' , token)
]

{ #category : #tests }
ConformanceAbortBoundaryTest >> testAWarningForwardedWithPassCrossesTheBoundary [
	<conforms: 'F-34.3-230'>
	"§34.3 'a Warning forwarded by a handler within a transaction aborting the transaction and
	reaching an outside handler as a non-resumable reconstruction' (§18.1 as revised, §18.2–18.3;
	ADR-019 L.1, L.4, L.5), the inner handler forwarding with pass: see assertForwardedWarning:."
	self skip: 'needs WS-T1.3, WS-X1.1 (ADR-019 R)'.
	self assertForwardedWarning: (self forwardWarningWith: [ :w | w pass ])
]

{ #category : #tests }
ConformanceAbortBoundaryTest >> testAWarningForwardedWithOuterCrossesTheBoundary [
	<conforms: 'F-34.3-230'>
	"§34.3 the same, the inner handler forwarding with outer (ADR-019 L.1: the search continues
	from the handler's on:do: frame and reaches the marker with the handler activation above
	the boundary): see assertForwardedWarning:."
	self skip: 'needs WS-T1.3, WS-X1.1 (ADR-019 R)'.
	self assertForwardedWarning: (self forwardWarningWith: [ :w | w outer ])
]

{ #category : #tests }
ConformanceAbortBoundaryTest >> testAWarningForwardedWithSignalCrossesTheBoundary [
	<conforms: 'F-34.3-230'>
	"§34.3 the same, the inner handler forwarding by signalling the exception it handles again
	(ADR-019 L.1: the search starts from the top of the stack and, finding no other inner
	handler, reaches the marker with the exception's handler activation above the boundary):
	see assertForwardedWarning:."
	self skip: 'needs WS-T1.3, WS-X1.1 (ADR-019 R)'.
	self assertForwardedWarning: (self forwardWarningWith: [ :w | w signal ])
]
