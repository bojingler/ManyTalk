"Several units go in one message or in one creation of an actor, and refer to each other (spec §15.11.3, §7.5, §15.12.2).

- F-34.3-913: the two together, either alone, and one that refers into a unit which has gone before.
- What only another unit of the message holds is a member, and goes along or refuses all of them (§4.17.4).

Each case runs with the arguments in every order, since none may matter."
Class {
	#name : #ConformanceCrossingUnitsTest,
	#superclass : #ConformanceTransferUnitCase,
	#category : 'Conformance-Transfer'
}

{ #category : #support }
ConformanceCrossingUnitsTest >> nameOf: aBlock [
	^ [ aBlock value. #none ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #support }
ConformanceCrossingUnitsTest >> reader [
	^ (Actor spawn: ConformanceUnitsReader with: (ActorSpec named: 'unitsReader')) reference
]

{ #category : #support }
ConformanceCrossingUnitsTest >> parts: aSymbol [
	"A new region, and its root: my name, what I refer to, and room for more."
	| region |
	region := OwnedRegion create.
	^ { region. region allocateDuring: [ Array with: aSymbol with: nil with: nil ] }
]

{ #category : #support }
ConformanceCrossingUnitsTest >> argumentFor: parts [
	^ TransferArgument root: (parts at: 2) unit: (TransferUnit define: (parts at: 1))
]

{ #category : #support }
ConformanceCrossingUnitsTest >> refer: parts to: others [
	(parts at: 2) at: 2 put: (others at: 2)
]

{ #category : #support }
ConformanceCrossingUnitsTest >> assertStill: anArgument of: parts [
	"The unit is sealed and this process's, and its argument can be sent."
	self assert: #prepared equals: anArgument state.
	self assert: (parts at: 1) unit == anArgument unit.
	self assert: anArgument root == (parts at: 2).
	self assert: ((parts at: 2) at: 1) isSymbol
]

{ #category : #support }
ConformanceCrossingUnitsTest >> inBothOrders: aBlock [
	"aBlock gets two places, 1 and 2 or 2 and 1."
	aBlock value: 1 value: 2.
	aBlock value: 2 value: 1
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testTwoUnitsOfOneMessageReferToEachOther [
	<conforms: 'F-34.3-913'>
	self inBothOrders: [ :first :second |
		| one two arguments actor |
		one := self parts: #one.
		two := self parts: #two.
		self refer: one to: two.
		self refer: two to: one.
		arguments := { self argumentFor: one. self argumentFor: two }.
		"Either alone: the other is still the sender's."
		arguments do: [ :each |
			self assert: #BoundaryViolation equals: (self nameOf: [ self reader send: #take: with: { each } asReadOnlyCopy ]).
			self assert: #BoundaryViolation equals: (self nameOf: [ Actor createFrom: each ]) ].
		self assertStill: (arguments at: 1) of: one.
		self assertStill: (arguments at: 2) of: two.
		"Both: the turn goes from each to the other and back."
		actor := self reader.
		self
			assert: ((first = 1) ifTrue: [ #(#one #two #one #two) ] ifFalse: [ #(#two #one #two #one) ])
			equals: (actor request: #take:and: with: (arguments at: first) with: (arguments at: second)) value.
		arguments do: [ :each | self assert: #accepted equals: each state ].
		{ one. two } do: [ :each | self assert: #OwnershipError equals: (self nameOf: [ (each at: 2) at: 1 ]) ].
		self assert: #(#one #two #one #two) equals: (actor request: #namesFrom: with: first) value ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testTwoUnitsOfOneCreationReferToEachOther [
	<conforms: 'F-34.3-913'>
	self inBothOrders: [ :first :second |
		| one two arguments creation |
		one := self parts: #one.
		two := self parts: #two.
		self refer: one to: two.
		self refer: two to: one.
		arguments := { self argumentFor: one. self argumentFor: two }.
		self assert: #BoundaryViolation equals: (self nameOf: [
			Actor createWith: [ :argument | ConformanceUnitsReader new ] asSafeCallable arguments: { arguments at: first } ]).
		self assertStill: (arguments at: 1) of: one.
		self assertStill: (arguments at: 2) of: two.
		creation := Actor
			createWith: [ :a :b | ConformanceUnitsReader new take: { a. b }; yourself ] asSafeCallable
			arguments: { arguments at: first. arguments at: second }.
		self assert: #(#one #two #one #two) equals: (creation reference request: #namesFrom: with: first) value.
		arguments do: [ :each | self assert: #accepted equals: each state ] ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testAUnitThatRefersIntoOneThatHasGoneBefore [
	<conforms: 'F-34.3-913'>
	self inBothOrders: [ :first :second |
		| one two arguments actor |
		one := self parts: #one.
		two := self parts: #two.
		self refer: one to: two.
		arguments := { self argumentFor: one. self argumentFor: two }.
		actor := self reader.
		actor send: #take: with: { arguments at: 2 } asReadOnlyCopy.
		self assert: #TransferStateError equals: (self nameOf: [
			actor send: #take:and: with: (arguments at: first) with: (arguments at: second) ]).
		self assertStill: (arguments at: 1) of: one.
		self assert: ((one at: 2) at: 2) == (two at: 2).
		self assert: #accepted equals: (arguments at: 2) state.
		"By itself it goes to that actor, which owns what it refers to (§15.11.4)."
		actor send: #keep: with: (arguments at: 1).
		self assert: #accepted equals: (arguments at: 1) state.
		self assert: #(#one #two) equals: (actor request: #keptNames) value ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testARootThatIsAValue [
	"§15.11.3: a root that refers into another unit of the message. Storage of that unit is no root (§15.11.2)."
	self inBothOrders: [ :first :second |
		| one two arguments |
		one := self parts: #one.
		two := self parts: #two.
		arguments := Array new: 2.
		arguments at: 2 put: (self argumentFor: two).
		arguments at: 1 put: (TransferArgument root: { #value. two at: 2 } asReadOnlyCopy unit: (TransferUnit define: (one at: 1))).
		self assert: #BoundaryViolation equals: (self nameOf: [ TransferArgument root: (two at: 2) unit: (arguments at: 1) unit ]).
		self assert: #BoundaryViolation equals: (self nameOf: [ self reader send: #take: with: { arguments at: 1 } asReadOnlyCopy ]).
		self assert: #prepared equals: (arguments at: 1) state.
		self assert: #two equals: (self reader request: #secondNameIn:and:at: withArguments: { arguments at: first. arguments at: second. first }) value ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testThreeUnitsInARing [
	"Every order of the arguments, and every two of them alone."
	#( #(1 2 3) #(1 3 2) #(2 1 3) #(2 3 1) #(3 1 2) #(3 2 1) ) do: [ :order |
		| units arguments |
		units := #(#one #two #three) collect: [ :name | self parts: name ].
		1 to: 3 do: [ :i | self refer: (units at: i) to: (units at: i \\ 3 + 1) ].
		arguments := units collect: [ :each | self argumentFor: each ].
		self assert: #BoundaryViolation equals: (self nameOf: [
			self reader send: #take: with: { arguments at: (order at: 1). arguments at: (order at: 2) } asReadOnlyCopy ]).
		1 to: 3 do: [ :i | self assertStill: (arguments at: i) of: (units at: i) ].
		self
			assert: #(#one #two #three #one)
			equals: (self reader request: #ringFrom:through: with: (order indexOf: 1) with: (order collect: [ :i | arguments at: i ]) asReadOnlyCopy) value ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testWhatOnlyTheOtherUnitHoldsIsAMember [
	"A stray of the second unit, which its root doesn't reach and its sender has let go of. The first unit holds it. It refers to storage of
	the sender, so none of the two goes, until the stray has let go of that."
	self inBothOrders: [ :first :second |
		| one two arguments |
		one := self parts: #one.
		two := self parts: #two.
		RuntimeDiagnostics withoutLevelZeroDo: [ (one at: 2) at: 3 put: (self class strayIn: (two at: 1)) ].
		arguments := { self argumentFor: one. self argumentFor: two }.
		self assert: #BoundaryViolation equals: (self nameOf: [
			self reader send: #take:and: with: (arguments at: first) with: (arguments at: second) ]).
		self assertStill: (arguments at: 1) of: one.
		self assertStill: (arguments at: 2) of: two.
		((one at: 2) at: 3) at: 1 put: #mended.
		self assert: #mended equals: (self reader request: #thirdOf:and:at: withArguments: { arguments at: first. arguments at: second. first }) value ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testWhatNobodyHoldsStaysBehind [
	"A stray in each unit that nobody holds, so that the whole region can't simply go. What the other unit holds goes along, and a weak
	reference from one unit into the other is cleared with what it designated."
	self inBothOrders: [ :first :second |
		self times do: [ :time |
			| one two arguments answer |
			one := self parts: #one.
			two := self parts: #two.
			RuntimeDiagnostics withoutLevelZeroDo: [
				{ one. two } do: [ :each | self class leaveAStrayIn: (each at: 1) ].
				(one at: 2) at: 2 put: ((two at: 1) allocateDuring: [ Array with: #heldByTheOther ]).
				(two at: 2) at: 2 put: ((two at: 1) allocateDuring: [ WeakArray with: (self class strayIn: (one at: 1)) ]).
				(two at: 2) at: 3 put: ((two at: 1) allocateDuring: [ WeakArray with: (one at: 2) ]) ].
			time == #beforeTheUnit ifTrue: [ RuntimeDiagnostics collectGarbage ].
			arguments := { self argumentFor: one. self argumentFor: two }.
			time == #beforeTheTransfer ifTrue: [ RuntimeDiagnostics collectGarbage ].
			answer := (self reader request: #heldIn:and:at: withArguments: { arguments at: first. arguments at: second. first }) value.
			self assert: time -> #(#heldByTheOther nil true) equals: time -> answer ] ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testWhatTheSenderHoldsInTheOtherUnit [
	"A stray that the sender still holds refuses both, in whichever unit it lies. An alias of a sound member doesn't, and is no use to
	the sender afterwards."
	self inBothOrders: [ :first :second |
		| one two arguments stray alias |
		one := self parts: #one.
		two := self parts: #two.
		self refer: one to: two.
		self refer: two to: one.
		stray := self class strayIn: (two at: 1).
		alias := (one at: 1) allocateDuring: [ Array with: #alias ].
		arguments := { self argumentFor: one. self argumentFor: two }.
		self assert: #BoundaryViolation equals: (self nameOf: [
			self reader send: #take:and: with: (arguments at: first) with: (arguments at: second) ]).
		self assert: (stray at: 1) isEmpty.
		self assertStill: (arguments at: 1) of: one.
		self assertStill: (arguments at: 2) of: two.
		stray at: 1 put: nil.
		self reader send: #take:and: with: (arguments at: first) with: (arguments at: second).
		{ stray. alias } do: [ :each | self assert: #OwnershipError equals: (self nameOf: [ each at: 1 ]) ] ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testWhoElseHoldsAMemberIsToldForEachUnit [
	"This process had both units, and its variable alone holds a member of one. The actor that has them now has spoiled it, and can't pass
	them on before this process lets go."
	self inBothOrders: [ :first :second |
		| one two var member arguments actor |
		one := self parts: #one.
		two := self parts: #two.
		self refer: one to: two.
		self refer: two to: one.
		member := (one at: 1) allocateDuring: [ Array new: 1 ].
		(one at: 2) at: 3 put: member.
		arguments := { self argumentFor: one. self argumentFor: two }.
		actor := self reader.
		(actor request: #take:and: with: (arguments at: first) with: (arguments at: second)) value.
		self assert: #BoundaryViolation equals: (actor request: #spoilAt:thenPassOnTo: with: first with: self reader) value.
		self assert: #OwnershipError equals: (self nameOf: [ member at: 1 ]).
		member := nil.
		self assert: #accepted equals: (actor request: #passOnTo: with: self reader) value ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testAWeakReferenceThatLeadsOutOfBoth [
	"Each unit has one to storage of the sender that nobody holds: from the acceptance on it yields nothing."
	self inBothOrders: [ :first :second |
		| one two arguments |
		one := self parts: #one.
		two := self parts: #two.
		self refer: one to: two.
		self refer: two to: one.
		{ one. two } do: [ :each | self class putAWeakReferenceOutOf: each ].
		arguments := { self argumentFor: one. self argumentFor: two }.
		self
			assert: #(nil nil)
			equals: (self reader request: #weaklyInTheThird:and: with: (arguments at: first) with: (arguments at: second)) value ]
]

{ #category : #support }
ConformanceCrossingUnitsTest class >> putAWeakReferenceOutOf: parts [
	RuntimeDiagnostics withoutLevelZeroDo: [
		| outside |
		outside := OrderedCollection new.
		(parts at: 2) at: 3 put: ((parts at: 1) allocateDuring: [ WeakArray with: outside ]) ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testRegistrationsInBoth [
	"In each unit one over a stray, which ends with the transfer, and a subregion with a stray and a member, which goes on without the stray."
	self inBothOrders: [ :first :second |
		| one two arguments descriptors |
		one := self parts: #one.
		two := self parts: #two.
		self refer: one to: two.
		self refer: two to: one.
		descriptors := { one. two } collect: [ :each | self class registrationsIn: each ].
		arguments := { self argumentFor: one. self argumentFor: two }.
		self
			assert: #(false 1 false 1)
			equals: (self reader
				request: #take:and:registrations:
				withArguments: { arguments at: first. arguments at: second. ((descriptors at: 1) , (descriptors at: 2)) asReadOnlyCopy }) value ]
]

{ #category : #support }
ConformanceCrossingUnitsTest class >> registrationsIn: parts [
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| region member |
		region := parts at: 1.
		member := region allocateDuring: [ Array new: 2 ].
		(parts at: 2) at: 3 put: member.
		{ region control registerRangeOf: (self strayIn: region) from: 1 length: 1.
			region control registerSubregionContaining: { self strayIn: region. member } } ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testWhatTheRefusalSays [
	"An object that its root reaches is no surprise, in whichever unit. One that only its sender holds is named. Neither unit refers to the
	other here."
	self inBothOrders: [ :first :second |
		| one two var text arguments stray |
		one := self parts: #one.
		two := self parts: #two.
		(two at: 2) at: 3 put: OrderedCollection new.
		arguments := { self argumentFor: one. self argumentFor: two }.
		text := [ self reader send: #take:and: with: (arguments at: first) with: (arguments at: second). 'accepted' ]
			on: BoundaryViolation
			do: [ :e | e return: e messageText ].
		self deny: (text = 'accepted').
		self deny: (text includesSubstring: 'does not reach').
		(two at: 2) at: 3 put: nil.
		(arguments at: 2) unit unseal.
		stray := self class strayIn: (two at: 1).
		arguments at: 2 put: (self argumentFor: two).
		text := [ self reader send: #take:and: with: (arguments at: first) with: (arguments at: second). 'accepted' ]
			on: BoundaryViolation
			do: [ :e | e return: e messageText ].
		self assert: (text includesSubstring: 'does not reach').
		self assert: (stray at: 1) isEmpty ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testWhatGoesAlongIsJudgedAgain [
	"Each unit leaves something behind in the first message. In the second one every member is judged again, in whichever unit."
	self inBothOrders: [ :first :second |
		| one two arguments actor |
		one := self parts: #one.
		two := self parts: #two.
		self refer: one to: two.
		self refer: two to: one.
		{ one. two } do: [ :each |
			self class leaveAStrayIn: (each at: 1).
			(each at: 2) at: 3 put: ((each at: 1) allocateDuring: [ Array new: 1 ]) ].
		arguments := { self argumentFor: one. self argumentFor: two }.
		actor := self reader.
		(actor request: #take:and: with: (arguments at: first) with: (arguments at: second)) value.
		1 to: 2 do: [ :index |
			self assert: #BoundaryViolation equals: (actor request: #burden:thenPassOnTo: with: index with: self reader) value.
			(actor request: #unburden: with: index) value ].
		self assert: #accepted equals: (actor request: #passOnTo: with: self reader) value ]
]

{ #category : #tests }
ConformanceCrossingUnitsTest >> testAUnitOfItsOwnBesidesOneThatAnotherHad [
	"The actor passes on what it has received from this process together with a new unit, of which nobody else can hold anything. This
	process holds a member of the one that it had, which the actor has spoiled."
	#(1 2) do: [ :place |
		| parts var member actor |
		parts := self parts: #received.
		member := (parts at: 1) allocateDuring: [ Array new: 1 ].
		(parts at: 2) at: 3 put: member.
		actor := self reader.
		(actor request: #take: with: { self argumentFor: parts } asReadOnlyCopy) value.
		self assert: #BoundaryViolation equals: (actor request: #spoilAndPassOnAt:withOneOfMineTo: with: place with: self reader) value.
		self assert: #OwnershipError equals: (self nameOf: [ member at: 1 ]).
		member := nil.
		self assert: #accepted equals: (actor request: #passOnAt:withOneOfMineTo: with: place with: self reader) value ]
]
