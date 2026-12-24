"Fixture of SelectedRegionTest: AllocationDomain whose process asks for its own cancellation as soon as
a domain is selected and before the block begins. A cancellation from outside is accepted there now
and then, when the block is sent ensure:, a scheduling safe point (§8.2); this one always is: the
fixture yields until then."
Class {
	#name : #SelectionCancelledFixture,
	#superclass : #AllocationDomain,
	#classVars : [ 'Cancellation' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
SelectionCancelledFixture class >> initialize [
	"Boot phase: the variable, shared and sealed."
	Cancellation := ProcessLocal default: nil
]

{ #category : #selecting }
SelectionCancelledFixture class >> select: anAuthority cancelling: aCancellation during: aBlock [
	"select:during:, aCancellation requested between the selection and aBlock."
	Cancellation value: aCancellation.
	^ self select: anAuthority during: aBlock
]

{ #category : #private }
SelectionCancelledFixture class >> privateSelect: anAuthorityOrNil [
	super privateSelect: anAuthorityOrNil.
	Cancellation value cancel.
	[ true ] whileTrue: [ Processor yield ]
]
