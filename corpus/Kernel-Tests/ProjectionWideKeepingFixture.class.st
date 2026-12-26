"Fixture of ProjectedReportGraphTest (ADR-016 §3): a ProjectionKeepingFixture with wide limits of nodes and bytes."
Class {
	#name : #ProjectionWideKeepingFixture,
	#superclass : #ProjectionKeepingFixture,
	#exportProjection : { #fields : { #kept : #survivingReference, #made : #projection }, #limits : { #nodes : 24, #bytes : 90 } },
	#category : 'Kernel-Tests'
}
