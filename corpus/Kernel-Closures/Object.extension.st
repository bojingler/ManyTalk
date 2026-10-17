Extension { #name : #Object }

{ #category : #'*Kernel-Closures' }
Object >> asCapturePlan [
	"The CapturePlan the receiver stands for as the under: argument of a boundary-crossing
	operation (ADR-013 §2): a plan answers itself, an Array of Symbols is the snapshot
	shorthand, and from M4 a BorrowRequest or an AllocationRequest is a one-element plan.
	Anything else is not a plan: InvalidArgument, before the operation has any effect."
	^ InvalidArgument signal: 'not a capture plan: ', self printString, ' (a CapturePlan, an Array of Symbols naming var cells, or a plan element)'
]
