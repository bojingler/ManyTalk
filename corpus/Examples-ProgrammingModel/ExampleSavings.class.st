"Fixture of the corpus idiom ExampleWorkOverAReceiver (slice A13): an identity object holding a
balance and an interest rate in percent, both integers. Its methods show the ways to run work
over a receiver in another process — none of them capturing self in an independent block:
interestInBackgroundFor: binds the values first, interestsFor:under: lends the receiver to
structured work under a plan, and interestFor:into:, run as an actor's turn, captures the actor's
reference (Actor current) rather than the actor-owned behaviour."
Class {
	#name : #ExampleSavings,
	#superclass : #IdentityObject,
	#instVars : [ 'balance', 'rate' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleSavings class >> balance: anInteger rate: aPercent [
	^ self new setBalance: anInteger rate: aPercent
]

{ #category : #'instance creation' }
ExampleSavings class >> newActorBehaviour: anArray [
	"The behaviour of an actor spawned with the arguments #(balance rate)."
	^ self balance: (anArray at: 1) rate: (anArray at: 2)
]

{ #category : #initialization }
ExampleSavings >> setBalance: anInteger rate: aPercent [
	balance := anInteger.
	rate := aPercent
]

{ #category : #accessing }
ExampleSavings >> balance [
	^ balance
]

{ #category : #accessing }
ExampleSavings >> rate [
	^ rate
]

{ #category : #computing }
ExampleSavings >> interestFor: years [
	"Simple interest over years whole years."
	^ balance * rate * years // 100
]

{ #category : #idioms }
ExampleSavings >> interestInBackgroundFor: years [
	"Bind the values first: the future captures two integers and an argument, never self, so it
	crosses whatever owns the receiver. Writing [ self interestFor: years ] future instead is
	warned about at compile time and fails with BoundaryViolation at run time."
	| amount percent |
	amount := balance.
	percent := rate.
	^ [ amount * percent * years // 100 ] future
]

{ #category : #idioms }
ExampleSavings >> interestsFor: someYears under: aPlan [
	"Lend the receiver to structured work: the callbacks capture self, which crosses only because
	aPlan borrows a footprint covering the receiver (§6.8.7) — a read-only borrow of the region it
	was allocated in, say. Without a plan the compiler warns and the operation fails."
	^ someYears parallelCollect: [ :years | self interestFor: years ] under: aPlan
]

{ #category : #idioms }
ExampleSavings >> interestFor: years into: aSharedStorage [
	"Run as a turn of an actor whose behaviour is the receiver: the future captures the actor's
	reference, Actor current, and asks the actor — never self, which the actor owns — and puts
	the answer into the shared cell; the turn answers at once."
	| me |
	me := Actor current.
	[ aSharedStorage at: 1 put: (me request: #interestFor: with: years) value ] future.
	^ #started
]
