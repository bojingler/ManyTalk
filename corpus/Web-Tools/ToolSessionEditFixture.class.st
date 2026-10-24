"Fixture of ToolSessionTest's editing tests (ADR-021 D.1, C.2; slice WS-E8.1): an identity class whose method dictionaries the tests change through code.save and code.removeMethod — each test under a selector of its own, removed again when the test ends — so that the changes, and the code.changed events they publish, name a class nothing else uses. original and classOriginal stay as they are; the export test expects them here, under the protocol fixture."
Class {
	#name : #ToolSessionEditFixture,
	#superclass : #IdentityObject,
	#category : 'Web-Tools'
}

{ #category : #fixture }
ToolSessionEditFixture class >> classOriginal [
	^ #classOriginal
]

{ #category : #fixture }
ToolSessionEditFixture >> original [
	^ #original
]
