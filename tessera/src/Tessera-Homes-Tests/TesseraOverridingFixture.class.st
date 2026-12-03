"A fixture of Tessera-Homes-Tests (T47; main's review of the pause): an application class that defines instVarAt:, which the home's walk over a turn's objects sends to its objects with the turn's work bound paused, here as a loop that never ends. A home with it among its classes does not open (TesseraHome open, TesseraObjectCodec walkSelectors), so that the loop can never run uncounted."
Class {
	#name : #TesseraOverridingFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'count' ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #overriding }
TesseraOverridingFixture >> instVarAt: anIndex [
	"A loop that never ends, where the home's walk would read a slot."
	| var n |
	n := 0.
	[ n >= 0 ] whileTrue: [ n := n + 1 ].
	^ n
]
