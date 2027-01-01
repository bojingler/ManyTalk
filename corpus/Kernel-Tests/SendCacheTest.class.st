"A place in compiled code remembers the methods of four classes that its receivers were of (D276).
Whatever it remembers, a send runs the method that a look-up would find now: with few classes and
with many, after a method was saved, removed or overridden, and with another process at the same place."
Class {
	#name : #SendCacheTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
SendCacheTest class >> ask: anObject [
	"The one place."
	^ anObject kind
]

{ #category : #support }
SendCacheTest class >> ask: objects rounds: aCount [
	"What the last of aCount rounds answers, and that the others answered the same."
	| var answers |
	answers := nil.
	aCount timesRepeat: [
		| now |
		now := (objects collect: [ :each | self ask: each ]) asArray.
		answers := (answers isNil or: [ answers = now ]) ifTrue: [ now ] ifFalse: [ #changed ] ].
	^ answers
]

{ #category : #support }
SendCacheTest >> define: aCount below: aClass [
	"As many classes, which no name is bound to. Of a package of its own, for a layout that changes."
	^ ((1 to: aCount) collect: [ :i |
		Behavior primDefine: {
			#name -> ('SendCache' , i printString , 'x' , (Array new: 1) identityHash printString) asSymbol.
			#superclass -> aClass.
			#instVars -> (aClass isSymbol ifTrue: [ #(#alpha) ] ifFalse: [ #() ]).
			#category -> #'Send-Caches'.
			#package -> #'Send-Caches' } ]) asArray
]

{ #category : #support }
SendCacheTest >> classes: aCount [
	"Each answers its number to kind."
	| classes |
	classes := self define: aCount below: #IdentityObject.
	classes withIndexDo: [ :class :i | self install: 'kind ^ ' , i printString in: class ].
	^ classes
]

{ #category : #support }
SendCacheTest >> install: aSource in: aClass [
	| method |
	method := Compiler compile: aSource in: aClass classified: #accessing.
	aClass addSelector: method selector withMethod: method
]

{ #category : #tests }
SendCacheTest >> testEveryReceiverRunsTheMethodOfItsClass [
	#(1 2 4 5 20) do: [ :count |
		| objects numbers |
		objects := ((self classes: count) collect: [ :class | class new ]) asArray.
		numbers := (1 to: count) asArray.
		self assert: numbers equals: (self class ask: objects rounds: 100).
		"Again, the other way round, and with the first at every second turn."
		self assert: numbers reversed asArray equals: (self class ask: objects reversed asArray rounds: 20).
		objects withIndexDo: [ :each :i |
			self assert: 1 equals: (self class ask: objects first).
			self assert: i equals: (self class ask: each) ] ]
]

{ #category : #tests }
SendCacheTest >> testAMethodSavedRemovedOrOverridden [
	| classes objects |
	classes := self classes: 4.
	objects := (classes collect: [ :class | class new ]) asArray.
	self assert: #(1 2 3 4) asArray equals: (self class ask: objects rounds: 50).
	self install: 'kind ^ #saved' in: (classes at: 3).
	self assert: #(1 2 #saved 4) asArray equals: (self class ask: objects rounds: 50).
	self install: 'kind | a b | a := 7. b := a + 1. ^ b' in: (classes at: 1).
	self assert: #(8 2 #saved 4) asArray equals: (self class ask: objects rounds: 50).
	(classes at: 2) removeSelector: #kind.
	self should: [ self class ask: (objects at: 2) ] raise: MessageNotUnderstood.
	self install: 'doesNotUnderstand: aMessage ^ aMessage selector' in: (classes at: 2).
	self assert: #(8 #kind #saved 4) asArray equals: (self class ask: objects rounds: 50).
	self install: 'kind ^ self' in: (classes at: 2).
	self assert: (self class ask: (objects at: 2)) == (objects at: 2)
]

{ #category : #tests }
SendCacheTest >> testAMethodThatSubclassesInherit [
	| parent classes objects |
	parent := (self define: 1 below: #IdentityObject) first.
	self install: 'kind ^ #parent' in: parent.
	classes := self define: 4 below: parent.
	objects := (classes collect: [ :class | class new ]) asArray.
	self assert: #(#parent #parent #parent #parent) asArray equals: (self class ask: objects rounds: 50).
	self install: 'kind ^ { 2. super kind }' in: (classes at: 2).
	self assert: { #parent. { 2. #parent }. #parent. #parent } equals: (self class ask: objects rounds: 50).
	self install: 'kind ^ #other' in: parent.
	self assert: { #other. { 2. #other }. #other. #other } equals: (self class ask: objects rounds: 50).
	(classes at: 2) removeSelector: #kind.
	self assert: #(#other #other #other #other) asArray equals: (self class ask: objects rounds: 50)
]

{ #category : #tests }
SendCacheTest >> testAClassWithAnotherLayout [
	"alpha is the first variable and then the second."
	| classes objects changed |
	classes := self define: 4 below: #IdentityObject.
	classes do: [ :class | self install: 'kind ^ alpha' in: class ].
	objects := (classes withIndexCollect: [ :class :i | class new instVarNamed: #alpha put: i; yourself ]) asArray.
	self assert: #(1 2 3 4) asArray equals: (self class ask: objects rounds: 50).
	changed := classes at: 3.
	Behavior primReshape: {
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#classes -> { { changed. #(#before #alpha) } } }.
	self assert: #(1 2 3 4) asArray equals: (self class ask: objects rounds: 50).
	self assert: nil equals: ((objects at: 3) instVarNamed: #before)
]

{ #category : #tests }
SendCacheTest >> testTwoProcessesAtOnePlace [
	| classes asking one two |
	classes := (self classes: 6) asReadOnlyCopy.
	asking := self class.
	one := [ (asking ask: ((1 to: 4) collect: [ :i | (classes at: i) new ]) asArray rounds: 200) asReadOnlyCopy ] future.
	two := [ (asking ask: ((1 to: 4) collect: [ :i | (classes at: 7 - i) new ]) asArray rounds: 200) asReadOnlyCopy ] future.
	self assert: '#(1 2 3 4)' equals: one value printString.
	self assert: '#(6 5 4 3)' equals: two value printString
]
