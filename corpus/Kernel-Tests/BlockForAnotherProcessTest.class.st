"Every operation that takes a block for another process asks how many arguments the block takes, and
refuses one that it cannot run with InvalidArgument before anything is accepted (§4.11.4, §6.1;
ADR-011's amendment on the arguments of a child's block). The operations are those that declare
<boundaryBlock:kind:> in the image, so one that is added later is tried here as well: it fails this
test when it does not ask, and when nobody has said here how many arguments its block may take. The
operations that keep a block in the calling process are in a list of their own: each signals an Error
there, too."
Class {
	#name : #BlockForAnotherProcessTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
BlockForAnotherProcessTest >> blocks [
	"One block for each number of arguments from 0 to 4. They answer what a sort block does."
	^ { [ true ]. [ :a | true ]. [ :a :b | true ]. [ :a :b :c | true ]. [ :a :b :c :d | true ] }
]

{ #category : #fixture }
BlockForAnotherProcessTest >> numbersFor: aSelector [
	"How many arguments the block may take, by the beginning of the operation's selector. A callable is
	made of any block: whoever evaluates it gives the arguments."
	#( #('future' #(0)) #('execute' #(0)) #('fork' #(0 1)) #('parallelCollect' #(1 2)) #('parallelDo:' #(1 2))
		#('parallelReduce' #(2 3)) #('parallelSort:' #(2)) #('on:' #(1)) #('asSafeCallable' #(0 1 2 3 4)) )
		do: [ :each | (aSelector beginsWith: (each at: 1)) ifTrue: [ ^ each at: 2 ] ].
	self fail: 'say in numbersFor: how many arguments the block of #' , aSelector asString , ' may take'
]

{ #category : #fixture }
BlockForAnotherProcessTest >> argumentFor: aKeyword [
	"What to pass beside the block, by the end of the keyword: futureUnder: as under:."
	| keyword |
	keyword := aKeyword asLowercase.
	(keyword endsWith: 'under') ifTrue: [ ^ #() ].
	(keyword endsWith: 'answering') ifTrue: [ ^ AnswerPlan on: KeyNotFound choose: #useNil with: #() ].
	(keyword endsWith: 'transferto') ifTrue: [ ^ TransferReceiver new ].
	keyword = 'on' ifTrue: [ ^ #default ].
	keyword = 'initial' ifTrue: [ ^ nil ].
	self fail: 'say in argumentFor: what to pass for ' , aKeyword , ':'
]

{ #category : #fixture }
BlockForAnotherProcessTest >> receiversFor: aBehavior scope: aScope [
	"Receivers whose operation is that of aBehavior, for one that does not take the block itself: with two
	elements and with none, since an empty input is refused what every other is (§11.2)."
	(Behavior isMeta: aBehavior) ifTrue: [ ^ { Behavior instanceSideOf: aBehavior } ].
	aBehavior == TaskScope ifTrue: [ ^ { aScope } ].
	(aBehavior == Collection or: [ aBehavior == SequenceableCollection ])
		ifTrue: [ ^ { Array with: 2 with: 1. Array new: 0 } ].
	(aBehavior == ValueSequence or: [ aBehavior == LiteralArray ]) ifTrue: [ ^ { #(2 1). #() } ].
	self fail: 'say in receiversFor:scope: what understands the operations of ' , (Behavior nameOf: aBehavior) asString
]

{ #category : #fixture }
BlockForAnotherProcessTest >> operations [
	"The methods of the kernel that take a block for another process. A program may declare its own."
	| found |
	found := OrderedCollection new.
	Smalltalk allClasses do: [ :class |
		{ class. Behavior classOf: class } do: [ :side |
			(Behavior methodDictionaryOf: side) do: [ :method |
				((method hasPragma: #boundaryBlock:kind:) and: [ self isKernel: class ]) ifTrue: [ found add: method ] ] ] ].
	^ found
]

{ #category : #fixture }
BlockForAnotherProcessTest >> isKernel: aClass [
	"Whether the kernel's packages define aClass."
	| package |
	package := Behavior packageOf: aClass.
	^ package notNil and: [ package asString beginsWith: 'Kernel-' ]
]

{ #category : #fixture }
BlockForAnotherProcessTest >> classOfErrorOf: aMethod to: aReceiver passing: aBlock at: aPosition [
	"The class of the Error that the operation signals in this process for aBlock, or nil. What it started
	is awaited."
	| selector arguments answer |
	selector := aMethod selector.
	arguments := Array new: selector numArgs.
	(selector asString substrings: ':') withIndexDo: [ :keyword :index |
		index <= arguments size ifTrue: [
			arguments at: index put: (index = aPosition
				ifTrue: [ (selector beginsWith: 'forkAll') ifTrue: [ { [ nil ]. aBlock } ] ifFalse: [ aBlock ] ]
				ifFalse: [ self argumentFor: keyword ]) ] ].
	self assert: (Behavior lookupSelector: selector in: (Behavior classOf: aReceiver)) methodClass == aMethod methodClass.
	answer := [ aReceiver perform: selector withArguments: arguments ] on: Error do: [ :error | ^ error class ].
	((answer isKindOf: Future) or: [ answer isKindOf: Task ]) ifTrue: [ answer awaitOutcome ].
	(answer isKindOf: TransferReceiver) ifTrue: [ [ answer claim ] on: Error do: [ :error | error return: nil ] ].
	^ nil
]

{ #category : #tests }
BlockForAnotherProcessTest >> testEveryOperationAsksHowManyArgumentsTheBlockTakes [
	| wrong |
	wrong := OrderedCollection new.
	self operations do: [ :method |
		| position numbers |
		position := (method pragmaAt: #boundaryBlock:kind:) at: 1.
		numbers := self numbersFor: method selector.
		self blocks doWithIndex: [ :block :index |
			[ TaskScope run: [ :scope |
				(position = 0 ifTrue: [ { block } ] ifFalse: [ self receiversFor: method methodClass scope: scope ]) do: [ :receiver |
					| class |
					class := self classOfErrorOf: method to: receiver passing: block at: position.
					(numbers includes: index - 1) = (class ~~ InvalidArgument) ifFalse: [
						wrong add: { method selector. index - 1. class printString } ] ] ] ]
				on: ScopeFailure
				do: [ :failure | wrong add: { method selector. index - 1. failure messageText } ] ] ].
	self assert: #() asArray equals: wrong asArray
]

{ #category : #tests }
BlockForAnotherProcessTest >> testTheOperationsAreFound [
	| selectors |
	selectors := self operations collect: [ :method | method selector ].
	#( #future #futureUnder: #futureAnswering: #futureSupervised #futureTransferTo: #futureTransferTo:under: #execute:
		#execute:on: #execute:transferTo:under: #executeSupervised: #fork: #forkAll: #forkAll:under: #forkSupervised:
		#parallelCollect: #parallelCollectTransfer: #parallelDo: #parallelReduce:initial: #parallelReduceFixed:initial:
		#parallelSort: #on: #asSafeCallable ) do: [ :each | self assert: (selectors includes: each) description: each asString ]
]

{ #category : #tests }
BlockForAnotherProcessTest >> testARefusedBlockLeavesNothingBehind [
	"No child, nothing bound, and the process that asked goes on, in a future of its own as well."
	| receiver before ran |
	receiver := TransferReceiver new.
	before := RuntimeDiagnostics ledgerCounts at: 1.
	self should: [ [ :x | x ] futureTransferTo: receiver ] raise: InvalidArgument.
	self should: [ Task execute: [ :x :y | x ] transferTo: receiver ] raise: InvalidArgument.
	self assert: (RuntimeDiagnostics ledgerCounts at: 1) <= before.
	self assert: receiver isPending.
	[ | region |
		region := OwnedRegion create.
		TransferResult root: 7 unit: (TransferUnit define: region) ] futureTransferTo: receiver.
	self assert: 7 equals: receiver claim.
	ran := OrderedCollection new.
	self
		assert: 'a future or a task takes a block of no argument'
		equals: ([ [ [ :x | x ] future ] ensure: [ ran add: #cleanup ] ] on: InvalidArgument do: [ :error | error return: error messageText ]).
	self assert: #(#cleanup) asArray equals: ran asArray.
	self assert: #refused equals: [ [ [ :x | x ] future. #accepted ] on: InvalidArgument do: [ :error | error return: #refused ] ] future value.
	self should: [ Transaction atomic: [ [ :x | x ] future ] ] raise: TransactionEffectError
]

{ #category : #tests }
BlockForAnotherProcessTest >> testABlockThatStaysInTheProcessSignalsAnErrorThere [
	"The operations that evaluate their block in the calling process, with a block that takes another
	number of arguments."
	| cases wrong |
	cases := {
		{ #value. Error. [ [ :x | x ] value ] }.
		{ #value:. Error. [ [ 1 ] value: 2 ] }.
		{ #ensure:. Error. [ [ 1 ] ensure: [ :x | x ] ] }.
		{ #ifCurtailed:. nil. [ [ 1 ] ifCurtailed: [ :x | x ] ] }.
		{ #on:do:. Error. [ [ KeyNotFound signal ] on: KeyNotFound do: [ :a :b :c | 1 ] ] }.
		{ #protected. Error. [ [ :x | x ] on: KeyNotFound do: [ :e | 1 ] ] }.
		{ #collect:. Error. [ #(1 2) collect: [ 1 ] ] }.
		{ #run:. InvalidArgument. [ TaskScope run: [ :a :b | 1 ] ] }.
		{ #run:answering:. InvalidArgument. [ TaskScope run: [ 1 ] answering: (self argumentFor: 'answering') ] }.
		{ #atomic:. InvalidArgument. [ Transaction atomic: [ :x | x ] ] }.
		{ #atomic:answering:. InvalidArgument. [ Transaction atomic: [ :x | x ] answering: (self argumentFor: 'answering') ] }.
		{ #atomicNested:. InvalidArgument. [ Transaction atomic: [ Transaction atomicNested: [ :x | x ] ] ] }.
		{ #afterCommit:. InvalidArgument. [ Transaction afterCommit: [ :x | x ] ] }.
		{ #afterCommitInside. InvalidArgument. [ Transaction atomic: [ Transaction afterCommit: [ :x | x ] ] ] }.
		{ #stepLimit:during:. InvalidArgument. [ Transaction stepLimit: 9 during: [ :x | x ] ] }.
		{ #rule:. InvalidArgument. [ WriteOnce rule: [ :x | x ] ] }.
		{ #TransferResult. Error. [ TransferResult build: [ :a :b | 1 ] ] }.
		{ #ActorSpec. Error. [ ActorSpec build: [ 1 ] ] }.
		{ #withRestart:do:. RestartSelectionError. [ [ [ KeyNotFound signal ] withRestart: #a do: [ :x | x ] ] on: KeyNotFound do: [ :e | e invokeRestart: #a ] ] }.
		{ #withRestart:offering:do:. InvalidArgument. [ [ 1 ] withRestart: #a offering: #() do: [ :x | x ] ] } }.
	wrong := OrderedCollection new.
	cases do: [ :each |
		| class |
		class := [ (each at: 3) value. nil ] on: Error do: [ :error | error return: error class ].
		class == (each at: 2) ifFalse: [ wrong add: { each at: 1. class printString } ] ].
	self assert: #() asArray equals: wrong asArray
]
