"What the tests of a unit's members share (§4.17.4): a stray, which is a member of a region with a reference to storage
of the current process outside it. No recipient admits that reference, and the root of the transfer doesn't reach the
stray, so what holds the stray decides whether the region can go.

The strays are made by methods that have returned, with restricted Level 0's candidacy off, so that neither a frame nor
a speculative attempt holds one (ADR-022 D.5)."
Class {
	#name : #ConformanceTransferUnitCase,
	#superclass : #TestCase,
	#category : 'Conformance-Transfer'
}

{ #category : #support }
ConformanceTransferUnitCase class >> strayIn: aRegion [
	"A fresh member of aRegion that refers to storage of the current process outside it."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| outside |
		outside := OrderedCollection new.
		aRegion allocateDuring: [ Array with: outside ] ]
]

{ #category : #support }
ConformanceTransferUnitCase class >> leaveAStrayIn: aRegion [
	"Nothing holds the stray once this method has returned."
	self strayIn: aRegion
]

{ #category : #support }
ConformanceTransferUnitCase class >> weakStrayIn: aRegion [
	"A weak array of the current process, whose referent is a stray that nothing else holds."
	^ WeakArray with: (self strayIn: aRegion)
]

{ #category : #support }
ConformanceTransferUnitCase >> actor [
	"A fresh actor that receives units."
	^ (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'unitKeeper')) reference
]

{ #category : #support }
ConformanceTransferUnitCase >> rootIn: aRegion [
	^ aRegion allocateDuring: [ Array with: #root ]
]

{ #category : #support }
ConformanceTransferUnitCase >> send: aRoot of: aRegion [
	"Try to hand aRegion over to a fresh actor. Answers #accepted, or the name of the exception that refused it: the
	region is then still this process's, which dissolves the unit."
	^ self send: aRoot of: aRegion collecting: #never
]

{ #category : #support }
ConformanceTransferUnitCase >> send: aRoot of: aRegion collecting: aSymbol [
	"As send:of:, with a collection forced #beforeTheUnit is defined, #beforeTheTransfer, or #never."
	| unit outcome |
	aSymbol == #beforeTheUnit ifTrue: [ RuntimeDiagnostics collectGarbage ].
	unit := TransferUnit define: aRegion.
	aSymbol == #beforeTheTransfer ifTrue: [ RuntimeDiagnostics collectGarbage ].
	outcome := [ self actor send: #receive: with: (TransferArgument root: aRoot unit: unit).
		#accepted ]
			on: Error
			do: [ :e | e return: e class name asSymbol ].
	outcome == #accepted ifFalse: [
		unit unseal.
		self assert: #root equals: (aRoot at: 1) ].
	^ outcome
]

{ #category : #support }
ConformanceTransferUnitCase >> times [
	"When a collection is forced."
	^ #(#never #beforeTheUnit #beforeTheTransfer)
]
