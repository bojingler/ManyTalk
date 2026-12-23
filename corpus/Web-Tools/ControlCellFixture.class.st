"A control cell for ToolSessionTest that stops the turn which writes its third cell (slice WS-LIM; ToolEvaluator >> recordingTurn:): it answers size, at: and at:put: as the SharedStorage it is made on, and the write of a pid into cell 3 does not return: the writer parks behind it, until a cancel, so that a test's cancel comes exactly between the write and what follows it. Process-owned: made in the process that writes."
Class {
	#name : #ControlCellFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'cells' ],
	#category : 'Web-Tools'
}

{ #category : #'instance creation' }
ControlCellFixture class >> on: aSharedStorage [
	^ self basicNew setCells: aSharedStorage
]

{ #category : #initialization }
ControlCellFixture >> setCells: aSharedStorage [
	cells := aSharedStorage
]

{ #category : #accessing }
ControlCellFixture >> size [
	^ cells size
]

{ #category : #accessing }
ControlCellFixture >> at: anIndex [
	^ cells at: anIndex
]

{ #category : #accessing }
ControlCellFixture >> at: anIndex put: anObject [
	cells at: anIndex put: anObject.
	(anIndex = 3 and: [ anObject notNil ]) ifTrue: [ SystemClock sleepMillis: LastingCleanupFixture parkMillis ].
	^ anObject
]
