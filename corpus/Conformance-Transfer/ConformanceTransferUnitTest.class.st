"A transfer is judged by every member of its unit, whatever holds the member, and by nothing that is no member
(spec §4.17.4, §4.12.4). In most tests a unit has a stray (ConformanceTransferUnitCase). The owner that goes on after the
transfer, and can hold the stray, is this test's process or an actor (ConformanceUnitKeeper).

- F-34.3-267: a block, a context and an exception that a settled child left in the unit.
- F-34.3-270, F-34.3-271, F-34.3-272: a stray that nothing holds, and one that a variable holds, with collections
  at each point.
- What a process that has ended could have left behind (F-34.3-270).
- F-34.3-273, F-34.3-274, F-34.3-275, F-34.3-278: a variable that is still read, a dead one, and one that has been
  rebound.
- F-34.3-284: what execution ahead of an answer has read.
- F-34.3-285 to F-34.3-288, F-34.3-290, F-34.3-291: weak references.

ConformanceUnitHoldersTest has the other places in which an owner can hold a member. A stray that somebody outside the
owner holds is not decided yet (F-34.3-279 to F-34.3-281, F-34.3-330, F-34.3-862)."
Class {
	#name : #ConformanceTransferUnitTest,
	#superclass : #ConformanceTransferUnitCase,
	#category : 'Conformance-Transfer'
}

{ #category : #support }
ConformanceTransferUnitTest class >> rootWithAWeakStrayIn: aRegion [
	"An Array of aRegion with a weak array of aRegion, whose referent is a stray that nothing else holds."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| stray |
		stray := self strayIn: aRegion.
		aRegion allocateDuring: [ Array with: (WeakArray with: stray) ] ]
]

{ #category : #support }
ConformanceTransferUnitTest class >> leftInTheUnit: aSymbol [
	"What a settled child left in the selected region: an Array with a block, a context or an exception of its own."
	^ TaskScope run: [ :scope |
		| child |
		child := scope fork: [
			| own |
			own := aSymbol.
			aSymbol == #block ifTrue: [ Array with: [ own ] ] ifFalse: [
				aSymbol == #context ifTrue: [ Array with: thisContext ] ifFalse: [
					Array with: ZeroDivide new ] ] ].
		scope join.
		child value ]
]

