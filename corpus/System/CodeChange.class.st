"I am the abstract root of the compound code modifications the tools ask PackageManager to apply
(ADR-021 C.1; §28.3): a value hierarchy whose instances describe one change completely — what
to change, with what, and what the requester knew — so that a change crosses into the manager's
turn as data and is applied there, by the one writer, in one non-reentrant turn. My concrete
subclasses are MethodSave and MethodRemoval (C.2, applied since slice WS-C8.1), PackageDefinition
and PackageRemoval (C.6, the manager's registry, WS-C8.1), and ClassSave, ClassUpdate and
ClassRemoval (C.3-C.6, declared by WS-C8.1 and applied since slice WS-C8.2: a class definition or
new version, a header change in place after the classifier, a removal).

A change is immutable and holds Symbols, Strings, Integers, Booleans and read-only Arrays of
them only, so it crosses every boundary as data (the method changes without an Array are
reference-free, ADR-016 §2). PackageManager apply:
aCodeChange answers a CodeChangeResult or signals CodeChangeRefused; apply:ifRefused: answers the
CodeChangeRefusal value instead of signalling. applyIn: is the double dispatch the manager's turn
uses: each subclass sends the manager its own applyXxx: message. kind names the kind of change as
a Symbol (#methodSave, #methodRemoval, #classSave, #classUpdate, #classRemoval,
#packageDefinition, #packageRemoval), which is not the SystemChange kind the change publishes
(#methodAdded, #methodChanged, #methodRemoved, #packageDefined, #packageRemoved, #classDefined,
#classChanged, #classVersioned, #classRemoved; ADR-021 C.7; a PackageDefinition that redefines
publishes #packageChanged since slice WS-K42)."
Class {
	#name : #CodeChange,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'System'
}

{ #category : #private }
CodeChange class >> methodTriples: aCollection [
	"aCollection, the methods that come with a change of a class (ClassSave, ClassUpdate), as a
	read-only Array of { side. source. category } Arrays, with a class's name as a fourth element for a method
	of a class below the changed one (ClassUpdate); InvalidArgument for anything else."
	aCollection do: [ :each |
		((each size = 3 or: [ each size = 4 and: [ (each at: 4) isNil or: [ (each at: 4) isString ] ] ])
			and: [ (#(#instance #class) includes: (each at: 1))
			and: [ (each at: 2) isString
			and: [ (each at: 3) isNil or: [ (each at: 3) isString ] ] ] ])
			ifFalse: [ ^ InvalidArgument signal: 'a method of a class definition is { side. source. category } or { side. source. category. className }: the side #instance or #class, the source a String, the category a Symbol or nil, the class a Symbol' ] ].
	^ (aCollection asArray collect: [ :each |
		((each size = 3 or: [ (each at: 4) isNil ])
			ifTrue: [ { each at: 1. each at: 2. each at: 3 } ]
			ifFalse: [ { each at: 1. each at: 2. each at: 3. (each at: 4) asSymbol } ]) asReadOnlyCopy ]) asReadOnlyCopy
]

{ #category : #accessing }
CodeChange >> kind [
	"The kind of change, as a Symbol: #methodSave, #methodRemoval, #classSave,
	#classUpdate, #classRemoval, #packageDefinition or #packageRemoval."
	^ self subclassResponsibility
]

{ #category : #applying }
CodeChange >> applyIn: aPackageManager [
	"Apply the receiver in aPackageManager's turn (PackageManager >> apply:, the double
	dispatch): answers a CodeChangeResult, or a CodeChangeRefusal when nothing was changed."
	^ self subclassResponsibility
]

{ #category : #testing }
CodeChange >> isMethodChange [
	"Whether the receiver changes one method (a save or a removal)."
	^ false
]

{ #category : #printing }
CodeChange >> printOn: aStream [
	aStream nextPutAll: self class name; nextPut: $(; print: self kind; nextPut: $)
]
