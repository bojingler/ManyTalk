"Fixture (F-34.3-224 to F-34.3-228): an ordinary identity object with two slots, a and b, read
and written through its methods (§4.14.5: 'The objects'
classes mediate access through their methods'). Allocated while a SharedRegion is selected
(SharedRegion >> allocateDuring:), an instance belongs to that shared region from allocation on:
every read and write of a slot is one shared access, and a store is validated for repeated
sharing before the slot changes (ADR-019 J.3, J.4)."
Class {
	#name : #ConformanceRegionSlots,
	#superclass : #IdentityObject,
	#instVars : [ 'a', 'b' ],
	#category : 'Conformance-SharedAccess'
}

{ #category : #'instance creation' }
ConformanceRegionSlots class >> a: anObject b: anotherObject [
	"A fresh instance, allocated in the current allocation domain."
	^ self new setA: anObject b: anotherObject
]

{ #category : #initialization }
ConformanceRegionSlots >> setA: anObject b: anotherObject [
	a := anObject.
	b := anotherObject
]

{ #category : #accessing }
ConformanceRegionSlots >> a [
	^ a
]

{ #category : #accessing }
ConformanceRegionSlots >> a: anObject [
	a := anObject
]

{ #category : #accessing }
ConformanceRegionSlots >> b [
	^ b
]

{ #category : #accessing }
ConformanceRegionSlots >> b: anObject [
	b := anObject
]