{ #category : #'tests - members that cannot move' }
ConformanceTransferUnitTest >> testWhatAChildLeftBelongsToItWhoeverHoldsIt [
	<conforms: 'F-34.3-267'>
	"The input: the sender's variable alone holds what the child left, and the unit can go once it no longer does."
	#(#block #context #exception) do: [ :kind |
		self times do: [ :time |
			| region root var left |
			region := OwnedRegion create.
			root := self rootIn: region.
			left := region allocateDuring: [ self class leftInTheUnit: kind ].
			self assert: kind -> #BoundaryViolation equals: kind -> (self send: root of: region collecting: time).
			self assert: 1 equals: left size.
			left := nil.
			self assert: kind -> #accepted equals: kind -> (self send: root of: region collecting: time) ] ]
]

{ #category : #'tests - members that cannot move' }
ConformanceTransferUnitTest >> testAResultWithWhatAChildLeft [
	<conforms: 'F-34.3-267'>
	"The result: the producer has ended, so the root alone can hold what the child left."
	#(#block #context #exception) do: [ :kind |
		{ false. true } do: [ :collects |
			| refused accepted |
			refused := TransferReceiver new.
			[ TransferResult build: [ ConformanceTransferUnitTest leftInTheUnit: kind ] ] futureTransferTo: refused.
			self should: [ refused claim ] raise: BoundaryViolation.
			accepted := TransferReceiver new.
			[ TransferResult build: [
				ConformanceTransferUnitTest leftInTheUnit: kind.
				collects ifTrue: [ RuntimeDiagnostics collectGarbage ].
				Array with: kind ] ] futureTransferTo: accepted.
			self assert: kind equals: (accepted claim at: 1) ] ]
]

{ #category : #'tests - a stray' }
ConformanceTransferUnitTest >> testAStrayThatNothingHoldsIsNoMember [
	<conforms: 'F-34.3-270'>
	<conforms: 'F-34.3-272'>
	"In a message, as the result of a process, and as the result of a request."
	self times do: [ :time |
		| region root |
		region := OwnedRegion create.
		root := self rootIn: region.
		self class leaveAStrayIn: region.
		self assert: #accepted equals: (self send: root of: region collecting: time).
		self should: [ root at: 1 ] raise: OwnershipError ].
	{ false. true } do: [ :collects |
		| result |
		result := TransferReceiver new.
		[ | region root |
		region := OwnedRegion create.
		root := region allocateDuring: [ Array with: #produced ].
		ConformanceTransferUnitTest leaveAStrayIn: region.
		collects ifTrue: [ RuntimeDiagnostics collectGarbage ].
		TransferResult root: root unit: (TransferUnit define: region) ] futureTransferTo: result.
		self assert: #produced equals: (result claim at: 1) ].
	self assert: #produced equals: (self claimedFromATurnThatKeeps: false)
]

{ #category : #support }
ConformanceTransferUnitTest >> claimedFromATurnThatKeeps: aBoolean [
	"What the root of a turn's result holds, or the name of the exception with which the claim ends."
	| receiver |
	receiver := TransferReceiver new.
	self actor request: #resultKeepingItsMember: withArguments: (Array with: aBoolean) transferTo: receiver.
	^ [ receiver claim at: 1 ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #'tests - a stray' }
ConformanceTransferUnitTest >> testAStrayThatItsOwnerHoldsIsAMember [
	<conforms: 'F-34.3-271'>
	<conforms: 'F-34.3-272'>
	"In a message a variable of the sender holds it, and for the result of a request the receiver of the actor."
	self times do: [ :time |
		| region root stray |
		region := OwnedRegion create.
		root := self rootIn: region.
		stray := self class strayIn: region.
		self assert: #BoundaryViolation equals: (self send: root of: region collecting: time).
		self assert: (stray at: 1) isEmpty ].
	self assert: #BoundaryViolation equals: (self claimedFromATurnThatKeeps: true)
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> putInAnArray: aMember over: anArray [
	(anArray at: 1) at: 1 put: aMember
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> putInAWeakArray: aMember over: anArray [
	(anArray at: 2) at: 1 put: aMember
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> putInAnEphemeron: aMember over: anArray [
	(anArray at: 3) value: aMember
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> putInAValue: aMember over: anArray [
	(anArray at: 1) at: 1 put: 1 -> aMember
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> putInASharedCell: aMember over: anArray [
	(anArray at: 4) at: 1 put: aMember
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> putInASharedRegion: aMember over: anArray [
	(anArray at: 5) at: 1 put: aMember
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> putInAGlobal: aMember over: anArray [
	Smalltalk at: #ConformanceTransferScratch put: aMember
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> captureInASafeCallable: aMember over: anArray [
	(anArray at: 4) at: 1 put: [ aMember ] asSafeCallable
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> captureInAFuture: aMember over: anArray [
	[ aMember ] future
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> unitAfterTrying: aSymbol over: anArray log: aStorage [
	"A callback's body: a unit with a stray that the callback has tried to leave behind in the way aSymbol. How that
	ended goes into cell 1 of aStorage."
	| unit stray |
	unit := OwnedRegion create.
	stray := unit allocateDuring: [ Array with: #stray ].
	stray at: 1 put: (OwnedRegion create allocateDuring: [ Array with: #outside ]).
	aStorage at: 1 put: ([ self perform: aSymbol with: stray with: anArray. #stored ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]).
	^ TransferResult
		root: (unit allocateDuring: [ Array with: #produced ])
		unit: (TransferUnit define: unit)
]

{ #category : #support }
ConformanceTransferUnitTest >> unitAfterTrying: aSymbol [
	"{ how the attempt to leave a stray behind ended. what the root of the unit holds, or the exception that refused
	the transfer. what the invoker's Array holds afterwards }. The callback borrows storage of this process, exclusively."
	| region storage log results |
	region := OwnedRegion create.
	storage := region allocateDuring: [ { Array new: 1. WeakArray new: 1. Ephemeron key: region value: nil. nil. nil } ].
	storage at: 4 put: (SharedStorage size: 1 initial: nil).
	storage at: 5 put: (SharedRegion create allocateDuring: [ Array new: 1 ]).
	log := SharedStorage size: 1 initial: nil.
	results := [ (#(1) parallelCollectTransfer: [ :i |
			ConformanceTransferUnitTest unitAfterTrying: aSymbol over: storage log: log ]
				under: (BorrowRequest exclusive: region control wholeRegionFootprint)) first at: 1 ]
		on: Error
		do: [ :e | e return: ((e isKindOf: CollectionFailure) ifTrue: [ e failures first className ] ifFalse: [ e class name ]) asSymbol ].
	^ { log at: 1. results. (storage at: 1) at: 1 }
]

{ #category : #'ways out' }
ConformanceTransferUnitTest class >> linkThroughAnArrayOfItsOwn: aMember over: anArray [
	"An Array that a callback allocates belongs to its invoker, so it can be linked in the invoker's storage, and nothing
	looks into it there (§4.21.5)."
	(anArray at: 1) at: 1 put: (Array with: aMember)
]

{ #category : #'tests - a stray' }
ConformanceTransferUnitTest >> testWhatACallbackLinkedInItsInvokersStorage [
	<conforms: 'F-34.3-271'>
	"The one way out: what the callback allocates for itself is its invoker's, and the invoker holds the stray through it
	after the callback has ended."
	| answer |
	answer := self unitAfterTrying: #linkThroughAnArrayOfItsOwn:over:.
	self assert: #stored equals: (answer at: 1).
	self assert: 1 equals: (answer at: 3) size.
	self assert: #BoundaryViolation equals: (answer at: 2)
]

{ #category : #'tests - a stray' }
ConformanceTransferUnitTest >> testWhatAnEndedProcessHeldNobodyHolds [
	<conforms: 'F-34.3-270'>
	"A process that has ended holds nothing, and while it ran it could leave the stray in no storage that outlives it: each
	attempt is refused before the store."
	#(#putInAnArray:over: #putInAWeakArray:over: #putInAnEphemeron:over: #putInAValue:over: #putInASharedCell:over:
		#putInASharedRegion:over: #putInAGlobal:over: #captureInAFuture:over:) do: [ :way |
			self assert: (Array with: way with: #BoundaryViolation with: #produced with: nil)
				equals: (Array with: way) , (self unitAfterTrying: way) ].
	self assert: { #InvalidCapture. #produced. nil } equals: (self unitAfterTrying: #captureInASafeCallable:over:)
]

{ #category : #'tests - variables' }
ConformanceTransferUnitTest >> testAVariableThatIsStillRead [
	<conforms: 'F-34.3-273'>
	"A temporary, an argument, a variable that a block has captured, and one in the activation of a caller."
	| region root var stray captured |
	region := OwnedRegion create.
	root := self rootIn: region.
	self assert: #BoundaryViolation equals: (self try: root of: region with: (self class strayIn: region)).
	stray := self class strayIn: region.
	captured := [ stray size ].
	self assert: #BoundaryViolation equals: (self send: root of: region).
	self assert: 1 equals: captured value.
	stray := nil.
	self assert: #BoundaryViolation equals: (self callerOf: [ self send: root of: region ] in: region)
]

{ #category : #support }
ConformanceTransferUnitTest >> try: aRoot of: aRegion with: aStray [
	"The argument is read after the attempt."
	| outcome |
	outcome := self send: aRoot of: aRegion.
	self assert: 1 equals: aStray size.
	^ outcome
]

{ #category : #support }
ConformanceTransferUnitTest >> callerOf: aBlock in: aRegion [
	"The attempt is made below this activation, whose variable is read after it."
	| stray outcome |
	stray := self class strayIn: aRegion.
	outcome := aBlock value.
	self assert: 1 equals: stray size.
	^ outcome
]

{ #category : #'tests - variables' }
ConformanceTransferUnitTest >> testAVariableThatNoLongerHoldsIt [
	<conforms: 'F-34.3-278'>
	"Refused while the variable holds the stray; accepted once the variable is rebound, or its activation has exited."
	| var region var root var stray |
	region := OwnedRegion create.
	root := self rootIn: region.
	stray := self class strayIn: region.
	self assert: #BoundaryViolation equals: (self send: root of: region).
	stray := nil.
	self assert: #accepted equals: (self send: root of: region).
	self assert: stray isNil.
	region := OwnedRegion create.
	root := self rootIn: region.
	self assert: #BoundaryViolation equals: (self try: root of: region with: (self class strayIn: region)).
	self assert: #accepted equals: (self send: root of: region)
]

{ #category : #'tests - variables' }
ConformanceTransferUnitTest >> testADeadVariable [
	<conforms: 'F-34.3-274'>
	<conforms: 'F-34.3-275'>
	<conforms: 'F-34.3-288'>
	"Refused, and the variable and the weak reference still yield the stray; or accepted, and neither does. The variable
	has the stray as it was made, or from a weak reference. A collection changes nothing about it."
	#(#made #read) do: [ :origin |
		| outcomes |
		outcomes := self times collect: [ :time | self outcomeWithADeadVariable: origin collecting: time ].
		self assert: ({ #(#BoundaryViolation #stray #stray) asArray. #(#accepted #VariableReleased #cleared) asArray } includes: outcomes first)
			description: origin , ': ' , outcomes first printString.
		self assert: 1 equals: outcomes asSet size ]
]

{ #category : #support }
ConformanceTransferUnitTest >> outcomeWithADeadVariable: origin collecting: time [
	"{ how the attempt ended. what the variable yields afterwards. what the weak reference yields }. stray is not read after the attempt; its position among the variables is found before it."
	| region root weak stray context position outcome yielded |
	region := OwnedRegion create.
	root := self rootIn: region.
	weak := self class weakStrayIn: region.
	stray := origin == #read ifTrue: [ weak at: 1 ] ifFalse: [ self strayIn: region recordedBy: weak ].
	context := thisContext.
	position := self positionIn: context of: stray.
	outcome := self send: root of: region collecting: time.
	yielded := [ (context tempAt: position) isNil ifTrue: [ #nil ] ifFalse: [ #stray ] ]
		on: Error
		do: [ :e | e return: e class name asSymbol ].
	^ { outcome. yielded. (weak at: 1) isNil ifTrue: [ #cleared ] ifFalse: [ #stray ] }
]

{ #category : #support }
ConformanceTransferUnitTest >> strayIn: aRegion recordedBy: aWeakArray [
	| stray |
	stray := self class strayIn: aRegion.
	aWeakArray at: 1 put: stray.
	^ stray
]

{ #category : #support }
ConformanceTransferUnitTest >> positionIn: aContext of: anObject [
	^ (1 to: 12) detect: [ :i | (aContext tempAt: i) == anObject ]
]

{ #category : #support }
ConformanceTransferUnitTest class >> count: anInteger [
	"anInteger, after a loop: a pure method, which Level 0 runs beside its caller (ADR-022 H.2)."
	| var sum |
	sum := 0.
	1 to: 2000 do: [ :i | sum := sum + i ].
	^ sum - 2001000 + anInteger
]

{ #category : #'tests - a stray' }
ConformanceTransferUnitTest >> testAStrayThatExecutionAheadHasRead [
	<conforms: 'F-34.3-284'>
	"Under Level 0 this process goes on while the counting runs, so it reads the weak reference ahead of an answer that it
	has yet to get. What such execution held is no holder; without Level 0 this is a weak read that has left no hold."
	1 to: 5 do: [ :i |
		| region root weak counted var held |
		region := OwnedRegion create.
		root := self rootIn: region.
		weak := self class weakStrayIn: region.
		counted := self class count: i.
		held := weak at: 1.
		held := held isNil.
		self assert: #accepted equals: (self send: root of: region).
		self assert: i equals: counted.
		self deny: held class == Array ]
]

{ #category : #'tests - weak references' }
ConformanceTransferUnitTest >> testAStrayThatAWeakReferenceDesignates [
	<conforms: 'F-34.3-285'>
	| region root weak |
	region := OwnedRegion create.
	root := self rootIn: region.
	weak := self class weakStrayIn: region.
	self assert: #accepted equals: (self send: root of: region).
	self assert: (weak at: 1) isNil
]

{ #category : #'tests - weak references' }
ConformanceTransferUnitTest >> testAStrayThatAWeakReferenceOfTheUnitDesignates [
	<conforms: 'F-34.3-285'>
	"The weak reference goes along with the unit: in a message, and in the result of a process."
	| region root keeper result |
	region := OwnedRegion create.
	root := self class rootWithAWeakStrayIn: region.
	keeper := self actor.
	(keeper request: #receive: with: (TransferArgument root: root unit: (TransferUnit define: region))) value.
	self assert: #cleared equals: (keeper request: #referentChangedTo: with: #changed) value.
	result := TransferReceiver new.
	[ | made |
	made := OwnedRegion create.
	TransferResult
		root: (ConformanceTransferUnitTest rootWithAWeakStrayIn: made)
		unit: (TransferUnit define: made) ] futureTransferTo: result.
	self assert: ((result claim at: 1) at: 1) isNil
]

{ #category : #'tests - weak references' }
ConformanceTransferUnitTest >> testAWeakReadThatHasLeftNoHold [
	<conforms: 'F-34.3-286'>
	| region root weak var temporary |
	region := OwnedRegion create.
	root := self rootIn: region.
	weak := self class weakStrayIn: region.
	temporary := weak at: 1.
	self assert: (temporary isNil or: [ (temporary at: 1) isEmpty ]).
	temporary := nil.
	self assert: #accepted equals: (self send: root of: region).
	self assert: (weak at: 1) isNil.
	self assert: temporary isNil
]

{ #category : #'tests - weak references' }
ConformanceTransferUnitTest >> testAWeakReadIntoAVariableThatIsStillRead [
	<conforms: 'F-34.3-287'>
	"A collection can clear the reference before it is read, so the stray is made again until the read yields it."
	| region root var weak var held |
	region := OwnedRegion create.
	root := self rootIn: region.
	[ weak := self class weakStrayIn: region.
	held := weak at: 1.
	held isNil ] whileTrue.
	self assert: #BoundaryViolation equals: (self send: root of: region).
	self assert: held == (weak at: 1).
	self assert: (held at: 1) isEmpty
]

{ #category : #support }
ConformanceTransferUnitTest >> weakArrayAndKeeperOfAWeakUnit [
	"A weak array of this process, and an actor that has a unit whose root holds a weak array. Both designate one member,
	which refers to nothing outside the unit and which nothing else holds."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| region member root weak keeper |
		region := OwnedRegion create.
		member := region allocateDuring: [ Array with: #original ].
		weak := WeakArray with: member.
		root := region allocateDuring: [ Array with: (WeakArray with: member) ].
		keeper := self actor.
		(keeper request: #receive: with: (TransferArgument root: root unit: (TransferUnit define: region))) value.
		weak -> keeper ]
]

{ #category : #'tests - weak references' }
ConformanceTransferUnitTest >> testAMemberThatOnlyWeakReferencesDesignate [
	<conforms: 'F-34.3-290'>
	"Both references are cleared, or both yield the object, which is then the new owner's."
	| pair yielded answer |
	pair := self weakArrayAndKeeperOfAWeakUnit.
	yielded := pair key at: 1.
	answer := (pair value request: #referentChangedTo: with: #changed) value.
	yielded isNil
		ifTrue: [ self assert: #cleared equals: answer ]
		ifFalse: [
			self assert: #changed equals: answer.
			self should: [ yielded at: 1 ] raise: OwnershipError ]
]

{ #category : #'tests - weak references' }
ConformanceTransferUnitTest >> testThoseWeakReferencesAfterACollection [
	<conforms: 'F-34.3-291'>
	| pair |
	pair := self weakArrayAndKeeperOfAWeakUnit.
	RuntimeDiagnostics collectGarbage.
	self assert: (pair key at: 1) isNil.
	self assert: #cleared equals: (pair value request: #referentChangedTo: with: #changed) value
]
