"The Iterable contract (ADR-010) run against Interval, a value sequence with its own do:: pure,
always repeatable; collect: and select: answer Arrays."
Class {
	#name : #IntervalIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
IntervalIterableTest >> newIterable [
	^ 2 to: 14 by: 3
]

{ #category : #fixture }
IntervalIterableTest >> elements [
	^ #(2 5 8 11 14)
]
