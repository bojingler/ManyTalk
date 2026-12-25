"The actor of ArrayLiteralTest: it answers what a message brought it, and whether that is == to the
literal its own method holds."
Class {
	#name : #ConformanceLiteralActor,
	#superclass : #IdentityObject,
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceLiteralActor class >> newActorBehaviour: anObject [
	^ self new
]

{ #category : #literals }
ConformanceLiteralActor class >> pairs [
	"A literal of a method of its own, compared with the literals other methods hold."
	^ #((1 one) (2 'two' $2) #[3 4] nil true)
]

{ #category : #messages }
ConformanceLiteralActor >> answer: anObject [
	^ anObject
]

{ #category : #messages }
ConformanceLiteralActor >> isPairs: anObject [
	^ anObject == #((1 one) (2 'two' $2) #[3 4] nil true)
]
