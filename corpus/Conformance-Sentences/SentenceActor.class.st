"A fixture of SentenceTest's subclasses: an actor."
Class {
	#name : #SentenceActor,
	#superclass : #IdentityObject,
	#instVars : [ 'n', 'log' ],
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentenceActor >> n [
	^ n
]

{ #category : #accessing }
SentenceActor >> setLog: x [
	log := x. n := 0
]

{ #category : #accessing }
SentenceActor >> add: x [
	n := n + x. ^ n
]

{ #category : #accessing }
SentenceActor >> addAndFail: x [
	n := n + x. Error signal: 'turn'
]

{ #category : #accessing }
SentenceActor >> process [
	^ Processor activeProcess
]

{ #category : #accessing }
SentenceActor >> dyn [
	^ SentenceBindings dyn
]

{ #category : #accessing }
SentenceActor >> local [
	| old | old := SentenceBindings loc. SentenceBindings loc: 99. ^ old
]

{ #category : #accessing }
SentenceActor >> spin: shared [
	[ shared at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ] ensure: [ shared at: 2 put: 5 ]
]

{ #category : #accessing }
SentenceActor >> futureOfMe [
	| me |
	me := self.
	^ [ [ me n ] future value ] on: BoundaryViolation do: [ :e | e return: #refused ]
]

{ #category : #accessing }
SentenceActor >> region [
	| r o | r := OwnedRegion create. o := r allocateDuring: [ Array new: 1 ]. ^ [ (OwnedRegion containing: o) class name ] value
]

{ #category : #accessing }
SentenceActor >> restartNames [
	^ [ SentencePlainException new signal ] on: SentencePlainException do: [ :e | e return: e restarts size ]
]
