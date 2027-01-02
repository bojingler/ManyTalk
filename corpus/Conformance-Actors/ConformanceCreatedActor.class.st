"Fixture of ConformanceActorCreationTest (§15.12): an object that becomes the receiver of an actor's turns, by transfer or from an initializer. cell is
a shared storage of three: 1, how many message turns have run; 2, whether the initializer has begun; 3, whether it may go on."
Class {
	#name : #ConformanceCreatedActor,
	#superclass : #IdentityObject,
	#instVars : [ 'cell', 'notes' ],
	#category : 'Conformance-Actors'
}

{ #category : #'instance creation' }
ConformanceCreatedActor class >> on: aSharedStorage [
	^ self basicNew setCell: aSharedStorage
]

{ #category : #'instance creation' }
ConformanceCreatedActor class >> newCell [
	^ SharedStorage size: 3 initial: 0
]

{ #category : #initializers }
ConformanceCreatedActor class >> plain [
	"An initializer without a cancellation point of its own."
	^ [ :cell | cell at: 2 put: 1. ConformanceCreatedActor on: cell ] asSafeCallable
]

{ #category : #initializers }
ConformanceCreatedActor class >> waiting [
	"Waits at a cancellation point, and nothing ends that wait for an hour."
	^ [ :cell :unit | cell at: 2 put: 1. SystemClock sleepMillis: 3600000. ConformanceCreatedActor on: cell ] asSafeCallable
]

{ #category : #initializers }
ConformanceCreatedActor class >> inACleanup [
	"Reads the third cell in a cleanup block until it is 1."
	^ [ :cell |
		[ cell at: 2 put: 1 ] ensure: [ [ (cell at: 3) = 1 ] whileFalse: [ Processor yield ] ].
		ConformanceCreatedActor on: cell ] asSafeCallable
]

{ #category : #initializers }
ConformanceCreatedActor class >> inACleanupThatFails [
	^ [ :cell |
		[ cell at: 2 put: 1 ] ensure: [ [ (cell at: 3) = 1 ] whileFalse: [ Processor yield ]. Error signal: 'the cleanup' ].
		ConformanceCreatedActor on: cell ] asSafeCallable
]

{ #category : #initializers }
ConformanceCreatedActor class >> waitingWithACleanupThatFails [
	^ [ :cell |
		[ cell at: 2 put: 1. SystemClock sleepMillis: 3600000 ] ensure: [ Error signal: 'the cleanup' ].
		ConformanceCreatedActor on: cell ] asSafeCallable
]

{ #category : #initializers }
ConformanceCreatedActor class >> failingOnceTold [
	"Takes a transfer argument as well, and fails."
	^ [ :cell :argument |
		argument root at: 1 put: #mine.
		cell at: 2 put: 1.
		[ (cell at: 3) = 1 ] whileFalse: [ Processor yield ].
		Error signal: 'the initializer' ] asSafeCallable
]

{ #category : #initialization }
ConformanceCreatedActor >> setCell: aSharedStorage [
	cell := aSharedStorage.
	notes := OrderedCollection new
]

{ #category : #turns }
ConformanceCreatedActor >> note: anObject [
	"Answers how many turns have run, this one included."
	notes add: anObject.
	cell at: 1 put: (cell at: 1) + 1.
	^ cell at: 1
]

{ #category : #turns }
ConformanceCreatedActor >> noteInACleanup: anObject [
	"note:, in a turn that then reads the third cell in a cleanup block until it is 1."
	^ [ self note: anObject ] ensure: [ [ (cell at: 3) = 1 ] whileFalse: [ Processor yield ] ]
]

{ #category : #turns }
ConformanceCreatedActor >> writerOfMyTurn [
	"Who changes code in this turn, and in a child of it."
	^ { ChangeJournal writer. [ ChangeJournal writer ] future value } asLiteralArray
]

{ #category : #turns }
ConformanceCreatedActor >> dissolveMyUnit [
	"Whether I lie in a unit, and then a new member of its region."
	| region was |
	region := OwnedRegion containing: self.
	was := region isSealed.
	region unit unseal.
	notes := region allocateDuring: [ OrderedCollection with: #member ].
	^ { was. region isSealed. notes first } asLiteralArray
]
