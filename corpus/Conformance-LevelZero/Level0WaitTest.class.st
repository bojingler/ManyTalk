"A continuation that waits while attempts of its sends live (spec §26.3; ADR-022 H.3 as amended),
under both forms of the flag and both executors. A process that waits takes no steps, so no bound
of steps resolves its attempts, and what it waits for may depend on it: on the signal of a send
before the wait, whose handler lets the other side go on, or on a write that broader Level 0 has
buffered. So a wait is a barrier: the attempts are resolved before the process waits. Most waits
are barriers by their primitive (E.1); these are the others, an access that another transaction's
grant keeps waiting (§4.16.6), by a primitive or by a bytecode. write:to:beside: and its two sends
are the body of a test of the binary (level0.rs in manytalk): behind a barrier the wait of a host
call is met beside an attempt that nobody wants.

The holder of a grant tells a fault from a late reader. It looks at the reader's row now and then,
and a reader that waits for the access before it has set the flag is the fault, answered at once. A
reader that merely comes late, because the system runs its worker late, is waited for: the holder
gives up only after patience looks, so that a test fails and does not hang. Checks beside the matrix,
no rows."
Class {
	#name : #Level0WaitTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
Level0WaitTest class >> patience [
	"How often a holder looks before it gives up. A look and its yield take a fraction of a
	microsecond on an idle worker, so this is one or two seconds, where the system may well set a
	thread aside for ten milliseconds."
	^ 4000000
]

{ #category : #bodies }
Level0WaitTest class >> isWaiting: aString [
	"Whether the process named aString waits for an access. The answer costs a list of all processes,
	so a holder asks for it at few of its looks."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 5) == #access ] ]
]

{ #category : #bodies }
Level0WaitTest class >> holdUntil: aFlag [
	"Hold the grant until aFlag's cell is 1, and answer #held. Answer #readerWaits when the process
	named 'reader' waits for the access and the cell, read after its row, is still 0: what should have
	come before the wait has not. A reader may set the cell between a look at it and one at the row,
	and then it waits rightly. #gaveUp after patience looks."
	| var looks |
	looks := 0.
	[ (aFlag at: 1) = 1 ] whileFalse: [
		looks := looks + 1.
		(looks \\ 1000 = 0 and: [ (self isWaiting: 'reader') and: [ (aFlag at: 1) = 0 ] ])
			ifTrue: [ ^ #readerWaits ].
		looks = self patience ifTrue: [ ^ #gaveUp ].
		Processor yield ].
	^ #held
]

{ #category : #bodies }
Level0WaitTest class >> holdUntilWaiting: aString [
	"Hold the grant until the process named aString waits for an access, and answer #held; #gaveUp after
	patience looks."
	| var looks |
	looks := 0.
	[ looks \\ 100 = 0 and: [ self isWaiting: aString ] ] whileFalse: [
		looks := looks + 1.
		looks = self patience ifTrue: [ ^ #gaveUp ].
		Processor yield ].
	^ #held
]

{ #category : #bodies }
Level0WaitTest class >> awaitGrantAs: aString [
	"Take the name aString, by which the holder of the grant finds this process, and go on once a
	transaction has lent something. The Array is the task's first allocation: a process issues an
	attempt only once its home region exists (ADR-022 C.1 item 3)."
	Processor activeProcess name: aString.
	Array new: 1.
	[ RuntimeDiagnostics leases anySatisfy: [ :row | (row at: 2) == #transactionLocal ] ]
		whileFalse: [ Processor yield ]
]

{ #category : #bodies }
Level0WaitTest class >> refusedBeforeTheCellOf: aStorage telling: aFlag [
	"A copy past the end, which signals, before the read of a cell that a transaction has lent. The
	read is never made, and the handler lets the transaction go on."
	self awaitGrantAs: 'reader'.
	^ [ 'abc' copyFrom: 5 to: 9. aStorage at: 1 ]
		on: SubscriptOutOfBounds
		do: [ :e | aFlag at: 1 put: 1. e return: #refused ]
]

{ #category : #bodies }
Level0WaitTest class >> refusedBeforeTheFieldOf: aFixture telling: aFlag [
	"As refusedBeforeTheCellOf:telling:, before the read of a field by a bytecode."
	self awaitGrantAs: 'reader'.
	^ [ 'abc' copyFrom: 5 to: 9. aFixture datum ]
		on: SubscriptOutOfBounds
		do: [ :e | aFlag at: 1 put: 1. e return: #refused ]
]

{ #category : #bodies }
Level0WaitTest class >> refusedBeforeTheSlotOf: aFixture telling: aFlag [
	"As refusedBeforeTheCellOf:telling:, before the read of a field by a primitive."
	self awaitGrantAs: 'reader'.
	^ [ 'abc' copyFrom: 5 to: 9. aFixture instVarAt: 1 ]
		on: SubscriptOutOfBounds
		do: [ :e | aFlag at: 1 put: 1. e return: #refused ]
]

{ #category : #bodies }
Level0WaitTest class >> tellBeforeTheCellOf: aStorage telling: aFlag [
	"A write that lets the transaction go on, beside an attempt and before the read of a cell that
	the transaction has lent: under broader Level 0 the write is buffered."
	| sum |
	self awaitGrantAs: 'reader'.
	sum := Level0Fixture slowPure: 3.
	aFlag at: 1 put: 1.
	^ (aStorage at: 1) + sum
]

{ #category : #bodies }
Level0WaitTest class >> sumOfTheCellOf: aStorage [
	"The read of a cell that a transaction has lent, beside an attempt that will be accepted. The process
	takes the name 'sum'."
	| sum |
	self awaitGrantAs: 'sum'.
	sum := Level0Fixture slowPure: 3.
	^ (aStorage at: 1) + sum
]

{ #category : #bodies }
Level0WaitTest class >> failAfter: aCount [
	"Signal ZeroDivide after aCount rounds."
	| var sum |
	sum := 0.
	1 to: aCount do: [ :i | sum := sum + i ].
	^ sum // 0
]

{ #category : #bodies }
Level0WaitTest class >> productBitOf: anInteger [
	"A bit of the square of anInteger, which is one long primitive where anInteger is large. The loop
	makes the send a candidate for an attempt."
	| var product |
	product := 0.
	1 to: 1 do: [ :i | product := anInteger * anInteger ].
	^ product bitAnd: 1
]

{ #category : #bodies }
Level0WaitTest class >> write: someBytes to: aSocket beside: anInteger [
	"The first send signals while the second still multiplies, so that the handler writes beside an
	attempt that nobody wants and a worker still runs. Answer how many workers run an attempt after
	the write. The question is a barrier, so none that the asker wants is among them, and the count of
	live attempts leaves an abandoned one out."
	^ [ (self failAfter: 20000) + (self productBitOf: anInteger) ]
		on: ZeroDivide
		do: [ :e |
			aSocket write: someBytes.
			e return: (RuntimeDiagnostics workers at: 4) ]
]

{ #category : #support }
Level0WaitTest >> cellOf40 [
	^ SharedStorage managedSize: 1 initial: 40
]

{ #category : #support }
Level0WaitTest >> assertHeld: aRequest until: aFlag while: aTask answers: anObject [
	"A transaction lends what aRequest names to a child, which holds it until aFlag's cell is 1.
	Fail unless the child saw that, and aTask, whose process is named 'reader', answers anObject and
	leaves no attempt behind."
	| answers |
	answers := Transaction atomic: [
		#(1) parallelCollect: [ :i | Level0WaitTest holdUntil: aFlag ] under: aRequest ].
	self assert: #held equals: (answers at: 1).
	self assert: anObject equals: aTask observation value.
	self assert: 0 equals: (self count: #liveAttempts in: RuntimeDiagnostics levelZero)
]

{ #category : #support }
Level0WaitTest >> assertRefusedBefore: aSelector [
	"A transaction lends a region, and a task sends aSelector with an object of the region and the
	flag that its handler sets."
	| region fixture flag task |
	self forgetPredictions.
	region := SharedRegion create.
	fixture := region allocateDuring: [ Level0Fixture datum: 1 ].
	flag := SharedStorage size: 1 initial: 0.
	task := Task execute: [ Level0WaitTest perform: aSelector with: fixture with: flag ].
	self
		assertHeld: (BorrowRequest exclusive: region control wholeRegionFootprint)
		until: flag
		while: task
		answers: #refused
]

{ #category : #tests }
Level0WaitTest >> testAWaitForACellDoesNotKeepASendFromSignalling [
	| control storage flag task |
	"§26.3, §25.4: the signal comes before the read. Without the resolution the reader waits for the
	grant, and its holder for the handler."
	self requireLevelZero.
	self forgetPredictions.
	control := self cellOf40.
	storage := control readWrite.
	flag := SharedStorage size: 1 initial: 0.
	task := Task execute: [ Level0WaitTest refusedBeforeTheCellOf: storage telling: flag ].
	self
		assertHeld: (BorrowRequest exclusive: control footprint)
		until: flag
		while: task
		answers: #refused
]

{ #category : #tests }
Level0WaitTest >> testAWaitForAFieldDoesNotKeepASendFromSignalling [
	"As for a cell, with a field that a bytecode reads and one that a primitive reads."
	self requireLevelZero.
	self assertRefusedBefore: #refusedBeforeTheFieldOf:telling:.
	self assertRefusedBefore: #refusedBeforeTheSlotOf:telling:
]

{ #category : #tests }
Level0WaitTest >> testAWriteBeforeAWaitIsSeen [
	| control storage flag task |
	"§23.7: what the process wrote before it waits is published, not buffered while it waits."
	self requireLevelZero.
	self forgetPredictions.
	control := self cellOf40.
	storage := control readWrite.
	flag := SharedStorage size: 1 initial: 0.
	task := Task execute: [ Level0WaitTest tellBeforeTheCellOf: storage telling: flag ].
	self assertHeld: (BorrowRequest exclusive: control footprint) until: flag while: task answers: 43
]

{ #category : #tests }
Level0WaitTest >> testAnAcceptedAttemptLeavesTheWaitAsItWas [
	| control storage request task answers |
	"The attempt is accepted and the process waits on. The grant stands until it waits."
	self requireLevelZero.
	self forgetPredictions.
	control := self cellOf40.
	storage := control readWrite.
	request := BorrowRequest exclusive: control footprint.
	task := Task execute: [ Level0WaitTest sumOfTheCellOf: storage ].
	answers := Transaction atomic: [
		#(1) parallelCollect: [ :i | Level0WaitTest holdUntilWaiting: 'sum' ] under: request ].
	self assert: #held equals: (answers at: 1).
	self assert: 43 equals: task observation value.
	self assert: 0 equals: (self count: #liveAttempts in: RuntimeDiagnostics levelZero)
]
