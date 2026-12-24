"Fixture of ConformanceValueSizeTest (§1.4, §19.8): an identity object whose export projection declares
small size limits, #nodes 13 and #bytes 100. Its own description takes one node and each of its four
fields another, first and second last, which leaves eight for the fields of the values that these
hold: four pairs. The bytes are for the elements of what it carries: filler, a ByteArray, takes as many as a
test gives it, and number has the rest, eight bits to a byte."
Class {
	#name : #ConformanceMeasured,
	#superclass : #IdentityObject,
	#instVars : [ 'filler', 'first', 'second', 'number' ],
	#exportProjection : { #fields : { #filler : #immutableBytes, #number : #scalar, #first : #completedValue, #second : #completedValue }, #limits : { #nodes : 13, #bytes : 100 } },
	#category : 'Conformance-Schemas'
}

{ #category : #'instance creation' }
ConformanceMeasured class >> first: aValue second: anotherValue [
	^ self new setFiller: nil first: aValue second: anotherValue number: nil
]

{ #category : #'instance creation' }
ConformanceMeasured class >> number: aNumber beside: anInteger [
	"aNumber after a filler of anInteger bytes."
	^ self new setFiller: (ByteArray new: anInteger) first: nil second: nil number: aNumber
]

{ #category : #initialization }
ConformanceMeasured >> setFiller: aByteArray first: aValue second: anotherValue number: aNumber [
	filler := aByteArray.
	first := aValue.
	second := anotherValue.
	number := aNumber
]
