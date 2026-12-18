"I am the pending events of a simulated run: each added with the simulated time it is due at, and taken in the order of that time and, at one time, of its arrival — so that a run is a pure function of what was added and when, under both executors. add:at: answers the event's arrival number; next takes the earliest; nextTime peeks at its time; removeAllSuchThat: drops events (a crash's messages in flight, a partition's)."
Class {
	#name : #TesseraEventQueue,
	#superclass : #IdentityObject,
	#instVars : [ 'events', 'arrivals' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraEventQueue class >> new [
	^ self basicNew setUp
]

{ #category : #adding }
TesseraEventQueue >> add: anEvent at: aTime [
	"Insert { time. arrival. event } after every event due at aTime or earlier; answer the arrival number."
	| var index |
	arrivals := arrivals + 1.
	index := events size.
	[ index > 0 and: [ (events at: index) first > aTime ] ] whileTrue: [ index := index - 1 ].
	events add: { aTime. arrivals. anEvent } beforeIndex: index + 1.
	^ arrivals
]

{ #category : #accessing }
TesseraEventQueue >> isEmpty [
	^ events isEmpty
]

{ #category : #taking }
TesseraEventQueue >> next [
	"The earliest event as { time. arrival. event }, removed."
	^ events removeFirst
]

{ #category : #taking }
TesseraEventQueue >> nextTime [
	"The time the earliest event is due at, or nil when none is pending."
	^ events isEmpty ifTrue: [ nil ] ifFalse: [ events first first ]
]

{ #category : #taking }
TesseraEventQueue >> removeAllSuchThat: aBlock [
	"Drop every pending event for which aBlock answers true; answer how many."
	| before |
	before := events size.
	events := (events reject: [ :each | aBlock value: (each at: 3) ]) asOrderedCollection.
	^ before - events size
]

{ #category : #initialization }
TesseraEventQueue >> setUp [
	events := OrderedCollection new.
	arrivals := 0
]

{ #category : #accessing }
TesseraEventQueue >> size [
	^ events size
]

{ #category : #accessing }
TesseraEventQueue >> anySatisfy: aBlock [
	"Whether a pending event satisfies aBlock (TesseraWorld anyPendingEvent:; TM6's slice 6n)."
	^ events anySatisfy: [ :each | aBlock value: (each at: 3) ]
]
