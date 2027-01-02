"I show a sentence of the specification by a small program: it runs in a process of its own, which has neither my variables nor what an earlier one left in
process-local state, and the answer is compared as it prints. A red test names the first sentence that isn't met."
Class {
	#name : #SentenceTest,
	#superclass : #TestCase,
	#category : 'Conformance-Sentences'
}

{ #category : #testing }
SentenceTest class >> isAbstract [
	^ self == SentenceTest
]

{ #category : #support }
SentenceTest class >> errorOf: aBlock [
	"The name of the class of the error that the block signals, or #none."
	^ [ aBlock value. #none ] on: Error do: [ :error | error return: error class name ]
]

{ #category : #asserting }
SentenceTest >> sentence: aText program: aBlock answers: aString [
	| program answer |
	program := aBlock asSafeCallable.
	answer := [ (Task execute: [ program value printString ]) value ]
		on: Error
		do: [ :error | error return: error class name , ': ' , error messageText asString ].
	self assert: answer = aString description: aText , '. Expected ' , aString , ', but it was ' , answer
]
