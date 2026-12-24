"What a program makes itself with the class of a protocol object is an ordinary object at every
boundary (§28.2, §8.11.1: raw instantiation and a reflective store manufacture no protocol handle;
ADR-011 C.5, D.2). A genuine protocol object crosses, and the boundary never looks behind it; the
runtime made it and protects it. An imitation is storage of the process that made it, whatever its
class, so it crosses no boundary, and with it no reference that was put into it. A read-only object
that the runtime made to report something, an outcome or a description, crosses where all that it
holds may. Before 0.10.0 the boundary asked for the class alone, and any such object carried a
reference to another process, into shared storage and to an actor."
Class {
	#name : #ImitatedProtocolObjectTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ImitatedProtocolObjectTest >> imitationsHolding: anObject [
	"Raw instances of the protocol classes, each with a reference to anObject."
	^ ({ Outcome. FailureDescription. CancellationDescription. TransferUnit. ValueDescriptor. CaptureManifest }
		collect: [ :each | each basicNew instVarAt: 1 put: anObject; yourself ]) ,
			({ Future. CancellationCapability. Process. TransferReceiver. SharedReference. SafeCallable.
				ActorReference. SharedRegion. CompiledMethod. CompiledBlock }
					collect: [ :each | (each basicNew: 4) basicAt: 1 put: anObject; yourself ])
]

{ #category : #tests }
ImitatedProtocolObjectTest >> testNoImitationIsShared [
	"Into shared storage, as the capture of an independent child and of a safe callable."
	| shared owned |
	shared := SharedStorage size: 1 initial: nil.
	owned := Array with: #owned.
	(self imitationsHolding: owned) do: [ :each |
		self should: [ shared at: 1 put: each ] raise: BoundaryViolation.
		self assert: (shared at: 1) isNil.
		self should: [ [ each ] future ] raise: BoundaryViolation.
		self should: [ [ each ] asSafeCallable ] raise: InvalidCapture ].
	self assert: #owned equals: (owned at: 1)
]

{ #category : #tests }
ImitatedProtocolObjectTest >> testNoImitationIsAResult [
	"Made in an independent child, as its result: every observer of the future could read it (§9.4)."
	1 to: (self imitationsHolding: nil) size do: [ :index |
		self
			should: [ [ (ImitatedProtocolObjectTest new imitationsHolding: (Array with: #owned)) at: index ] future value ]
			raise: BoundaryViolation ]
]

{ #category : #tests }
ImitatedProtocolObjectTest >> testNoImitationIsHiddenInAValue [
	"A value may hold identity references, and each is judged by its own rules (§1.6)."
	| shared |
	shared := SharedStorage size: 1 initial: nil.
	(self imitationsHolding: (Array with: #owned)) do: [ :each |
		self should: [ shared at: 1 put: #key -> each ] raise: BoundaryViolation.
		self assert: (shared at: 1) isNil ]
]

{ #category : #tests }
ImitatedProtocolObjectTest >> testAnImitatedEnvelopeMovesNothing [
	"What a transfer unit refers to outside itself is validated for the recipient (§4.17.2). A
	TransferResult made with basicNew outside the unit is refused there as any other object of the
	sender's is, whatever its class says."
	| control |
	control := Actor spawn: PrimitiveBarrierTestKeeper with: (ActorSpec named: 'imitatedEnvelopeKeeper').
	[ { Array new: 2. TransferResult basicNew instVarAt: 2 put: #root; yourself } do: [ :each | | unit |
		unit := TransferResult build: [ Array with: each ].
		self should: [ control reference send: #keep: with: unit ] raise: BoundaryViolation ] ]
			ensure: [ control close ]
]

{ #category : #tests }
ImitatedProtocolObjectTest >> testWhatTheRuntimeReportsCarriesNoOwnedObject [
	"The outcome of a scoped child whose result belongs to this process, and the description of a
	failure with a surviving reference (§19.4) to such an object: both are the runtime's and
	read-only, and what they hold may not cross. This process reads both."
	| owned outcome failure shared |
	owned := Array with: #owned.
	outcome := TaskScope run: [ :scope | (scope fork: [ Array with: #result ]) outcome ].
	self assert: #result equals: (outcome result at: 1).
	"A note that is no text makes the delivery descriptive; the reference stays."
	failure := [ Transaction atomic: [ (TransactionRegionZeroFailure new setNote: 3 reference: owned; yourself) signal ] ]
		on: TransactionFailure
		do: [ :e | e return: e description ].
	self assert: (failure fieldAt: #reference ifAbsent: [ nil ]) == owned.
	shared := SharedStorage size: 1 initial: nil.
	{ outcome. failure } do: [ :each |
		self should: [ shared at: 1 put: each ] raise: BoundaryViolation.
		self should: [ [ each ] future ] raise: BoundaryViolation ].
	self assert: (shared at: 1) isNil
]

{ #category : #tests }
ImitatedProtocolObjectTest >> testGenuineProtocolObjectsCross [
	"What the runtime made crosses as before, and is the same object for the receiver: an outcome
	too whose result is a value, an object of a shared region or shared storage."
	| shared failure |
	shared := SharedStorage size: 1 initial: nil.
	failure := [ Error signal: 'refused' ] future awaitOutcome.
	self assert: failure isFailed.
	TaskScope run: [ :scope |
		| region |
		region := SharedRegion create.
		{ [ 3 -> 'three' ]. [ region allocateDuring: [ Array with: 7 ] ]. [ SharedStorage size: 1 initial: 7 ] } do: [ :result |
			| outcome |
			outcome := (scope fork: result) outcome.
			shared at: 1 put: outcome.
			self assert: [ (shared at: 1) result ] future value == outcome result ] ].
	{ [ 1 ] future. [ 1 ] future awaitOutcome. failure. failure failureDescription. SharedStorage size: 1 initial: 0.
	[ 1 ] asSafeCallable. TransferReceiver new. SharedRegion create. Fraction valueDescriptor. Object >> #yourself.
	Object. Object class }
		do: [ :each |
			shared at: 1 put: each.
			self assert: (shared at: 1) == each.
			self assert: [ each ] future value == each ]
]
