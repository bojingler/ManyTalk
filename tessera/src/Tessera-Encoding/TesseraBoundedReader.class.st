"I read bytes of a sender that has proved nothing yet: a ReadStream that lets a decoder take no more than a number of elements in all, those of every array and every map, however deep they stand (TesseraTce decode:elements:). Bytes alone are a poor bound: 128 KiB hold some 130,000 elements, which take seconds to read, and a node's loop has to serve its peers meanwhile."
Class {
	#name : #TesseraBoundedReader,
	#superclass : #ReadStream,
	#instVars : [ 'elements' ],
	#category : 'Tessera-Encoding'
}

{ #category : #initialization }
TesseraBoundedReader >> elements: anInteger [
	elements := anInteger
]

{ #category : #reading }
TesseraBoundedReader >> tesseraTake: aCount [
	"aCount elements are about to be read: whether my bound allows them."
	aCount > elements ifTrue: [ ^ false ].
	elements := elements - aCount.
	^ true
]
