"Fixture of ConformanceCrossingUnitsTest (§15.11.3): an actor that receives units which refer to each other. The root of each has its
name, what it refers to, and something more."
Class {
	#name : #ConformanceUnitsReader,
	#superclass : #IdentityObject,
	#instVars : [ 'arguments', 'kept' ],
	#category : 'Conformance-Transfer'
}

{ #category : #turns }
ConformanceUnitsReader >> take: anArray [
	arguments := anArray
]

{ #category : #turns }
ConformanceUnitsReader >> take: anArgument and: anotherArgument [
	"Answers the names from the first root on."
	self take: { anArgument. anotherArgument }.
	^ self namesFrom: 1
]

{ #category : #turns }
ConformanceUnitsReader >> keep: anArgument [
	kept := anArgument
]

{ #category : #turns }
ConformanceUnitsReader >> keptNames [
	^ { kept root at: 1. (kept root at: 2) at: 1 } asLiteralArray
]

{ #category : #turns }
ConformanceUnitsReader >> namesFrom: index [
	"Four names: from that root along what each refers to."
	^ self names: 4 from: (arguments at: index) root
]

{ #category : #turns }
ConformanceUnitsReader >> names: count from: aRoot [
	| var at |
	at := aRoot.
	^ ((1 to: count) collect: [ :i | | name | name := at at: 1. at := at at: 2. name ]) asLiteralArray
]

{ #category : #turns }
ConformanceUnitsReader >> ringFrom: index through: anArray [
	self take: anArray.
	^ self namesFrom: index
]

{ #category : #turns }
ConformanceUnitsReader >> secondNameIn: anArgument and: anotherArgument at: index [
	"Of the root at index, a value: the name of what it refers to. I write there too."
	self take: { anArgument. anotherArgument }.
	((arguments at: index) root at: 2) at: 3 put: #written.
	^ ((arguments at: index) root at: 2) at: 1
]

{ #category : #turns }
ConformanceUnitsReader >> thirdOf: anArgument and: anotherArgument at: index [
	self take: { anArgument. anotherArgument }.
	^ ((arguments at: index) root at: 3) at: 1
]

{ #category : #turns }
ConformanceUnitsReader >> heldIn: anArgument and: anotherArgument at: index [
	"What the root at index refers to; then what the two weak references of the other designate: nothing, and the first root."
	| one two |
	self take: { anArgument. anotherArgument }.
	one := (arguments at: index) root.
	two := (arguments at: 3 - index) root.
	^ { (one at: 2) at: 1. (two at: 2) at: 1. ((two at: 3) at: 1) == one } asLiteralArray
]

{ #category : #turns }
ConformanceUnitsReader >> weaklyInTheThird: anArgument and: anotherArgument [
	"What the weak references in the third slots designate."
	self take: { anArgument. anotherArgument }.
	^ (arguments collect: [ :each | (each root at: 3) at: 1 ]) asLiteralArray
]

{ #category : #turns }
ConformanceUnitsReader >> take: anArgument and: anotherArgument registrations: descriptors [
	"A range and a subregion for each unit: whether the one is valid, and how many parts the other has."
	self take: { anArgument. anotherArgument }.
	^ ((1 to: descriptors size) collect: [ :i |
		i odd ifTrue: [ (descriptors at: i) isValid ] ifFalse: [ (descriptors at: i) parts size ] ]) asLiteralArray
]

{ #category : #turns }
ConformanceUnitsReader >> spoilAt: index thenPassOnTo: anActorReference [
	"The member in the third slot of the root at index refers to storage of mine now, and the root no longer to it."
	((arguments at: index) root at: 3) at: 1 put: OrderedCollection new.
	(arguments at: index) root at: 3 put: nil.
	^ self passOnTo: anActorReference
]

{ #category : #turns }
ConformanceUnitsReader >> passOnTo: anActorReference [
	"Try to pass the units on. Answers #accepted, or the name of what refuses them."
	^ [ anActorReference
			send: #take:and:
			withArguments: (arguments collect: [ :each | TransferArgument root: each root unit: each unit ]).
		#accepted ]
			on: Error
			do: [ :e | e return: e class name asSymbol ]
]

{ #category : #turns }
ConformanceUnitsReader >> burden: index thenPassOnTo: anActorReference [
	"The member in the third slot of the root at index refers to storage of mine now, and stays where it is."
	((arguments at: index) root at: 3) at: 1 put: OrderedCollection new.
	^ self passOnTo: anActorReference
]

{ #category : #turns }
ConformanceUnitsReader >> unburden: index [
	((arguments at: index) root at: 3) at: 1 put: nil
]

{ #category : #turns }
ConformanceUnitsReader >> spoilAndPassOnAt: place withOneOfMineTo: anActorReference [
	"The member in the third slot of what I have received refers to storage of mine now, and the root no longer to it."
	| root |
	root := (arguments at: 1) root.
	(root at: 3) at: 1 put: OrderedCollection new.
	root at: 3 put: nil.
	^ self passOnAt: place withOneOfMineTo: anActorReference
]

{ #category : #turns }
ConformanceUnitsReader >> passOnAt: place withOneOfMineTo: anActorReference [
	"Try to pass on what I have received, as the argument at place, with a new unit that it refers to and that refers to it."
	| region mine received both |
	received := arguments at: 1.
	region := OwnedRegion create.
	mine := region allocateDuring: [ Array with: #mine with: received root with: nil ].
	received root at: 2 put: mine.
	both := Array new: 2.
	both at: place put: (TransferArgument root: received root unit: received unit).
	both at: 3 - place put: (TransferArgument root: mine unit: (TransferUnit define: region)).
	^ [ anActorReference send: #take:and: withArguments: both. #accepted ] on: Error do: [ :e | e return: e class name asSymbol ]
]
