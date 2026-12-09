"Fixture of DeepCopyContextTest and DeepCopyTest (slices WS-K73 and WS-K75; D180): an identity
object with a named slot and indexed slots. A range footprint covers indexed slots only, never a
named one (§4.13.3), so a lease of every indexed slot does not admit a read of the object whole,
which a deep copy makes (shallowCopy, ADR-018 B.4 step 4); a subregion's lease covers it, named
slot and all. DeepCopyTest numbers its slots as a deferred record does: the named one 1, the
indexed ones from 2."
Class {
	#name : #DeepCopyNode,
	#superclass : #IdentityObject,
	#type : #variable,
	#instVars : [ 'label' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
DeepCopyNode >> label [
	^ label
]

{ #category : #accessing }
DeepCopyNode >> label: anObject [
	label := anObject
]
