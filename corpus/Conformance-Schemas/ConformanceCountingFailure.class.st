"Fixture (F-34.3-176): counts new and initialize in two SharedStorage cells created at boot. A
typed reconstruction is a raw allocation (§19.11.8): the counts stay at the producer's one."
Class {
	#name : #ConformanceCountingFailure,
	#superclass : #Error,
	#classVars : [ 'Log' ],
	#escapeSchema : { #tag : #ConformanceCountingFailure, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Conformance-Schemas'
}

{ #category : #'class initialization' }
ConformanceCountingFailure class >> initialize [
	"Boot phase: the counters live in shared storage (ADR-009 P1)."
	Log := SharedStorage size: 2 initial: 0
]

{ #category : #'instance creation' }
ConformanceCountingFailure class >> new [
	Log at: 1 put: (Log at: 1) + 1.
	^ super new
]

{ #category : #logging }
ConformanceCountingFailure class >> resetLog [
	Log at: 1 put: 0.
	Log at: 2 put: 0
]

{ #category : #logging }
ConformanceCountingFailure class >> creations [
	^ Log at: 1
]

{ #category : #logging }
ConformanceCountingFailure class >> initializations [
	^ Log at: 2
]

{ #category : #initialization }
ConformanceCountingFailure >> initialize [
	Log at: 2 put: (Log at: 2) + 1
]
