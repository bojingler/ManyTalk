"An evaluator for ToolSessionTest whose turn is cancelled at one moment of its end (slice WS-LIM; ToolSession >> runTests:id:, evaluate:id:): #afterTheRun, in the last cleanup of the test run or the evaluation itself, one that began by itself, so that the cancel waits and is pending when the run has ended; or #beforeTheEntry, when the change journal's entry is about to be written. The turn asks for its own cancellation, by the capability the test puts into the first cell of log, so that the moment is the same in every run and nothing waits. Process-owned: made in the process that is cancelled."
Class {
	#name : #CancelledTurnFixture,
	#superclass : #ToolEvaluator,
	#instVars : [ 'log', 'moment' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
CancelledTurnFixture class >> cancelledBy: aSharedStorage at: aSymbol [
	"An evaluator without a control cell, once the capability is there."
	[ (aSharedStorage at: 1) isNil ] whileTrue: [ Processor yield ].
	^ (self newActorBehaviour: nil) setLog: aSharedStorage moment: aSymbol; yourself
]

{ #category : #initialization }
CancelledTurnFixture >> setLog: aSharedStorage moment: aSymbol [
	log := aSharedStorage.
	moment := aSymbol
]

{ #category : #'change journal' }
CancelledTurnFixture >> asEvaluationDo: aBlock [
	^ [ super asEvaluationDo: aBlock ] ensure: [ self cancelAt: #afterTheRun ]
]

{ #category : #'change journal' }
CancelledTurnFixture >> journalTestRun: aSelectionString counts: someCounts outcome: aSymbol [
	self cancelAt: #beforeTheEntry.
	super journalTestRun: aSelectionString counts: someCounts outcome: aSymbol
]

{ #category : #'change journal' }
CancelledTurnFixture >> journalEvaluation: aSource handles: anInteger outcome: aSymbol printed: aStringOrNil since: anEpochOrNil [
	self cancelAt: #beforeTheEntry.
	super journalEvaluation: aSource handles: anInteger outcome: aSymbol printed: aStringOrNil since: anEpochOrNil
]

{ #category : #private }
CancelledTurnFixture >> cancelAt: aSymbol [
	moment == aSymbol ifTrue: [ (log at: 1) cancel ]
]
