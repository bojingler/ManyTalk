"A value class whose instances answer false to isValue, for WeakArrayTest (ADR-023 A.3, the
owner's decision D47; slice WS-W2.1): a value nevertheless — completed, immutable, of the value
branch —, which a weak slot refuses because the store primitives decide by the referent's header
branch and never by isValue, which any class may redefine. WeakArray >> at:put: asks isValue and
lets one through to basicAt:put:, whose primitive refuses it. A fixture only: no other class
redefines isValue so."
Class {
	#name : #WeakDisguisedValue,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #number ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
WeakDisguisedValue class >> number: anInteger [
	^ self basicNew setNumber: anInteger; complete
]

{ #category : #initialization }
WeakDisguisedValue >> setNumber: anInteger [
	number := anInteger
]

{ #category : #accessing }
WeakDisguisedValue >> number [
	^ number
]

{ #category : #testing }
WeakDisguisedValue >> isValue [
	"Claims not to be a value, which only its header's branch decides (ADR-023 A.3)."
	^ false
]
