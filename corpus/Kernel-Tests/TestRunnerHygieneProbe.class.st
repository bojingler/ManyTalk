"A TestRunner that counts its hygiene's Level 0 resets and fault-scope clears (slice WS-MC2, m5 of the review; ADR-035 E.3): TestRunnerTest checks that a hygienic run does both once for each test and a plain run neither. Each still does what TestRunner does."
Class {
	#name : #TestRunnerHygieneProbe,
	#superclass : #TestRunner,
	#instVars : [ 'resets', 'clears' ],
	#category : 'Kernel-Tests'
}

{ #category : #initialization }
TestRunnerHygieneProbe >> initialize [
	super initialize.
	resets := 0.
	clears := 0
]

{ #category : #accessing }
TestRunnerHygieneProbe >> resets [
	^ resets
]

{ #category : #accessing }
TestRunnerHygieneProbe >> clears [
	^ clears
]

{ #category : #hygiene }
TestRunnerHygieneProbe >> resetLevelZeroPredictor [
	resets := resets + 1.
	super resetLevelZeroPredictor
]

{ #category : #hygiene }
TestRunnerHygieneProbe >> clearFaultScope [
	clears := clears + 1.
	super clearFaultScope
]
