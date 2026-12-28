"Reified contexts as views of the running process's own activations (spec §28.1, §5.2, §17.4).

- F-34.3-598 ('thisContext and its sender chain answering the activations of the current logical
  process only'): the chain of the test process runs over its own sends and block activations to a
  base activation without a sender, through a handler and into a transaction too; the chain of a
  child — a future, a task, a fork, an invocation of a parallel collection, inside a transaction as
  well — holds the method the child sent and the child's own body, and ends there, though the
  creator waits for the child and its worker may run it.
- F-34.3-599 ('reads ... through a live context of the same process answering their current
  values, and inside a transaction the values of the attempt's view'): the receiver, an argument
  and temporaries of a method and of a block, before and after their activation and a block it
  handed out assigned them, in compiled code too; inside an attempt what the attempt assigned,
  after an abort what the variable held before it, and in a retried attempt nothing of the
  discarded one.

The code of an activation (Context >> method) tells which activation a context denotes: a child
logs it, since a context crosses no boundary. valueOf:in: finds a variable's slot by its name
(temps: arguments first, then the temporaries)."
Class {
	#name : #ConformanceContextTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #contexts }
ConformanceContextTest class >> chainFrom: aContext [
	"aContext and its senders, the innermost first, to the activation whose sender is nil."
	| chain var each |
	chain := OrderedCollection new.
	each := aContext.
	[ each isNil ] whileFalse: [
		chain add: each.
		each := each sender ].
	^ chain asArray
]

{ #category : #contexts }
ConformanceContextTest class >> logChainIn: aLog [
	"Log the code of every activation of the running process, this one first."
	(self chainFrom: thisContext) do: [ :each | self logEntry: each method in: aLog ]
]

{ #category : #contexts }
ConformanceContextTest class >> valueOf: aSymbol in: aContext [
	"What aContext answers for its argument or temporary named aSymbol."
	| index |
	index := aContext method temps findFirst: [ :each | (each at: 1) asSymbol == aSymbol ].
	^ aContext tempAt: index
]

{ #category : #tasks }
ConformanceContextTest class >> countAround: aCell log: aLog [
	"F-34.3-599's task (role attempt599): an attempt reads its count through this activation's
	context, counts, reads it again, notes both — a note survives the rollback — and updates
	aCell, so that a conflicting write retries it. After the transaction the task logs the count
	as the context answers it."
	| var count context |
	Processor activeProcess name: 'attempt599'.
	count := 10.
	context := thisContext.
	Transaction atomic: [ | before |
		before := self valueOf: #count in: context.
		count := count + 1.
		self note: 'saw599 ' , before printString , ' ' , (self valueOf: #count in: context) printString.
		aCell at: 1 put: (aCell at: 1) + 1 ].
	self logEntry: (self valueOf: #count in: context) in: aLog
]

{ #category : #fixtures }
ConformanceContextTest >> evaluate: aBlock [
	^ aBlock value
]

{ #category : #fixtures }
ConformanceContextTest >> evaluate: aBlock with: anObject [
	^ aBlock value: anObject
]

{ #category : #fixtures }
ConformanceContextTest >> readsThrough: aContext [
	"What another activation of the process reads through aContext, an activation of
	readsOfAMethod: or of its kind: the receiver, the argument and two temporaries."
	^ { aContext receiver.
		self class valueOf: #anArgument in: aContext.
		self class valueOf: #changing in: aContext.
		self class valueOf: #fixed in: aContext }
]

{ #category : #fixtures }
ConformanceContextTest >> readsOfAMethod: anArgument [
	"The reads through this activation's context before an assignment, after it, and after a block
	it handed out assigned the variable."
	| var changing fixed context before between after |
	changing := #first.
	fixed := #bound.
	context := thisContext.
	before := self readsThrough: context.
	changing := #second.
	between := self readsThrough: context.
	self evaluate: [ :value | changing := value ] with: #third.
	after := self readsThrough: context.
	^ { before. between. after }
]

{ #category : #fixtures }
ConformanceContextTest >> readsOfABlock: anObject [
	"The same reads through the context of a block activation."
	^ self
		evaluate: [ :anArgument |
			| var changing fixed context before between after |
			changing := #first.
			fixed := #bound.
			context := thisContext.
			before := self readsThrough: context.
			changing := #second.
			between := self readsThrough: context.
			self evaluate: [ :value | changing := value ] with: #third.
			after := self readsThrough: context.
			{ before. between. after } ]
		with: anObject
]

{ #category : #fixtures }
ConformanceContextTest >> staleReadsOf: aCount [
	"How many of aCount reads through this activation's context answered another value than the
	loop had just assigned."
	| var changing var stale context |
	changing := 0.
	stale := 0.
	context := thisContext.
	1 to: aCount do: [ :i |
		changing := i * 3.
		(self class valueOf: #changing in: context) = (i * 3) ifFalse: [ stale := stale + 1 ] ].
	^ stale
]

{ #category : #asserting }
ConformanceContextTest >> assertReads: anArray of: anArgument [
	"anArray holds the three reads of readsOfAMethod: or readsOfABlock:, sent to me with
	anArgument."
	self assert: (anArray allSatisfy: [ :each | (each at: 1) == self ]).
	self
		assert: { { anArgument. #first. #bound }. { anArgument. #second. #bound }. { anArgument. #third. #bound } }
		equals: (anArray collect: [ :each | each copyFrom: 2 to: 4 ])
]

{ #category : #asserting }
ConformanceContextTest >> assertChainIn: aLog endsAt: aBlock [
	"The child that evaluated aBlock logged two activations: logChainIn: and its own body."
	| entries |
	entries := self entriesOf: aLog.
	self assert: 2 equals: entries size.
	self assert: #logChainIn: equals: (entries at: 1) selector.
	self assert: (entries at: 2) == aBlock compiledBlock
]

{ #category : #tests }
ConformanceContextTest >> testTheSenderChainIsTheProcesssOwn [
	<conforms: 'F-34.3-598'>
	| here chain block inner handled attempted |
	"§28.1, §5.2: from this activation the chain runs to a base activation that answers nil for its
	sender. A send and a block activation stand in front of it, and the rest is the same chain,
	activation by activation; a handler and the body of a transaction, which run in this process,
	find this activation in their chains."
	here := thisContext.
	chain := self class chainFrom: here.
	self assert: chain first == here.
	self assert: #testTheSenderChainIsTheProcesssOwn equals: here selector.
	self assert: chain last sender isNil.
	block := [ self class chainFrom: thisContext ].
	inner := self evaluate: block.
	self assert: chain size + 2 equals: inner size.
	self assert: (inner at: 1) method == block compiledBlock.
	self assert: #evaluate: equals: (inner at: 2) selector.
	1 to: chain size do: [ :i | self assert: (inner at: i + 2) == (chain at: i) ].
	handled := [ Error signal: 'handled' ] on: Error do: [ :e | e return: (self class chainFrom: thisContext) ].
	self assert: (handled anySatisfy: [ :each | each == here ]).
	self assert: handled last == chain last.
	attempted := Transaction atomic: [ self class chainFrom: thisContext ].
	self assert: (attempted anySatisfy: [ :each | each == here ]).
	self assert: attempted last == chain last
]

{ #category : #tests }
ConformanceContextTest >> testTheChainOfAChildEndsAtItsOwnBody [
	<conforms: 'F-34.3-598'>
	| tests future task fork each member |
	"§28.1, §5.3: a child's chain does not continue into its creator's stack, whichever operation
	created the child, though the creator waits for it and may run it on its own worker. Each
	child logs the code of its activations; the base is its body, whose sender is nil: there the
	walk of chainFrom: ends."
	tests := self class.
	future := self newLog.
	task := self newLog.
	fork := self newLog.
	each := self newLog.
	member := self newLog.
	self assertChainIn: future endsAt: (self run: [ tests logChainIn: future ] by: [ :body | body future value ]).
	self assertChainIn: task endsAt: (self run: [ tests logChainIn: task ] by: [ :body | (Task execute: body) value ]).
	self assertChainIn: fork endsAt: (self run: [ tests logChainIn: fork ] by: [ :body | TaskScope run: [ :scope | scope fork: body. scope join ] ]).
	self assertChainIn: each endsAt: (self run: [ :x | tests logChainIn: each ] by: [ :body | #(1) parallelDo: body ]).
	self assertChainIn: member endsAt: (self run: [ :x | tests logChainIn: member ] by: [ :body | Transaction atomic: [ #(1) parallelDo: body ] ]).
	"A combining invocation of a reduction, whose operands are chain lengths: its body's is 1."
	self assert: 1 equals: (#(0 0 0) parallelReduceFixed: [ :a :b | (a max: b) max: (tests chainFrom: thisContext) size ] initial: 0).
	self assert: 1 equals: (Transaction atomic: [ #(0 0 0) parallelReduceFixed: [ :a :b | (a max: b) max: (tests chainFrom: thisContext) size ] initial: 0 ])
]

{ #category : #fixtures }
ConformanceContextTest >> run: aBody by: anOperation [
	"Have anOperation create a child over aBody and wait for it; answers aBody."
	anOperation value: aBody.
	^ aBody
]

{ #category : #tests }
ConformanceContextTest >> testReadsThroughALiveContextAnswerCurrentValues [
	<conforms: 'F-34.3-599'>
	"§28.1: a context is a view of its activation, so a read answers what the variable holds now.
	The loop reads often enough for the method to run compiled."
	self assertReads: (self readsOfAMethod: #given) of: #given.
	self assertReads: (self readsOfABlock: #given) of: #given.
	self assert: 0 equals: (self staleReadsOf: 3000)
]

{ #category : #tests }
ConformanceContextTest >> testReadsInsideATransactionAnswerTheAttemptsView [
	<conforms: 'F-34.3-599'>
	| var counter context committed nested aborted |
	"§28.1, §17.4: a read through a context inside an attempt answers what the attempt assigned,
	of an activation older than the attempt and of the attempt's own. A commit keeps it, a
	discarded closed child and an abort leave the value from before."
	counter := 10.
	context := thisContext.
	committed := Transaction atomic: [ | before |
		before := self class valueOf: #counter in: context.
		counter := counter + 1.
		{ before. self class valueOf: #counter in: context } ].
	self assert: #(10 11) asArray equals: committed.
	self assert: 11 equals: (self class valueOf: #counter in: context).
	nested := Transaction atomic: [ | inside |
		counter := 20.
		inside := [ Transaction atomicNested: [
				counter := 30.
				Error signal: (self class valueOf: #counter in: context) printString ] ]
			on: Error
			do: [ :e | e return: e messageText ].
		{ inside. self class valueOf: #counter in: context } ].
	self assert: { '30'. 20 } equals: nested.
	aborted := [ Transaction atomic: [
			counter := 50.
			Error signal: (self class valueOf: #counter in: context) printString ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: '50' equals: aborted.
	self assert: 20 equals: (self class valueOf: #counter in: context).
	self assert: 20 equals: counter.
	self assertReads: (Transaction atomic: [ self readsOfAMethod: #given ]) of: #given.
	self assertReads: (Transaction atomic: [ self readsOfABlock: #given ]) of: #given
]

{ #category : #tests }
ConformanceContextTest >> testARetriedAttemptReadsNothingOfTheDiscardedOne [
	<conforms: 'F-34.3-599'>
	| cell log script |
	"§28.1, §17.4, §16.5: the script holds the first attempt of the task before its commit until the
	test has written the cell the attempt updates, so the attempt is discarded and runs again. Both
	attempts read 10 through the context and 11 after they counted: the second finds the variable as
	it was before the first."
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #retriedReads.
	script checkpoint: #atomicBeforeCommit for: 'attempt599' occurrence: 1.
	script checkpoint: #conflictWritten599.
	script order: #conflictWritten599 before: #atomicBeforeCommit.
	self runSchedule: script during: [ | tests task |
		tests := self class.
		task := Task execute: [ tests countAround: cell log: log ].
		self waitUntil: [ self isProcessNamed: 'attempt599' waitingOn: #checkpoint ].
		cell at: 1 put: 100.
		Checkpoint reach: #conflictWritten599.
		task value ].
	self assert: #(#'saw599 10 11' #'saw599 10 11') asArray equals: (self notesBeginningWith: 'saw599').
	self assert: #(11) asArray equals: (self entriesOf: log).
	self assert: 101 equals: (cell at: 1)
]

{ #category : #fixtures }
ConformanceContextTest class >> renameAround: aCell for: aLog [
	"The task of testTheNameOfAProcessIsNoPartOfAnAttempt: it logs its Process, renames itself in an attempt that a
	write to aCell discards, and answers its name after the transaction."
	self logEntry: Processor activeProcess in: aLog.
	Transaction atomic: [
		aCell at: 1 put: (aCell at: 1) + 1.
		Processor activeProcess name: 'renamed' , (aCell at: 1) printString ].
	^ Processor activeProcess name
]

{ #category : #tests }
ConformanceContextTest >> testTheNameOfAProcessIsNoPartOfAnAttempt [
	"§16.5, §8.11.7: every holder of a Process may read its name. What another process reads while an attempt of that
	one runs is still that text when the attempt has been discarded."
	| cell log script |
	cell := SharedStorage size: 1 initial: 0.
	log := self newLog.
	script := ScheduleScript named: #renamed.
	script checkpoint: #atomicBeforeCommit for: 'renamed1' occurrence: 1.
	script checkpoint: #conflictWrittenRename.
	script order: #conflictWrittenRename before: #atomicBeforeCommit.
	self runSchedule: script during: [ | tests task seen |
		tests := self class.
		task := Task execute: [ tests renameAround: cell for: log ].
		self waitUntil: [ self isProcessNamed: 'renamed1' waitingOn: #checkpoint ].
		seen := (self entriesOf: log) first name.
		cell at: 1 put: 100.
		Checkpoint reach: #conflictWrittenRename.
		self assert: 'renamed101' equals: task value.
		RuntimeDiagnostics collectGarbage.
		self assert: 'renamed1' equals: seen ]
]
