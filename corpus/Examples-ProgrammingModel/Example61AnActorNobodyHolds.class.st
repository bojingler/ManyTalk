"Example 61 of spec §33.6: an actor that is sent one request and then let go, beside the same actor with
its reference in a global binding (§4.12.4, §15.7).

	total := (((Actor spawn: ExampleClerk with: spec) reference) request: #enter: with: 12) value

After this line the program holds the answer and nothing of the actor. The request has run to its end. The
actor is idle, no message can reach it any more, and nobody can terminate it. The specification lets an
implementation collect such an actor with its state, and requires it of none. ManyTalk's collection takes
it: the clerk's ledger, which only the clerk held, goes with it. That is no termination. No code runs and
nobody is told.

	Smalltalk at: #ExampleNightClerk put: aReference

The second clerk is reachable through the global binding, so it stays, idle or not, until it is
terminated. A program that needs an actor later, or needs its end at a definite point, keeps a reference
and terminates it.

The tests look at the ledger through a weak reference, which holds nothing, and force the collections.
See docs/understand/programming-model/61-actor-nobody-holds.md."
Class {
	#name : #Example61AnActorNobodyHolds,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #fixtures }
Example61AnActorNobodyHolds class >> clerkWithLedgerIn: aWeakArray [
	"The reference of a fresh clerk whose ledger the first slot of aWeakArray refers to weakly."
	| ledger |
	ledger := SharedRegion create allocateDuring: [ Array with: 0 ].
	aWeakArray at: 1 put: ledger.
	^ (Actor
		spawn: ExampleClerk
		with: (ActorSpec build: [ :spec | spec name: 'clerk'; arguments: ledger ])) reference
]

{ #category : #fixtures }
Example61AnActorNobodyHolds class >> enterOnce: anInteger weakly: aWeakArray [
	"The answer of a clerk that is sent one request and let go when this method returns. (Candidacy off:
	under --level0 a speculative attempt could keep the reference a little longer.)"
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		((self clerkWithLedgerIn: aWeakArray) request: #enter: with: anInteger) value ]
]

{ #category : #fixtures }
Example61AnActorNobodyHolds class >> hireNightClerkWeakly: aWeakArray [
	"The same clerk, its reference kept in the global binding ExampleNightClerk."
	RuntimeDiagnostics withoutLevelZeroDo: [
		Smalltalk at: #ExampleNightClerk put: (self clerkWithLedgerIn: aWeakArray) ]
]

{ #category : #support }
Example61AnActorNobodyHolds >> waitUntil: aBlock looks: anInteger [
	"Look anInteger times and let others run between two looks. A worker's thread can be off its
	processor for longer than that takes, so afterwards sleep between two, for up to five seconds."
	| deadline |
	1 to: anInteger do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	deadline := SystemClock monotonicMillis + 5000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		aBlock value ifTrue: [ ^ self ].
		SystemClock sleepMillis: 1 ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
Example61AnActorNobodyHolds >> collectUntilCleared: aWeakArray [
	"Force collections until the ledger is gone. The first may come before the runtime is done with the
	clerk's last turn, which ends after its reply."
	self
		waitUntil: [
			RuntimeDiagnostics collectGarbage.
			(aWeakArray at: 1) isNil ]
		looks: 200
]

{ #category : #examples }
Example61AnActorNobodyHolds >> testAnActorNobodyHoldsIsCollectedWithItsState [
	<conforms: 'E-33.6-61'>
	| ledger |
	ledger := WeakArray new: 1.
	self assert: 12 equals: (Example61AnActorNobodyHolds enterOnce: 12 weakly: ledger).
	self collectUntilCleared: ledger
]

{ #category : #examples }
Example61AnActorNobodyHolds >> testAnActorInAGlobalBindingStaysUntilItIsTerminated [
	<conforms: 'E-33.6-61'>
	| ledger |
	ledger := WeakArray new: 1.
	Example61AnActorNobodyHolds hireNightClerkWeakly: ledger.
	[ self assert: 12 equals: ((Smalltalk at: #ExampleNightClerk) request: #enter: with: 12) value.
	  3 timesRepeat: [ Processor yield. RuntimeDiagnostics collectGarbage ].
	  "Nobody has used the clerk meanwhile. It is there, with its ledger."
	  self assert: (ledger at: 1) notNil.
	  self assert: 12 equals: ((ledger at: 1) at: 1).
	  self assert: 17 equals: ((Smalltalk at: #ExampleNightClerk) request: #enter: with: 5) value.
	  (Smalltalk at: #ExampleNightClerk) send: #goHome.
	  self waitUntil: [ (Smalltalk at: #ExampleNightClerk) isTerminated ] looks: 20000.
	  self collectUntilCleared: ledger ]
		ensure: [ Smalltalk removeKey: #ExampleNightClerk ]
]
