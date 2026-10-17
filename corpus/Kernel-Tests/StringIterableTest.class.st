"The Iterable contract (ADR-010) run against String, a value sequence of Characters: pure,
always repeatable; the blocks work on Characters (asUppercase, isVowel) so collect: and select:
can answer Strings."
Class {
	#name : #StringIterableTest,
	#superclass : #IterableContractTest,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
StringIterableTest >> newIterable [
	^ 'stream'
]

{ #category : #fixture }
StringIterableTest >> elements [
	^ Array with: $s with: $t with: $r with: $e with: $a with: $m
]

{ #category : #fixture }
StringIterableTest >> absentElement [
	^ $z
]

{ #category : #fixture }
StringIterableTest >> collectBlock [
	^ [ :each | each asUppercase ]
]

{ #category : #fixture }
StringIterableTest >> selectBlock [
	^ [ :each | each isVowel ]
]
