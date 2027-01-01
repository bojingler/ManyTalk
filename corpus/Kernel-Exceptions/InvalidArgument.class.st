"I am signalled, before any effect, by a primitive or a kernel method that received an argument
outside its vocabulary (ADR-011 C.4): an unknown mode symbol in Object >>
boundaryAssessmentFor:mode: (#repeatedSharing or #transfer), an unknown injection point,
allocation class or operation symbol in RuntimeFaultInjection failAt:class:operation:nth:during:,
the under: argument of a boundary-crossing operation that is not a capture plan (asCapturePlan:
anything but a CapturePlan or an Array of Symbols, ADR-013), or a generator capacity that is not
a positive Integer. An Error with a typed escape schema."
Class {
	#name : #InvalidArgument,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidArgument, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
InvalidArgument class >> signal: aString not: anObject [
	"Signal that aString, which says what somebody takes, is not what anObject is: '#, takes a String' not: 3
	says '#, takes a String, not a SmallInteger'."
	^ self signal: aString , ', not ' , (self kindOf: anObject)
]

{ #category : #private }
InvalidArgument class >> isAnswerOf: anObject to: aSelector [
	"Whether anObject may answer aSelector: its class has a method for it, or the object forwards what it does
	not understand, by a doesNotUnderstand: of its own or as the stand-in of a remote object. Read without a
	message to anObject. Who refuses an argument asks this first, so that whatever answers goes on."
	| class |
	class := Behavior classOf: anObject.
	^ (Behavior lookupSelector: aSelector in: class) notNil or: [
		class describesRemoteObjects or: [
			(Behavior lookupSelector: #doesNotUnderstand: in: class) ~~ (Behavior lookupSelector: #doesNotUnderstand: in: Object) ] ]
]

{ #category : #private }
InvalidArgument class >> kindOf: anObject [
	"What an error calls an object that it did not expect: nil, true and false by themselves, any other by
	its class, with an article. Read without a message to anObject (Behavior class >> classOf:)."
	| name |
	(anObject == nil or: [ anObject == true or: [ anObject == false ] ]) ifTrue: [ ^ anObject printString ].
	name := (Behavior nameOf: (Behavior classOf: anObject)) asString.
	^ (name first isVowel ifTrue: [ 'an ' ] ifFalse: [ 'a ' ]) , name
]
