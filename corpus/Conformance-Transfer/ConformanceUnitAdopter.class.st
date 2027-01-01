"Fixture of ConformanceTransferArgumentTest (§15.11): an actor that receives units in transfer arguments, keeps the last argument and counts
its messages."
Class {
	#name : #ConformanceUnitAdopter,
	#superclass : #IdentityObject,
	#instVars : [ 'argument', 'count' ],
	#category : 'Conformance-Transfer'
}

{ #category : #turns }
ConformanceUnitAdopter >> adopt: anArgument [
	argument := anArgument.
	count := self count + 1
]

{ #category : #turns }
ConformanceUnitAdopter >> adoptBoth: anArgument and: anotherArgument [
	"Answers the first slot of each root."
	self adopt: anArgument.
	^ { anArgument root at: 1. anotherArgument root at: 1 } asLiteralArray
]

{ #category : #turns }
ConformanceUnitAdopter >> adoptFrom: anArray at: index [
	"The argument lies in an Array or a value."
	self adopt: (anArray at: index).
	^ argument root at: 1
]

{ #category : #turns }
ConformanceUnitAdopter >> adopt: anArgument with: aMember [
	"aMember lies in the unit. Answers what it is once I have written into it, and whether it is what the root holds."
	self adopt: anArgument.
	aMember at: 1 put: #written.
	^ { aMember at: 1. aMember == (anArgument root at: 2) } asLiteralArray
]

{ #category : #turns }
ConformanceUnitAdopter >> take: anObject [
	"Something that is no argument of mine."
	count := self count + 1
]

{ #category : #turns }
ConformanceUnitAdopter >> dissolveAndExtend [
	"What the unit's region lets its owner do: first a refusal, then the unit dissolved, and a new member."
	| region sealed member |
	region := argument region.
	sealed := [ region allocateDuring: [ Array new: 1 ]. #allocated ] on: RegionSealed do: [ :e | e return: #sealed ].
	argument unit unseal.
	member := region allocateDuring: [ Array with: 9 ].
	argument root at: 1 put: member.
	^ { sealed. region unit. (OwnedRegion containing: member) descriptor == region descriptor. argument state } asLiteralArray
]

{ #category : #turns }
ConformanceUnitAdopter >> first [
	^ argument root at: 1
]

{ #category : #turns }
ConformanceUnitAdopter >> dissolve [
	argument unit unseal
]

{ #category : #turns }
ConformanceUnitAdopter >> answerAnArgument [
	"A reply that cannot cross."
	| region |
	region := OwnedRegion create.
	argument := TransferArgument
		root: (region allocateDuring: [ Array with: #mine ])
		unit: (TransferUnit define: region).
	^ argument
]

{ #category : #turns }
ConformanceUnitAdopter >> offerTo: anActorReference [
	"The argument that I have, or a new one for its unit, once more. Answers the name of what refuses it, or #accepted."
	^ [ anActorReference send: #adopt: with: argument. #accepted ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #turns }
ConformanceUnitAdopter >> offerMyUnitToMyself [
	^ [ Actor current send: #adopt: with: (TransferArgument root: argument root unit: argument unit). #accepted ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #turns }
ConformanceUnitAdopter >> count [
	"How many messages have brought me something."
	^ count ifNil: [ 0 ]
]

{ #category : #turns }
ConformanceUnitAdopter >> state [
	^ argument state
]
