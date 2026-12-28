"A LongArithmetic that counts what it asks the primitives for, for LongArithmeticTest: the largest
product of two lengths in bytes, and the sum of them."
Class {
	#name : #CountedLongArithmetic,
	#superclass : #LongArithmetic,
	#instVars : [ 'mostWork', 'largest', 'sum' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
CountedLongArithmetic class >> new [
	^ self mostWork: LongArithmetic new mostWork
]

{ #category : #'instance creation' }
CountedLongArithmetic class >> mostWork: anInteger [
	^ self basicNew setMostWork: anInteger
]

{ #category : #private }
CountedLongArithmetic >> setMostWork: anInteger [
	mostWork := anInteger.
	largest := 0.
	sum := 0
]

{ #category : #constants }
CountedLongArithmetic >> mostWork [
	^ mostWork
]

{ #category : #accessing }
CountedLongArithmetic >> largest [
	^ largest
]

{ #category : #accessing }
CountedLongArithmetic >> sum [
	^ sum
]

{ #category : #private }
CountedLongArithmetic >> count: work [
	largest := largest max: work.
	sum := sum + work
]

{ #category : #private }
CountedLongArithmetic >> product: anInteger by: another [
	self count: (self lengthOf: anInteger) * (self lengthOf: another).
	^ super product: anInteger by: another
]

{ #category : #private }
CountedLongArithmetic >> quotient: anInteger by: divisor [
	self count: (self lengthOfQuotient: anInteger by: divisor) * (self lengthOf: divisor).
	^ super quotient: anInteger by: divisor
]
