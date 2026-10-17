"The Iterable contract (ADR-010) run against Symbol, with the Character fixture of
StringIterableTest: pure, always repeatable; collect: answers a String, select: a String of the
species."
Class {
	#name : #SymbolIterableTest,
	#superclass : #StringIterableTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
SymbolIterableTest >> newIterable [
	^ #stream
]
