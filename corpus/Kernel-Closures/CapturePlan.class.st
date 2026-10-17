"I describe a request for non-default capture treatment of named lexical bindings (spec §6.8.6):
which cells to snapshot, which to borrow, and the allocation lease to select. I am a value with
three Array fields; the facilities take me (or the literal symbol arrays of their keyword
messages, which the compiler resolves against the capture manifest at compile time, ADR-004).
I am purely descriptive: I read nothing, grant no borrow, transfer nothing and create no child."
Class {
	#name : #CapturePlan,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #snapshotting, #borrowing, #allocating ],
	#category : 'Kernel-Closures'
}

{ #category : #'instance creation' }
CapturePlan class >> snapshotting: bindingNames [
	^ self snapshotting: bindingNames borrowing: #() allocating: nil
]

{ #category : #'instance creation' }
CapturePlan class >> snapshotting: snapshotNames borrowing: borrowNames allocating: aLeaseOrNil [
	^ self basicNew setSnapshotting: snapshotNames borrowing: borrowNames allocating: aLeaseOrNil; complete
]

{ #category : #initialization }
CapturePlan >> setSnapshotting: snapshotNames borrowing: borrowNames allocating: aLeaseOrNil [
	snapshotting := snapshotNames.
	borrowing := borrowNames.
	allocating := aLeaseOrNil
]

{ #category : #accessing }
CapturePlan >> snapshotting [
	^ snapshotting
]

{ #category : #accessing }
CapturePlan >> borrowing [
	^ borrowing
]

{ #category : #accessing }
CapturePlan >> allocating [
	^ allocating
]

{ #category : #printing }
CapturePlan >> printOn: aStream [
	aStream nextPutAll: 'CapturePlan(snapshotting: '; print: snapshotting; nextPutAll: ' borrowing: '; print: borrowing; nextPut: $)
]
