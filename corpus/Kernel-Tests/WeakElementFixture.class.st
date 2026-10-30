"An identity object with a number, for the weak collections' tests (ADR-023 F.2; slice
WS-W1.1): what a weak position holds — values are refused there (D47) — and what the tests keep
in their own temporaries and instance variables, so that no assertion depends on an entry nothing
else holds (A.4 items 1 and 2). It sorts by its number (<=) and prints it, for
IterableContractTest's unordered fixtures and for the failure messages. The class side supplies
what the tests share: one value of each kind a weak position refuses (valuesOfEveryKind), identity
objects of several regions and kinds (identityObjectsOfEveryKind), elements whose identity hashes
collide modulo a capacity, so that they probe from one home slot (collidingElements:modulo:), and
fresh class names for the run-time definitions."
Class {
	#name : #WeakElementFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'number' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
WeakElementFixture class >> number: anInteger [
	^ self new setNumber: anInteger
]

{ #category : #fixtures }
WeakElementFixture class >> valuesOfEveryKind [
	"One value of each kind a weak position refuses (ADR-023 A.3, D47): immediates, true and false,
	a String, a Symbol, completed values of the numeric domain (a Fraction, a Float, a large
	Integer) and of a value class (an Association), and a value that embeds an identity object."
	^ { 3. -7. $a. true. false. 'text'. #symbol. 3 / 4. 2.5. 100000000000000000000000000000. 1 -> 2. #key -> OrderedCollection new }
]

{ #category : #fixtures }
WeakElementFixture class >> identityObjectsOfEveryKind [
	"Identity objects of several regions and kinds, which a weak position takes (ADR-023 A.3): a
	fresh object of the calling process, a mutable collection, a class, a region-0 object (the
	Transcript's façade), a SharedReference (a protocol object) and a read-only literal Array."
	^ { self number: 1. OrderedCollection new. Object. Transcript. SharedStorage size: 1 initial: nil. #(1 2) }
]

{ #category : #fixtures }
WeakElementFixture class >> collidingElements: count modulo: capacity [
	"count fresh fixtures whose identity hashes are congruent modulo capacity, so that a table of
	that capacity probes them from one home slot (ADR-023 A.7). Among count * capacity fresh
	objects some residue has count of them."
	| byResidue |
	byResidue := Dictionary new.
	1 to: count * capacity do: [ :index |
		| element group |
		element := self number: index.
		group := byResidue at: element identityHash \\ capacity ifAbsentPut: [ OrderedCollection new ].
		group add: element.
		group size = count ifTrue: [ ^ group asArray ] ].
	^ self error: 'no residue reached ' , count printString
]

{ #category : #fixtures }
WeakElementFixture class >> freshClassName: aString [
	"A class name no run has used: the prefix with the identity hash of a fresh object."
	^ (aString , (Array new: 1) identityHash printString , 'x') asSymbol
]

{ #category : #initialization }
WeakElementFixture >> setNumber: anInteger [
	number := anInteger
]

{ #category : #accessing }
WeakElementFixture >> number [
	^ number
]

{ #category : #comparing }
WeakElementFixture >> <= aFixture [
	"Ordered by number, for sorted:."
	^ number <= aFixture number
]

{ #category : #printing }
WeakElementFixture >> printOn: aStream [
	aStream nextPutAll: 'a WeakElementFixture('; print: number; nextPut: $)
]
