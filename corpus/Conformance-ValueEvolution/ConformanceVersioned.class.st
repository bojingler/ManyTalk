"Fixture: the first version of a declarative value with the fields a and b, both in the equality
key. The tests declare later versions under the same name at run time with ValueClass
named:fields:equalityKey: and temporarily rebind the global; this class, its descriptor and its
values must stay exactly as declared here (§28.6.2, §28.6.6)."
Class {
	#name : #ConformanceVersioned,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #a, #b ],
	#category : 'Conformance-ValueEvolution'
}

{ #category : #'instance creation' }
ConformanceVersioned class >> a: anA b: aB [
	^ self basicNew setA: anA b: aB; complete
]

{ #category : #initialization }
ConformanceVersioned >> setA: anA b: aB [
	a := anA.
	b := aB
]

{ #category : #accessing }
ConformanceVersioned >> a [
	^ a
]

{ #category : #accessing }
ConformanceVersioned >> b [
	^ b
]
