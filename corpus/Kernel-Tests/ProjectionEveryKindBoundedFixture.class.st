"Fixture of ProjectedReportGraphTest (ADR-016 §3): a ProjectionEveryKindFixture whose projection has limits."
Class {
	#name : #ProjectionEveryKindBoundedFixture,
	#superclass : #ProjectionEveryKindFixture,
	#exportProjection : { #fields : { #source : #immutableText, #items : #boundedSequence, #value : #completedValue, #number : #scalar, #other : #optional, #bytes : #immutableBytes, #kept : #survivingReference, #made : #projection }, #limits : { #nodes : 26, #bytes : 90, #sequenceLength : 3 } },
	#category : 'Kernel-Tests'
}
