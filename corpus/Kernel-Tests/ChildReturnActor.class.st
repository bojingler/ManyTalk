"Fixture of ChildReturnTest: an actor whose turns return from nested blocks. A turn runs a method of
its behaviour, which is the home of the blocks made in it, so a ^ in them answers the request; a
child that the turn starts has no home for one."
Class {
	#name : #ChildReturnActor,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
ChildReturnActor class >> newActorBehaviour: anObject [
	"The initializer returns from a nested block as well."
	#(1 2) do: [ :x | ^ self new ].
	^ nil
]

{ #category : #requests }
ChildReturnActor >> returnFromDo [
	#(1 2) do: [ :x | ^ 5 ].
	^ 6
]

{ #category : #requests }
ChildReturnActor >> returnFromHandler [
	[ Error signal ] on: Error do: [ :e | ^ 5 ].
	^ 6
]

{ #category : #requests }
ChildReturnActor >> returnFromCleanup [
	[ 1 ] ensure: [ ^ 5 ].
	^ 6
]

{ #category : #requests }
ChildReturnActor >> returnFromAChild [
	"The home of the child's blocks is this turn's method, in another process than the child's."
	^ [ #(1 2) do: [ :x | ^ 5 ]. 6 ] future value
]
