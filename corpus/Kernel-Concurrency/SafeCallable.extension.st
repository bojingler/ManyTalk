Extension { #name : #SafeCallable }

{ #category : #'*Kernel-Concurrency' }
SafeCallable >> privateGovernedBy: anAnswerPlan [
	"The entry of a future, a task or a fork that anAnswerPlan governs (spec §19.12.6; ADR-041 E, G): the
	runtime begins the child here, over the callable of its body. My activation carries the plan and the
	counts as that of BlockClosure >> privateGovernedBy: does. It is the base of the child, so the default
	action of an exception comes before the plan, and the child's logical stack does not show it."
	<primitive: #planMarker>
	| counts |
	counts := anAnswerPlan privateCounts.
	^ self value
]
