"Fixture of TransactionFailureTest (ADR-019 L.1, L.7): an exception that a transaction hands out and nobody takes, while
reporting is short of memory. exhaust loses another transaction in the shortage, which spends that one's reservation,
and leaves a shortage behind that lasts until the test ends it. My default action does so where my text is 'action',
and returns. The state is in shared storage, which crosses as it is: #short, #over, and what the governors answered."
Class {
	#name : #TransactionShortageFixture,
	#superclass : #Exception,
	#instVars : [ 'state' ],
	#escapeSchema : { #tag : #TransactionShortageFixture, #delivery : #typed, #fields : { #messageText : #immutableText, #state : #survivingReference }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
TransactionShortageFixture class >> state: aStorage text: aString [
	^ self new
		setState: aStorage;
		messageText: aString;
		yourself
]

{ #category : #private }
TransactionShortageFixture >> setState: aStorage [
	state := aStorage
]

{ #category : #injecting }
TransactionShortageFixture class >> short: aBlock [
	"Evaluate aBlock while no reconstruction gets memory, and answer whether that has struck."
	^ RuntimeFaultInjection
		failAt: #duringFailureEncoding
		class: #reporting
		operation: #failureReconstruct
		nth: 1
		during: aBlock
]

{ #category : #injecting }
TransactionShortageFixture >> exhaust [
	| shared |
	shared := state.
	shared at: 2 put: (TransactionShortageFixture short: [
		[ Transaction atomic: [ Error signal: 'another' ] ] on: TransactionFailure do: [ :e | e return: nil ] ]).
	TransactionShortageFixture begin: shared
]

{ #category : #injecting }
TransactionShortageFixture class >> begin: aStorage [
	"A shortage begins that lasts until end: is sent."
	Task execute: [ | fired |
		fired := TransactionShortageFixture short: [
			aStorage at: 1 put: #short.
			[ (aStorage at: 1) == #over ] whileFalse: [ Processor yield ] ].
		aStorage at: 3 put: fired ].
	[ (aStorage at: 1) == #short ] whileFalse: [ Processor yield ]
]

{ #category : #injecting }
TransactionShortageFixture class >> end: aStorage [
	"The shortage is over. Answer whether it has struck."
	aStorage at: 1 put: #over.
	[ (aStorage at: 3) isNil ] whileTrue: [ Processor yield ].
	^ aStorage at: 3
]

{ #category : #'handler control' }
TransactionShortageFixture >> defaultAction [
	self messageText = 'action' ifTrue: [ self exhaust ].
	^ #late
]
