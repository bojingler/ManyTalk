"Example 28 of spec §33.6: explicit local construction after allocation redelegation depth is
exhausted (§4.22.12.5–4.22.12.6; ADR-018 C.5, E.9, F.4); the corpus pattern R-4.22.12.5-01,
TreeBuilder >> build:allocating:.

A builder whose lease has no redelegation depth left does not request descendant leases it
would be refused (example 13). It decides before any acceptance — remainingRedelegationDepth = 0
— to build its subtree with buildLocally:, an ordinary synchronous recursion that creates no
structured child: it runs in the builder's own logical process and inherits the builder's
selected allocation domain, so every node is allocated under the builder's own lease and
belongs to the owner's region like the parallel build's. The two builds answer equal trees. The
branch is an application decision; the runtime never converts an accepted parallel operation into
a local loop, and a scheduler that runs a collection's callbacks on one worker still runs them
as distinct logical processes (§4.22.12.6).

The branches are not equivalent for code that observes the difference (§4.22.12.6), and the
example shows each difference ManyTalk has today:

- process identity: the local branch runs in the builder's process, every callback in a logical
  process of its own;
- dynamic context: a callback starts from the inheritable bindings its collection's snapshot
  holds — a binding to a process-owned object is not inherited and shows its default —, while
  the local loop sees the builder's own bindings (§6.2, §11.3; DynamicBinding);
- handler boundaries: an exception in the local loop reaches the builder's handlers; in a
  callback it is a child failure, which no handler of the invoker sees as itself;
- failure aggregation: the local loop stops at the first exception; a collection settles every
  callback and delivers one CollectionFailure naming its failed callbacks by input position
  (§11.6) — which of several failing callbacks failed before the others were cancelled depends
  on the schedule;
- non-local return: ^ in the local loop returns from the builder's method; in a callback it is
  CannotReturn, a child failure (§11.5).

