"The reflective snapshot primitives read one published version (ADR-021 L.12 and ADR-011's
amendment; spec §28.1, §28.3; slice WS-A11.1). Behavior >> methodDictionary copies the published
selectors and methods pairwise into one runtime Array before its first send and builds the
IdentityDictionary from that copy alone, and Behavior >> subclasses copies the counted entries of
the one SUBCLASSES Array it took a reference of (since slice WS-K81 an Array with spare room,
appended in place under the world stop and doubled when full), so a snapshot taken while other
processes install and remove methods, or define and bind subclasses, is internally consistent: every
selector's method answers that selector and belongs to the class, the size is the count of the
entries, no entry is nil, and a subclass list holds classes of the receiver only and never shrinks;
writers appending to one superclass at once link every class once, each writer's in its own order.
Since slice WS-M1 (ADR-039) writers of one hashed method dictionary at once, beside readers that send
its methods, lose no method and find every one, and a class update beside them installs its generated
method with them.
Under the parallel executor (manytalk test --parallel, the soak of docs/maintain/conformance.md) the writer
and the readers run on several workers at once; under the reference executor they interleave by the
seed. Every run defines fresh classes (an identity hash in their names), so a soak exercises new
ones at every seed. The patterns live on the class side so that the spawned blocks capture a class
and Integers only, never the test case, which is process-owned."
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
BehaviorSnapshotTest class >> write: count methodsOf: aClass as: aPrefix times: rounds [
	"One of several writers of aClass: rounds times, installs count methods of its own, whose
	selectors begin with aPrefix, sends each, and removes them, those of the last round kept. The
	methods are compiled once (churn:methodsOf:times:). Answers the sends whose answer was wrong."
	| var bad selectors methods |
	bad := 0.
	selectors := (1 to: count) collect: [ :i | (aPrefix , i printString) asSymbol ].
	methods := (1 to: count) collect: [ :i |
		Compiler compile: aPrefix , i printString , ' ^ ' , i printString in: aClass classified: #snapshot ].
	1 to: rounds do: [ :round |
		1 to: count do: [ :i | aClass addSelector: (selectors at: i) withMethod: (methods at: i) ].
		1 to: count do: [ :i | (aClass new perform: (selectors at: i)) = i ifFalse: [ bad := bad + 1 ] ].
		round < rounds ifTrue: [ selectors do: [ :each | aClass removeSelector: each ] ] ].
	^ bad
]

{ #category : #patterns }
BehaviorSnapshotTest class >> missesOf: count methodsOf: aClass over: rounds [
	"A reader beside the writers: sends the methods m1 to m<count>, which no writer touches, rounds
	times, and answers how many answered anything else or were not in the dictionary."
	| var bad selectors |
	bad := 0.
	selectors := (1 to: count) collect: [ :i | ('m' , i printString) asSymbol ].
	1 to: rounds do: [ :round |
		1 to: count do: [ :i |
			((aClass new perform: (selectors at: i)) = i and: [ aClass includesSelector: (selectors at: i) ])
				ifFalse: [ bad := bad + 1 ] ] ].
	^ bad
]

{ #category : #patterns }
BehaviorSnapshotTest class >> copy: selectors from: aClass to: anotherClass [
	"A writer: installs aClass's methods of selectors in anotherClass, a class below it. Answers
	their number."
	selectors do: [ :each | anotherClass addSelector: each withMethod: (aClass compiledMethodAt: each) ].
	^ selectors size
]

{ #category : #patterns }
BehaviorSnapshotTest class >> define: count subclassesOf: aClass named: aPrefix [
	"The writer: defines, seals and binds count subclasses of aClass one after the other, each
	an append to aClass's SUBCLASSES under the world stop (ADR-021 C.3) — into its spare room, or
	into an Array of twice the count prepared outside the stop when it is full (slice WS-K81).
	Answers count."
	1 to: count do: [ :i | | subclass |
		subclass := Behavior primDefine: { #name -> (aPrefix , i printString) asSymbol. #superclass -> aClass }.
		subclass privateSealDefined.
		subclass primBind ].
	^ count
]

{ #category : #support }
BehaviorSnapshotTest class >> names: count prefixed: aString [
	"The names define:subclassesOf:named: gives, in its order, as Strings."
	^ (1 to: count) asArray collect: [ :i | aString , i printString ]
]

{ #category : #support }
BehaviorSnapshotTest class >> namesIn: aList prefixed: aString [
	"The names of aList's classes that begin with aString, in aList's order, as Strings."
	^ (aList collect: [ :each | each name asString ]) select: [ :name | name beginsWith: aString ]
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

{ #category : #support }
BehaviorSnapshotTest >> update: aClass whileWriting: selectors from: aParent [
	"One round of testAClassUpdateBesideWritersOfItsClassSideKeepsEveryMethod: a writer for each
	Array of selectors copies aParent's class-side methods to aClass's class side while an update
	adds a dynamic class variable."
	| writers updater |
	writers := selectors collect: [ :each | [ BehaviorSnapshotTest copy: each from: aParent class to: aClass class ] future ].
	updater := [ aClass primUpdate: { #classVars -> #('dynamic Mode := #off') }. true ] future.
	writers do: [ :each | self assert: 7 equals: each value ].
	self assert: updater value.
	self assert: (aClass class includesSelector: #initializeDeclaredBindings).
	self assert: 22 equals: aClass class selectors size.
	selectors do: [ :each | each do: [ :selector | self assert: (aClass class includesSelector: selector) ] ]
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
BehaviorSnapshotTest >> testMethodsWrittenByWritersAtOnceAreEachKeptAndFound [
	"ADR-039 (slice WS-M1): four writers install, send and remove twelve methods each of one fresh
	class, whose dictionary grows and shrinks under them, while two readers send four methods no
	writer touches. Every installation is prepared outside the world stop and again when another
	writer changed the dictionary meanwhile, so each method is there and answers, and the dictionary
	holds what the last rounds installed."
	| class writers readers dictionary |
	class := self class freshClassNamed: 'SnapshotWritten'.
	self class install: 4 methodsIn: class.
	writers := (1 to: 4) collect: [ :k |
		[ BehaviorSnapshotTest write: 12 methodsOf: class as: 'w' , k printString , 'x' times: 6 ] future ].
	readers := (1 to: 2) collect: [ :k | [ BehaviorSnapshotTest missesOf: 4 methodsOf: class over: 250 ] future ].
	writers do: [ :each | self assert: 0 equals: each value ].
	readers do: [ :each | self assert: 0 equals: each value ].
	dictionary := class methodDictionary.
	self assert: 52 equals: dictionary size.
	1 to: 4 do: [ :k |
		1 to: 12 do: [ :i | self assert: (dictionary includesKey: ('w' , k printString , 'x' , i printString) asSymbol) ] ]
]

{ #category : #tests }
BehaviorSnapshotTest >> testAClassUpdateBesideWritersOfItsClassSideKeepsEveryMethod [
	"ADR-021 C.8 and ADR-039 (slice WS-M1): a class update that adds a dynamic class variable
	installs the regenerated initializeDeclaredBindings into the metaclass's dictionary, which three
	writers fill at the same time: in every round the generated method and all of theirs are there."
	| parent selectors |
	parent := self class freshClassNamed: 'SnapshotUpdated'.
	selectors := (1 to: 3) collect: [ :k | ((1 to: 7) collect: [ :i | ('u' , k printString , 'x' , i printString) asSymbol ]) asArray asReadOnlyCopy ].
	selectors do: [ :each | each do: [ :selector |
		parent class addSelector: selector withMethod: (Compiler compile: selector , ' ^ #' , selector in: parent class classified: #snapshot) ] ].
	1 to: 16 do: [ :round |
		self
			update: (Behavior primDefine: { #name -> (parent name , 'R' , round printString) asSymbol. #superclass -> parent })
			whileWriting: selectors
			from: parent ]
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

{ #category : #tests }
BehaviorSnapshotTest >> testSubclassesAppendedByWritersAtOnceAreEachLinkedOnce [
	"Slice WS-K81 (the size audit's F20): four writers define and bind twelve subclasses each of one
	fresh class at once, while two readers snapshot its subclasses. Each append goes into the spare
	room under the world stop, or into an Array of twice the count prepared outside it — prepared
	again when another writer filled the room meanwhile —, so every class is linked once, on both
	sides, each writer's classes in the order it bound them, and every snapshot is consistent."
	| parent writers readers list |
	parent := self class freshClassNamed: 'SnapshotShared'.
	writers := (1 to: 4) collect: [ :k |
		[ BehaviorSnapshotTest define: 12 subclassesOf: parent named: parent name , 'W' , k printString , 'x' ] future ].
	readers := (1 to: 2) collect: [ :k | [ BehaviorSnapshotTest inconsistentSubclassListsOf: parent over: 100 ] future ].
	writers do: [ :each | self assert: 12 equals: each value ].
	readers do: [ :each | self assert: 0 equals: each value ].
	list := parent subclasses.
	self assert: 48 equals: list size.
	self assert: (list allSatisfy: [ :each | (list occurrencesOf: each) = 1 and: [ each superclass == parent ] ]).
	self assert: (list collect: [ :each | each class ]) equals: parent class subclasses.
	1 to: 4 do: [ :k | | prefix |
		prefix := parent name , 'W' , k printString , 'x'.
		self assert: (self class names: 12 prefixed: prefix) equals: (self class namesIn: list prefixed: prefix) ]
]

{ #category : #tests }
BehaviorSnapshotTest >> testASelectorIsTheInternedSymbol [
	"§1.1, §28.3: a completed Symbol that no table knows installs, finds and removes a method as the literal does,
	and a send finds what it installed. One still under construction installs nothing."
	| made class |
	made := [ :text | | bytes |
		bytes := Symbol basicNew: text size.
		text asByteArray doWithIndex: [ :byte :index | bytes basicAt: index put: byte ].
		bytes ].
	class := self class freshClassNamed: 'SelectorOwner'.
	self
		should: [ class addSelector: (made value: 'm1') withMethod: (self class method: 1 in: class) ]
		raise: Error.
	self deny: (class includesSelector: #m1).
	class addSelector: (made value: 'm1') complete withMethod: (self class method: 1 in: class).
	self assert: (class includesSelector: #m1).
	self assert: (class includesSelector: (made value: 'm1') complete).
	self assert: 1 equals: (class new perform: #m1).
	class removeSelector: (made value: 'm1') complete.
	self deny: (class includesSelector: #m1)
]

{ #category : #tests }
BehaviorSnapshotTest >> testAnUnfinishedSelectorIsNotPerformed [
	"§1.3: a Symbol under construction can still become another one. perform: refuses it, whatever its characters are
	now, for any receiver; nothing is sent to it, and a stand-in forwards nothing."
	#('yourself' 'hash' 'identityHash' 'class' 'nobodyHasThis') do: [ :text |
		| unfinished |
		unfinished := Symbol basicNew: text size.
		text asByteArray doWithIndex: [ :byte :index | unfinished basicAt: index put: byte ].
		{ 3. 'text'. OrderedCollection new.
			RemoteStandIn for: RemoteStandInUnroutedFixture oid: #[0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15] timeline: 7 } do: [ :each |
			self
				assert: #refused
				equals: ([ each perform: unfinished ]
					on: Error
					do: [ :e | e return: ((e messageText includesSubstring: 'completed Symbol') ifTrue: [ #refused ] ifFalse: [ e class name ]) ]) ] ]
]

{ #category : #tests }
BehaviorSnapshotTest >> testAMadeSelectorIsPerformed [
	"§1.1: a completed Symbol that the program has built is == to the literal, so perform: finds the method, with
	arguments, by super's way, for a protected selector and inside a transaction too. What nobody understands
	names the selector as before."
	| made message |
	made := [ :text | | bytes |
		bytes := Symbol basicNew: text size.
		text asByteArray doWithIndex: [ :byte :index | bytes basicAt: index put: byte ].
		bytes complete ].
	self assert: -7 equals: (7 perform: (made value: 'negated')).
	self assert: 9 equals: (7 perform: (made value: '+') with: 2).
	self assert: 9 equals: (7 perform: (made value: '+') withArguments: #(2)).
	self assert: (7 perform: (made value: '==') with: 7).
	self deny: ('a' perform: (made value: '~=') with: 'a').
	self assert: #abc hash equals: (#abc perform: (made value: 'hash')).
	self assert: -7 equals: (Transaction atomic: [ 7 perform: (made value: 'negated') ]).
	message := [ 7 perform: (made value: 'nobodyHasThis:') with: 1 ]
		on: MessageNotUnderstood
		do: [ :e | e return: e message ].
	self assert: message selector == #nobodyHasThis:.
	self assert: #(1) asArray equals: message arguments
]
