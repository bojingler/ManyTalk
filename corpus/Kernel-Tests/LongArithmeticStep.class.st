"Signalled by CountedLongArithmetic before each multiplication or division that it asks a primitive for."
Class {
	#name : #LongArithmeticStep,
	#superclass : #Notification,
	#instVars : [ 'work' ],
	#category : 'Kernel-Tests'
}

{ #category : #signalling }
LongArithmeticStep class >> signalWork: anInteger [
	^ self new setWork: anInteger; signal
]

{ #category : #initialization }
LongArithmeticStep >> setWork: anInteger [
	work := anInteger
]

{ #category : #accessing }
LongArithmeticStep >> work [
	"The product of both lengths in bytes, or of the quotient's and the divisor's."
	^ work
]
