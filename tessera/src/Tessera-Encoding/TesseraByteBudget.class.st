"I count what values must at least take in the canonical encoding while they are made into structures (TesseraValues structureOf:depth:within:): one byte for a number, three for a value of a kind, and a String's or a ByteArray's size. Past my bound I signal TesseraLengthError. A value may hold the same Array, or the same bytes, many times, and is written out each time: thirty Arrays that each hold the one before twice are small in memory and 2^30 elements long when written. What a turn made is encoded outside its work bound, so it is stopped here, as soon as it can no longer fit."
Class {
	#name : #TesseraByteBudget,
	#superclass : #IdentityObject,
	#instVars : [ 'bound', 'taken' ],
	#category : 'Tessera-Encoding'
}

{ #category : #'instance creation' }
TesseraByteBudget class >> of: anInteger [
	"A budget of anInteger bytes."
	^ self basicNew setBound: anInteger
]

{ #category : #initialization }
TesseraByteBudget >> setBound: anInteger [
	bound := anInteger.
	taken := 0
]

{ #category : #accessing }
TesseraByteBudget >> taken [
	"The bytes counted so far."
	^ taken
]

{ #category : #accessing }
TesseraByteBudget >> taken: anInteger [
	"Go back to an earlier count: what was counted since is not to be written."
	taken := anInteger
]

{ #category : #counting }
TesseraByteBudget >> take: anInteger [
	"anInteger bytes more, at least."
	taken := taken + anInteger.
	taken > bound ifTrue: [ TesseraLengthError new signal: 'values of more than ' , bound printString , ' bytes' ]
]
