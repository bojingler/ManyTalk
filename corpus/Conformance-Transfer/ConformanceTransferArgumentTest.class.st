"A unit goes to an actor in a message with a transfer argument (spec §15.11.2 to §15.11.5).

- F-34.3-557: what the sender has left after the acceptance, and what the turn can do.
- F-34.3-558, F-34.3-560 to F-34.3-564: what refuses a message, with which error, and that nothing has changed then.
- F-34.3-566: the other boundaries.
- F-34.3-567: references into the unit beside its argument.
- F-34.3-912: a transfer result in its place.

F-34.3-568 and F-34.3-569, a turn that is active when a unit arrives, are in AuthorityReturnTest."
Class {
	#name : #ConformanceTransferArgumentTest,
	#superclass : #TestCase,
	#category : 'Conformance-Transfer'
}

{ #category : #support }
ConformanceTransferArgumentTest class >> nameOf: aBlock [
	"The name of the exception that aBlock signals, or #none."
	^ [ aBlock value. #none ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #support }
ConformanceTransferArgumentTest >> nameOf: aBlock [
	^ self class nameOf: aBlock
]

{ #category : #support }
ConformanceTransferArgumentTest >> adopter [
	^ (Actor spawn: ConformanceUnitAdopter with: (ActorSpec named: 'adopter')) reference
]

{ #category : #support }
ConformanceTransferArgumentTest >> parts [
	"A new region, its root with a member, its unit, and an argument for it."
	| region root unit |
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: 7 with: (Array with: 8) ].
	unit := TransferUnit define: region.
	^ { region. root. unit. TransferArgument root: root unit: unit }
]

{ #category : #support }
ConformanceTransferArgumentTest >> assertStill: parts [
	"The unit is sealed and this process's, and its argument can be sent."
	self assert: #prepared equals: (parts at: 4) state.
	self assert: (parts at: 1) unit == (parts at: 3).
	self assert: (parts at: 4) root == (parts at: 2).
	self assert: 8 equals: (((parts at: 2) at: 2) at: 1)
]

{ #category : #'tests - accepted' }
ConformanceTransferArgumentTest >> testWhatTheSenderHasLeftAndWhatTheTurnGets [
	<conforms: 'F-34.3-557'>
	| actor parts region root unit argument |
	actor := self adopter.
	parts := self parts.
	region := parts at: 1. root := parts at: 2. unit := parts at: 3. argument := parts at: 4.
	self assertStill: parts.
	self assert: argument region descriptor == region descriptor.
	actor send: #adopt: with: argument.
	{ [ root at: 1 ]. [ root at: 1 put: 2 ]. [ unit unseal ]. [ region unit ]. [ region allocateDuring: [ Array new: 1 ] ].
		[ argument root ]. [ argument unit ]. [ argument region ] }
			doWithIndex: [ :use :i | self assert: i -> #OwnershipError equals: i -> (self nameOf: use) ].
	self assert: #accepted equals: argument state.
	self assert: #(#sealed nil true #accepted) equals: (actor request: #dissolveAndExtend) value.
	"The actor has dissolved it, and that is none of the sender's business."
	{ [ unit unseal ]. [ TransferArgument root: 1 unit: unit ]. [ TransferResult root: 1 unit: unit ] }
		doWithIndex: [ :use :i | self assert: i -> #OwnershipError equals: i -> (self nameOf: use) ]
]

{ #category : #'tests - accepted' }
ConformanceTransferArgumentTest >> testReferencesIntoTheUnitGoAlong [
	<conforms: 'F-34.3-567'>
	"In another argument, before or after the transfer argument, and in a read-only Array. A reference into a unit that stays is none
	of them."
	| var parts other |
	parts := self parts.
	self assert: #(#written true) equals: (self adopter request: #adopt:with: with: (parts at: 4) with: ((parts at: 2) at: 2)) value.
	parts := self parts.
	other := self parts.
	#(#first #last #within) do: [ :place |
		self assert: place -> #BoundaryViolation equals: place -> (self nameOf: [
			self adopter send: #adopt:with: with: (parts at: 4) with: (place == #within
				ifTrue: [ { other at: 2 } asReadOnlyCopy ]
				ifFalse: [ place == #first ifTrue: [ other at: 2 ] ifFalse: [ (other at: 2) at: 2 ] ]) ]) ].
	self assertStill: parts.
	self assertStill: other.
	self assert: 7 equals: (self adopter request: #adoptFrom:at: with: { (parts at: 2) at: 2. parts at: 4 } asReadOnlyCopy with: 2) value
]

{ #category : #'tests - accepted' }
ConformanceTransferArgumentTest >> testAnArgumentWithinAnArgument [
	"§15.11.2: embedded in an argument value, however deep; the same one reached again is one transfer."
	| parts nested actor |
	parts := self parts.
	nested := { 1. { parts at: 4 } asReadOnlyCopy. parts at: 4 } asReadOnlyCopy.
	actor := self adopter.
	self assert: 7 equals: (actor request: #adoptFrom:at: with: nested with: 3) value.
	self assert: #accepted equals: (parts at: 4) state.
	self assert: #OwnershipError equals: (self nameOf: [ (parts at: 2) at: 1 ])
]

{ #category : #'tests - accepted' }
ConformanceTransferArgumentTest >> testTwoUnitsOfOneMessage [
	| one two |
	one := self parts.
	two := self parts.
	(two at: 2) at: 1 put: 17.
	self assert: #(7 17) equals: (self adopter request: #adoptBoth:and: with: (one at: 4) with: (two at: 4)) value.
	self assert: #accepted equals: (one at: 4) state.
	self assert: #accepted equals: (two at: 4) state
]

{ #category : #'tests - accepted' }
ConformanceTransferArgumentTest >> testARootThatIsAValue [
	"§15.11.2: the turn gets at the region whatever the root is."
	| region argument actor |
	region := OwnedRegion create.
	argument := TransferArgument root: 42 unit: (TransferUnit define: region).
	actor := self adopter.
	actor send: #adopt: with: argument.
	self assert: #accepted equals: argument state.
	(actor request: #dissolve) value.
	self assert: #OwnershipError equals: (self nameOf: [ region unit ]).
	self assert: #BoundaryViolation equals: (self nameOf: [ TransferArgument root: (Array new: 1) unit: (self parts at: 3) ])
]

{ #category : #'tests - accepted' }
ConformanceTransferArgumentTest >> testAnArgumentMadeInATransaction [
	"§15.11.2: making one is transactional; sending it is not."
	| parts argument |
	parts := self parts.
	argument := Transaction atomic: [ TransferArgument root: (parts at: 2) unit: (parts at: 3) ].
	self assert: argument root == (parts at: 2).
	self assert: #TransactionEffectError equals: (self nameOf: [ Transaction atomic: [ self adopter send: #adopt: with: argument ] ]).
	self assertStill: parts.
	self adopter send: #adopt: with: argument.
	self assert: #accepted equals: argument state.
	self assert: #prepared equals: (parts at: 4) state
]

{ #category : #'tests - refused' }
ConformanceTransferArgumentTest >> testAReferenceOutOfTheUnitRefusesIt [
	<conforms: 'F-34.3-558'>
	| actor parts |
	actor := self adopter.
	parts := self parts.
	(parts at: 2) at: 1 put: OrderedCollection new.
	self assert: #BoundaryViolation equals: (self nameOf: [ actor send: #adopt: with: (parts at: 4) ]).
	self assertStill: parts.
	self assert: 0 equals: (actor request: #count) value.
	(parts at: 2) at: 1 put: 3.
	actor send: #adopt: with: (parts at: 4).
	self assert: 3 equals: (actor request: #first) value
]

{ #category : #'tests - refused' }
ConformanceTransferArgumentTest >> testAUnitNamedTwice [
	<conforms: 'F-34.3-560'>
	| actor parts another |
	actor := self adopter.
	parts := self parts.
	another := TransferArgument root: (parts at: 2) unit: (parts at: 3).
	{ another. { another } asReadOnlyCopy } do: [ :second |
		self assert: #TransferStateError equals: (self nameOf: [ actor send: #adopt:with: with: (parts at: 4) with: second ]) ].
	self assertStill: parts.
	self assert: #prepared equals: another state.
	actor send: #adopt: with: another.
	self assert: #TransferStateError equals: (self nameOf: [ actor send: #adopt: with: another ]).
	self assert: 1 equals: (actor request: #count) value
]

{ #category : #'tests - refused' }
ConformanceTransferArgumentTest >> testAnAcceptedArgumentOfferedAgain [
	<conforms: 'F-34.3-561'>
	| first second argument |
	first := self adopter.
	second := self adopter.
	argument := self parts at: 4.
	first send: #adopt: with: argument.
	{ first. second } do: [ :actor |
		self assert: #TransferStateError equals: (self nameOf: [ actor send: #adopt: with: argument ]).
		self assert: #accepted equals: argument state ].
	self assert: 1 equals: (first request: #count) value.
	self assert: 7 equals: (first request: #first) value.
	self assert: 0 equals: (second request: #count) value.
	self assert: #TransferStateError equals: (first request: #offerTo: with: second) value
]

{ #category : #'tests - refused' }
ConformanceTransferArgumentTest >> testAUnitThatHasBeenDissolved [
	<conforms: 'F-34.3-562'>
	| actor parts |
	actor := self adopter.
	parts := self parts.
	(parts at: 3) unseal.
	self assert: #TransferStateError equals: (self nameOf: [ actor send: #adopt: with: (parts at: 4) ]).
	self assert: #prepared equals: (parts at: 4) state.
	self assert: (parts at: 1) unit isNil.
	self assert: 1 equals: ((parts at: 1) allocateDuring: [ Array new: 1 ]) size.
	TransferUnit define: (parts at: 1).
	"Another unit seals the region now."
	self assert: #TransferStateError equals: (self nameOf: [ actor send: #adopt: with: (parts at: 4) ]).
	self assert: #prepared equals: (parts at: 4) state.
	self assert: 0 equals: (actor request: #count) value
]

{ #category : #'tests - refused' }
ConformanceTransferArgumentTest >> testAUnitThatHasLeftTheSender [
	<conforms: 'F-34.3-563'>
	"The sender learns that it isn't the owner, and nothing else."
	| owner other parts left |
	owner := self adopter.
	other := self adopter.
	parts := self parts.
	left := TransferArgument root: (parts at: 2) unit: (parts at: 3).
	owner send: #adopt: with: (parts at: 4).
	#(#sealed #dissolved) do: [ :state |
		{ owner. other } do: [ :actor |
			self assert: state -> #OwnershipError equals: state -> (self nameOf: [ actor send: #adopt: with: left ]).
			self assert: #prepared equals: left state ].
		state == #sealed ifTrue: [ (owner request: #dissolve) value ] ].
	self assert: 7 equals: (owner request: #first) value
]

{ #category : #'tests - refused' }
ConformanceTransferArgumentTest >> testOneOfTwoArgumentsHasBeenAccepted [
	<conforms: 'F-34.3-564'>
	| actor accepted parts |
	actor := self adopter.
	accepted := self parts at: 4.
	self adopter send: #adopt: with: accepted.
	parts := self parts.
	{ { accepted. parts at: 4 }. { parts at: 4. accepted } } do: [ :pair |
		self assert: #TransferStateError equals: (self nameOf: [ actor send: #adoptBoth:and: withArguments: pair ]).
		self assertStill: parts ].
	self assert: 0 equals: (actor request: #count) value.
	actor send: #adopt: with: (parts at: 4).
	self assert: #accepted equals: (parts at: 4) state
]

{ #category : #'tests - refused' }
ConformanceTransferArgumentTest >> testAUnitThatTheActorOwnsAlready [
	"§15.11.3: an actor offers a unit of its own to itself."
	| actor |
	actor := self adopter.
	actor send: #adopt: with: (self parts at: 4).
	self assert: #TransferStateError equals: (actor request: #offerMyUnitToMyself) value.
	self assert: 7 equals: (actor request: #first) value
]

{ #category : #'tests - refused' }
ConformanceTransferArgumentTest >> testAUnitOfWhichSomethingIsLent [
	"§15.11.3: BorrowConflict. The loan begins after the unit has been defined."
	| actor parts footprint |
	actor := self adopter.
	parts := self parts.
	(parts at: 3) unseal.
	footprint := (parts at: 1) registerRangeOf: (parts at: 2) from: 1 length: 1.
	parts at: 3 put: (TransferUnit define: (parts at: 1)).
	parts at: 4 put: (TransferArgument root: (parts at: 2) unit: (parts at: 3)).
	TaskScope run: [ :scope |
		| gate |
		gate := SharedStorage size: 1 initial: false.
		scope fork: [ [ gate at: 1 ] whileFalse: [ Processor yield ] ] under: (BorrowRequest exclusive: footprint).
		[ self assert: #BorrowConflict equals: (self nameOf: [ actor send: #adopt: with: (parts at: 4) ]) ]
			ensure: [ gate at: 1 put: true ] ].
	self assert: #prepared equals: (parts at: 4) state.
	actor send: #adopt: with: (parts at: 4).
	self assert: #accepted equals: (parts at: 4) state
]

{ #category : #'tests - other boundaries' }
ConformanceTransferArgumentTest >> testTheOtherBoundaries [
	<conforms: 'F-34.3-566'>
	| parts argument actor |
	parts := self parts.
	argument := parts at: 4.
	self assert: #BoundaryViolation equals: (self nameOf: [ [ argument state ] future value ]).
	self assert: #BoundaryViolation equals: (self nameOf: [ Task execute: [ argument state ] ]).
	TaskScope run: [ :scope |
		self assert: #BoundaryViolation equals: (self nameOf: [ scope fork: [ argument state ] ]) ].
	self assertStill: parts.
	actor := self adopter.
	self assert: #BoundaryViolation equals: (self nameOf: [ (actor request: #answerAnArgument) value ]).
	self assert: #prepared equals: (actor request: #state) value.
	self assert: #mine equals: (actor request: #first) value.
	self assert: #accepted equals: (actor request: #offerTo: with: self adopter) value
]

{ #category : #'tests - other boundaries' }
ConformanceTransferArgumentTest >> testATransferResultIsNoTransferArgument [
	<conforms: 'F-34.3-912'>
	"The error names what to send instead."
	| region root unit result actor ways |
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: 7 ].
	unit := TransferUnit define: region.
	result := TransferResult root: root unit: unit.
	actor := self adopter.
	ways := {
		#send -> [ actor send: #take: with: result ].
		#request -> [ (actor request: #take: with: result) value ].
		#embedded -> [ actor send: #take: with: { 1. { result } asReadOnlyCopy } asReadOnlyCopy ].
		#creation -> [ Actor spawn: ConformanceUnitAdopter with: (ActorSpec build: [ :s | s name: 'never'; arguments: result ]) ].
		#embeddedInACreation -> [ Actor spawn: ConformanceUnitAdopter with: (ActorSpec build: [ :s | s name: 'never'; arguments: { result } asReadOnlyCopy ]) ] }.
	ways do: [ :way |
		| text |
		text := [ way value value. 'accepted' ] on: BoundaryViolation do: [ :e | e return: e messageText ].
		self assert: way key -> true equals: way key -> (text includesSubstring: 'TransferArgument root: aRoot unit: aUnit').
		self assert: unit == region unit.
		self assert: 7 equals: (root at: 1) ].
	self assert: 0 equals: (actor request: #count) value.
	actor send: #adopt: with: (TransferArgument root: root unit: unit).
	self assert: 7 equals: (actor request: #first) value
]

{ #category : #'tests - other boundaries' }
ConformanceTransferArgumentTest >> testWhatIsNoArgument [
	"An instance of the class that the runtime has not made."
	| parts |
	parts := self parts.
	self assert: #InvalidArgument equals: (self nameOf: [ TransferArgument root: 1 unit: 3 ]).
	(parts at: 3) unseal.
	self assert: #TransferStateError equals: (self nameOf: [ TransferArgument root: 1 unit: (parts at: 3) ]).
	self assert: #OwnershipError equals: (self nameOf: [ TransferArgument basicNew root ]).
	"Another unit seals the region now: its owner learns that the first one has gone."
	TransferUnit define: (parts at: 1).
	self assert: #TransferStateError equals: (self nameOf: [ TransferArgument root: 1 unit: (parts at: 3) ]).
	self assert: #BoundaryViolation equals: (self nameOf: [ self adopter send: #adopt: with: TransferArgument basicNew ])
]
