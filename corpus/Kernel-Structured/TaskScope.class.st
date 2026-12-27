"I am a task scope (spec §10; ADR-018 E): the owner-bound handle of a structured operation whose
children — forks — cannot outlive it. TaskScope run: [ :scope | ... ] creates me for the current
process, evaluates the block with me and answers its value only after the scope has exited:
every fork has settled and the scope's outcome has been delivered (§10.8).

	TaskScope run: [ :scope |
		| first second |
		first := scope fork: [ self computeFirst ].
		second := scope fork: [ self computeSecond ].
		scope join.
		self combine: first value with: second value ]

fork: and fork:under: admit one child each (Companion §4.2: a refused fork is no child, earlier
children run on); forkAll: and forkAll:under: admit an Array of blocks atomically, all or none
(§4.16.3), answering an Array of ScopedResults. A fork block takes no argument or one, its
ChildAuthority; whatever enters the child beyond its immutable bindings travels in the one
under: plan (ADR-013): snapshots, BorrowRequests and AllocationRequests (ADR-018 B.1, C.1),
accepted with the child all or none (§4.15.3, §4.21.3) and held in its ChildAuthority.
Every child runs in my owner's band and pool and starts from the dynamic bindings my owner had
when I was created, those whose values may cross to it (§6.2, §10.4); it polls my cancellation
word (§8.6, §10.5): a child failure or cancellation, an accepted cancellation of my owner, a
failure of the body and my owner's cancel request cancel the unfinished children. The second and
the third do so before a cleanup block of the body runs, so that the block may wait for a child to
end (§10.8). From then on I carry the scope-cancellation condition (isCancelled), which is no state
of mine: while I am open I still accept forks, and never refuse one on that account; such a child
settles cancelled without its body having begun, since the start of a body is a cancellation point
(§8.2).

cancel is how my owner stops the children it no longer needs and goes on (§10.5):

	answer := TaskScope run: [ :scope |
		| first second result |
		first := scope fork: [ self searchQuickly ].
		second := scope fork: [ self searchThoroughly ].
		result := first value.
		scope cancel.
		scope join.
		result ]

It requests, waits for nothing and answers me; the join, or the exit, waits for the children's
cleanup. The cancellation is contained in me: I record #cancelledByOwner, join answers me, a body
that returns completes that return, and my owner is not cancelled. What it does not contain: a
child whose cleanup fails still fails me, and a cancellation of my owner itself still ends it.
A child that had completed keeps its result; asking a cancelled one for its value is NoResult.

Each child settles when it ends, its authority returned before its outcome is visible: its
ScopedResult answers then, waiting for it before, while I stay open — the owner may consume one
child's result while its siblings run and fork more children afterwards (§10.3 as revised on
2026-10-19). Such an early observation changes nothing of my arbitration.

join closes me and waits until every child has settled, then delivers the recorded outcome —
failure over my owner's cancellation of me over cancellation over success (§8.9, §10.5): a
ScopeFailure for the first, outcome-mediated cancellation (§8.8) for the third, and myself for
the two others. An unmasked owner's cancellation arriving meanwhile is accepted by the join and
propagated, and the join keeps waiting (§10.7); a join inside an ensure: cleanup leaves it
pending. Repeated joins re-observe the recorded outcome: a fresh ScopeFailure each time over the
identical failures Array, no child run again. An Error escaping the body reaches the boundary
below it. Where my owner's process is supervised or runs under an answer plan and a restart is on offer,
in the body or around it, whoever answers is asked first, and the body may go on. Otherwise
the children are cancelled and settled, and a ScopeFailure whose cause is the error is
signalled from below the boundary, carrying the child failures no join has delivered (§10.8). That
cancels me and not my owner, as cancel does: a join in a cleanup block of the body returns. A
Notification or a Warning passes the boundary as usual. After exit, fork:, join, cancel and the
other control operations signal ScopeStateError; state, isSettled, isCancelled and
recordedOutcome still answer (§10.9).

nextSettled answers my children one after the other as they settle, whichever is first (§10.3):

	answer := TaskScope run: [ :scope | | result |
		scope keepSettled.
		scope fork: [ self searchQuickly ].
		scope fork: [ self searchThoroughly ].
		result := scope nextSettled value.
		scope cancel.
		scope join.
		result ]

