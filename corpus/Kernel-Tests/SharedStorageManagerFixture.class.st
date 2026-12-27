"Fixture of SharedStorageRangeTest and FootprintDescriptorTest: an actor behaviour that makes a shared
storage in one turn and manages it in the turns after (§4.14.4), or registers any footprint and keeps the
descriptor. For mt-interp's executor.rs it keeps the members of a subregion that has ended, too."
Class {
	#name : #SharedStorageManagerFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'control', 'ranges', 'weakMark', 'lookAlike' ],
	#category : 'Kernel-Tests'
}

{ #category : #turns }
SharedStorageManagerFixture >> makeStorage [
	control := SharedStorage managedSize: 3 initial: 0.
	^ control readWrite
]

{ #category : #turns }
SharedStorageManagerFixture >> referenceSize [
	^ control readOnly size
]

{ #category : #turns }
SharedStorageManagerFixture >> registerTwo [
	"The first slots of two ranges, 1 and 2, as 12."
	ranges := control registerDisjointRanges: #( #(1 1) #(2 2) ).
	^ (ranges at: 1) first * 10 + (ranges at: 2) first
]

{ #category : #turns }
SharedStorageManagerFixture >> registeredCount [
	^ control registeredFootprints size
]

{ #category : #turns }
SharedStorageManagerFixture >> lendWhole [
	"A child writes the first slot under an exclusive borrow of the whole storage."
	| shared |
	shared := control readWrite.
	^ TaskScope run: [ :scope |
		(scope fork: [ shared at: 1 put: #lent ] under: (BorrowRequest exclusive: control footprint)) value ]
]

{ #category : #turns }
SharedStorageManagerFixture >> unregisterFirst [
	control unregister: ranges first.
	^ self registeredCount
]

{ #category : #turns }
SharedStorageManagerFixture >> firstIsValid [
	"Whether the first range that registerTwo answered last is still registered."
	^ ranges first isValid
]

{ #category : #turns }
SharedStorageManagerFixture >> wholeIsValid [
	"Whether the footprint of the whole storage is valid."
	^ control footprint isValid
]

{ #category : #turns }
SharedStorageManagerFixture >> register: aKind in: aStorage [
	"FootprintDescriptorTest class >> register:markedIn:, in a turn of mine."
	ranges := FootprintDescriptorTest register: aKind markedIn: aStorage.
	^ ranges kind
]

{ #category : #turns }
SharedStorageManagerFixture >> keepOnlyTheDescriptorOf: aKind by: aSymbol [
	"Keep the descriptor of a footprint over storage with a new mark and, weakly, the mark. I have
	registered it myself for #me, or a task that has ended for #another. Beside it I keep an instance of
	the class that is no descriptor, made by basicNew."
	| cells |
	cells := SharedStorage size: 2 initial: nil.
	aSymbol == #me
		ifTrue: [ FootprintDescriptorTest register: aKind markedIn: cells ]
		ifFalse: [ (Task execute: [ FootprintDescriptorTest register: aKind markedIn: cells ]) awaitOutcome ].
	ranges := cells at: 1.
	weakMark := WeakArray with: (cells at: 2).
	lookAlike := FootprintDescriptor basicNew.
	^ 1
]

{ #category : #turns }
SharedStorageManagerFixture >> endASubregion [
	"Register two objects of a region that I manage in a subregion, end that, and keep the control, the
	objects and the descriptor."
	| region first second old |
	region := SharedRegion create.
	control := region control.
	first := region allocateDuring: [ Array with: 1 ].
	second := region allocateDuring: [ Array with: 2 ].
	old := control registerSubregionContaining: { first. second }.
	control unregister: old.
	ranges := { first. second. old }.
	^ 1
]

{ #category : #turns }
SharedStorageManagerFixture >> registerTheFormerMembers [
	"1 where they are registered anew and a child has written one of them, 0 where that is refused, and 10
	more if the old descriptor were valid."
	| answer first |
	first := ranges at: 1.
	answer := [ | new |
		new := control registerSubregionContaining: { first. ranges at: 2 }.
		TaskScope run: [ :scope | (scope fork: [ first at: 1 put: 3 ] under: (BorrowRequest exclusive: new)) value ].
		(first at: 1) = 3 ifTrue: [ 1 ] ifFalse: [ 2 ] ] on: Error do: [ :e | e return: 0 ].
	^ (ranges at: 3) isValid ifTrue: [ answer + 10 ] ifFalse: [ answer ]
]

{ #category : #turns }
SharedStorageManagerFixture >> holdsTheMark [
	"1 as long as the mark is there after a few collections, 0 when it is gone."
	3 timesRepeat: [ RuntimeDiagnostics collectGarbage ].
	^ weakMark first isNil ifTrue: [ 0 ] ifFalse: [ 1 ]
]
