"Fixture of ProjectedReportGraphTest (ADR-016 §3): a ProjectionKeepingFixture with a limit of the depth alone."
Class {
	#name : #ProjectionDeepKeepingFixture,
	#superclass : #ProjectionKeepingFixture,
	#exportProjection : { #fields : { #kept : #survivingReference, #made : #projection }, #limits : { #depth : 3 } },
	#category : 'Kernel-Tests'
}
