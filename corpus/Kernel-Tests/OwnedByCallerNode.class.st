"Fixture of OwnedByCallerTest (slice WS-K73; D174 (3)): an identity object with a named slot and
indexed slots. A range footprint covers indexed slots only, never a named one (§4.13.3), so a
lease of every indexed slot does not cover the object whole and its borrower does not hold it as
its own; a subregion's lease covers it, named slot and all."
Class {
	#name : #OwnedByCallerNode,
	#superclass : #IdentityObject,
	#type : #variable,
	#instVars : [ 'label' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
OwnedByCallerNode >> label [
	^ label
]
