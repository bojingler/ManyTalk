"An EvaluatorRequest for ToolSessionTest whose cancel returns only when the evaluator has gone past its turn: the turn has ended, and the test's block answers true, which says what came after it. So the moment between the cancels of two requests, which is as short as the machine makes it, is as long as the evaluator needs to take the next one, without a pause. Owner-bound to the session's process, as the request it stands for."
Class {
	#name : #CancelledRequestFixture,
	#superclass : #EvaluatorRequest,
	#instVars : [ 'evaluatorIsPast' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
CancelledRequestFixture class >> for: anEvaluatorRequest until: aBlock [
	^ (self
		task: anEvaluatorRequest task
		id: anEvaluatorRequest id
		operation: anEvaluatorRequest operation
		generation: anEvaluatorRequest generation
		purpose: anEvaluatorRequest purpose) evaluatorIsPast: aBlock
]

{ #category : #initialization }
CancelledRequestFixture >> evaluatorIsPast: aBlock [
	evaluatorIsPast := aBlock
]

{ #category : #cancelling }
CancelledRequestFixture >> cancel [
	super cancel.
	[ self isAnswered and: [ evaluatorIsPast value ] ] whileFalse: [ SystemClock sleepMillis: 1 ]
]
