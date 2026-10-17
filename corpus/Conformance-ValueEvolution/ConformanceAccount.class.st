"Fixture: an identity object (an account record) whose balance field holds a value. Migrating
the balance replaces the field's contents with a value of the new version and leaves the
account's identity, identity hash and other fields alone (§28.6.5)."
Class {
	#name : #ConformanceAccount,
	#superclass : #IdentityObject,
	#instVars : [ 'holder', 'balance' ],
	#category : 'Conformance-ValueEvolution'
}

{ #category : #'instance creation' }
ConformanceAccount class >> holder: aString balance: aValue [
	^ self new setHolder: aString balance: aValue
]

{ #category : #initialization }
ConformanceAccount >> setHolder: aString balance: aValue [
	holder := aString.
	balance := aValue
]

{ #category : #accessing }
ConformanceAccount >> holder [
	^ holder
]

{ #category : #accessing }
ConformanceAccount >> balance [
	^ balance
]

{ #category : #accessing }
ConformanceAccount >> balance: aValue [
	"Install a replacement value: an ordinary store into an owned identity object (§28.6.4)."
	balance := aValue
]