The sixth, child rollback, is the transactional contract of stage 6 (§4.22.9). See
docs/programming-model/28-local-construction.md."
Class {
	#name : #Example28LocalConstruction,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #differences }
Example28LocalConstruction class >> firstEvenLocally: anArray [
	"The first even element, found with a non-local return out of a local loop."
	anArray do: [ :each | each even ifTrue: [ ^ each ] ].
	^ nil
]

{ #category : #differences }
Example28LocalConstruction class >> firstEvenInParallel: anArray [
	"The same in parallel callbacks: their ^ cannot return from this activation (§11.5)."
	anArray parallelDo: [ :each | each even ifTrue: [ ^ each ] ].
	^ nil
]

{ #category : #building }
Example28LocalConstruction >> build: plan in: region depth: anInteger [
	"plan's tree, built by TreeBuilder in a structured child under a root lease into region of
	redelegation depth anInteger; answered after the outermost return."
	^ TaskScope run: [ :scope |
		| builder |
		builder := scope
			fork: [ :authority | TreeBuilder build: plan allocating: (authority allocationNamed: #growth) ]
			under: (AllocationRequest into: region named: #growth redelegationDepth: anInteger).
		scope join.
		builder value ]
]

{ #category : #examples }
Example28LocalConstruction >> testLocalConstructionOnceTheDepthIsExhausted [
	<conforms: 'E-33.6-28'>
	| region plan parallel local |
	region := OwnedRegion create.
	plan := ExampleTreePlan height: 2 fanOut: 2.
	parallel := self build: plan in: region depth: plan height.
	local := self build: plan in: region depth: 0.
	"Equal trees."
	self assert: plan shape equals: local shape.
	self assert: parallel shape equals: local shape.
	"The local build ran in its builder's one process; the parallel one in seven."
	self assert: 1 equals: local builders size.
	self assert: 7 equals: parallel builders size.
	"Under the builder's own lease: the local loop's Arrays belong to the owner's region too."
	self assert: (region registerRangeOf: local children from: 1 length: 2) isValid
]

{ #category : #examples }
Example28LocalConstruction >> testTreeBuilderTakesTheBranchItsDepthAllows [
	<conforms: 'R-4.22.12.5-01'>
	| region plan flat oneLevel |
	region := OwnedRegion create.
	plan := ExampleTreePlan height: 2 fanOut: 2.
	"Depth 0: the root's builder takes the local branch at once — its children, and theirs, are
	built in its own process."
	flat := self build: plan in: region depth: 0.
	flat nodesDo: [ :node | self assert: node builder == flat builder ].
	"Depth 1: the root's builder takes the parallel branch — each child is built by a callback
	of its own, distinct from the root's process and from each other —, and each child, with
	depth 0, the local branch for its own children."
	oneLevel := self build: plan in: region depth: 1.
	self assert: 2 equals: (oneLevel children collect: [ :child | child builder ]) asIdentitySet size.
	oneLevel children do: [ :child |
		self deny: child builder == oneLevel builder.
		child children do: [ :grandchild | self assert: grandchild builder == child builder ] ].
	self assert: plan shape equals: flat shape.
	self assert: plan shape equals: oneLevel shape
]

{ #category : #examples }
Example28LocalConstruction >> testTheBranchesDifferForCodeThatObservesThem [
	<conforms: 'E-33.6-28'>
	| me inLoop inCallbacks owned seen handledLocally handledInParallel var failure |
	"Process identity."
	me := Processor activeProcess.
	inLoop := #(1 2) collect: [ :i | Processor activeProcess ].
	inCallbacks := #(1 2) parallelCollect: [ :i | Processor activeProcess ].
	self assert: (inLoop allSatisfy: [ :each | each == me ]).
	self assert: (inCallbacks noneSatisfy: [ :each | each == me ]).
	self deny: inCallbacks first == inCallbacks last.
	"Dynamic context: a process-owned binding is not inherited by a callback."
	owned := Array new: 1.
	seen := ExampleContext binding value: owned during: [
		Array
			with: (#(1 2) collect: [ :i | ExampleContext binding value == owned ])
			with: (#(1 2) parallelCollect: [ :i | ExampleContext binding value ]) ].
	self assert: #(true true) equals: seen first.
	self assert: #(#unbound #unbound) equals: seen last.
	"Handler boundaries: the invoker's ZeroDivide handler sees the local exception, not the
	callback's, which reaches it as a CollectionFailure naming the failure."
	handledLocally := [ #(3 0) collect: [ :x | 6 / x ] ] on: ZeroDivide do: [ :e | e return: #handled ].
	handledInParallel := [ [ #(3 0) parallelCollect: [ :x | 6 / x ] ] on: ZeroDivide do: [ :e | e return: #handled ] ]
		on: CollectionFailure
		do: [ :e | e return: e failures first className ].
	self assert: #handled equals: handledLocally.
	self assert: #ZeroDivide equals: handledInParallel.
	"Failure aggregation: the local loop stops at its first exception, delivered as itself; the
	collection settles every callback and delivers one CollectionFailure naming the failed
	callbacks by input position — 1, 3 or both: a failure cancels the unfinished siblings
	(§11.6), so which of the two also failed depends on the schedule."
	failure := [ #(0 1 0) parallelCollect: [ :x | 6 / x ]. nil ] on: CollectionFailure do: [ :e | e return: e ].
	self assert: failure positions notEmpty.
	self assert: (failure positions allSatisfy: [ :position | #(1 3) includes: position ]).
	self assert: (failure failures allSatisfy: [ :each | each className == #ZeroDivide ]).
	"Non-local return: from a local loop it returns; from a callback it is CannotReturn."
	self assert: 2 equals: (Example28LocalConstruction firstEvenLocally: #(1 2 3)).
	failure := [ Example28LocalConstruction firstEvenInParallel: #(1 2 3) ] on: CollectionFailure do: [ :e | e return: e ].
	self assert: #CannotReturn equals: failure failures first className
]
