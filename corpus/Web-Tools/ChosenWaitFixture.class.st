"An EvaluationWait for EvaluationWaitTest in which a choice lies as soon as the evaluation waits. When it is to be cancelled the wait is closed right after the evaluation has read the choice, a moment that is too short to meet from another process."
Class {
	#name : #ChosenWaitFixture,
	#superclass : #EvaluationWait,
	#instVars : [ 'choice', 'cancelled' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ChosenWaitFixture class >> choosing: aText cancelled: aBoolean [
	^ self new setChoice: aText cancelled: aBoolean; yourself
]

{ #category : #initialization }
ChosenWaitFixture >> setChoice: aText cancelled: aBoolean [
	choice := aText.
	cancelled := aBoolean
]

{ #category : #evaluation }
ChosenWaitFixture >> awaitChoiceIn: aNumber until: aMillis [
	| text |
	self choose: choice in: aNumber answering: 8.
	text := super awaitChoiceIn: aNumber until: aMillis.
	cancelled ifTrue: [ self endAll ].
	^ text
]
