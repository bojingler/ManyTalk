Extension { #name : #Object }

{ #category : #'*Kernel-Shared' }
Object >> boundaryAssessmentFor: recipient mode: mode [
	"A preliminary shareability assessment (Companion §5; ADR-011 C.4): whether the receiver
	would be admissible at a boundary towards recipient — #child, #shared, or a Future or Task —
	in mode #repeatedSharing or #transfer. Answers #admissible, #inadmissible or
	#requiresValidation (the verdict would need another process's authority, or the publication
	itself). The assessment grants nothing and reserves nothing; the boundary validates again
	when the crossing happens (C-6-010). Unknown recipient or mode: InvalidArgument."
	<primitive: #boundaryAssess>
	^ InvalidArgument signal: 'boundaryAssessmentFor:mode: takes #child, #shared, a Future or a Task, and #repeatedSharing or #transfer'
]