keepSettled comes before the first fork: I keep the handle and the outcome of every settled child, whether
or not my owner holds the handle, until nextSettled has answered it or I have exited. A join releases
none. So I grow if my owner stops asking. An owner that forks without end asks once for every fork beyond
the number that it wants unfinished. Without keepSettled I keep nothing, and nextSettled is a
ScopeStateError. With or without it, about 9 bytes of my record stay for each fork until I have exited,
its process and its state, also when nextSettled has answered every child.

A cancellation request that arrives when nextSettled has answered already is delivered at my owner's
next send (§8.2), and that child has been answered then: nextSettled does not answer it again in a
cleanup block. Whoever must not lose it keeps the handle before anything else: child := scope
nextSettled.

The first to settle need not be a successful one. If it failed, value signals NoResult, and the other
children have been requested to cancel. An owner that wants the first success handles the error inside
each child and asks again until one has a result:

	answer := TaskScope run: [ :scope | | var child var result |
		scope keepSettled.
		scope fork: [ [ self searchQuickly ] on: Error do: [ :e | e return: nil ] ].
		scope fork: [ [ self searchThoroughly ] on: Error do: [ :e | e return: nil ] ].
		result := nil.
		[ (child := scope nextSettled) notNil and: [ (result := child value) isNil ] ] whileTrue.
		scope cancel.
		scope join.
		result ]

A fork may be supervised (forkSupervised:; §19.12.8): when nobody handles an exception in it and
restarts are on offer, it waits for my owner to choose one instead of failing. My owner is asked while
it waits in join, for a result or in nextSettled: RestartOffered is signalled there, for one offer after
the other.
The exit asks nobody: a body that ends without join leaves the pending offers unanswered, and their
forks fail; one that fails or is cancelled cancels them.

I am runtime-protected (mt_core::layout::task_scope; the slots are reached by the scope*
primitives) and owner-bound (§8.11.2): every control operation checks the owner before
inspecting anything (OwnershipError, F-34.3-076) and no boundary passes me. The runtime-internal
checkpoints are #scopeForkBeforeAcceptance (inside the fork, before acceptance),
#scopeForkAccepted (my fork methods, after it) and #scopeJoinParked (before each park of a join
or of the exit)."
Class {
	#name : #TaskScope,
	#superclass : #IdentityObject,
	#category : 'Kernel-Structured'
}

