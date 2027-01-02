"A context is a view of one activation (spec §28.1): it shows its process the activation while that runs, and nothing afterwards; it changes nothing in it
and moves no control; and another process learns from it which activation it is, and no more."
Class {
	#name : #ConformanceLiveContextTest,
	#superclass : #TestCase,
	#instVars : [ 'marks' ],
	#category : 'Conformance-Execution'
}

{ #category : #support }
ConformanceLiveContextTest class >> nameOf: aBlock [
	"The name of the error that aBlock signals, or #none."
	^ [ aBlock value. #none ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #support }
ConformanceLiveContextTest class >> readsOf: aContext [
	"Every read of §28.1's table but the identification."
	^ {
		[ aContext receiver ]. [ aContext tempAt: 1 ]. [ aContext variableNamed: #first ]. [ aContext variableNamed: #absent ].
		[ aContext tempAt: 99 ]. [ aContext sender ]. [ aContext home ] }
]

{ #category : #support }
ConformanceLiveContextTest class >> changesOf: aContext [
	"Every operation that is rejected."
	^ {
		[ aContext tempAt: 1 put: 3 ]. [ aContext variableNamed: #first put: 3 ]. [ aContext tempAt: 99 put: 3 ].
		[ aContext sender: nil ]. [ aContext receiver: nil ]. [ aContext method: nil ]. [ aContext pc: 0 ].
		[ aContext return ]. [ aContext return: 3 ]. [ aContext resume ]. [ aContext resume: 3 ]. [ aContext restart ].
		[ aContext unwindTo: aContext ]. [ aContext terminate ]. [ aContext jump ].
		[ aContext copy ]. [ aContext shallowCopy ]. [ aContext deepCopy ]. [ aContext copyStack ] }
]

{ #category : #support }
ConformanceLiveContextTest class >> namesOf: blocks [
	"The different answers of nameOf: for the blocks."
	^ (blocks collect: [ :each | self nameOf: each ]) asSet asArray
]

{ #category : #support }
ConformanceLiveContextTest class >> evaluate: aBlock [
	"The send makes an activation of the block."
	^ aBlock value
]

{ #category : #support }
ConformanceLiveContextTest class >> contextWith: first and: second [
	"The context of an activation that has ended when it arrives."
	^ thisContext
]

{ #category : #support }
ConformanceLiveContextTest class >> endedBlockOf: first [
	^ self evaluate: [ thisContext ]
]

{ #category : #support }
ConformanceLiveContextTest class >> occupyTheFrameOf: first with: second [
	"An activation where the one of contextWith:and: has been, and its own context."
	^ { thisContext isLive. thisContext }
]

{ #category : #tests }
ConformanceLiveContextTest >> testALiveActivation [
	"What the table answers for the process whose activation it is."
	| first context seen |
	first := 7.
	context := thisContext.
	self assert: context isLive.
	self assert: context process == Processor activeProcess.
	self assert: context receiver == self.
	self assert: context home == context.
	self deny: context isBlockContext.
	self assert: #testALiveActivation equals: context selector.
	self assert: 7 equals: (context variableNamed: #first).
	self assert: 7 equals: (context variableNamed: 'first').
	self assert: 7 equals: (context tempAt: 1).
	self assert: #(#first #context #seen) asArray equals: context variableNames.
	self should: [ context variableNamed: #absent ] raise: InvalidArgument.
	self should: [ context tempAt: 99 ] raise: SubscriptOutOfBounds.
	self assert: context sender isLive.
	seen := self class evaluate: [ { thisContext home == context. thisContext isBlockContext. thisContext sender sender == context } ].
	self assert: #(true true true) asArray equals: seen
]

{ #category : #tests }
ConformanceLiveContextTest >> testAnActivationThatHasEnded [
	<conforms: 'F-34.3-600'>
	"Dead, and it stays so: also when another activation runs at its place, after a collection, and in a transaction."
	{ self class contextWith: 1 and: 2. self class endedBlockOf: 1 } do: [ :context |
		| look |
		look := [
			self deny: context isLive.
			self assert: #(#InvalidContextOperation) asArray equals: (self class namesOf: (self class readsOf: context)).
			self assert: context process == Processor activeProcess.
			self assert: context homeMethod selector equals: context selector.
			self assert: (context printString endsWith: context selector).
			self assert: context pc isInteger.
			self assert: context sourceText equals: (context isBlockContext ifTrue: [ '[ thisContext ]' ] ifFalse: [ context method sourceCode ]) ].
		look value.
		self assert: (self class occupyTheFrameOf: 3 with: 4) first.
		look value.
		RuntimeDiagnostics collectGarbage.
		look value.
		Transaction atomic: [ look value. nil ] ]
]

{ #category : #tests }
ConformanceLiveContextTest >> testNothingIsWrittenThroughAContext [
	<conforms: 'F-34.3-601'>
	"Live or dead, an argument, a var and a variable that is assigned once: refused, and each is what it was."
	| var changing fixed context |
	changing := #before.
	fixed := #once.
	context := thisContext.
	1 to: 3 do: [ :i | self should: [ context tempAt: i put: #after ] raise: InvalidContextOperation ].
	self should: [ context variableNamed: #changing put: #after ] raise: InvalidContextOperation.
	self assert: { #before. #once } equals: { changing. fixed }.
	self assert: #before equals: (context variableNamed: #changing).
	changing := #by.
	self assert: #by equals: (context variableNamed: #changing).
	self should: [ (self class contextWith: 1 and: 2) tempAt: 1 put: 3 ] raise: InvalidContextOperation
]

{ #category : #tests }
ConformanceLiveContextTest >> testNoContextMovesControl [
	<conforms: 'F-34.3-602'>
	<conforms: 'F-34.3-603'>
	"Of the running activation, of one below it that holds a cleanup, and of the methods of a scope, of a restart and of a transaction. Each is refused, in
	the activation that asks: the code after it runs, every cleanup runs once, and each scope ends as it would have."
	| cleaned |
	marks := OrderedCollection new.
	cleaned := [
		self refuseEverythingUpFrom: thisContext.
		marks add: #after.
		#answer ] ensure: [ marks add: #cleaned ].
	self assert: #answer equals: cleaned.
	self assert: #(#after #cleaned) asArray equals: marks asArray.
	self assert: 4 equals: (TaskScope run: [ :scope |
		| child |
		child := scope fork: [ 4 ].
		self refuseEverythingUpFrom: thisContext.
		scope join.
		child value ]).
	self assert: #restarted equals: ([ [ self refuseEverythingUpFrom: thisContext. Error signal. #notHere ]
		withRestart: #useIt offering: #() do: [ #restarted ] ] on: Error do: [ :e | e invokeRestart: #useIt ]).
	self assert: 5 equals: (Transaction atomic: [ self refuseEverythingUpFrom: thisContext. 5 ])
]

{ #category : #support }
ConformanceLiveContextTest >> refuseEverythingUpFrom: aContext [
	"On aContext and the activations that lead to it, up to the test's own."
	| var context depth var steps |
	context := aContext.
	depth := self depthOf: thisContext.
	steps := 0.
	[ context notNil and: [ steps < 12 ] ] whileTrue: [
		self assert: #(#InvalidContextOperation) asArray equals: (self class namesOf: (self class changesOf: context)).
		self assert: context isLive.
		context := context sender.
		steps := steps + 1 ].
	self assert: depth equals: (self depthOf: thisContext)
]

{ #category : #support }
ConformanceLiveContextTest >> depthOf: aContext [
	| var context var depth |
	context := aContext.
	depth := 0.
	[ context notNil ] whileTrue: [ depth := depth + 1. context := context sender ].
	^ depth
]

{ #category : #tests }
ConformanceLiveContextTest >> testAnotherProcessLearnsWhichActivationItIs [
	<conforms: 'F-34.3-604'>
	"Of an activation that runs and of one that has ended, met in the storage of its process that is lent to a child: every read and every change signals
	OwnershipError, before it is known whether the activation lives. Which activation it is, everybody may know."
	| region shelf told owner |
	region := OwnedRegion create.
	shelf := region allocateDuring: [ Array new: 3 ].
	shelf at: 1 put: thisContext; at: 2 put: (self class contextWith: 1 and: 2); at: 3 put: (self class endedBlockOf: 1).
	told := SharedStorage size: 12 initial: nil.
	owner := Processor activeProcess.
	TaskScope run: [ :scope |
		scope
			fork: [ 1 to: 3 do: [ :i |
				| context |
				context := shelf at: i.
				told at: i put: ((ConformanceLiveContextTest namesOf: (ConformanceLiveContextTest readsOf: context) , (ConformanceLiveContextTest changesOf: context)) asReadOnlyCopy).
				told at: 3 + i put: (ConformanceLiveContextTest nameOf: [ context isLive ]).
				told at: 6 + i put: context selector.
				told at: 9 + i put: (context process == owner and: [ context printString notEmpty and: [ context sourceText = (context isBlockContext ifTrue: [ '[ thisContext ]' ] ifFalse: [ context method sourceCode ]) ] ]) ] ]
			under: (BorrowRequest readOnly: (region registerRangeOf: shelf from: 1 length: 3)) ].
	1 to: 3 do: [ :i |
		self assert: #(#OwnershipError) asArray equals: (told at: i) asArray.
		self assert: #OwnershipError equals: (told at: 3 + i).
		self assert: (told at: 9 + i) ].
	self
		assert: #(#testAnotherProcessLearnsWhichActivationItIs #contextWith:and: #endedBlockOf:) asArray
		equals: ((7 to: 9) collect: [ :i | told at: i ]) asArray.
	self assert: thisContext isLive
]

{ #category : #tests }
ConformanceLiveContextTest >> testTheVariablesOfABlock [
	<conforms: 'F-34.3-520'>
	"Those that it uses of the scopes around it, by name, with what they hold now, also where only a block in it uses one, and after its home has ended. Another
	process learns the names alone."
	| fixed var changing block region shelf told |
	fixed := 5.
	changing := #before.
	block := [ :own | | another | another := own. { [ fixed ]. changing. another } ].
	self assert: #(#fixed #changing) asArray equals: block variableNames.
	self assert: 5 equals: (block variableNamed: #fixed).
	self assert: #before equals: (block variableNamed: 'changing').
	changing := #after.
	self assert: #after equals: (block variableNamed: #changing).
	self should: [ block variableNamed: #own ] raise: InvalidArgument.
	self assert: #() asArray equals: [ :x | x ] variableNames.
	self assert: 7 equals: ((self class blockOver: 7) variableNamed: #anObject).
	region := OwnedRegion create.
	shelf := region allocateDuring: [ Array with: block ].
	told := SharedStorage size: 2 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ | other |
				other := shelf at: 1.
				told at: 1 put: other variableNames asLiteralArray.
				told at: 2 put: (ConformanceLiveContextTest namesOf: { [ other variableNamed: #fixed ]. [ other variableNamed: #changing ] }) asReadOnlyCopy ]
			under: (BorrowRequest readOnly: (region registerRangeOf: shelf from: 1 length: 1)) ].
	self assert: #(#fixed #changing) equals: (told at: 1).
	self assert: #(#OwnershipError) asArray equals: (told at: 2) asArray
]

{ #category : #support }
ConformanceLiveContextTest class >> blockOver: anObject [
	^ [ anObject ]
]

{ #category : #tests }
ConformanceLiveContextTest >> testATurnEndsAtItsOwnMethod [
	"What starts an actor's turn is the runtime's, so the chain of senders doesn't lead to it."
	| actor |
	actor := (Actor spawn: TurnContextActor) reference.
	self assert: #('TurnContextActor>>chain') asArray equals: (actor request: #chain) value asArray.
	self
		assert: #('[] in TurnContextActor>>chainInABlock' 'TurnContextActor>>chainInABlock') asArray
		equals: ((actor request: #chainInABlock) value select: [ :each | each includesSubstring: 'TurnContextActor' ]) asArray.
	self assert: 'TurnContextActor>>chainInABlock' equals: (actor request: #chainInABlock) value last
]

{ #category : #tests }
ConformanceLiveContextTest >> testVariablesOfOneNameInMergedBlocks [
	"Two blocks of control messages with a variable of one name each, one in the other, and the method's own beside them: the one that the place in the source means."
	| answers inner |
	answers := OrderedCollection new.
	true ifTrue: [ | x | x := #first. answers add: (thisContext variableNamed: #x) ].
	true ifTrue: [ | x | x := #second. answers add: (thisContext variableNamed: #x).
		#(1) isEmpty ifFalse: [ | x | x := #within. answers add: (thisContext variableNamed: #x) ].
		answers add: (thisContext variableNamed: #x) ].
	self assert: #(#first #second #within #second) asArray equals: answers asArray.
	"Here none of them is meant."
	self should: [ thisContext home variableNamed: #x ] raise: InvalidArgument.
	inner := [ :y | true ifTrue: [ | z | z := y + 1. thisContext variableNamed: #z ] ifFalse: [ | z | z := y. z ] ].
	self assert: 4 equals: (inner value: 3)
]

{ #category : #tests }
ConformanceLiveContextTest >> testTheHomeOfAnothersBlock [
	<conforms: 'F-34.3-520'>
	"The process that has made the block sees its home, also when that has ended. Another sees the method that it is written in, while the first one
	lives and when it has terminated."
	| region shelf told left own seen |
	own := [ :x | x + 1 ].
	seen := [ thisContext home ].
	self assert: seen value == thisContext.
	self assert: own home == thisContext.
	self deny: (self class endedHome) home isLive.
	region := OwnedRegion create.
	shelf := region allocateDuring: [ Array with: own with: seen ].
	told := SharedStorage size: 2 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ told at: 1 put: (shelf at: 1) home; at: 2 put: (shelf at: 2) value ]
			under: (BorrowRequest readOnly: (region registerRangeOf: shelf from: 1 length: 2)) ].
	"The other one evaluates it: its activation is that process's, and its home is not."
	self assert: (told at: 2) equals: (HomeDescriptor ofBlock: seen compiledBlock).
	self assert: (told at: 1) equals: (HomeDescriptor ofBlock: own compiledBlock).
	self assert: #testTheHomeOfAnothersBlock equals: (told at: 1) selector.
	self assert: #ConformanceLiveContextTest equals: (told at: 1) className.
	self assert: (told at: 1) isValue.
	#(#receiver #sender #tempAt: #variableNamed: #home #return: #restart) do: [ :each | self deny: ((told at: 1) respondsTo: each) ].
	"A child of a scope, which has terminated, left the block in its storage, and that is this process's now."
	left := TaskScope run: [ :scope |
		| child |
		child := scope fork: [ { [ :y | y ] } ].
		scope join.
		child value ].
	self assert: left first home equals: (HomeDescriptor ofBlock: left first compiledBlock).
	self assert: 'the home ConformanceLiveContextTest>>testTheHomeOfAnothersBlock' equals: left first home printString
]

{ #category : #support }
ConformanceLiveContextTest class >> endedHome [
	^ [ 3 ]
]

{ #category : #tests }
ConformanceLiveContextTest >> testTheHomeOfAChildsBody [
	"§28.1: a block that has crossed a boundary has the description in place of a home context, in the body and in a block made in it."
	| texts |
	texts := {
		[ thisContext home printString ] future value.
		(Task execute: [ thisContext home printString ]) value.
		TaskScope run: [ :scope | (scope fork: [ ConformanceLiveContextTest evaluate: [ thisContext home printString ] ]) value ].
		((Array with: 1) parallelCollect: [ :x | thisContext home printString ]) first.
		[ thisContext home printString ] asSafeCallable value }.
	self assert: (texts allSatisfy: [ :each | each = 'the home ConformanceLiveContextTest>>testTheHomeOfAChildsBody' ]).
	self assert: [ thisContext sender isNil ] future value
]

{ #category : #tests }
ConformanceLiveContextTest >> testALiteralBlockIsAnActivationWhereItNamesItsContext [
	"§28.1: thisContext answers the activation that evaluates it, for a block that stands where it is evaluated too."
	| method |
	method := thisContext.
	self assert: [ thisContext isBlockContext ] value.
	self assert: ([ :x | thisContext isBlockContext and: [ (thisContext tempAt: 1) == x ] ] value: 7).
	self assert: [ thisContext sender == method ] value.
	self assert: [ [ thisContext sender sender == method ] value ] value.
	self deny: [ thisContext ] value isLive.
	self assert: ([ :x | x ] value: thisContext) == method.
	"The blocks of the control messages have no activation of their own."
	true ifTrue: [ self assert: thisContext == method ].
	1 to: 1 do: [ :i | self assert: thisContext == method ]
]

{ #category : #support }
ConformanceLiveContextTest class >> contextAfterFilling: aWeakArray [
	"A context of an activation whose receiver stays, and whose variables were the only ones to hold what is in aWeakArray."
	| var captured kept var plain |
	captured := Array new: 1000.
	plain := Array new: 1000.
	aWeakArray at: 1 put: captured; at: 2 put: plain.
	kept := [ captured size ].
	self assertSize: kept value.
	^ thisContext
]

{ #category : #support }
ConformanceLiveContextTest class >> assertSize: anInteger [
	anInteger = 1000 ifFalse: [ self error: 'the block saw another Array' ]
]

{ #category : #tests }
ConformanceLiveContextTest >> testAContextKeepsNothingOfItsActivation [
	<conforms: 'F-34.3-600'>
	"§28.1: a context that is kept keeps alive nothing that the activation held, whether a block had captured it or not."
	| held context |
	held := WeakArray new: 2.
	context := self class contextAfterFilling: held.
	RuntimeDiagnostics collectGarbage.
	self assert: (held at: 1) isNil.
	self assert: (held at: 2) isNil.
	self deny: context isLive.
	self assert: #contextAfterFilling: equals: context selector
]

{ #category : #tests }
ConformanceLiveContextTest >> testOneActivationHasOneContext [
	"Whoever asks, and in whichever way. What an activation's blocks share is shown to nobody."
	| here block |
	here := thisContext.
	block := [ thisContext home ].
	self assert: here == thisContext.
	self assert: block value == here.
	self assert: block home == here.
	self assert: [ thisContext sender ] value == here.
	self assert: [ 1 / 0 ] home == here.
	self assert: (self class nameOf: [ block basicAt: 2 ]) equals: #OwnershipError.
	self assert: (self class nameOf: [ block instVarAt: 2 ]) equals: #SubscriptOutOfBounds
]

{ #category : #tests }
ConformanceLiveContextTest >> testAViewThatATransactionHasAskedFor [
	"The activation is older than the transaction. What it asks for stays valid after the transaction has been discarded and a collection has passed, and
	the transaction's own activations are over."
	| here inner kept |
	here := OrderedCollection new.
	kept := [ thisContext ].
	inner := [ Transaction atomic: [
		| var context |
		context := thisContext.
		[ context isNil ] whileFalse: [ context := context sender ].
		Error signal: 'discard' ] ] on: Error do: [ :e | e return: e signalerContext ].
	RuntimeDiagnostics collectGarbage.
	here add: thisContext.
	self assert: here first isLive.
	self assert: here first == kept home.
	self assert: #testAViewThatATransactionHasAskedFor equals: here first selector.
	self assert: (here first variableNamed: #here) == here.
	self assert: (inner isNil or: [ inner isLive not ])
]

{ #category : #support }
ConformanceLiveContextTest class >> askedTwice [
	| first |
	first := thisContext.
	^ { first. thisContext }
]

{ #category : #tests }
ConformanceLiveContextTest >> testAContextThatIsAskedForTwiceIsOne [
	"One activation has one context. Where it ended in the source nobody writes down, so it tells its whole method."
	| asked |
	asked := self class askedTwice.
	self assert: (asked at: 1) == (asked at: 2).
	self deny: (asked at: 1) isLive.
	self assert: (asked at: 1) method sourceCode equals: (asked at: 1) sourceText
]

{ #category : #tests }
ConformanceLiveContextTest >> testAHomeThatNobodyHadLookedAt [
	"Its activation has ended before anybody asked: it tells which one it was, and its whole method in the source. Asked for the first time by a transaction that is
	discarded, it is there afterwards."
	| home block |
	block := self class endedHome.
	[ Transaction atomic: [ block home. Error signal: 'discard' ] ] on: Error do: [ :e | e return: nil ].
	RuntimeDiagnostics collectGarbage.
	(1 to: 2000) collect: [ :i | Array new: 5 ].
	self assert: #endedHome equals: block home selector.
	self assert: block home == block home.
	home := self class endedHome home.
	self deny: home isLive.
	self assert: #endedHome equals: home selector.
	self deny: home == self class endedHome home.
	self assert: home process == Processor activeProcess.
	self assert: 0 equals: home pc.
	self assert: home method sourceCode equals: home sourceText
]
