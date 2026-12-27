"Fixture of mt-interp's executor.rs: an actor behaviour that manages two shared storages, which the test gives one
identity hash. Each check answers whether the two are kept apart."
Class {
	#name : #SharedStorageTwinFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'one', 'two', 'weak' ],
	#category : 'Kernel-Tests'
}

{ #category : #turns }
SharedStorageTwinFixture >> makeBoth [
	one := SharedStorage managedSize: 3 initial: 1.
	two := SharedStorage managedSize: 3 initial: 2.
	^ 0
]

{ #category : #turns }
SharedStorageTwinFixture >> askOneFirst: aBoolean [
	"The footprints of the whole are asked for in this order, ten times."
	10 timesRepeat: [
		aBoolean ifTrue: [ one footprint ].
		two footprint.
		one footprint ].
	^ 0
]

{ #category : #turns }
SharedStorageTwinFixture >> dropOne [
	"The storage one goes with this turn, and a descriptor of the whole is held weakly alone. 0 if that one is valid."
	weak := WeakArray with: one footprint.
	one := nil.
	^ weak first isValid ifTrue: [ 0 ] ifFalse: [ 1 ]
]

{ #category : #turns }
SharedStorageTwinFixture >> renewOne [
	"0 if a collection has taken the descriptor that dropOne left, and with it the storage."
	one := SharedStorage managedSize: 3 initial: 1.
	^ weak first isNil ifTrue: [ 0 ] ifFalse: [ 1 ]
]

{ #category : #turns }
SharedStorageTwinFixture >> wrongAnswers [
	"How many of my checks fail."
	^ {
		self wholesAreApart.
		self wholesAreLentInOnePlan.
		self unionsAreLentInOnePlan.
		self rangesEndApart } inject: 0 into: [ :wrong :right | right ifTrue: [ wrong ] ifFalse: [ wrong + 1 ] ]
]

{ #category : #checks }
SharedStorageTwinFixture >> wholesAreApart [
	"Two valid descriptors, which differ, each of its own storage, and which no union takes together."
	| first second both |
	first := one footprint.
	second := two footprint.
	both := Set withAll: { first. second }.
	^ first isValid and: [ second isValid and: [ first ~= second and: [ both size = 2 and: [
		(first target at: 1) = 1 and: [ (second target at: 1) = 2 and: [
			({ { first. second }. { second. first } } allSatisfy: [ :parts |
				[ FootprintDescriptor unionOf: parts. false ] on: InvalidFootprint do: [ :e | e return: true ] ]) ] ] ] ] ] ]
]

{ #category : #checks }
SharedStorageTwinFixture >> write: aBlock lending: footprints [
	"Each of two children writes slot 2 of its storage, and gets its own."
	| storages |
	storages := { one readWrite. two readWrite } asReadOnlyCopy.
	#(1 2) parallelDo: [ :i | (storages at: i) at: 2 put: i * 10 ] under: (BorrowRequest exclusiveEach: footprints).
	^ ((storages at: 1) at: 2) = 10 and: [ ((storages at: 2) at: 2) = 20 and: aBlock ]
]

{ #category : #checks }
SharedStorageTwinFixture >> wholesAreLentInOnePlan [
	^ self write: [ true ] lending: { one footprint. two footprint }
]

{ #category : #checks }
SharedStorageTwinFixture >> unionsAreLentInOnePlan [
	"Each whole with an empty range, so that the plan is asked for empty footprints that it names twice."
	| empty |
	empty := { one registerRangeFrom: 1 length: 0. two registerRangeFrom: 1 length: 0 }.
	^ self
		write: [ one unregister: (empty at: 1). two unregister: (empty at: 2). true ]
		lending: {
			FootprintDescriptor unionOf: { one footprint. empty at: 1 }.
			FootprintDescriptor unionOf: { empty at: 2. two footprint } }
]

{ #category : #checks }
SharedStorageTwinFixture >> rangesEndApart [
	"The same slots registered in both. The end of the one leaves the other valid, listed and lent."
	^ { { one. two }. { two. one } } allSatisfy: [ :pair |
		| ended lives ranges faults |
		ended := pair at: 1.
		lives := pair at: 2.
		ranges := { ended registerRangeFrom: 2 length: 1. lives registerRangeFrom: 2 length: 1 }.
		faults := [ :footprint |
			[ #(1) parallelDo: [ :i | i ] under: (BorrowRequest exclusiveEach: { footprint }). #none ]
				on: InvalidFootprint
				do: [ :e | e return: #InvalidFootprint ] ].
		ended unregister: (ranges at: 1).
		((ranges at: 1) isValid not and: [ (ranges at: 2) isValid
			and: [ ended registeredFootprints isEmpty
			and: [ lives registeredFootprints size = 1
			and: [ (faults value: (ranges at: 1)) == #InvalidFootprint
			and: [ (faults value: (ranges at: 2)) == #none
			and: [ ended footprint isValid and: [ lives footprint isValid ] ] ] ] ] ] ])
				and: [ lives unregister: (ranges at: 2). true ] ]
]
