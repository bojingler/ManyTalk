"The members of a subregion once it has been unregistered (spec §4.13.2, §4.13.5; ADR-018's amendment on
the members of an ended registration):

- F-34.3-867: they are registered in other subregions, together or apart, which are lent, and the old
  descriptor names nothing, whatever is registered since; a member of a subregion that is still
  registered is refused.
- F-34.3-868: a range within a member stays registered and lent when the subregion ends and when the
  member is registered anew, which waits for the loan's return.
- Without a row of its own: the same over many rounds in which the members change their neighbours, and
  what these leave behind.

Each test has the objects of an owned region and of a shared one. Children write what they have borrowed
and nothing else, so what an object holds in the end says who had it.

Every test runs under both executors."
Class {
	#name : #ConformanceFormerMemberTest,
	#superclass : #ConformanceBorrowCase,
	#category : 'Conformance-Borrowing'
}

{ #category : #children }
ConformanceFormerMemberTest class >> add: anInteger to: first and: second [
	"A borrower's body: both objects are its own, and both hold afterwards that it was there."
	first at: 1 put: (first at: 1) + anInteger.
	second at: 1 put: (second at: 1) + anInteger
]

{ #category : #children }
ConformanceFormerMemberTest class >> lend: pairs registeredAs: footprints adding: anInteger [
	"Lend each footprint exclusively to a child of its own, all at once, which adds anInteger to the two
	objects of its pair."
	TaskScope run: [ :scope |
		pairs with: footprints do: [ :pair :footprint | | first second |
			first := pair at: 1.
			second := pair at: 2.
			scope
				fork: [ ConformanceFormerMemberTest add: anInteger to: first and: second ]
				under: (BorrowRequest exclusive: footprint) ].
		scope join ]
]

{ #category : #support }
ConformanceFormerMemberTest >> faultOfLending: aRequest [
	"What the admission of a child under aRequest signals to its owner."
	^ TaskScope run: [ :scope | self class faultOf: [ scope fork: [ 1 ] under: aRequest ] ]
]

{ #category : #support }
ConformanceFormerMemberTest >> regions [
	"The two kinds of region with registrations, each new."
	^ { OwnedRegion create. SharedRegion create }
]

{ #category : #support }
ConformanceFormerMemberTest >> objects: anInteger in: aRegion [
	^ ((1 to: anInteger) collect: [ :i | aRegion allocateDuring: [ Array with: i ] ]) asArray
]

{ #category : #support }
ConformanceFormerMemberTest >> faultOfRegistering: members in: aControl [
	"What a registration that is refused signals. It leaves the registrations as they were."
	| before fault |
	before := aControl registeredFootprints.
	fault := self class faultOf: [ aControl registerSubregionContaining: members ].
	self assert: before equals: aControl registeredFootprints.
	^ fault
]

{ #category : #tests }
ConformanceFormerMemberTest >> testFormerMembersJoinOtherSubregions [
	<conforms: 'F-34.3-867'>
	"§34.3 'the members of a subregion being registered in two other subregions after it has been
	unregistered, in an explicitly created owned region and in a shared region, each of the two being lent
	exclusively to a child that writes its members, and a use of the old descriptor failing with
	InvalidFootprint; and a registration that names a member of a subregion that is still registered and
	not lent failing with InvalidFootprint and changing nothing' (§4.13.2, §4.13.5)."
	self regions do: [ :region | | control objects a b c d old new |
		control := region control.
		objects := self objects: 5 in: region.
		a := objects at: 1. b := objects at: 2. c := objects at: 3. d := objects at: 4.
		old := control registerSubregionContaining: { a. b. c. d }.
		self assert: #InvalidFootprint equals: (self faultOfRegistering: { a. b } in: control).
		self assert: #InvalidFootprint equals: (self faultOfRegistering: { objects at: 5. d } in: control).
		control unregister: old.
		new := { control registerSubregionContaining: { a. c }. control registerSubregionContaining: { b. d } }.
		self class lend: { { a. c }. { b. d } } registeredAs: new adding: 10.
		self assert: #(11 12 13 14 5) asArray equals: (objects collect: [ :each | each at: 1 ]).
		"What was refused has changed nothing: the fifth object joins a subregion, the others are in theirs."
		self assert: #InvalidFootprint equals: (self faultOfRegistering: { objects at: 5. d } in: control).
		self assert: (control registerSubregionContaining: { objects at: 5 }) isValid.
		self assertNothingIsLeftOf: old in: control ]
]

{ #category : #support }
ConformanceFormerMemberTest >> assertNothingIsLeftOf: aDescriptor in: aControl [
	"aDescriptor of a subregion that has ended names no storage: it is not valid, lends nothing, alone or in
	a union made now, and doesn't end again."
	self deny: aDescriptor isValid.
	self assert: aDescriptor parts isNil.
	self assert: #InvalidFootprint equals: (self faultOfLending: (BorrowRequest exclusive: aDescriptor)).
	self assert: #InvalidFootprint equals: (self class faultOf: [
		#(1 2) parallelDo: [ :i | i ] under: (BorrowRequest sequential: aDescriptor) ]).
	self assert: #InvalidFootprint equals: (self class faultOf: [ FootprintDescriptor unionOf: { aDescriptor } ]).
	self assert: #InvalidFootprint equals: (self class faultOf: [ aControl unregister: aDescriptor ])
]

{ #category : #tests }
ConformanceFormerMemberTest >> testTheOldDescriptorStaysEndedWhenTheSameObjectsAreRegistered [
	<conforms: 'F-34.3-867'>
	"§4.13.5 'A new registration has a new descriptor, and the old one stays invalid': the same objects in the
	same order, again and again. A union that was made of the first descriptor has ended with it."
	self regions do: [ :region | | control objects old union |
		control := region control.
		objects := self objects: 2 in: region.
		old := control registerSubregionContaining: objects.
		union := FootprintDescriptor unionOf: { old }.
		control unregister: old.
		1 to: 3 do: [ :round | | new |
			new := control registerSubregionContaining: objects.
			self deny: new == old.
			self assert: new isValid.
			self assertNothingIsLeftOf: old in: control.
			self deny: union isValid.
			self assert: #InvalidFootprint equals: (self faultOfLending: (BorrowRequest readOnly: union)).
			self class lend: { objects } registeredAs: { new } adding: 10.
			control unregister: new ].
		self assert: #(31 32) asArray equals: (objects collect: [ :each | each at: 1 ]).
		self assert: 0 equals: control registeredFootprints size ]
]

{ #category : #tests }
ConformanceFormerMemberTest >> testALentRangeOutlivesTheSubregionOfItsObject [
	<conforms: 'F-34.3-868'>
	"§34.3 'a subregion being unregistered while a registered, nonempty range of one of its members is lent
	under an ordinary grant: the unregistration accepted, the borrow unaffected, a registration of a
	subregion that names the member failing with BorrowConflict and changing nothing until the range has
	been returned, the same registration being accepted afterwards, and the range still being registered
	then' (§4.13.5, §4.13.4, §4.13.2). The range is lent again from within the new subregion."
	self regions do: [ :region | | control member other range subregion flag var new |
		control := region control.
		member := region allocateDuring: [ Array new: 3 withAll: 0 ].
		other := region allocateDuring: [ Array with: 0 ].
		subregion := control registerSubregionContaining: { member. other }.
		range := control registerRangeOf: member from: 2 length: 1.
		flag := self newFlag.
		TaskScope run: [ :scope | | child |
			child := scope
				fork: [
					member at: 2 put: 1.
					flag at: 1 put: 1.
					[ (flag at: 1) = 2 ] whileFalse: [ Processor yield ].
					member at: 2 put: (member at: 2) + 1 ]
				under: (BorrowRequest exclusive: range).
			self waitUntil: [ (flag at: 1) = 1 ].
			control unregister: subregion.
			self deny: subregion isValid.
			self assert: range isValid.
			self assert: #BorrowConflict equals: (self faultOfRegistering: { member. other } in: control).
			self assert: #BorrowConflict equals: (self faultOfRegistering: { other. member } in: control).
			flag at: 1 put: 2.
			child value.
			new := control registerSubregionContaining: { member. other } ].
		self assert: 2 equals: (member at: 2).
		self assert: range isValid.
		self assert: { range. new } equals: control registeredFootprints.
		TaskScope run: [ :scope | (scope fork: [ member at: 2 put: 3 ] under: (BorrowRequest exclusive: range)) value ].
		self assert: 3 equals: (member at: 2).
		self
			assert: #InvalidFootprint
			equals: (self faultOfLending: (BorrowRequest exclusive: range) , (BorrowRequest exclusive: new)) ]
]

{ #category : #support }
ConformanceFormerMemberTest >> pairsOf: objects at: aDistance [
	"The eight objects in four pairs, the partners aDistance apart, 1, 2 or 4."
	| pairs |
	pairs := OrderedCollection new.
	0 to: 7 do: [ :i |
		(i // aDistance) even ifTrue: [ pairs add: { objects at: i + 1. objects at: i + aDistance + 1 } ] ].
	^ pairs asArray
]

{ #category : #support }
ConformanceFormerMemberTest >> divide: objects anewIn: aControl rounds: anInteger [
	"In each round, other pairs: registered, each lent to a child, which adds 100 to both, and unregistered."
	1 to: anInteger do: [ :round | | pairs footprints |
		pairs := self pairsOf: objects at: (#(1 2 4) at: round \\ 3 + 1).
		footprints := pairs collect: [ :each | aControl registerSubregionContaining: each ].
		self class lend: pairs registeredAs: footprints adding: 100.
		footprints do: [ :each | aControl unregister: each ] ]
]

{ #category : #children }
ConformanceFormerMemberTest class >> lookAt: objects until: aFlag countingIn: aStorage [
	"A stranger's body: transactions that read the eight objects, until aFlag is set and once more. The
	first cell of aStorage counts those that saw rounds more than one apart, the second the others.
	One that a loan suspends counts nowhere."
	| var last |
	last := false.
	[ last ] whileFalse: [
		last := (aFlag at: 1) = 1.
		[ | rounds cell |
			rounds := Transaction atomic: [ | seen |
				seen := objects collect: [ :each | (each at: 1) // 100 ].
				(seen inject: 0 into: [ :a :b | a max: b ]) - (seen inject: 1000000 into: [ :a :b | a min: b ]) ].
			cell := rounds > 1 ifTrue: [ 1 ] ifFalse: [ 2 ].
			aStorage at: cell put: (aStorage at: cell) + 1 ] on: AccessSuspended do: [ :e | e return: nil ].
		Processor yield ]
]

{ #category : #tests }
ConformanceFormerMemberTest >> testMembersChangeTheirNeighboursInEveryRound [
	"§4.13.5 'They may be registered anew, together or apart': a program that divides its data anew for each
	phase. In the end each object has been written once in each round."
	self regions do: [ :region | | objects |
		objects := self objects: 8 in: region.
		self divide: objects anewIn: region control rounds: 24.
		self
			assert: ((1 to: 8) asArray collect: [ :i | 2400 + i ])
			equals: (objects collect: [ :each | each at: 1 ]) ]
]

{ #category : #tests }
ConformanceFormerMemberTest >> testEndedSubregionsLeaveNothingBehind [
	"§4.13.5, §4.13.1: the runtime has a subdivision for each registered subregion, and for one that has ended as
	long as it has members. After five hundred rounds of four pairs there are about as many as before. A loan
	of a whole shared region goes through them all, and its return again."
	self regions do: [ :region | | objects seventh before after |
		objects := self objects: 8 in: region.
		seventh := objects at: 7.
		before := self liveSubdivisions.
		1 to: 500 do: [ :round | | footprints |
			footprints := (self pairsOf: objects at: (#(1 2 4) at: round \\ 3 + 1))
				collect: [ :each | region control registerSubregionContaining: each ].
			footprints do: [ :each | region control unregister: each ] ].
		after := self liveSubdivisions.
		self assert: after - before <= 50 description: (after - before) printString , ' more'.
		self
			assert: 7
			equals: (TaskScope run: [ :scope |
				(scope
					fork: [ seventh at: 1 ]
					under: (BorrowRequest readOnly: region control wholeRegionFootprint)) value ]) ]
]

{ #category : #support }
ConformanceFormerMemberTest >> liveSubdivisions [
	"How many subdivisions the runtime has a record of: those issued so far without those whose record has
	gone, whether or not their tags have come back."
	| budget |
	budget := RuntimeDiagnostics tagBudget.
	^ (budget at: 1) - (budget at: 2)
]

{ #category : #tests }
ConformanceFormerMemberTest >> testAStrangerSeesOneRoundAtATime [
	"§4.13.5, §4.14.2, §3.4.1: any process may read the objects of a shared region that are not lent. While the
	manager divides them anew, no transaction sees one object as it was more than one round before
	another: a read of an object doesn't outlive the loan of a subregion that the object has joined since."
	| region objects shared flag counts strangers |
	region := SharedRegion create.
	objects := self objects: 8 in: region.
	shared := objects asReadOnlyCopy.
	flag := self newFlag.
	counts := SharedStorage size: 2 initial: 0.
	strangers := [ ConformanceFormerMemberTest lookAt: shared until: flag countingIn: counts ] future.
	self divide: objects anewIn: region control rounds: 60.
	flag at: 1 put: 1.
	strangers value.
	self assert: 0 equals: (counts at: 1).
	self assert: (counts at: 2) > 0
]
