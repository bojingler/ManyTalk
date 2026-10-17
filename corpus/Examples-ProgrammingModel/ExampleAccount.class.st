"Fixture of example 7 (§33.6 item 7): an identity object, the account record of §28.6.5, whose
balance field holds a money value. Installing a replacement value is an ordinary store into this
owned record (§28.6.4): the account keeps its identity and identity hash, only the contents of
one field change."
Class {
	#name : #ExampleAccount,
	#superclass : #IdentityObject,
	#instVars : [ 'holder', 'balance' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleAccount class >> holder: aString balance: aMoney [
	^ self new setHolder: aString balance: aMoney
]

{ #category : #initialization }
ExampleAccount >> setHolder: aString balance: aMoney [
	holder := aString.
	balance := aMoney
]

{ #category : #accessing }
ExampleAccount >> holder [
	^ holder
]

{ #category : #accessing }
ExampleAccount >> balance [
	^ balance
]

{ #category : #accessing }
ExampleAccount >> balance: aMoney [
	"Install a replacement value: an ordinary store into an owned identity object (§28.6.4)."
	balance := aMoney
]
