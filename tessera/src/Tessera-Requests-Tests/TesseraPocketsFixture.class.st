"A fixture of Tessera-Requests-Tests: an ordinary object with two inherited variables and two of its own (TesseraCopyTest)."
Class {
	#name : #TesseraPocketsFixture,
	#superclass : #TesseraPurseFixture,
	#instVars : [ 'right', 'next' ],
	#category : 'Tessera-Requests-Tests'
}

{ #category : #accessing }
TesseraPocketsFixture >> left: anObject middle: another right: third next: fourth [
	left := anObject.
	middle := another.
	right := third.
	next := fourth
]

{ #category : #accessing }
TesseraPocketsFixture >> next [
	^ next
]

{ #category : #accessing }
TesseraPocketsFixture >> right [
	^ right
]
