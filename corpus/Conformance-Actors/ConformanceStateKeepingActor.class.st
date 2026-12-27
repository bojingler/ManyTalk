"Fixture of ActorCollectionTest (§4.12.4, ""Collection of actors""): an actor behaviour whose receiver
holds one object, the spawn arguments, and on request the reference of another actor. A test looks at
the object through a weak reference of its own process: while the actor is a root the object is held,
and from the actor's termination or collection it is not. A turn can wait on a future and then answer
into a shared cell what the object holds, or count on in the object."
Class {
	#name : #ConformanceStateKeepingActor,
	#superclass : #IdentityObject,
	#instVars : [ 'kept', 'peer' ],
	#category : 'Conformance-Actors'
}

{ #category : #'instance creation' }
ConformanceStateKeepingActor class >> newActorBehaviour: anArray [
	"The init turn: the receiver holds anArray, an object of a shared region."
	^ self new setKept: anArray
]

{ #category : #initialization }
ConformanceStateKeepingActor >> setKept: anArray [
	kept := anArray
]

{ #category : #keeping }
ConformanceStateKeepingActor >> remember: anActorReference [
	"Holds anActorReference in the actor's own state."
	peer := anActorReference
]

{ #category : #waiting }
ConformanceStateKeepingActor >> waitOn: aFuture thenWriteInto: aStorage [
	"A turn that waits on aFuture and then writes the first element of the object it holds into cell 1
	of aStorage."
	aFuture value.
	aStorage at: 1 put: (kept at: 1)
]

{ #category : #counting }
ConformanceStateKeepingActor >> count [
	"Count on in the object and answer the new number."
	kept at: 1 put: (kept at: 1) + 1.
	^ kept at: 1
]

{ #category : #counting }
ConformanceStateKeepingActor >> countInto: aStorage [
	"A turn that lets others run and then counts, into cell 1 of aStorage as well."
	3 timesRepeat: [ Processor yield ].
	aStorage at: 1 put: self count.
	^ aStorage at: 1
]
