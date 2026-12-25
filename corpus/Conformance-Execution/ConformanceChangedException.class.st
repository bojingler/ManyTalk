"Fixture of ConformanceResumabilityTest, which installs methods isResumable here and removes them. The
instance variable is what such a method reads."
Class {
	#name : #ConformanceChangedException,
	#superclass : #Exception,
	#instVars : [ 'state' ],
	#category : 'Conformance-Execution'
}

{ #category : #accessing }
ConformanceChangedException >> state: anObject [
	state := anObject
]
