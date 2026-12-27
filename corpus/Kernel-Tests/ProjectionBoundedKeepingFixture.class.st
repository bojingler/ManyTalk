"Fixture of ProjectionAtFurtherBoundariesTest (ADR-016 §3): a ProjectionKeepingFixture whose projection has limits."
Class {
	#name : #ProjectionBoundedKeepingFixture,
	#superclass : #ProjectionKeepingFixture,
	#exportProjection : { #fields : { #kept : #survivingReference, #made : #projection }, #limits : { #depth : 2, #nodes : 12, #bytes : 40, #sequenceLength : 5 } },
	#category : 'Kernel-Tests'
}
