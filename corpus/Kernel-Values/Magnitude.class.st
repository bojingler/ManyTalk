"I am the abstract value class of objects with a linear order: numbers, characters, and any value
class that implements <. Everything else is derived from < (spec §1.5: ordering is provided only
for values whose domains support it). The numeric domain's order is total and consistent with =
(§1.8.4): NaN lies above every other number and equal to every NaN, so min: and max: are
defined for every pair; IEEE comparison is the separate ieeeLessThan: protocol."
Class {
	#name : #Magnitude,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Kernel-Values'
}

{ #category : #comparing }
Magnitude >> < aMagnitude [
	self subclassResponsibility
]

{ #category : #comparing }
Magnitude >> > aMagnitude [
	^ aMagnitude < self
]

{ #category : #comparing }
Magnitude >> <= aMagnitude [
	^ (aMagnitude < self) not
]

{ #category : #comparing }
Magnitude >> >= aMagnitude [
	^ (self < aMagnitude) not
]

{ #category : #comparing }
Magnitude >> between: min and: max [
	^ self >= min and: [ self <= max ]
]

{ #category : #comparing }
Magnitude >> min: aMagnitude [
	^ self < aMagnitude ifTrue: [ self ] ifFalse: [ aMagnitude ]
]

{ #category : #comparing }
Magnitude >> max: aMagnitude [
	^ self > aMagnitude ifTrue: [ self ] ifFalse: [ aMagnitude ]
]
