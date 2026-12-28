"A CountedLongArithmetic whose bound is so low that numbers of some twenty bytes are taken apart."
Class {
	#name : #ShortStepsLongArithmetic,
	#superclass : #CountedLongArithmetic,
	#category : 'Kernel-Tests'
}

{ #category : #constants }
ShortStepsLongArithmetic class >> mostWork [
	^ 200
]
