Extension { #name : #LiteralArray }

{ #category : #'*Kernel-Closures' }
LiteralArray >> asCapturePlan [
	"As Array >> asCapturePlan: the snapshot shorthand of ADR-013, an array of the names of the
	mutable cells a plan snapshots."
	^ CapturePlan snapshotting: self
]
