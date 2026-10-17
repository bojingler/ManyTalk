"Fixture: an identity object whose application-defined = and hash signal an Error. Embedded in
a ConformanceBox it proves that value equality and hashing use the referent's identity and never
dispatch to its comparison methods (§1.7.3, §1.7.4, F-34.3-048)."
Class {
	#name : #ConformanceLoudIdentity,
	#superclass : #IdentityObject,
	#category : 'Conformance-Values'
}

{ #category : #comparing }
ConformanceLoudIdentity >> = anObject [
	^ self error: 'application equality was invoked'
]

{ #category : #comparing }
ConformanceLoudIdentity >> hash [
	^ self error: 'application hash was invoked'
]
