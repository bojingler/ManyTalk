"A generator of numbers from 0 to 65535, the same ones in every language and at every run.
Ported from SomRandom.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #SomRandom,
	#superclass : #IdentityObject,
	#instVars : [ #seed ],
	#category : 'AWFY-Core'
}

{ #category : #initialization }
SomRandom >> initialize [
	seed := 74755
]

{ #category : #accessing }
SomRandom >> next [
	seed := seed * 1309 + 13849 bitAnd: 65535.
	^ seed
]
