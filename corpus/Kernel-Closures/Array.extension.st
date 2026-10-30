Extension { #name : #Array }

{ #category : #'*Kernel-Closures' }
Array >> asCapturePlan [
	"The snapshot shorthand of ADR-013: an Array of Symbols names the mutable cells a plan
	snapshots, so [ ... ] futureUnder: #(total) is [ ... ] futureUnder: (CapturePlan
	snapshotting: #(total)). Written as a literal in the under: position the Array never comes
	here: both compilers build its plan once, a capture-plan literal (ADR-022 J row 3); an Array
	held in a variable is converted here when the operation runs. A literal array keeps the
	compile-time resolution of its names against the capture manifest (ADR-004) and the lint of
	ADR-012. InvalidArgument when an
	element is not a Symbol. Array >> , stays the collection concatenation (#(a) , #(b) is the
	shorthand #(a b)); a composition with any other plan element starts from a plan
	(#(a) asCapturePlan , other)."
	^ CapturePlan snapshotting: self
]
