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
ConformanceUnitKeeper >> claimAResult [
	"A turn claims a result, and its receiver stays with me. Answers what the root holds."
	member := TransferReceiver new.
	[ TransferResult build: [ Array with: #root with: 1 ] ] futureTransferTo: member.
	root := member claim.
	^ root asLiteralArray
]

{ #category : #changing }
ConformanceUnitKeeper >> dissolveWhatTheReceiverHas [
	"Another turn than the one that claimed it."
	| region kind |
	region := member region.
	kind := region unit class name asSymbol.
	region unit unseal.
	^ { kind. region unit. (region allocateDuring: [ Array new: 2 ]) size } asLiteralArray
]

{ #category : #changing }
ConformanceUnitKeeper >> regionAfterHandingItOn: anActor [
	"What the receiver answers once I have handed the claimed unit on."
	anActor send: #receive: with: (TransferArgument root: root unit: (TransferUnit define: member region)).
	^ [ member region. #none ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #changing }
ConformanceUnitKeeper >> namesOfTheRegionsOfMyRoot [
	"What regionAt: signals for the first two positions of the collection that is my root."
	^ (#(1 2) collect: [ :i | [ root regionAt: i. #none ] on: Error do: [ :e | e return: e class name asSymbol ] ]) asLiteralArray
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
	^ [ anActorReference send: #receive: with: (TransferArgument root: root unit: unit).
		#accepted ]
			on: Error
			do: [ :e | e return: e class name asSymbol ]
]

{ #category : #passing }
ConformanceUnitKeeper >> refusalOfPassingOnTo: anActorReference [
	"The text of the exception that refuses it."
	^ [ anActorReference send: #receive: with: (TransferArgument root: root unit: unit).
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

{ #category : #receiving }
ConformanceUnitKeeper >> waitFor: aSymbol thenReach: anotherSymbol [
	"As waitFor:, and then tell a test that has no reference to me that I have gone on."
	Checkpoint await: aSymbol.
	Checkpoint reach: anotherSymbol
]

{ #category : #changing }
ConformanceUnitKeeper >> designate: anEnvelope thenSendItTo: anActorReference [
	"The weak array that my root holds designates the root of another unit, which I pass on."
	(root at: 1) at: 1 put: anEnvelope root.
	anActorReference send: #receive: with: (TransferArgument root: anEnvelope root unit: anEnvelope unit)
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
	^ [ anActorReference send: #receive: with: (TransferArgument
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

{ #category : #answering }
ConformanceUnitKeeper class >> waysToAMember [
	"Each way that leads to an object and holds it not: what somebody keeps of the object, and how they take it, or
	something that leads to it, out of there again."
	^ {
		#object -> { [ :it | WeakArray with: (Array with: it) ]. [ :kept | kept at: 1 ] }.
		#block -> { [ :it | WeakArray with: [ it ] ]. [ :kept | kept at: 1 ] }.
		#weakArray -> { [ :it | WeakArray with: (WeakArray with: it) ]. [ :kept | (kept at: 1) ifNotNil: [ :inner | inner at: 1 ] ] }.
		#key -> { [ :it | Ephemeron key: (Array with: it) value: 5 ]. [ :kept | kept key ] }.
		#value -> { [ :it | Ephemeron key: (Array with: 1) value: it ]. [ :kept | kept value ] }.
		#anotherRegion -> {
			[ :it | WeakArray with: (OwnedRegion create allocateDuring: [ Array with: it ]) ].
			[ :kept | kept at: 1 ] }.
		#range -> {
			[ :it | | region |
				region := OwnedRegion create.
				region control registerRangeOf: (region allocateDuring: [ Array with: it ]) from: 1 length: 1 ].
			[ :kept | kept target ] } }
]

{ #category : #answering }
ConformanceUnitKeeper class >> wayToAMember: aSymbol [
	^ (self waysToAMember detect: [ :way | way key == aSymbol ]) value
]

{ #category : #answering }
ConformanceUnitKeeper >> resultWhoseMemberIReachBy: aSymbol [
	"A unit whose root holds a member. I keep what leads to the member in that way, and nothing that holds it."
	| region held |
	region := OwnedRegion create.
	held := region allocateDuring: [ Array new: 1 ].
	witness := ((self class wayToAMember: aSymbol) at: 1) value: held.
	^ TransferResult
		root: (region allocateDuring: [ Array with: held ])
		unit: (TransferUnit define: region)
]

{ #category : #changing }
ConformanceUnitKeeper >> holdWhatIReachBy: aSymbol [
	"Answer whether it is still there."
	member := ((self class wayToAMember: aSymbol) at: 2) value: witness.
	^ member notNil
]

{ #category : #answering }
ConformanceUnitKeeper >> attemptsOnTheMember [
	"I hold an Array that holds the member of a unit which is no longer mine. What comes out of each attempt to get
	something out of the member, or to change it: the name of the exception, or #succeeded."
	| it |
	it := member at: 1.
	^ ({
		[ it at: 1 ]. [ it first ]. [ it at: 1 put: 5 ]. [ it do: [ :each | each ] ]. [ it collect: [ :each | each ] ].
		[ it copy ]. [ it deepCopy ]. [ it asReadOnlyCopy ]. [ it asOrderedCollection ]. [ it , #(1) ].
		[ it printString ]. [ member printString ]. [ it hash ]. [ it = (Array with: #secret) ].
		[ (Array with: #secret) = it ]. [ (Array new: 1) replaceFrom: 1 to: 1 with: it startingAt: 1 ].
		[ Set with: it ]. [ ((WeakArray with: it) at: 1) at: 1 ]. [ (Ephemeron key: it value: 1) key at: 1 ].
		[ [ it at: 1 ] future value ]. [ Transaction atomic: [ it at: 1 ] ].
		[ (SharedStorage size: 1 initial: nil) at: 1 put: it ] } collect: [ :attempt |
			[ attempt value. #succeeded ] on: Error do: [ :e | e return: e class name asSymbol ] ]) asReadOnlyCopy
]

{ #category : #sending }
ConformanceUnitKeeper >> sendUntilEverybodyIsAskedTo: anActorReference [
	"I have received a large region. I send units of my own, each with a stray, for which I go through that region, until it
	pays to ask everybody once. Answer whether that came."
	| before |
	before := RuntimeDiagnostics transferStops at: 1.
	^ (1 to: 200) anySatisfy: [ :i |
		self sendAUnitWithAStrayTo: anActorReference.
		(RuntimeDiagnostics transferStops at: 1) > before ]
]

{ #category : #sending }
ConformanceUnitKeeper >> after: aSymbol sendUntilEverybodyIsAskedTo: anActorReference thenReach: anotherSymbol [
	| asked |
	Checkpoint await: aSymbol.
	asked := self sendUntilEverybodyIsAskedTo: anActorReference.
	Checkpoint reach: anotherSymbol.
	^ asked
]

{ #category : #sending }
ConformanceUnitKeeper >> sendAUnitWithAStrayTo: anActorReference [
	| region own |
	region := OwnedRegion create.
	own := OrderedCollection new.
	region allocateDuring: [ Array with: own ].
	(anActorReference request: #hold: with: (TransferArgument
		root: (region allocateDuring: [ Array with: #root ])
		unit: (TransferUnit define: region))) value
]

{ #category : #sending }
ConformanceUnitKeeper >> sendAUnitWhoseStrayMyMemberHasTo: anActorReference [
	"The first member of the region that I have received has the only reference to the stray, and I let go of that member."
	| region |
	region := OwnedRegion create.
	self class referTheFirstOf: root toAStrayIn: region.
	^ [ anActorReference send: #hold: with: (TransferArgument
			root: (region allocateDuring: [ Array with: #root ])
			unit: (TransferUnit define: region)).
		#accepted ]
			on: Error
			do: [ :e | e return: e class name asSymbol ]
]

{ #category : #sending }
ConformanceUnitKeeper class >> referTheFirstOf: anArray toAStrayIn: aRegion [
	| own |
	own := OrderedCollection new.
	(anArray at: 1) at: 1 put: (aRegion allocateDuring: [ Array with: own ]).
	anArray at: 1 put: nil
]

{ #category : #answering }
ConformanceUnitKeeper >> giveBack [
	"The unit that I have received."
	^ TransferResult root: root unit: unit
]

{ #category : #sending }
ConformanceUnitKeeper >> send: aCount unitsFilledByChildrenTo: anActorReference [
	aCount timesRepeat: [
		| region filled |
		region := OwnedRegion create.
		filled := region allocateDuring: [ #(1 2 3) parallelCollect: [ :i | Array with: i ] ].
		(anActorReference request: #hold: with: (TransferArgument root: filled unit: (TransferUnit define: region))) value ]
]

{ #category : #changing }
ConformanceUnitKeeper >> write: anObject into: aMember [
	"aMember has come in a message of its own. Answers what it is now, and whether the first slot of my root holds it."
	aMember at: 1 put: anObject.
	^ { aMember at: 1. aMember == (root at: 1) } asLiteralArray
]

{ #category : #changing }
ConformanceUnitKeeper >> writeInto: anArray [
	"The same for a member that lies in a read-only Array."
	^ self write: #inAnArray into: (anArray at: 1)
]

{ #category : #changing }
ConformanceUnitKeeper >> followTheSecondSlot [
	"What my root leads to in its second slot, and from there on, once I have written there."
	| found |
	found := root at: 2.
	found at: 2 put: #mine.
	^ { found at: 2. (found at: 1) at: 1 } asLiteralArray
]

{ #category : #passing }
ConformanceUnitKeeper >> sendMyselfWhatIsMine [
	"My state, a member of the unit that I have received, and from a child of my turn what I lend it. Answers what refuses each."
	| mine received myself region lent |
	mine := OrderedCollection with: 1.
	received := root at: 1.
	myself := Actor current.
	region := OwnedRegion create.
	lent := region allocateDuring: [ Array new: 1 ].
	^ { self class nameOf: [ myself send: #hold: with: mine ].
		self class nameOf: [ myself send: #hold: with: received ].
		self class
			nameFromAChildSending: lent
			to: myself
			under: (BorrowRequest readOnly: (region registerRangeOf: lent from: 1 length: 1)) } asLiteralArray
]

{ #category : #passing }
ConformanceUnitKeeper >> waitUntil: aCell thenSpoilAndPassOnTo: anActorReference [
	"What is sent to me while I wait stays in my mailbox."
	[ (aCell at: 1) = 1 ] whileFalse: [ Processor yield ].
	self spoil.
	^ self passOnTo: anActorReference
]

{ #category : #passing }
ConformanceUnitKeeper >> waitUntil: aCell send: anInteger to: aSink thenSpoilAndPassOnTo: anActorReference [
	"The same with so many units of my own to aSink in between."
	[ (aCell at: 1) = 1 ] whileFalse: [ Processor yield ].
	ConformanceKeptReferenceTest sendUnitsTo: aSink times: anInteger.
	self spoil.
	^ self passOnTo: anActorReference
]

{ #category : #producing }
ConformanceUnitKeeper >> linkFromTheFirstUnit [
	"member is the root of a unit that I received first, and my root is that of the second. The first refers to the member of the
	second then, whose root doesn't any more; and the second is my answer."
	| answer |
	member at: 1 put: (root at: 1).
	root at: 1 put: nil.
	member := nil.
	answer := TransferResult root: root unit: unit.
	root := unit := nil.
	^ answer
]

{ #category : #changing }
ConformanceUnitKeeper >> keepMyRoot [
	member := root
]

{ #category : #support }
ConformanceUnitKeeper class >> nameOf: aBlock [
	^ [ aBlock value. #accepted ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #support }
ConformanceUnitKeeper class >> nameFromAChildSending: anObject to: anActorReference under: aBorrowRequest [
	"What refuses the message if a structured child sends it, which may read anObject by aBorrowRequest."
	^ (TaskScope run: [ :scope |
		(scope
			fork: [ self nameOf: [ anActorReference send: #hold: with: anObject ] ]
			under: aBorrowRequest) value ])
]
