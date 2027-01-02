"A fixture of SentenceTest's subclasses: an object with two variables, and blocks of its own."
Class {
	#name : #SentenceThing,
	#superclass : #IdentityObject,
	#instVars : [ 'a', 'b' ],
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentenceThing >> a [
	^ a
]

{ #category : #accessing }
SentenceThing >> a: x [
	a := x
]

{ #category : #accessing }
SentenceThing >> b [
	^ b
]

{ #category : #accessing }
SentenceThing >> blockOfMe [
	^ [ a ]
]

{ #category : #accessing }
SentenceThing >> blockOfNothing [
	^ [ 5 ]
]

{ #category : #accessing }
SentenceThing class >> with: x [
	^ self new a: x; yourself
]

{ #category : #accessing }
SentenceThing class >> returner [
	^ [ ^ 7 ]
]

{ #category : #accessing }
SentenceThing class >> returnerThatNeverDoes [
	^ [ false ifTrue: [ ^ 1 ]. 2 ]
]

{ #category : #accessing }
SentenceThing class >> run: aBlock [
	^ { aBlock value }
]
