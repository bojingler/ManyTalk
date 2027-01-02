"Actor spawn:, the short form of Actor createWith:arguments: (spec §15.12). The specification doesn't name it, so what it does is what the long form
does, without the handle for the initialization and without arguments:

- what it takes, and that the receiver is made in the actor's first turn;
- what it refuses, with which error, before there is an actor; in a transaction always with TransactionEffectError;
- that every failed start is reported and ends the actor, a result that is no receiver too (§15.12.3, §15.4);
- that the control stays with its creator (§8.11.2)."
Class {
	#name : #ConformanceActorSpawnTest,
	#superclass : #TestCase,
	#category : 'Conformance-Actors'
}

{ #category : #support }
ConformanceActorSpawnTest >> refusalOf: aBlock [
	"The name of the exception that aBlock signals with its text, or what aBlock answers."
	^ aBlock on: Error do: [ :e | e return: e class name asSymbol -> e messageText ]
]

{ #category : #support }
ConformanceActorSpawnTest >> asAnEvaluation: aBlock [
	"aBlock as an evaluation in a workspace runs it, whose actors carry its writer (ChangeJournalCarrier)."
	^ ChangeJournal origin: 'w1' writer: 'evaluation in workspace w1' throughTools: false during: aBlock
]

{ #category : #support }
ConformanceActorSpawnTest >> waitUntil: aBlock [
	| deadline |
	deadline := SystemClock monotonicMillis + 30000.
	[ aBlock value ] whileFalse: [
		SystemClock monotonicMillis > deadline ifTrue: [ self fail: 'the awaited condition never held' ].
		Processor yield ]
]

{ #category : #support }
ConformanceActorSpawnTest >> unit [
	"A new region's root and its unit."
	| region |
	region := OwnedRegion create.
	^ { region allocateDuring: [ Array with: 7 ]. TransferUnit define: region }
]

{ #category : #tests }
ConformanceActorSpawnTest >> testAClassAndASafeCallable [
	"Each makes the receiver in the actor's own first turn. So the receiver is the actor's, and its turns can write into it."
	{ ConformanceSpawnedActor. [ ConformanceSpawnedActor made ] asSafeCallable } do: [ :initializer |
		{ [ Actor spawn: initializer ]. [ Actor spawn: initializer with: nil ]. [ Actor spawn: initializer with: (ActorSpec named: 'spawned') ] } do: [ :spawn |
			| control reference |
			control := spawn value.
			self assert: control class == ActorControl.
			reference := control reference.
			self assert: (reference request: #maker) value == reference.
			self assert: #(1 2) asArray equals: { (reference request: #increment) value. (reference request: #increment) value }.
			control close.
			self waitUntil: [ reference state == #terminated ] ] ].
	self assert: 'spawned' equals: (Actor spawn: [ 3 ] asSafeCallable with: (ActorSpec named: 'spawned')) reference name.
	self asAnEvaluation: [
		self assert: '3' equals: ((Actor spawn: [ 3 ] asSafeCallable) reference request: #printString) value ]
]

{ #category : #tests }
ConformanceActorSpawnTest >> testAClassThatSetsUpItsActor [
	"ConformanceSpawnedActor defines newActorBehaviour:, which gives the receiver its two variables, one of them the actor in whose turn it ran. The
	short form and the long one that the comment of spawn: names give the same actor; the long one with new gives one that isn't set up."
	| short long bare |
	short := (Actor spawn: ConformanceSpawnedActor) reference.
	long := (Actor createWith: [ ConformanceSpawnedActor newActorBehaviour: nil ] asSafeCallable arguments: {}) control reference.
	{ short. long } do: [ :reference |
		self assert: (reference request: #maker) value == reference.
		self assert: 1 equals: (reference request: #increment) value ].
	bare := (Actor createWith: [ ConformanceSpawnedActor new ] asSafeCallable arguments: {}) control reference.
	self assert: (bare request: #maker) value isNil
]

{ #category : #tests }
ConformanceActorSpawnTest >> testWhatItRefuses [
	"Before there is an actor, and alike for an evaluation of the browser's. The text says what to take instead. In a transaction nothing of
	it matters, and nor does what an object says of itself."
	| one other |
	one := self unit.
	other := self unit.
	{ { [ ConformanceSpawnedActor made ]. #BoundaryViolation. 'asSafeCallable' }.
		{ [ :argument | argument ]. #BoundaryViolation. 'asSafeCallable' }.
		{ TransferResult root: (one at: 1) unit: (one at: 2). #BoundaryViolation. 'Actor createFrom: (TransferArgument root:' }.
		{ TransferArgument root: (other at: 1) unit: (other at: 2). #InvalidArgument. 'Actor createFrom:' }.
		{ [ :argument | argument ] asSafeCallable. #InvalidArgument. 'Actor createWith:' }.
		{ 3. #InvalidArgument. 'a class or a safe callable' }.
		{ nil. #InvalidArgument. 'a class or a safe callable' }.
		{ #ConformanceSpawnedActor. #InvalidArgument. 'a class or a safe callable' }.
		{ OrderedCollection new. #InvalidArgument. 'a class or a safe callable' }.
		{ OrderedCollection class. #InvalidArgument. 'a class or a safe callable' }.
		{ ConformanceNoInitializer new. #InvalidArgument. 'a class or a safe callable' } } do: [ :each |
			| name |
			name := 'refused' , (Array new: 1) identityHash printString.
			{ [ Actor spawn: (each at: 1) ].
				[ Actor spawn: (each at: 1) with: (ActorSpec named: name) ].
				[ self asAnEvaluation: [ Actor spawn: (each at: 1) with: (ActorSpec named: name) ] ] } do: [ :spawn |
				| refusal inside |
				refusal := self refusalOf: spawn.
				self assert: (each at: 2) equals: refusal key.
				self assert: (each at: 3) -> true equals: (each at: 3) -> (refusal value includesSubstring: (each at: 3)).
				inside := self refusalOf: [ Transaction atomic: spawn ].
				self assert: #TransactionEffectError equals: inside key ].
			self deny: (RuntimeDiagnostics actors anySatisfy: [ :row | (row at: 1) = name ]) ].
	self assert: #(7 7) asArray equals: { (one at: 1) at: 1. (other at: 1) at: 1 }.
	"Each unit can go still."
	(Actor createFrom: (TransferArgument root: (one at: 1) unit: (one at: 2))) control close
]

{ #category : #tests }
ConformanceActorSpawnTest >> testASpecWithArguments [
	"They are for a class: a safe callable without arguments has no use for them."
	| spec |
	spec := ActorSpec build: [ :it | it arguments: #value ].
	self assert: #InvalidArgument equals: (self refusalOf: [ Actor spawn: [ 3 ] asSafeCallable with: spec ]) key.
	self assert: '3' equals: ((Actor spawn: ConformanceSpawnedActor with: spec) reference request: #printString) value
]

{ #category : #tests }
ConformanceActorSpawnTest >> testEveryFailedStartIsReported [
	"An exception, and a result that is no receiver: an ordinary block, a context, an exception. The actor ends, and who sends to it learns that.
	What the Transcript shows where no reporter is named is in the binary's tests (run.rs)."
	| tests log reporter starts |
	tests := ActorTest new.
	log := tests newLog.
	reporter := tests recorderOn: log named: 'reporter'.
	starts := (#(#block #context #exception #error) collect: [ :kind |
		[ Actor spawn: ConformanceSpawnedActor with: (ActorSpec build: [ :spec | spec arguments: kind; reporter: reporter ]) ] ]) ,
			({ [ [ 3 ] ] asSafeCallable. [ ZeroDivide new ] asSafeCallable. [ Error signal: 'no receiver' ] asSafeCallable } collect: [ :initializer |
				[ Actor spawn: initializer with: (ActorSpec reporter: reporter) ] ]).
	starts do: [ :start |
		| reference |
		reference := start value reference.
		self waitUntil: [ reference state == #terminated ].
		self assert: #ActorUnavailable equals: (self refusalOf: [ reference send: #increment ]) key ].
	(reporter request: #yourself) value.
	"Each once, and under the name that the long form has for it."
	self
		assert: ((1 to: starts size * 2) asArray collect: [ :i | i odd ifTrue: [ #failed ] ifFalse: [ #initialization ] ])
		equals: (tests entriesOf: log) asArray
]

{ #category : #tests }
ConformanceActorSpawnTest >> testTheControlStaysWithItsCreator [
	"§8.11.2: another activity gets the reference. The control crosses to none."
	| control reference |
	control := Actor spawn: ConformanceSpawnedActor.
	reference := control reference.
	self assert: 1 equals: [ (reference request: #increment) value ] future value.
	self assert: #BoundaryViolation equals: (self refusalOf: [ [ control reference ] future value ]) key.
	self assert: #BoundaryViolation equals: (self refusalOf: [ Task execute: [ control close ] ]) key.
	self assert: #BoundaryViolation equals: (self refusalOf: [ reference send: #take: with: control ]) key.
	self assert: 2 equals: (reference request: #increment) value.
	control close
]
