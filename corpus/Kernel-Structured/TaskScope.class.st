"I am a task scope (spec §10; ADR-018 E): the owner-bound handle of a structured operation whose
children — forks — cannot outlive it. TaskScope run: [ :scope | ... ] creates me for the current
process, evaluates the block with me and answers its value only after the scope has exited:
every fork has settled and the scope's outcome has been delivered (§10.8).

	TaskScope run: [ :scope |
		| first second |
		first := scope fork: [ self computeFirst ].
		second := scope fork: [ :authority | self grow: authority ]
			under: (AllocationRequest into: region named: #growth).
		scope join.
		self combine: first value with: second value ]

fork: and fork:under: admit one child each (Companion §4.2: a refused fork is no child, earlier
children run on); forkAll: and forkAll:under: admit an Array of blocks atomically, all or none
(§4.16.3), answering an Array of ScopedResults. A fork block takes no argument or one, its
ChildAuthority; whatever enters the child beyond its immutable bindings travels in the one
under: plan (ADR-013): snapshots, BorrowRequests and AllocationRequests. Every child polls my
cancellation word (§8.6, §10.5): a child failure or cancellation, an accepted cancellation of
mine and a failure of the body cancel the unfinished children.

join closes me and waits until every child has settled, then delivers the recorded outcome —
failure over cancellation over success (§8.9, §10.5): myself, a ScopeFailure, or
outcome-mediated cancellation (§8.8). An unmasked owner's cancellation arriving meanwhile is
accepted by the join and propagated, and the join keeps waiting (§10.7). Repeated joins
re-observe the recorded outcome. An Error escaping the body reaches the boundary below it: the
children are cancelled and settled, and a ScopeFailure whose cause is the error is signalled
from below the boundary (§10.8). After exit, fork:, join and the other control operations signal
ScopeStateError; state and isSettled read the recorded outcome (§10.9).

I am runtime-protected (mt_core::layout::task_scope; the slots are reached by the scope*
primitives) and owner-bound (§8.11.2): every control operation checks the owner before
inspecting anything (OwnershipError, F-34.3-076) and no boundary passes me. No cancel is exposed
(§10.9 says if exposed). Not available before ADR-018's round 1 (WS-F3): the primitives fail into
their method bodies, which signal so."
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

{ #category : #private }
TaskScope class >> privateRun: aBlock [
	"The scopeRun primitive (ADR-018 E.2, E.6): admits the scope with its aggregate
	(#scopeRun), activates aBlock above the scope's exit frame and answers the block's value
	after exit. Forbidden in a transaction (§10.6)."
	<primitive: #scopeRun>
	^ self error: 'TaskScope run: is not available yet (primitive #scopeRun, ADR-018 E)'
]

{ #category : #forking }
TaskScope >> fork: aBlock [
	"Admit one child running aBlock (no argument, or its ChildAuthority) and answer its
	ScopedResult (§10.2, §10.3)."
	^ self privateFork: aBlock plan: nil
]

{ #category : #forking }
TaskScope >> fork: aBlock under: aPlan [
	"Admit one child running aBlock under aPlan — one CapturePlan, BorrowRequest or
	AllocationRequest (ADR-013) — and answer its ScopedResult; the plan's grants and leases are
	accepted with the child, all or none (§4.15.3)."
	^ self privateFork: aBlock plan: aPlan
]

{ #category : #forking }
TaskScope >> forkAll: blocks [
	"Admit one child per block of the Array blocks atomically, all or none, and answer an Array
	of their ScopedResults in order (§4.16.3)."
	^ self privateForkAll: blocks plan: nil
]

{ #category : #forking }
TaskScope >> forkAll: blocks under: aPlan [
	"forkAll: with one plan for the whole operation (a disjoint plan gives footprint i to block i,
	§4.16.3)."
	^ self privateForkAll: blocks plan: aPlan
]

{ #category : #private }
TaskScope >> privateFork: aBlock plan: aPlanOrNil [
	"The scopeFork primitive (ADR-018 E.3, B.3): the owner only, an open scope, not in a
	transaction; the plan resolved for the structured recipient, then one compound acceptance
	of the child's record, grants, leases and ScopedResult (#scopeFork)."
	<primitive: #scopeFork>
	^ self error: 'TaskScope fork: is not available yet (primitive #scopeFork, ADR-018 E.3)'
]

{ #category : #private }
TaskScope >> privateForkAll: blocks plan: aPlanOrNil [
	"The scopeFork primitive for an Array of blocks, accepted in one acceptance (§4.16.3)."
	<primitive: #scopeFork>
	^ self error: 'TaskScope forkAll: is not available yet (primitive #scopeFork, ADR-018 E.3)'
]

{ #category : #joining }
TaskScope >> join [
	"Close the scope, wait until every child has settled and deliver the recorded outcome:
	the receiver, a ScopeFailure, or outcome-mediated cancellation (§10.5, §10.7, §8.8)."
	<primitive: #scopeJoin>
	^ self error: 'TaskScope join is not available yet (primitive #scopeJoin, ADR-018 E.5)'
]

{ #category : #accessing }
TaskScope >> state [
	"#open, #settling, #settled or #exited (§10.9), for the owner only."
	<primitive: #scopeState>
	^ self error: 'TaskScope state is not available yet (primitive #scopeState, ADR-018 E.2)'
]

{ #category : #testing }
TaskScope >> isSettled [
	"Whether every child has settled and the outcome is recorded."
	| state |
	state := self state.
	^ state == #settled or: [ state == #exited ]
]
