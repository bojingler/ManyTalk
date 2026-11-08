"Example 20 of spec §33.6: nontransactional Level 0 suffix recovery after an ordinary effect has
become irreversible (§23.6, §23.7.1–23.7.5, §21.4, §34.3; ADR-028 D, K.5; E-33.6-20, the one §33.6
example M9 adds). See docs/programming-model/20-level0-suffix-recovery.md.

A bookkeeper closes a ledger: it computes the interest on the opening amount, publishes the new
balance, computes the fee, reads the deposits made so far and publishes the closing statement. The
program is standard Smalltalk and says nothing of Level 0 — no selector, pragma or annotation of
it exists (ADR-028 A.6) —; the ledger's three cells are shared storage, one per entry, which a
teller process writes too:

	interest := self interestOn: 1000.
	balance := 1000 + interest.
	balanceCell at: 1 put: balance.
	fee := self feeFor: balance.
	deposits := depositsCell at: 1.
	statementCell at: 1 put: balance + deposits - fee.

Under manytalk --level0=broad the two computations are candidate sends: each runs ahead as a
speculative attempt and the bookkeeper runs on past it as a segment (ADR-028 B.1), so the
publication of the balance and the reading of the deposits are provisional until the chain is
resolved. At the resolution the first segment is released — the balance, 1050, published and
irrevocable — and, in the order this example scripts, the teller deposits 250 before the second
segment is released. The second segment's read of the deposits (0) is no longer justified: its
release fails, the segment is recovered — its read and its statement discarded —, and the
bookkeeper resumes from the second computation's send, its result standing, with the balance
still published once. It reads 250 and publishes the statement 1050 + 250 - 10 = 1290. The answer
is the reference execution's for the same order — the deposit after the balance's publication and
before the deposits' reading — which the example's second test shows without Level 0; the counters
of RuntimeDiagnostics levelZero and the checkpoint trace show the release, the interference and
the recovery.

