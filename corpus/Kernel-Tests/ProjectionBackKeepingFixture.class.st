"Fixture of ProjectedReportGraphTest (ADR-016 §3): a ProjectionKeepingFixture that tells what it always
describes before what it may keep."
Class {
	#name : #ProjectionBackKeepingFixture,
	#superclass : #ProjectionKeepingFixture,
	#exportProjection : { #fields : { #made : #projection, #kept : #survivingReference }, #limits : { #nodes : 14, #sequenceLength : 2 } },
	#category : 'Kernel-Tests'
}
