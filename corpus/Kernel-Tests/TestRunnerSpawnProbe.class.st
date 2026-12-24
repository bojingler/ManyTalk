"A TestRunner that waits after it has spawned a test's task and before it answers the task, until its gate's second slot is set, and then passes many scheduling safe points: TestRunnerTest cancels it there, where a cancel used to lose the running test."
Class {
	#name : #TestRunnerSpawnProbe,
	#superclass : #TestRunner,
	#instVars : [ 'gate' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
TestRunnerSpawnProbe >> gate: aSharedReference [
	"Two slots: I set the first once the test's task is spawned, and go on once the second is set."
	gate := aSharedReference
]

{ #category : #running }
TestRunnerSpawnProbe >> spawnCase: testClass selector: aSymbol stackInto: aCellOrNil named: aName [
	| task |
	task := super spawnCase: testClass selector: aSymbol stackInto: aCellOrNil named: aName.
	gate at: 1 put: true.
	[ (gate at: 2) isNil ] whileTrue: [ Processor yield ].
	100 timesRepeat: [ Processor yield ].
	^ task
]
