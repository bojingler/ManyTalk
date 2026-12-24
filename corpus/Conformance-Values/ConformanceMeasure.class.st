"Fixture: a value whose methods send each of the six selectors of §1.7.4 to super
(F-34.3-355); for a value each is the protected operation, as for self."
Class {
	#name : #ConformanceMeasure,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #amount ],
	#equalityKey : [ #amount ],
	#category : 'Conformance-Values'
}

{ #category : #'instance creation' }
ConformanceMeasure class >> amount: anInteger [
	^ self basicNew setAmount: anInteger; complete
]

{ #category : #initialization }
ConformanceMeasure >> setAmount: anInteger [
	amount := anInteger
]

{ #category : #'super sends' }
ConformanceMeasure >> superEquals: anObject [
	^ super = anObject
]

{ #category : #'super sends' }
ConformanceMeasure >> superDiffers: anObject [
	^ super ~= anObject
]

{ #category : #'super sends' }
ConformanceMeasure >> superIdentical: anObject [
	^ super == anObject
]

{ #category : #'super sends' }
ConformanceMeasure >> superNotIdentical: anObject [
	^ super ~~ anObject
]

{ #category : #'super sends' }
ConformanceMeasure >> superHash [
	^ super hash
]

{ #category : #'super sends' }
ConformanceMeasure >> superIdentityHash [
	^ super identityHash
]
