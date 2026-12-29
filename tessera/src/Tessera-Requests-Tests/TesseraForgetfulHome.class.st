"I am the behaviour of an actor that stands before a home on its route (TesseraRouter) and loses answers, as a leader does that ends before it replies: the home runs each request that I am given, and of the first deliveries of each, as many as I was made with, the caller hears that the outcome is unknown. Of the strict queries I lose as many answers in all."
Class {
	#name : #TesseraForgetfulHome,
	#superclass : #IdentityObject,
	#instVars : [ 'home', 'losses', 'queries', 'attempts' ],
	#category : 'Tessera-Requests-Tests'
}

{ #category : #'instance creation' }
TesseraForgetfulHome class >> newActorBehaviour: someArguments [
	"someArguments are { the home's reference. how many answers I lose }."
	^ self new setHome: someArguments first losses: someArguments last; yourself
]

{ #category : #'instance creation' }
TesseraForgetfulHome class >> before: aHomeReference losing: anInteger [
	"The reference of an actor of my behaviour."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec | spec name: 'tessera forgetful home'; arguments: { aHomeReference. anInteger } asReadOnlyCopy ])) reference
]

{ #category : #accessing }
TesseraForgetfulHome >> attempts [
	"The attempt numbers of the requests I was given, in order."
	^ attempts asArray asReadOnlyCopy
]

{ #category : #operations }
TesseraForgetfulHome >> submit: anAttempt [
	| response |
	attempts add: anAttempt attemptId.
	response := (home request: #submit: with: anAttempt) observation value.
	^ anAttempt attemptId <= losses ifTrue: [ TesseraResponse outcomeUnknown ] ifFalse: [ response ]
]

{ #category : #operations }
TesseraForgetfulHome >> query: someBytes references: somePairs [
	| response |
	queries := queries + 1.
	response := (home request: #query:references: with: someBytes with: somePairs) observation value.
	^ queries <= losses ifTrue: [ TesseraResponse outcomeUnknown ] ifFalse: [ response ]
]

{ #category : #initialization }
TesseraForgetfulHome >> setHome: aHomeReference losses: anInteger [
	home := aHomeReference.
	losses := anInteger.
	queries := 0.
	attempts := OrderedCollection new
]
