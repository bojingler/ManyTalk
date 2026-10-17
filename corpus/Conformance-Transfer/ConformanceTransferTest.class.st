"Conformance tests for shared storage as versioned cells (spec §4.14; ADR-011 E) and transfer
units (§4.17): a write of a process-owned reference is rejected with BoundaryViolation before
the cell changes while values, shared objects and protocol objects are stored (F-34.3-017); the
read-only mode is checked before anything else; the management control is owner-bound; global
bindings are shared storage under the same rule (§4.9, ADR-011 E.3); a transfer unit seals its
region and dissolves again."
Class {
	#name : #ConformanceTransferTest,
	#superclass : #TestCase,
	#category : 'Conformance-Transfer'
}

{ #category : #tests }
ConformanceTransferTest >> testSharedWriteRejectsOwnedReferenceBeforeMutation [
	<conforms: 'F-34.3-017'>
	| shared owned readOnly |
	shared := SharedStorage size: 3 initial: 0.
	owned := OrderedCollection new.
	"A process-owned identity object never enters shared storage: BoundaryViolation, and the
	cell keeps its value (§4.14.2)."
	self should: [ shared at: 1 put: owned ] raise: BoundaryViolation.
	self assert: (shared at: 1) equals: 0.
	"An ordinary block is rejected alike (F-34.3-143), as is a value embedding an owned
	identity reference (§6.8.4)."
	self should: [ shared at: 1 put: [ 3 ] ] raise: BoundaryViolation.
	self should: [ shared at: 1 put: 1 -> owned ] raise: BoundaryViolation.
	self assert: (shared at: 1) equals: 0.
	"Values, read-only literals, shared objects and protocol objects are stored."
	shared at: 1 put: 42.
	self assert: (shared at: 1) equals: 42.
	shared at: 2 put: 'text'.
	self assert: (shared at: 2) equals: 'text'.
	shared at: 3 put: #(1 2 3).
	self assert: (shared at: 3) equals: #(1 2 3).
	shared at: 3 put: 1 -> 'one'.
	self assert: (shared at: 3) key equals: 1.
	shared at: 3 put: Transcript.
	self assert: (shared at: 3) == Transcript.
	shared at: 3 put: OrderedCollection.
	self assert: (shared at: 3) == OrderedCollection.
	shared at: 3 put: shared readOnly.
	self assert: (shared at: 3) isReadOnly.
	self assert: ((shared at: 3) at: 1) equals: 42.
	"A read-only reference rejects every write before inspecting the value or the index."
	readOnly := shared readOnly.
	self should: [ readOnly at: 1 put: owned ] raise: OwnershipError.
	self should: [ readOnly at: 1 put: 7 ] raise: OwnershipError.
	self should: [ readOnly at: 9 put: 7 ] raise: OwnershipError.
	self assert: (readOnly at: 1) equals: 42.
	self assert: readOnly isReadOnly.
	self deny: shared isReadOnly.
	"Bounds are checked before the value."
	self should: [ shared at: 0 put: 1 ] raise: SubscriptOutOfBounds.
	self should: [ shared at: 4 put: owned ] raise: SubscriptOutOfBounds.
	self should: [ shared at: 4 ] raise: SubscriptOutOfBounds.
	self should: [ shared at: 'x' ] raise: SubscriptOutOfBounds.
	self assert: shared size equals: 3.
	self assert: readOnly size equals: 3
]

{ #category : #tests }
ConformanceTransferTest >> testStorageControlIsOwnerBoundAndCellsAreNeverExposed [
	| control readWrite readOnly |
	control := SharedStorage managedSize: 2 initial: nil.
	readWrite := control readWrite.
	readOnly := control readOnly.
	readWrite at: 1 put: #a.
	self assert: (readOnly at: 1) == #a.
	self assert: (readWrite at: 2) isNil.
	"The control is owner-bound (ADR-011 C.5): it never enters shared storage."
	self should: [ readWrite at: 1 put: control ] raise: BoundaryViolation.
	self assert: (control boundaryAssessmentFor: #shared mode: #repeatedSharing) == #inadmissible.
	"Reflection reaches a reference's own slots only, never a cell (§4.14.1, §28.2)."
	self should: [ readWrite basicAt: 1 ] raise: OwnershipError.
	self should: [ readWrite instVarAt: 1 put: 3 ] raise: Error.
	"Creation validates its arguments and the initial value."
	self should: [ SharedStorage size: -1 initial: 0 ] raise: InvalidArgument.
	self should: [ SharedStorage size: 1 initial: OrderedCollection new ] raise: BoundaryViolation.
	self assert: (SharedStorage size: 0 initial: nil) size equals: 0.
	self should: [ (SharedStorage size: 0 initial: nil) at: 1 ] raise: SubscriptOutOfBounds.
	self assert: (SharedStorage size: 2 initial: 'x') printString equals: 'a SharedReference(2 readWrite)'
]

{ #category : #tests }
ConformanceTransferTest >> testGlobalsAreSharedStorage [
	| before |
	"A global binding may not expose a process-owned reference (§4.9; ADR-011 E.3): the store
	is rejected before the binding exists or changes; values and classes are fine."
	self should: [ Smalltalk at: #ConformanceTransferScratch put: OrderedCollection new ] raise: BoundaryViolation.
	self deny: (Smalltalk includesKey: #ConformanceTransferScratch).
	self should: [ Smalltalk at: #ConformanceTransferScratch put: [ 1 ] ] raise: BoundaryViolation.
	Smalltalk at: #ConformanceTransferScratch put: 3.
	self assert: (Smalltalk at: #ConformanceTransferScratch) equals: 3.
	self should: [ Smalltalk at: #ConformanceTransferScratch put: Array new ] raise: BoundaryViolation.
	self assert: (Smalltalk at: #ConformanceTransferScratch) equals: 3.
	Smalltalk at: #ConformanceTransferScratch put: OrderedCollection.
	self assert: (Smalltalk at: #ConformanceTransferScratch) == OrderedCollection.
	"The Transcript's listener registry is shared storage too: a block is rejected, a
	SafeCallable accepted (TranscriptStream >> addListener:)."
	before := Transcript.
	self should: [ before addListener: [ :text | text ] ] raise: BoundaryViolation.
	self assert: (OrderedCollection new boundaryAssessmentFor: #shared mode: #repeatedSharing) == #inadmissible.
	self assert: (3 boundaryAssessmentFor: #child mode: #repeatedSharing) == #admissible.
	self should: [ 3 boundaryAssessmentFor: #shared mode: #sideways ] raise: InvalidArgument.
	self should: [ 3 boundaryAssessmentFor: #nowhere mode: #transfer ] raise: InvalidArgument
]

{ #category : #tests }
ConformanceTransferTest >> testTransferUnitSealsAndDissolves [
	| region unit shared |
	region := OwnedRegion create.
	unit := TransferUnit define: region.
	self assert: region isSealed.
	self assert: unit isSealed.
	self assert: unit region == region descriptor.
	"A sealed region accepts no further unit and no structural change (§4.17.1)."
	self should: [ TransferUnit define: region ] raise: RegionSealed.
	self should: [ region registerRangeOf: (Array new: 2) from: 1 length: 1 ] raise: Error.
	"The descriptor is a read-only identity object that passes a boundary (ADR-011 C.5)."
	self assert: unit isReadOnly.
	self should: [ unit instVarAt: 1 put: nil ] raise: ImmutableError.
	shared := SharedStorage size: 1 initial: nil.
	shared at: 1 put: unit.
	self assert: (shared at: 1) == unit.
	"Dissolution unseals the region; a second unseal is a state error."
	unit unseal.
	self deny: region isSealed.
	self deny: unit isSealed.
	self should: [ unit unseal ] raise: TransferStateError.
	self should: [ TransferUnit define: 3 ] raise: InvalidArgument.
	"A dissolved unit's region can be sealed again by a fresh definition."
	self assert: (TransferUnit define: region) isSealed
]
