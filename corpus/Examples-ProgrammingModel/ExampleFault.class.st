"How the structured examples of spec §33.6 (1–3, 12–14, 23, 27–29) observe a refusal from inside
a child: of: aBlock evaluates the block and answers #ok, or the class name of the authority,
boundary or delegation error it signalled as a Symbol (#BoundaryViolation, #OwnershipError,
#BorrowConflict, #InvalidFootprint, #ResourceExhausted, #AllocationDelegationDepthExceeded). A
child reports that Symbol into a SharedStorage cell, so its own outcome stays success and the
example asserts the refusal itself. A class-side method: a child calls it without capturing the
test case, which is process-owned and crosses no boundary (ADR-018 B.4)."
Class {
	#name : #ExampleFault,
	#superclass : #Object,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #probing }
ExampleFault class >> of: aBlock [
	"#ok after aBlock completed, or the name of the refusal it signalled."
	^ [ aBlock value. #ok ]
		on: BoundaryViolation, OwnershipError, BorrowConflict, InvalidFootprint, ResourceExhausted, AllocationDelegationDepthExceeded
		do: [ :e | e return: e class name ]
]

{ #category : #probing }
ExampleFault class >> cells: aSharedReference [
	"The cells of aSharedReference, in order, as an Array (what a test compares)."
	^ ((1 to: aSharedReference size) collect: [ :i | aSharedReference at: i ]) asArray
]
