"A TestRunner that counts its looks for the process of a test it leaves (slice WS-LIM; TestRunner >> noteStillRunning:of:): TestRunnerTest checks that they end once the process is shown, named or not, and with the time. I am also a clock on which a tenth of a second passes at each reading, whatever the machine does."
Class {
	#name : #TestRunnerLooksProbe,
	#superclass : #TestRunner,
	#instVars : [ 'looks', 'time' ],
	#category : 'Kernel-Tests'
}

{ #category : #initialization }
TestRunnerLooksProbe >> initialize [
	super initialize.
	looks := 0.
	time := 0
]

{ #category : #accessing }
TestRunnerLooksProbe >> looks [
	^ looks
]

{ #category : #limits }
TestRunnerLooksProbe >> lookAtTestOwnedBy: aName after: anEarlierLook [
	looks := looks + 1.
	^ super lookAtTestOwnedBy: aName after: anEarlierLook
]

{ #category : #clock }
TestRunnerLooksProbe >> monotonicMillis [
	time := time + 100.
	^ time
]