{ #category : #'instance creation' }
TaskScope class >> new [
	"Scopes are created by run:, never directly."
	^ self shouldNotImplement
]

{ #category : #running }
TaskScope class >> run: aBlock [
	"Evaluate aBlock with a fresh scope owned by the current process and answer its value once
	the scope has exited: every fork has settled and the outcome was delivered (§10.8)."
	^ self privateRun: aBlock
]

{ #category : #running }
TaskScope class >> run: aBlock answering: anAnswerPlan [
	"run:, aBlock governed by anAnswerPlan (spec §19.12.4, §19.12.6; ADR-041 E). When an exception has found no
	handler in aBlock, the plan is asked: an entry that applies chooses a restart established in aBlock, which
	goes on, and none of my forks is cancelled.

		TaskScope
			run: [ :scope | lines do: [ :each |
				[ self parse: each ] withRestart: #skip offering: #() do: [ rejected add: each ] ] ]
			answering: (AnswerPlan on: ParseError choose: #skip with: #() times: 100)

	Where no entry applies everything is as without the plan: for an Error the plans of the scopes around are
	asked, from the inside outwards, then the one that the process runs under, and whoever supervises the
	process; the handlers outside take the ScopeFailure. Any other exception goes to the handlers outside. A
	Warning or a Notification goes there first, and the plan is asked only when its default action would end
	the process. In a cleanup block of the failing aBlock an entry finds the restarts of that cleanup block.

	My forks are not governed. The failure that join signals is, for it is a signal of aBlock. Every evaluation
	counts anew. InvalidArgument, before anything has begun, for anything but a block that takes the scope and
	an AnswerPlan."
	^ self privateRun: (self governed: aBlock by: anAnswerPlan)
]

{ #category : #private }
TaskScope class >> governed: aBlock by: anAnswerPlan [
	"A block that evaluates aBlock with its scope, governed by anAnswerPlan. The search for a handler knows the
	activation that carries the plan by its place, two above the boundary of the scope."
	((aBlock isKindOf: BlockClosure) and: [ aBlock numArgs = 1 ])
		ifFalse: [ ^ InvalidArgument signal: 'TaskScope run: takes a block of one argument, the scope' ].
	AnswerPlan checked: anAnswerPlan.
	^ [ :scope | aBlock privateGovernedBy: anAnswerPlan with: scope ]
]

{ #category : #plans }
TaskScope class >> plan: aPlan for: anOperation [
	"aPlan — a CapturePlan, BorrowRequest, AllocationRequest, an Array of Symbols or nil
	(ADR-013) — as the plan of the structured operation anOperation (#fork, #forkAll or
	#collection; CapturePlan >> asStructuredPlanFor:), made in the current process's default
	allocation domain whatever allocation domain is selected (ADR-018 C.2, A9.1): a plan is the
	runtime's input to the operation, not storage of a destination, and a request from a lease
	names a holder-bound handle that an explicit lease's fresh storage may not hold. So a builder
	that redelegates its lease while it allocates under it (spec §4.22.11) describes its
	descendant leases in its own default domain, and the operation's result collection still
	takes the selected lease (§11.4)."
	AllocationDomain current isNil ifTrue: [ ^ aPlan asCapturePlan asStructuredPlanFor: anOperation ].
	^ AllocationDomain select: nil during: [ aPlan asCapturePlan asStructuredPlanFor: anOperation ]
]

{ #category : #private }
TaskScope class >> privateRun: aBlock [
	"The scopeRun primitive (ADR-018 E.2, E.6): admits the scope with its aggregate
	(#scopeRun), activates aBlock above the scope's exit frame and answers the block's value
	after exit. Forbidden in a transaction (§10.6). Fails for a block that does not take the
	scope."
	<primitive: #scopeRun>
	^ InvalidArgument signal: 'TaskScope run: takes a block of one argument, the scope'
]

{ #category : #forking }
TaskScope >> fork: aBlock [
	"Admit one child running aBlock (no argument, or its ChildAuthority) and answer its
	ScopedResult (§10.2, §10.3)."
	<boundaryBlock: 1 kind: #structured>
	^ self accepted: (self privateFork: aBlock plan: nil)
]

{ #category : #forking }
TaskScope >> fork: aBlock under: aPlan [
	"Admit one child running aBlock under aPlan — one CapturePlan, BorrowRequest or
	AllocationRequest (ADR-013) — and answer its ScopedResult; the plan's grants and leases are
	accepted with the child, all or none (§4.15.3)."
	<boundaryBlock: 1 kind: #structured>
	^ self accepted: (self privateFork: aBlock plan: (TaskScope plan: aPlan for: #fork))
]

{ #category : #forking }
TaskScope >> fork: aBlock answering: anAnswerPlan [
	"As fork:, the child governed by anAnswerPlan (spec §19.12.6; BlockClosure >> futureAnswering:): an
	answered exception fails neither the child nor the scope. forkAll:under: gives a plan to several
	children, each of which it governs on its own."
	<boundaryBlock: 1 kind: #structured>
	^ self fork: aBlock under: (CapturePlan answering: anAnswerPlan)
]

{ #category : #forking }
TaskScope >> forkSupervised: aBlock [
	"As fork:, supervised by my owner (§19.12.8): when nobody handles an exception in the child and
	restarts are on offer, the child waits, and join and the requests for results signal
	RestartOffered here."
	<boundaryBlock: 1 kind: #structured>
	^ self fork: aBlock under: CapturePlan supervised
]

{ #category : #forking }
TaskScope >> forkAll: blocks [
	"Admit one child per block of the Array blocks atomically, all or none, and answer an Array
	of their ScopedResults in order (§4.16.3)."
	<boundaryBlock: 1 kind: #structured>
	^ self accepted: (self privateForkAll: blocks plan: nil)
]

{ #category : #forking }
TaskScope >> forkAll: blocks under: aPlan [
	"forkAll: with one plan for the whole operation (a disjoint plan gives footprint i to block i,
	§4.16.3)."
	<boundaryBlock: 1 kind: #structured>
	^ self accepted: (self privateForkAll: blocks plan: (TaskScope plan: aPlan for: #forkAll))
]

{ #category : #private }
TaskScope >> accepted: anObject [
	"The runtime-internal checkpoint after a fork's acceptance (ADR-018 I), arrived at one send
	after the primitive so that a hold there never re-executes the acceptance."
	Checkpoint reach: #scopeForkAccepted.
	^ anObject
]

{ #category : #private }
TaskScope >> privateFork: aBlock plan: aPlanOrNil [
	"The scopeFork primitive (ADR-018 E.3, B.3): the owner only, an open scope, not in a
	transaction; the plan resolved for the structured recipient, then one compound acceptance
	of the child's record and ScopedResult (#scopeFork). Fails for a receiver that is not a
	scope."
	<primitive: #scopeFork>
	^ self primitiveFailed
]

{ #category : #private }
TaskScope >> privateForkAll: blocks plan: aPlanOrNil [
	"The scopeFork primitive for an Array of blocks, accepted in one acceptance (§4.16.3)."
	<primitive: #scopeFork>
	^ self primitiveFailed
]

{ #category : #joining }
TaskScope >> join [
	"Close the scope, wait until every child has settled and deliver the recorded outcome:
	the receiver, a ScopeFailure, or outcome-mediated cancellation (§10.5, §10.7, §8.8). The offers
	of supervised children are signalled meanwhile (RestartOffered, §19.12.12)."
	<primitive: #scopeJoin>
	^ self primitiveFailed
]

{ #category : #joining }
TaskScope >> keepSettled [
	"Declare, before my first fork, that nextSettled will be asked, and answer me (§10.3). From here on I
	keep the handle and the outcome of every settled child until nextSettled has answered it or I have
	exited. ScopeStateError, and no effect, once I have accepted a child: it would be missing from the
	answers. Before that a second declaration has no effect. For my owner only; refused inside a
	transaction (§10.6)."
	<primitive: #scopeKeepSettled>
	^ self primitiveFailed
]

{ #category : #joining }
TaskScope >> nextSettled [
	"The ScopedResult of the next child that has settled, the one that its fork answered: each child
	once, in the order in which they settled, whatever the outcome (§10.3). nil when every child so far
	has been answered; a later fork gives me one again, so nil is final only once I am closed. Where
	children are unfinished and none is there to be answered my owner waits, as for a result: the wait is
	a cancellation point, closes nothing, and signals the offers of my supervised children
	(RestartOffered, §19.12.12). A wait that a cancellation or a handler ends has used up no child. A
	handler that asks while it holds the offer of my last unfinished child waits for that child, which
	waits for the answer: a deadlock, as in join.

	ScopeStateError unless keepSettled came before my first fork, also when I have no child, and after my
	exit. For my owner only; refused inside a transaction, also when a child has settled (§10.6)."
	<primitive: #scopeNextSettled>
	| var offer |
	[ (offer := self privateAwaitOffer: false) isNil ] whileFalse: [ offer privateDeliver ].
	^ self nextSettled
]

{ #category : #private }
TaskScope >> privateAwaitOffer: aBoolean [
	"Wait for an offer of one of my supervised children or until nextSettled has an answer, and answer the
	LiveOffer or nil; with aBoolean also an offer that is being handled further down."
	<primitive: #offerAwait>
	^ self primitiveFailed
]

{ #category : #cancelling }
TaskScope >> cancel [
	"Cancel the children that have not finished and go on: a request, which waits for nothing and
	answers the receiver. The cancellation is contained in the scope: without a failure it records
	#cancelledByOwner, and the join and the exit return (§10.5, §10.7, §10.8). No effect once the
	scope has settled; ScopeStateError after its exit (§10.9). For the owner only; refused inside
	a transaction (§10.6)."
	<primitive: #scopeCancel>
	^ self primitiveFailed
]

{ #category : #accessing }
TaskScope >> recordedOutcome [
	"The recorded child settlement outcome (§10.5): #successful, #failed, #cancelled or
	#cancelledByOwner, or nil before the scope has settled (§10.9), for the owner only. Asking
	delivers nothing (§10.7)."
	<primitive: #scopeState>
	^ self primitiveFailed
]

{ #category : #accessing }
TaskScope >> state [
	"#open, #settling, #settled or #exited (§10.9), for the owner only."
	<primitive: #scopeState>
	^ self primitiveFailed
]

{ #category : #testing }
TaskScope >> isCancelled [
	"Whether the scope carries the scope-cancellation condition (§10.5, §10.9), whatever
	established it: a child's failure or cancellation, a failure or an accepted cancellation of
	the owner, or cancel. For the owner only."
	<primitive: #scopeState>
	^ self primitiveFailed
]

{ #category : #testing }
TaskScope >> isSettled [
	"Whether every child has settled and the outcome is recorded."
	| state |
	state := self state.
	^ state == #settled or: [ state == #exited ]
]
