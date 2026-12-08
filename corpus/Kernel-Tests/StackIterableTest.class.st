"The Iterable contract (ADR-010) run against Stack (slice WS-L1c): withAll: puts the first
element on top and do: goes from the top down, so the order is the order of elements."
Class {
	#name : #StackIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
StackIterableTest >> newIterable [
	^ Stack withAll: self elements
]
