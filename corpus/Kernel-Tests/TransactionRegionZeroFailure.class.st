"Fixture of TransactionFailureTest's region-0 cases (spec §19.2, §19.4-19.5, §3.4.1; ADR-019
L.3, D.3, D.7; slice WS-X1.2): a typed failure whose class side answers the instance the boot
process allocated (shared) — a region-0 exception, whose fields are shared locations under their
stripes. Signalled inside a transaction, its message text and signal context are written into
the attempt's redo buffer, and the export reads its fields in the attempt's view: the attempt's
own writes first, a read-set entry otherwise, a read that cannot be made consistent retrying the
transaction instead of exporting. note is #immutableText; reference is a #survivingReference, so
an object the attempt allocated that it stored there makes the delivery descriptive, while one
from before the attempt survives with its identity. Only shareable values can be stored into its
fields (a shared region's objects, values, nil); reset clears them by ordinary writes."
Class {
	#name : #TransactionRegionZeroFailure,
	#superclass : #Error,
	#instVars : [ 'note', 'reference' ],
	#classVars : [ 'Shared' ],
	#escapeSchema : { #tag : #TransactionRegionZeroFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #note : #immutableText, #reference : #survivingReference }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
TransactionRegionZeroFailure class >> initialize [
	"Boot phase: the instance allocated by the boot process, in region 0."
	Shared := self new
]

{ #category : #accessing }
TransactionRegionZeroFailure class >> shared [
	"The region-0 instance."
	^ Shared
]

{ #category : #accessing }
TransactionRegionZeroFailure class >> reset [
	"The region-0 instance's message text, note and reference back to nil, by ordinary writes."
	Shared setNote: nil reference: nil.
	Shared messageText: nil
]

{ #category : #initialization }
TransactionRegionZeroFailure >> setNote: aString reference: anObject [
	note := aString.
	reference := anObject
]

{ #category : #accessing }
TransactionRegionZeroFailure >> note [
	^ note
]

{ #category : #accessing }
TransactionRegionZeroFailure >> reference [
	^ reference
]

{ #category : #accessing }
TransactionRegionZeroFailure >> storedMessageText [
	"The messageText field itself (messageText answers the class's description for nil)."
	^ messageText
]
