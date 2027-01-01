"Fixture of the tests of a unit's members (§4.17.4): an actor that receives a unit in a message and is then its
owner. It can spoil the member that the first slot of the root holds, which puts a reference to the actor's own
storage into that member and takes the member out of the root; keep a reference to that member; and try to pass
the unit on to another actor. An attempt answers #accepted or the name of the exception that refused it."
Class {
	#name : #ConformanceUnitKeeper,
	#superclass : #IdentityObject,
	#instVars : [ 'root', 'unit', 'member', 'witness' ],
	#category : 'Conformance-Transfer'
}

{ #category : #receiving }
ConformanceUnitKeeper >> receive: anEnvelope [
	root := anEnvelope root.
	unit := anEnvelope unit
]

{ #category : #receiving }
ConformanceUnitKeeper >> receive: anEnvelope besides: anObject [
	"Receive the unit, keep the member that its root holds, and hold anObject of a shared region besides."
	self receive: anEnvelope.
	member := root at: 1.
	witness := anObject
]

{ #category : #receiving }
ConformanceUnitKeeper >> hold: anObject [
	"Hold anObject in place of the member."
	member := anObject
]

{ #category : #producing }
ConformanceUnitKeeper >> blockAskingForItsReceiver [
	"A block that doesn't use me, and that answers the name of the class of what its context has for its receiver."
	^ [ thisContext receiver class name asSymbol ]
]

{ #category : #producing }
ConformanceUnitKeeper >> askElsewhereForTheSizeOf: anObject [
	"No superclass of mine understands the message, and I do: sent again, it finds my method."
	^ super sizeOfWhatIsGiven: anObject
]

{ #category : #producing }
ConformanceUnitKeeper >> sizeOfWhatIsGiven: anObject [
	^ anObject size
]

{ #category : #changing }
ConformanceUnitKeeper >> spoil [
	self spoilAt: 1
]

{ #category : #changing }
ConformanceUnitKeeper >> spoilAt: anInteger [
	"The member refers to storage of mine outside the unit, and the root no longer refers to the member."
	(root at: anInteger) at: 1 put: OrderedCollection new.
	root at: anInteger put: nil
]

{ #category : #passing }
ConformanceUnitKeeper >> passOnTo: anActorReference [
	"Try to pass the unit on."
	^ [ anActorReference send: #receive: with: (TransferResult root: root unit: unit).
		#accepted ]
			on: Error
			do: [ :e | e return: e class name asSymbol ]
]

{ #category : #passing }
ConformanceUnitKeeper >> refusalOfPassingOnTo: anActorReference [
	"The text of the exception that refuses it."
	^ [ anActorReference send: #receive: with: (TransferResult root: root unit: unit).
		'accepted' ]
			on: BoundaryViolation
			do: [ :e | e return: e messageText ]
]

{ #category : #passing }
ConformanceUnitKeeper >> spoil: anEnvelope thenPassOnTo: anActorReference [
	"Receive the unit, spoil its member and try to pass the unit on, in one turn."
	self receive: anEnvelope.
	self spoil.
	^ self passOnTo: anActorReference
]

{ #category : #passing }
ConformanceUnitKeeper >> after: aSymbol passOnTo: anActorReference thenReach: anotherSymbol [
	"Try to pass the unit on between the two checkpoints."
	| outcome |
	Checkpoint await: aSymbol.
	outcome := self passOnTo: anActorReference.
	Checkpoint reach: anotherSymbol.
	^ outcome
]

{ #category : #changing }
ConformanceUnitKeeper >> changeByThePlanOf: seed [
	"The root is the Array of all nodes. I give some of them a reference to storage of mine, hold others, and take some out
	of the root. See ConformanceUnitHeldOutsideTest class >> planFrom:."
	| plan nodes |
	plan := ConformanceUnitHeldOutsideTest planFrom: (Random seed: seed).
	nodes := root.
	(plan at: #spoiled) do: [ :i | (nodes at: i) at: 4 put: OrderedCollection new ].
	member := (plan at: #heldByTheKeeper) collect: [ :i | nodes at: i ].
	(1 to: nodes size) do: [ :i | ((plan at: #inTheRoot) includes: i) ifFalse: [ nodes at: i put: nil ] ]
]

{ #category : #producing }
ConformanceUnitKeeper >> resultKeepingItsMember: aBoolean [
	"The result of a request by transfer: a unit with a member that refers to storage of mine outside it and that the
	root doesn't reach. I keep a reference to the member if aBoolean says so."
	| region stray |
	region := OwnedRegion create.
	stray := ConformanceTransferUnitCase strayIn: region.
	member := aBoolean ifTrue: [ stray ] ifFalse: [ nil ].
	^ TransferResult
		root: (region allocateDuring: [ Array with: #produced ])
		unit: (TransferUnit define: region)
]

{ #category : #reading }
ConformanceUnitKeeper >> referentChangedTo: anObject [
	"What the weak array that the root holds answers: #cleared; or its referent, an object of my unit, which I change
	to hold anObject and read again."
	| referent |
	referent := (root at: 1) at: 1.
	referent isNil ifTrue: [ ^ #cleared ].
	referent at: 1 put: anObject.
	^ referent at: 1
]

{ #category : #reading }
ConformanceUnitKeeper >> statesOfWeakReferences [
	"See ConformanceUnitHoldersTest class >> statesFrom:."
	^ ConformanceUnitHoldersTest statesFrom: { root }
]

{ #category : #reading }
ConformanceUnitKeeper >> referencesBack [
	"See ConformanceUnitHoldersTest class >> linkedWithReferencesBack:."
	^ ConformanceUnitHoldersTest referencesBackOf: root
]

{ #category : #receiving }
ConformanceUnitKeeper >> letGo [
	root := unit := member := witness := nil
]

{ #category : #receiving }
ConformanceUnitKeeper >> waitFor: aSymbol [
	"What is sent to me meanwhile waits."
	Checkpoint await: aSymbol
]

{ #category : #changing }
ConformanceUnitKeeper >> designate: anEnvelope thenSendItTo: anActorReference [
	"The weak array that my root holds designates the root of another unit, which I pass on."
	(root at: 1) at: 1 put: anEnvelope root.
	anActorReference send: #receive: with: (TransferResult root: anEnvelope root unit: anEnvelope unit)
]

{ #category : #producing }
ConformanceUnitKeeper >> designateAndAnswer: anEnvelope [
	"The same with the unit as my answer, which waits until somebody claims it."
	(root at: 1) at: 1 put: anEnvelope root.
	^ TransferResult root: anEnvelope root unit: anEnvelope unit
]

{ #category : #producing }
ConformanceUnitKeeper >> sendWithMyselfAsKeyTo: anActorReference [
	"The name of the exception that refuses a unit with an ephemeron for my own reference, which I can ask for as long as
	the turn goes on."
	| region |
	region := OwnedRegion create.
	^ [ anActorReference send: #receive: with: (TransferResult
			root: (ConformanceUnitHoldersTest rootIn: region withEphemeronKey: Actor current)
			unit: (TransferUnit define: region)).
		#accepted ]
			on: BoundaryViolation
			do: [ :e | e return: #BoundaryViolation ]
]

{ #category : #producing }
ConformanceUnitKeeper >> resultThatIKeep [
	"The result of a request by transfer. I keep a reference to its root."
	| region |
	region := OwnedRegion create.
	member := region allocateDuring: [ Array with: #produced ].
	^ TransferResult root: member unit: (TransferUnit define: region)
]

{ #category : #changing }
ConformanceUnitKeeper >> spoilTheEphemeron [
	"Its value is storage of mine from now on."
	(root at: 2) value: OrderedCollection new
]
