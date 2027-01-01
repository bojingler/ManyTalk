"An operand that the arithmetic of Integers may ask, and no other number's: ExceptionProtocolTest's."
Class {
	#name : #IntegerOperandFixture,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #converting }
IntegerOperandFixture >> adaptToInteger: anInteger andSend: aSelector [
	^ anInteger perform: aSelector with: 6
]
