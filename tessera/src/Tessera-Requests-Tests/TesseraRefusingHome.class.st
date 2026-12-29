"I am the behaviour of an actor that stands before a home on its route (TesseraRouter) and answers the first requests and strict queries that I am given, as many as I was made with, with a response of my own, without asking the home. I keep the attempt number of each request, and when it came."
Class {
	#name : #TesseraRefusingHome,
	#superclass : #IdentityObject,
	#instVars : [ 'home', 'response', 'left', 'given' ],
	#category : 'Tessera-Requests-Tests'
}

{ #category : #'instance creation' }
TesseraRefusingHome class >> newActorBehaviour: someArguments [
	"someArguments are { the home's reference. my response. how often I give it }."
	^ self new setHome: someArguments first response: (someArguments at: 2) times: someArguments last; yourself
]

{ #category : #'instance creation' }
TesseraRefusingHome class >> before: aHomeReference answering: aResponse times: anInteger [
	"The reference of an actor of my behaviour."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec | spec name: 'tessera refusing home'; arguments: { aHomeReference. aResponse. anInteger } asReadOnlyCopy ])) reference
]

{ #category : #accessing }
TesseraRefusingHome >> given [
	"{ the attempt number. when it came, in milliseconds } of each request, in order."
	^ given asArray asReadOnlyCopy
]

{ #category : #operations }
TesseraRefusingHome >> submit: anAttempt [
	given add: { anAttempt attemptId. SystemClock monotonicMillis } asReadOnlyCopy.
	^ self orMine: [ (home request: #submit: with: anAttempt) observation value ]
]

{ #category : #operations }
TesseraRefusingHome >> query: someBytes references: somePairs [
	^ self orMine: [ (home request: #query:references: with: someBytes with: somePairs) observation value ]
]

{ #category : #private }
TesseraRefusingHome >> orMine: aBlock [
	left = 0 ifTrue: [ ^ aBlock value ].
	left := left - 1.
	^ response
]

{ #category : #initialization }
TesseraRefusingHome >> setHome: aHomeReference response: aResponse times: anInteger [
	home := aHomeReference.
	response := aResponse.
	left := anInteger.
	given := OrderedCollection new
]
