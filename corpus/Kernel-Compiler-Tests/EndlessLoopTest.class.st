"A loop without an end where a value is wanted: returned with ^ or assigned to a variable of the scope
around, within a block (§6.8.3, §6.9.6). It never completes, so nothing reaches the return or the store.
The block contains them all the same, as its source does, and both compilers made code that the verifier
refused. My methods are compiled by manytalk build and run here; both compilers are held to each other."
Class {
	#name : #EndlessLoopTest,
	#superclass : #TestCase,
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #fixture }
EndlessLoopTest >> returnWhileRunning: aBlock [
	^ [ ^ [ aBlock value ] repeat ] value
]

{ #category : #fixture }
EndlessLoopTest >> assignWhileRunning: aBlock [
	"The variable lies two blocks further out, and its old value stays."
	| var last |
	last := #before.
	[ [ [ last := [ aBlock value ] repeat ] value ] value ] on: Error do: [ :error | error return: nil ].
	^ last
]

{ #category : #fixture }
EndlessLoopTest >> retrying: aBlock [
	| var never |
	never := #never.
	^ [ aBlock value ] on: Error do: [ :error | never := [ error retry ] repeat ]
]

{ #category : #fixture }
EndlessLoopTest >> leaving: aBlock [
	"A return within the loop leaves the method, and with it the return around the loop."
	^ [ ^ [ aBlock value ifTrue: [ ^ #left ] ] repeat ] value
]

{ #category : #helpers }
EndlessLoopTest >> failingAfter: anInteger [
	| var rounds |
	rounds := 0.
	^ [
		rounds := rounds + 1.
		rounds > anInteger ifTrue: [ Error signal: rounds printString ].
		rounds = anInteger ]
]

{ #category : #tests }
EndlessLoopTest >> testALoopWithoutAnEndIsReturnedOrAssigned [
	"Often enough for compiled code."
	1 to: 300 do: [ :i |
		| var tries |
		self
			assert: ([ self returnWhileRunning: (self failingAfter: 3) ] on: Error do: [ :error | error return: error messageText ])
			equals: '4'.
		self assert: (self assignWhileRunning: (self failingAfter: 2)) equals: #before.
		self assert: (self leaving: (self failingAfter: 3)) equals: #left.
		tries := 0.
		self
			assert: (self retrying: [ tries := tries + 1. tries < 4 ifTrue: [ Error signal ]. tries ])
			equals: 4 ]
]

{ #category : #tests }
EndlessLoopTest >> testBothCompilersMakeTheSame [
	#('m ^ [ ^ [ self foo ] repeat ]'
		'm: aBlock | var t | aBlock on: Error do: [ :e | t := [ e retry ] repeat ]'
		'm | var t | ^ [ self foo: (t := [ self bar ] repeat) ]'
		'm | var t | ^ [ [ t := [ self bar ] repeat ] ]'
		'm | var t | ^ [ :x | x ifTrue: [ t := [ self bar ] repeat ] ifFalse: [ t ] ]'
		'm ^ [ :x | x ifTrue: [ ^ [ self bar ] repeat ]. [ ^ x ] ]'
		'm ^ [ :x | ^ x ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ] ]'
		'm ^ [ ^ [ ^ [ self foo ] repeat ] ]'
		'm ^ [ ^ self foo: [ self bar ] repeat ]'
		'm | var t | ^ [ [ true ] whileTrue: [ t := [ self bar ] repeat ]. [ ^ t ] ]') do: [ :source | | inImage inRust |
			inImage := Compiler compile: source in: EndlessLoopTest classified: nil.
			inRust := Compiler primCompile: source in: EndlessLoopTest classified: nil.
			self assert: inRust disassembly equals: inImage disassembly ]
]

{ #category : #tests }
EndlessLoopTest >> testABlockContainsWhatItsSourceNames [
	"As with a statement behind such a loop: the block captures the cell, and has the return. A boundary
	refuses both before anything runs."
	<expectsBoundaryRejection>
	| var cell messageOf refusals |
	cell := nil.
	messageOf := [ :aBlock | aBlock on: Error do: [ :error | error return: error messageText ] ].
	refusals := {
		messageOf value: [ [ cell := [ self foo ] repeat ] asSafeCallable ].
		messageOf value: [ [ [ self foo ] repeat. cell := 1 ] asSafeCallable ].
		messageOf value: [ [ ^ [ Processor yield ] repeat ] asSafeCallable ].
		messageOf value: [ [ [ Processor yield ] repeat. ^ 1 ] asSafeCallable ] }.
	self assert: (refusals allSatisfy: [ :each | each isKindOf: String ]).
	self assert: (refusals at: 1) equals: (refusals at: 2).
	self assert: (refusals at: 3) equals: (refusals at: 4).
	self deny: (refusals at: 1) = (refusals at: 3)
]