The tests: testTheSuffixIsRecoveredAfterThePublishedBalance (order depositAfterPublishedBalance,
under --level0=broad only, both executors) and testTheReferenceExecutionAnswersTheSame (the same
program's oracle, inside RuntimeDiagnostics withoutLevelZeroDo:, under every session). Written by
WS-D9.1 as skeletons (ADR-028 N.2): each skips until WS-L2.1's chain and WS-D9.2, which fills the
example and removes the lines."
Class {
	#name : #Example20Level0SuffixRecovery,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #ledger }
Example20Level0SuffixRecovery class >> interestOn: anAmount [
	"The interest on anAmount, one unit per twenty: 50 on 1000, by a loop — a pure computation."
	| var interest |
	interest := 0.
	1 to: anAmount do: [ :i | i \\ 20 = 0 ifTrue: [ interest := interest + 1 ] ].
	^ interest
]

{ #category : #ledger }
Example20Level0SuffixRecovery class >> feeFor: aBalance [
	"The closing fee on aBalance, one unit per hundred: 10 on 1050, by a loop — a pure computation."
	| var fee |
	fee := 0.
	1 to: aBalance do: [ :i | i \\ 100 = 0 ifTrue: [ fee := fee + 1 ] ].
	^ fee
]

{ #category : #ledger }
Example20Level0SuffixRecovery class >> closeBalance: balanceCell deposits: depositsCell statement: statementCell as: aName [
	"The bookkeeper's closing run, standard Smalltalk with nothing of Level 0 in it: publish the new
	balance, then the statement over the deposits made so far. Answers the balance."
	| interest balance fee deposits |
	Processor activeProcess name: aName.
	interest := self interestOn: 1000.
	balance := 1000 + interest.
	balanceCell at: 1 put: balance.
	fee := self feeFor: balance.
	deposits := depositsCell at: 1.
	statementCell at: 1 put: balance + deposits - fee.
	^ balance
]

{ #category : #ledger }
Example20Level0SuffixRecovery class >> closeNotingBalance: balanceCell deposits: depositsCell statement: statementCell [
	"The same run with a note after the balance's publication, #balancePublished20, at which the
	oracle's script holds the bookkeeper while the teller deposits: the order the Level 0 test
	scripts at #level0Published. Answers the balance."
	| interest balance fee deposits |
	interest := self interestOn: 1000.
	balance := 1000 + interest.
	balanceCell at: 1 put: balance.
	Checkpoint reach: #balancePublished20.
	fee := self feeFor: balance.
	deposits := depositsCell at: 1.
	statementCell at: 1 put: balance + deposits - fee.
	^ balance
]

{ #category : #ledger }
Example20Level0SuffixRecovery class >> deposit: anAmount into: depositsCell after: aCheckpoint noting: aNote [
	"The teller: once the bookkeeper has arrived at aCheckpoint, deposit anAmount and note aNote."
	Checkpoint await: aCheckpoint.
	depositsCell at: 1 put: (depositsCell at: 1) + anAmount.
	Checkpoint reach: aNote.
	^ #deposited
]

{ #category : #examples }
Example20Level0SuffixRecovery >> testTheSuffixIsRecoveredAfterThePublishedBalance [
	<conforms: 'E-33.6-20'>
	| balanceCell depositsCell statementCell before script var balance after |
	"§33.6 item 20 under manytalk --level0=broad, order depositAfterPublishedBalance: the balance is
	published at the first segment's release (#level0Published), the bookkeeper is held there while
	the teller deposits 250, and the second segment, which read the deposits as 0, is recovered
	(#level0Recovered) and re-executed: the statement is 1290, the balance 1050 published once."
	self skip: 'needs WS-L2.1, WS-D9.2 (ADR-028 O)'.
	RuntimeDiagnostics levelZeroMode == #broad ifFalse: [
		self skip: 'needs manytalk --level0=broad (ADR-028 A.2, N.1: a broad test runs under --level0=broad only)' ].
	balanceCell := SharedStorage size: 1 initial: 1000.
	depositsCell := SharedStorage size: 1 initial: 0.
	statementCell := SharedStorage size: 1 initial: 0.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #depositAfterPublishedBalance.
	script checkpoint: #level0Published for: 'bookkeeper20' occurrence: 1.
	script checkpoint: #deposited20.
	script order: #deposited20 before: #level0Published.
	script checkpoint: #level0Recovered for: 'bookkeeper20' occurrence: 1.
	self runSchedule: script during: [
		| teller bookkeeper |
		teller := Task execute: [ Example20Level0SuffixRecovery deposit: 250 into: depositsCell after: #level0Published noting: #deposited20 ].
		bookkeeper := Task execute: [ Example20Level0SuffixRecovery closeBalance: balanceCell deposits: depositsCell statement: statementCell as: 'bookkeeper20' ].
		balance := bookkeeper observation value.
		teller observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: 1050 equals: balance.
	self assert: 1050 equals: (balanceCell at: 1).
	self assert: 250 equals: (depositsCell at: 1).
	self assert: 1290 equals: (statementCell at: 1).
	self assert: (RuntimeDiagnostics checkpointTrace indexOf: #deposited20) < (RuntimeDiagnostics checkpointTrace indexOf: #level0Recovered).
	self assert: ((after at: 17) - (before at: 17)) >= 1 description: 'a segment released'.
	self assert: ((after at: 19) - (before at: 19)) >= 1 description: 'a segment recovered by interference'
]

{ #category : #examples }
Example20Level0SuffixRecovery >> testTheReferenceExecutionAnswersTheSame [
	<conforms: 'E-33.6-20'>
	| balanceCell depositsCell statementCell script var balance |
	"The oracle (§21.4, §34.2): the same program without Level 0 — inside
	RuntimeDiagnostics withoutLevelZeroDo:, under every session — with the teller's deposit ordered
	after the balance's publication and before the deposits' reading answers what the Level 0 run
	answers: balance 1050, statement 1290."
	self skip: 'needs WS-L2.1, WS-D9.2 (ADR-028 O)'.
	balanceCell := SharedStorage size: 1 initial: 1000.
	depositsCell := SharedStorage size: 1 initial: 0.
	statementCell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #depositAfterBalanceWithoutLevelZero.
	script checkpoint: #balancePublished20.
	script checkpoint: #depositedWithout20.
	script order: #depositedWithout20 before: #balancePublished20.
	self runSchedule: script during: [
		| teller |
		teller := Task execute: [ Example20Level0SuffixRecovery deposit: 250 into: depositsCell after: #balancePublished20 noting: #depositedWithout20 ].
		balance := RuntimeDiagnostics withoutLevelZeroDo: [
			Example20Level0SuffixRecovery closeNotingBalance: balanceCell deposits: depositsCell statement: statementCell ].
		teller observation value ].
	self assert: 1050 equals: balance.
	self assert: 1290 equals: (statementCell at: 1)
]
