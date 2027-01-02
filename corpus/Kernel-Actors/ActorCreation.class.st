"What the creation of an actor answers (spec §15.12.1): Actor createFrom: and Actor createWith:arguments:.

- reference: the ActorReference, for everybody.
- control: the ActorControl, for the process that has created the actor.
- initialization: a Future that completes with the reference once the actor has a receiver. It fails if the initializer does, and is
  cancelled if the actor is terminated before. For an actor that starts from a unit it is complete at once. A later termination doesn't
  change it.

I am an object of the creator's own storage, whatever allocation domain it has selected: control belongs to it and lies in no shared region.
Whoever shall send to the actor needs the reference alone."
Class {
	#name : #ActorCreation,
	#superclass : #IdentityObject,
	#instVars : [ 'reference', 'control', 'initialization' ],
	#category : 'Kernel-Actors'
}

{ #category : #'instance creation' }
ActorCreation class >> new [
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
ActorCreation class >> forTheCreator [
	"One that can take its parts whatever is selected. It is made before the actor: nothing that can be refused comes after that."
	^ AllocationDomain workingDuring: [ self basicNew ]
]

{ #category : #'actor behaviour' }
ActorCreation class >> newActorBehaviour: aPair [
	"The initialization turn of Actor createWith:arguments:, and of Actor spawn: with a safe callable. aPair holds the initializer and its
	arguments."
	^ (aPair at: 1) valueWithArguments: (aPair at: 2)
]

{ #category : #initialization }
ActorCreation >> setParts: anArray [
	"What the runtime has established in one step."
	reference := anArray at: 1.
	control := anArray at: 2.
	initialization := anArray at: 3
]

{ #category : #accessing }
ActorCreation >> reference [
	^ reference
]

{ #category : #accessing }
ActorCreation >> control [
	^ control
]

{ #category : #accessing }
ActorCreation >> initialization [
	^ initialization
]

{ #category : #printing }
ActorCreation >> printOn: aStream [
	aStream nextPutAll: 'the creation of '; print: reference
]
