"What a shared storage's control does with ranges of the slots (§4.14.1; ADR-018's amendment on the
ranges of a shared storage), beyond the rows of §34.3 (ConformanceSharedStorageRangesTest): the
descriptor and what it does not show, the end of a registration, what a loan of the whole storage
forbids, a transaction, the manager that is an actor (§4.14.4), and the refusal to lend a range."
Class {
	#name : #SharedStorageRangeTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tasks }
SharedStorageRangeTest class >> waitFor: anInteger in: aFlag [
	"Yield until cell 1 of aFlag is at least anInteger."
	[ (aFlag at: 1) < anInteger ] whileTrue: [ Processor yield ]
]

{ #category : #tasks }
SharedStorageRangeTest class >> errorOf: aBlock [
	"#ok, or the class name of the Error that aBlock signals."
	^ [ aBlock value. #ok ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #tests }
SharedStorageRangeTest >> testARangeShowsNeitherItsStorageNorARegion [
	"§4.11.2, §7.5: the descriptor of a range gives its kind, its first slot and its length. It
	crosses into a future, which has no access by it."
	| control range |
	control := SharedStorage managedSize: 4 initial: 7.
	range := control registerRangeFrom: 2 length: 3.
	self assert: #range equals: range kind.
	self assert: range isRange.
	self deny: range isSharedStorage.
	self deny: range isTemporary.
	self assert: 2 equals: range first.
	self assert: 3 equals: range length.
	self assert: range region isNil.
	self assert: range target isNil.
	self assert: range parts isNil.
	self assert: range isValid.
	self assert: { #range. 2. nil. true }
		equals: [ (Array with: range kind with: range first with: range target with: range isValid) asReadOnlyCopy ] future value asArray
]

{ #category : #tests }
SharedStorageRangeTest >> testReflectionFindsNoStorageInADescriptor [
	"The object that holds the slots of a shared storage is the runtime's own. A walk over every slot
	that instVarAt: and basicAt: read, as a serializer makes it, meets plain values, a region's
	descriptor and the lent object, and ends at basicSize: the slot behind it is refused."
	| control region array descriptors |
	control := SharedStorage managedSize: 3 initial: 0.
	region := OwnedRegion create.
	array := region allocateDuring: [ Array new: 3 ].
	descriptors := {
		control registerRangeFrom: 1 length: 2.
		(control registerDisjointRanges: #( #(3 1) )) first.
		region registerRangeOf: array from: 1 length: 2.
		region control wholeRegionFootprint }.
	descriptors do: [ :each |
		| found |
		found := OrderedCollection new.
		1 to: each class allInstanceVariableNames size do: [ :index | found add: (each instVarAt: index) ].
		1 to: each basicSize do: [ :index | found add: (each basicAt: index) ].
		self assert: 8 equals: found size.
		self assert: (found allSatisfy: [ :value |
			value isNil or: [ value isInteger or: [ value isSymbol
				or: [ value == array or: [ value == region descriptor ] ] ] ] ]).
		self should: [ each basicAt: each basicSize + 1 ] raise: Error.
		self should: [ each basicAt: each basicSize + 1 put: 1 ] raise: Error ].
	"The footprint of the whole storage shows its reference, and no more than that."
	self assert: 2 equals: control footprint basicSize.
	self should: [ control footprint basicAt: 3 ] raise: Error
]

{ #category : #tests }
SharedStorageRangeTest >> testADescriptorIsKnownWhateverItsClassIsCalled [
	"What the runtime has made stays what it is when a program binds the global FootprintDescriptor to
	something else, or removes it: the slot behind basicSize is refused to read and to write, and the
	registrations go on."
	| control range class |
	control := SharedStorage managedSize: 3 initial: 7.
	range := control registerRangeFrom: 1 length: 2.
	class := Smalltalk at: #FootprintDescriptor.
	{
		[ Smalltalk at: #FootprintDescriptor put: Object ].
		[ Smalltalk removeKey: #FootprintDescriptor ] } do: [ :change |
			[
				change value.
				self assert: 2 equals: range basicSize.
				self should: [ range basicAt: 3 ] raise: Error.
				self should: [ range basicAt: 3 put: nil ] raise: Error.
				self assert: range isValid.
				self should: [ control registerRangeFrom: 2 length: 1 ] raise: InvalidFootprint.
				control unregister: (control registerRangeFrom: 3 length: 1).
				self assert: class equals: (control registeredFootprints first) class ]
					ensure: [ Smalltalk at: #FootprintDescriptor put: class ] ].
	self assert: 1 equals: control registeredFootprints size
]

{ #category : #tests }
SharedStorageRangeTest >> testUnregisteringEndsOneRegistrationAndNothingElse [
	"§4.13.5: the slots keep their contents and the other ranges stay registered. The slots can be
	registered again. What is no valid registration of this storage is InvalidFootprint."
	| control other region halves again |
	control := SharedStorage managedSize: 4 initial: 0.
	other := SharedStorage managedSize: 4 initial: 0.
	region := OwnedRegion create.
	control readWrite at: 1 put: 5.
	halves := control registerDisjointRanges: #( #(1 2) #(3 2) ).
	self assert: (control unregister: halves first) == control.
	self deny: halves first isValid.
	self assert: (halves at: 2) isValid.
	self assert: 1 equals: control registeredFootprints size.
	self assert: 5 equals: (control readOnly at: 1).
	{
		halves first.
		control footprint.
		other registerRangeFrom: 3 length: 2.
		region registerRangeOf: (region allocateDuring: [ Array new: 4 ]) from: 1 length: 2.
		nil.
		#(1 2) } do: [ :each | self should: [ control unregister: each ] raise: InvalidFootprint ].
	self should: [ region unregister: (halves at: 2) ] raise: InvalidFootprint.
	self assert: (halves at: 2) isValid.
	again := control registerRangeFrom: 1 length: 2.
	self assert: again isValid.
	self deny: halves first isValid.
	self should: [ control registerRangeFrom: 2 length: 1 ] raise: InvalidFootprint
]

{ #category : #tests }
SharedStorageRangeTest >> testManyRegistrationsEndAndBegin [
	"The control's list keeps the order of the registrations while ranges end and new ones begin, and
	an overlap is found among all that are valid."
	| control ranges |
	control := SharedStorage managedSize: 100 initial: 0.
	ranges := OrderedCollection new.
	1 to: 40 do: [ :i | ranges add: (control registerRangeFrom: i * 2 - 1 length: 2) ].
	1 to: 3 do: [ :round |
		1 to: 40 by: 2 do: [ :i |
			control unregister: (ranges at: i).
			ranges at: i put: (control registerRangeFrom: i * 2 - 1 length: 2).
			self should: [ control registerRangeFrom: i * 2 length: 2 ] raise: InvalidFootprint ] ].
	self assert: 40 equals: control registeredFootprints size.
	self assert: (ranges allSatisfy: [ :each | each isValid ]).
	"Those that stayed come first, then those of the last round."
	self assert: 3 equals: control registeredFootprints first first.
	self assert: 79 equals: (control registeredFootprints at: 20) first.
	self assert: 1 equals: (control registeredFootprints at: 21) first.
	self assert: 77 equals: (control registeredFootprints at: 40) first
]

{ #category : #tests }
SharedStorageRangeTest >> testWhatIsNoRangeIsNotRegistered [
	"§4.13.3: bounds, wrong arguments and specifications that are none, each InvalidFootprint."
	| control |
	control := SharedStorage managedSize: 4 initial: 0.
	{
		[ control registerRangeFrom: 0 length: 1 ].
		[ control registerRangeFrom: 1 length: 5 ].
		[ control registerRangeFrom: 5 length: 1 ].
		[ control registerRangeFrom: 6 length: 0 ].
		[ control registerRangeFrom: 2 length: -1 ].
		[ control registerRangeFrom: SmallInteger maxVal length: SmallInteger maxVal ].
		[ control registerRangeFrom: 1 length: (2 raisedTo: 70) ].
		[ control registerRangeFrom: nil length: 1 ].
		[ control registerDisjointRanges: nil ].
		[ control registerDisjointRanges: #(1 2) ].
		[ control registerDisjointRanges: #( #(1) ) ].
		[ control registerDisjointRanges: #( #(1 2 3) ) ].
		[ control registerDisjointRanges: { 1 -> 2 } ].
		[ control registerDisjointRanges: #( #(1 #two) ) ] }
		do: [ :each | self should: each raise: InvalidFootprint ].
	self assert: control registeredFootprints isEmpty.
	self assert: (control registerDisjointRanges: #()) isEmpty.
	self assert: (control registerRangeFrom: 5 length: 0) isValid.
	self assert: (control registerRangeFrom: 1 length: 4) isValid
]

{ #category : #tests }
SharedStorageRangeTest >> testALoanOfTheWholeStorageForbidsARegistration [
	"§4.13.3: a range contains no slot that a live ordinary borrow covers when it is registered, else
	BorrowConflict and nothing changes; an empty range contains none. A range that was registered
	before the storage was lent stays, and unregistering it is no concern of a loan that does not
	depend on it (§4.13.5)."
	| control |
	control := SharedStorage managedSize: 4 initial: 0.
	#(exclusive readOnly) do: [ :mode |
		| before flag footprint answers |
		before := control registerRangeFrom: 1 length: 1.
		flag := SharedStorage size: 1 initial: 0.
		footprint := control footprint.
		answers := TaskScope run: [ :scope |
			| seen |
			scope
				fork: [ flag at: 1 put: 1. SharedStorageRangeTest waitFor: 2 in: flag. #done ]
				under: (mode == #exclusive
					ifTrue: [ BorrowRequest exclusive: footprint ]
					ifFalse: [ BorrowRequest readOnly: footprint ]).
			SharedStorageRangeTest waitFor: 1 in: flag.
			seen := {
				SharedStorageRangeTest errorOf: [ control registerRangeFrom: 2 length: 1 ].
				SharedStorageRangeTest errorOf: [ control registerDisjointRanges: #( #(4 0) #(2 1) ) ].
				"A loan of a slot is the reason before an overlap."
				SharedStorageRangeTest errorOf: [ control registerRangeFrom: 1 length: 2 ].
				control registeredFootprints size.
				SharedStorageRangeTest errorOf: [ control unregister: (control registerRangeFrom: 3 length: 0) ].
				SharedStorageRangeTest errorOf: [ control unregister: before ].
				control registeredFootprints size }.
			flag at: 1 put: 2.
			scope join.
			seen ].
		self assert: { #BorrowConflict. #BorrowConflict. #BorrowConflict. 1. #ok. #ok. 0 } equals: answers.
		control unregister: (control registerRangeFrom: 2 length: 1) ]
]

{ #category : #tests }
SharedStorageRangeTest >> testARangeOfAnObjectIsRegisteredBesideALentOne [
	"§4.13.3, the same rule for the ranges of an object in a region: only the slots of the range itself
	count. While the first two slots are lent, the third is registered; one of the two is
	BorrowConflict, alone and in a batch, which then registers nothing."
	| region array flag lent answers |
	region := OwnedRegion create.
	array := region allocateDuring: [ Array new: 4 ].
	flag := SharedStorage size: 1 initial: 0.
	lent := region registerRangeOf: array from: 1 length: 2.
	answers := TaskScope run: [ :scope |
		| seen |
		scope
			fork: [ flag at: 1 put: 1. SharedStorageRangeTest waitFor: 2 in: flag. array at: 1 put: #lent. #done ]
			under: (BorrowRequest exclusive: lent).
		SharedStorageRangeTest waitFor: 1 in: flag.
		seen := {
			SharedStorageRangeTest errorOf: [ region registerRangeOf: array from: 2 length: 2 ].
			SharedStorageRangeTest errorOf: [ region registerDisjointRanges: { { array. 4. 1 }. { array. 2. 1 } } ].
			region registeredFootprints size.
			SharedStorageRangeTest errorOf: [ region registerRangeOf: array from: 3 length: 1 ].
			SharedStorageRangeTest errorOf: [ region registerDisjointRanges: { { array. 4. 1 }. { array. 1. 0 } } ].
			region registeredFootprints size }.
		flag at: 1 put: 2.
		scope join.
		seen ].
	self assert: { #BorrowConflict. #BorrowConflict. 1. #ok. #ok. 4 } equals: answers.
	self assert: lent isValid.
	self assert: #lent equals: (array at: 1)
]

{ #category : #tests }
SharedStorageRangeTest >> testARangeIsNotLentYet [
	"A borrow lends the whole storage by control footprint. A range is refused as a footprint before
	any child exists, alone and as a part of a union, and stays registered."
	| control range |
	control := SharedStorage managedSize: 2 initial: 0.
	range := control registerRangeFrom: 1 length: 1.
	#(exclusive: readOnly:) do: [ :mode |
		| message |
		message := TaskScope run: [ :scope |
			[ scope fork: [ 1 ] under: (BorrowRequest perform: mode with: range). 'admitted' ]
				on: InvalidFootprint do: [ :e | e return: e messageText ] ].
		self assert: (message includesSubstring: 'lent as a whole') ].
	self should: [ FootprintDescriptor unionOf: { range } ] raise: InvalidFootprint.
	self assert: range isValid.
	self assert: 1 equals: control registeredFootprints size
]

{ #category : #tests }
SharedStorageRangeTest >> testRegistrationIsForbiddenInATransaction [
	"§4.13.3, §4.13.5: TransactionEffectError, and nothing changes. The manager may look."
	| control range |
	control := SharedStorage managedSize: 4 initial: 0.
	range := control registerRangeFrom: 1 length: 1.
	{
		[ control registerRangeFrom: 2 length: 1 ].
		[ control registerDisjointRanges: #( #(2 1) ) ].
		[ control unregister: range ] }
		do: [ :each | self should: [ Transaction atomic: each ] raise: TransactionEffectError ].
	self assert: 1 equals: (Transaction atomic: [ control registeredFootprints size ]).
	self assert: range isValid
]

{ #category : #tests }
SharedStorageRangeTest >> testTheSpecificationsAreReadWithTheSendersAuthority [
	"§4.11.4, §4.15.6: while a child has the Array of the specifications, or one of them, under an
	exclusive borrow, the registration is AccessSuspended, as at: is, and nothing is registered."
	#(1 2) do: [ :which |
		| control region specification specifications array flag footprint answers |
		control := SharedStorage managedSize: 4 initial: 0.
		region := OwnedRegion create.
		specification := region allocateDuring: [ Array with: 1 with: 2 ].
		specifications := region allocateDuring: [ Array with: specification ].
		array := which = 1 ifTrue: [ specification ] ifFalse: [ specifications ].
		flag := SharedStorage size: 1 initial: 0.
		footprint := region registerRangeOf: array from: 1 length: 1.
		answers := TaskScope run: [ :scope |
			| seen |
			scope
				fork: [ flag at: 1 put: 1. SharedStorageRangeTest waitFor: 2 in: flag. array at: 1 put: nil. #done ]
				under: (BorrowRequest exclusive: footprint).
			SharedStorageRangeTest waitFor: 1 in: flag.
			seen := SharedStorageRangeTest errorOf: [ control registerDisjointRanges: specifications ].
			flag at: 1 put: 2.
			scope join.
			seen ].
		self assert: #AccessSuspended equals: answers.
		self should: [ control registerDisjointRanges: specifications ] raise: InvalidFootprint.
		self assert: control registeredFootprints isEmpty ]
]

{ #category : #tests }
SharedStorageRangeTest >> testAnActorManagesItsStorageInEveryTurn [
	"§4.14.4: 'The creating process or actor domain owns the management capability.' A storage made in
	one turn is managed in the next: its references, its footprint, its registrations, a loan. What is
	registered in one turn is unregistered in another."
	| actor shared |
	actor := (Actor spawn: SharedStorageManagerFixture) reference.
	shared := (actor request: #makeStorage) value.
	self assert: 3 equals: shared size.
	self assert: 3 equals: (actor request: #referenceSize) value.
	self assert: 12 equals: (actor request: #registerTwo) value.
	self assert: 2 equals: (actor request: #registeredCount) value.
	self assert: #lent equals: (actor request: #lendWhole) value.
	self assert: #lent equals: (shared at: 1).
	self assert: 1 equals: (actor request: #unregisterFirst) value
]
