"A LongArithmetic that tells what it asks the primitives for, for LongArithmeticTest, by a
LongArithmeticStep for each. What is less than a thousandth of the bound is not told."
Class {
	#name : #CountedLongArithmetic,
	#superclass : #LongArithmetic,
	#category : 'Kernel-Tests'
}

{ #category : #private }
CountedLongArithmetic class >> tell: work [
	work * 1000 < self mostWork ifFalse: [ LongArithmeticStep signalWork: work ]
]

{ #category : #private }
CountedLongArithmetic class >> product: anInteger by: another [
	self tell: (self lengthOf: anInteger) * (self lengthOf: another).
	^ super product: anInteger by: another
]

{ #category : #private }
CountedLongArithmetic class >> quotient: anInteger by: divisor [
	self tell: (self lengthOfQuotient: anInteger by: divisor) * (self lengthOf: divisor).
	^ super quotient: anInteger by: divisor
]
