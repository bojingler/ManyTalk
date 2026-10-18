"I am the failed outcome of a parallel reduction — parallelFold:initial:,
parallelReduceFixed:initial:, parallelReduce:initial: and their under: forms (spec §12.7;
ADR-018 F.6): the failures in fold position or in left-to-right postorder of the tree. A failed
or cancelled node makes its dependents unrunnable; nothing substitutes the initial value or an
operand for a missing one (F-34.3-070)."
Class {
	#name : #ReductionFailure,
	#superclass : #StructuredFailure,
	#category : 'Kernel-Structured'
}
