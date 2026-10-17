"I collect the elements of a CapturePlan for CapturePlan build: [ :plan | ... ] (ADR-013 §2), the
cascade form of a plan: CapturePlan build: [ :plan | plan snapshot: #counter; snapshot: #total ]
answers a plan equal to #(counter total) asCapturePlan. I am an ordinary identity object owned
by the process that builds the plan and used only inside the block: build: closes me and answers
the plan, after which every message of mine signals Error. snapshot: aSymbol adds a snapshot
entry for the var cell aSymbol names (§6.8.5), snapshotAll: anArray one for each of its names;
a name already present is not added again (the compatible repeated policy of §6.8.6), so the
plan keeps the first occurrence as , does. A name that is not a Symbol is InvalidArgument at
once. Snapshot names given here are resolved at boundary setup, not at compile time (ADR-013,
Consequences). The borrow and allocation messages arrive with BorrowRequest and
AllocationRequest in M4."
Class {
	#name : #CapturePlanBuilder,
	#superclass : #IdentityObject,
	#instVars : [ 'names', 'closed' ],
	#category : 'Kernel-Closures'
}

{ #category : #initialization }
CapturePlanBuilder >> initialize [
	names := OrderedCollection new.
	closed := false
]

{ #category : #building }
CapturePlanBuilder >> snapshot: aSymbol [
	"Add a snapshot entry for the mutable cell named aSymbol."
	self checkOpen.
	aSymbol isSymbol ifFalse: [ ^ InvalidArgument signal: 'a capture plan names its cells with Symbols, not ', aSymbol printString ].
	(names includes: aSymbol) ifFalse: [ names add: aSymbol ]
]

{ #category : #building }
CapturePlanBuilder >> snapshotAll: cellNames [
	"Add a snapshot entry for each name of cellNames (an Array of Symbols), in order."
	self checkOpen.
	(cellNames isCollection and: [ cellNames isSymbol not ]) ifFalse: [ ^ InvalidArgument signal: 'snapshotAll: takes an Array of Symbols, not ', cellNames printString ].
	cellNames do: [ :each | self snapshot: each ]
]

{ #category : #building }
CapturePlanBuilder >> plan [
	"The plan described so far, a completed CapturePlan; closes me (sent by CapturePlan
	build:)."
	self checkOpen.
	closed := true.
	^ CapturePlan snapshotting: names asArray
]

{ #category : #testing }
CapturePlanBuilder >> isClosed [
	^ closed
]

{ #category : #private }
CapturePlanBuilder >> checkOpen [
	closed ifTrue: [ ^ self error: 'a CapturePlanBuilder is used only inside the block of CapturePlan build:' ]
]

{ #category : #printing }
CapturePlanBuilder >> printOn: aStream [
	aStream nextPutAll: 'a CapturePlanBuilder'.
	closed ifTrue: [ aStream nextPutAll: ' (closed)' ]
]
