"The reflective snapshot primitives read one published version (ADR-021 L.12 and ADR-011's
amendment; spec §28.1, §28.3; slice WS-A11.1). Behavior >> methodDictionary copies the published
selectors and methods pairwise into one runtime Array before its first send and builds the
IdentityDictionary from that copy alone, and Behavior >> subclasses copies the one SUBCLASSES Array
it took a reference of, so a snapshot taken while another process installs and removes methods, or
defines and binds subclasses, is internally consistent: every selector's method answers that
selector and belongs to the class, the size is the count of the entries, no entry is nil, and a
subclass list holds classes of the receiver only and never shrinks. Under the parallel executor
(manytalk test --parallel, the soak of docs/conformance.md) the writer and the readers run on
several workers at once; under the reference executor they interleave by the seed. Every run defines
fresh classes (an identity hash in their names), so a soak exercises new ones at every seed. The
patterns live on the class side so that the spawned blocks capture a class and Integers only, never
the test case, which is process-owned."
Class {
	#name : #BehaviorSnapshotTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
BehaviorSnapshotTest class >> freshClassNamed: aString [
	"A fresh identity class under IdentityObject, sealed and bound, with a name no run has used."
	| class |
	class := Behavior primDefine: {
		#name -> (aString , (Array new: 1) identityHash printString , 'x') asSymbol.
		#superclass -> #IdentityObject.
		#category -> #'Kernel-Tests' }.
	class privateSealDefined.
	^ class primBind
]

{ #category : #patterns }
BehaviorSnapshotTest class >> method: anIndex in: aClass [
	"The method m<anIndex>, answering its index, compiled in aClass and installed nowhere."
	^ Compiler compile: 'm' , anIndex printString , ' ^ ' , anIndex printString in: aClass classified: #snapshot
]

{ #category : #patterns }
BehaviorSnapshotTest class >> install: count methodsIn: aClass [
	"Installs the methods m1 to m<count>."
	1 to: count do: [ :i | aClass addSelector: ('m' , i printString) asSymbol withMethod: (self method: i in: aClass) ]
]

{ #category : #patterns }
BehaviorSnapshotTest class >> churn: count methodsOf: aClass times: rounds [
	"The writer: rounds times, removes one of the count methods and installs it again, then
	installs an extra method and removes it — every step a code modification of the method
	dictionary published under the world stop (§28.3). The methods are compiled once, before the
	rounds, and the same objects installed again: the race is between publications and snapshots,
	not compilations, which the in-image compiler (slice WS-B6.3) makes the slow part of a
	collector-stress run. Answers rounds."
	| methods extra |
	methods := (1 to: count) collect: [ :i | self method: i in: aClass ].
	extra := Compiler compile: 'extra ^ #extra' in: aClass classified: #snapshot.
	1 to: rounds do: [ :round | | index |
		index := round \\ count + 1.
		aClass removeSelector: ('m' , index printString) asSymbol.
		aClass addSelector: ('m' , index printString) asSymbol withMethod: (methods at: index).
		aClass addSelector: #extra withMethod: extra.
		aClass removeSelector: #extra ].
	^ rounds
]

{ #category : #patterns }
BehaviorSnapshotTest class >> inconsistenciesOf: count methodsOf: aClass over: snapshots [
	"The reader: takes snapshots of aClass's method dictionary and counts those that are not
	internally consistent — a key that is not a Symbol, a method that does not answer its key as
	its selector or does not belong to aClass, a size that is not the count of the entries, or a
	count outside count - 1 to count + 1 (one method removed, or the extra one installed)."
	| var bad |
	bad := 0.
	1 to: snapshots do: [ :s | | dictionary var entries var broken |
		dictionary := aClass methodDictionary.
		entries := 0.
		broken := false.
		dictionary keysAndValuesDo: [ :selector :method |
			entries := entries + 1.
			(selector isSymbol and: [ method selector == selector and: [ method methodClass == aClass ] ])
				ifFalse: [ broken := true ] ].
		(broken or: [ entries ~= dictionary size or: [ entries < (count - 1) or: [ entries > (count + 1) ] ] ])
			ifTrue: [ bad := bad + 1 ] ].
	^ bad
]

{ #category : #patterns }
BehaviorSnapshotTest class >> define: count subclassesOf: aClass named: aPrefix [
	"The writer: defines, seals and binds count subclasses of aClass one after the other, each
	the publication of a longer SUBCLASSES Array under the world stop (ADR-021 C.3). Answers
	count."
	1 to: count do: [ :i | | subclass |
		subclass := Behavior primDefine: { #name -> (aPrefix , i printString) asSymbol. #superclass -> aClass }.
		subclass privateSealDefined.
		subclass primBind ].
	^ count
]

{ #category : #patterns }
BehaviorSnapshotTest class >> inconsistentSubclassListsOf: aClass over: snapshots [
	"The reader: takes snapshots of aClass's subclasses and counts those that are not consistent
	— an entry that is nil or not a class whose superclass is aClass, or a list shorter than the
	one before (a publication never loses an entry)."
	| var bad var last |
	bad := 0.
	last := 0.
	1 to: snapshots do: [ :s | | list |
		list := aClass subclasses.
		((list allSatisfy: [ :each | each notNil and: [ each isClass and: [ each superclass == aClass ] ] ])
			and: [ list size >= last ])
			ifFalse: [ bad := bad + 1 ].
		last := list size ].
	^ bad
]

{ #category : #tests }
BehaviorSnapshotTest >> testMethodDictionarySnapshotsStayConsistentUnderInstallsAndRemovals [
	"L.12: one writer churns the methods of a fresh class while three readers snapshot its method
	dictionary; every snapshot is internally consistent, and the dictionary is whole afterwards."
	| class writer readers dictionary |
	class := self class freshClassNamed: 'SnapshotMethods'.
	self class install: 6 methodsIn: class.
	writer := [ BehaviorSnapshotTest churn: 6 methodsOf: class times: 120 ] future.
	readers := (1 to: 3) collect: [ :k | [ BehaviorSnapshotTest inconsistenciesOf: 6 methodsOf: class over: 120 ] future ].
	self assert: 120 equals: writer value.
	readers do: [ :each | self assert: 0 equals: each value ].
	dictionary := class methodDictionary.
	self assert: 6 equals: dictionary size.
	self deny: (dictionary includesKey: #extra).
	1 to: 6 do: [ :i | self assert: i equals: (class new perform: ('m' , i printString) asSymbol) ]
]

{ #category : #tests }
BehaviorSnapshotTest >> testSubclassSnapshotsStayConsistentUnderDefinitions [
	"L.12: one writer defines and binds subclasses of a fresh class while three readers snapshot
	its subclasses; every snapshot holds classes of the receiver only and never shrinks, and the
	list is whole afterwards."
	| parent prefix writer readers |
	parent := self class freshClassNamed: 'SnapshotParent'.
	prefix := parent name , 'Sub'.
	writer := [ BehaviorSnapshotTest define: 24 subclassesOf: parent named: prefix ] future.
	readers := (1 to: 3) collect: [ :k | [ BehaviorSnapshotTest inconsistentSubclassListsOf: parent over: 150 ] future ].
	self assert: 24 equals: writer value.
	readers do: [ :each | self assert: 0 equals: each value ].
	self assert: 24 equals: parent subclasses size.
	self assert: (parent subclasses allSatisfy: [ :each | each superclass == parent ]).
	self assert: 24 equals: (Smalltalk allClasses count: [ :each | each superclass == parent ])
]
