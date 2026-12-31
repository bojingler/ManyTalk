"Example 20 of spec §33.6: nontransactional Level 0 suffix recovery after an ordinary effect has
become irreversible (§23.6, §23.7.1–23.7.5, §21.4, §34.3; ADR-028 D, K.5; E-33.6-20, the one §33.6
example M9 adds). See docs/understand/programming-model/20-level0-suffix-recovery.md.

A bookkeeper closes the month on a ledger whose entries — the balance, the deposits and the closing
statement — are shared cells, one per entry, which a teller process writes too. It computes the
month's interest and its fee on the opening amount, posts the month's last transfer to the balance
and publishes it, reads the deposits made so far and publishes the statement. The program is
standard Smalltalk and says nothing of Level 0 — no selector, pragma or annotation of it exists
(ADR-028 A.6):

	interest := self interestOn: 1000.
	balance := (balanceCell at: 1) + 200.
	balanceCell at: 1 put: balance.
	fee := self feeFor: 1000.
	deposits := depositsCell at: 1.
	statementCell at: 1 put: balance + deposits + interest - fee.

Under manytalk --level0=broad the two computations are candidate sends — the bookkeeper's worker
keeps a predictor record of each, always since slice WS-K69 (the known limit below) —: each runs
ahead as a speculative attempt and the bookkeeper runs on past it as a segment of its continuation
(ADR-028 B.1), so the publication of the balance and the reading of the deposits are provisional
until the chain is resolved — at the statement, whose sum is the first use of the interest. At the
resolution the first segment is released — the balance, 1200, published and irrevocable — and, in
the order this example scripts, the teller deposits 250 before the second segment is released. The
second segment's read of the deposits (0) is no longer justified: its release fails, the segment
is recovered — its read and its partial sum discarded —, and the bookkeeper resumes after the fee's
send, its result standing, with the balance still published once. It reads 250 and publishes the
statement 1200 + 250 + 50 - 10 = 1490. The answer is the reference execution's for the same order
— the deposit after the balance's publication and before the deposits' reading — which the
example's second test shows without Level 0; the counters of RuntimeDiagnostics levelZero and the
script's order show the release, the interference and the recovery.

A known limit until slice WS-K69 (found by slice WS-K50): a method was tried only where its
worker's predictor held a record of it, in one of 512 sets of two ways chosen by its class index
and selector (ADR-022 H.2, H.3), and a set holding two other methods' lessons left the method
inline, so which methods that hit followed the image's layout. Since slice WS-K69 a method that
may be a candidate always gets a record — a full set gives it the way of a record unused since the
set's last eviction, else of the one that keeps least alone — and only its own lessons suppress
it. The answers were never affected; only the speed-up, the diagnostic counts and the Level 0
test's script, which needs both computations tried and so forgets what earlier tests taught of
them (forgetLedgerPredictions).

The tests: testTheSuffixIsRecoveredAfterThePublishedBalance (order depositAfterPublishedBalance,
under --level0=broad only, both executors) and testTheReferenceExecutionAnswersTheSame (the same
program's oracle, inside RuntimeDiagnostics withoutLevelZeroDo:, under every session). Written by
WS-D9.1 as skeletons (ADR-028 N.2); WS-D9.2 filled the example (the program reworked so that the
interest's first use is the statement: a balance computed from the interest would observe it, and
resolve the chain, before the balance's publication) and removed the lines. The teller starts by a
note the script orders after the bookkeeper's #level0Published — for the bookkeeper's role —,
never by Checkpoint await: of a Level 0 name, which under --level0=broad any process's resolution
arrives at (slice WS-L2.1's finding 2)."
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
Example20Level0SuffixRecovery class >> feeFor: anAmount [
	"The closing fee on anAmount, one unit per hundred: 10 on 1000, by a loop — a pure computation."
	| var fee |
	fee := 0.
	1 to: anAmount do: [ :i | i \\ 100 = 0 ifTrue: [ fee := fee + 1 ] ].
	^ fee
]

{ #category : #ledger }
Example20Level0SuffixRecovery class >> closeBalance: balanceCell deposits: depositsCell statement: statementCell as: aName [
	"The bookkeeper's closing run, standard Smalltalk with nothing of Level 0 in it: post the month's
	last transfer and publish the balance, then the statement over the deposits made so far, with
	the interest and the fee on the opening amount. Answers the balance. The process takes the name
	aName first, the role the Level 0 test's script binds."
	| interest balance fee deposits |
	Processor activeProcess name: aName.
	interest := self interestOn: 1000.
	balance := (balanceCell at: 1) + 200.
	balanceCell at: 1 put: balance.
	fee := self feeFor: 1000.
	deposits := depositsCell at: 1.
	statementCell at: 1 put: balance + deposits + interest - fee.
	^ balance
]

{ #category : #ledger }
Example20Level0SuffixRecovery class >> closeNotingBalance: balanceCell deposits: depositsCell statement: statementCell [
	"The same run with a note after the balance's publication, #balancePublished20, at which the
	oracle's script holds the bookkeeper while the teller deposits: the order the Level 0 test
	scripts at #level0Published. Answers the balance."
	| interest balance fee deposits |
	interest := self interestOn: 1000.
	balance := (balanceCell at: 1) + 200.
	balanceCell at: 1 put: balance.
	Checkpoint reach: #balancePublished20.
	fee := self feeFor: 1000.
	deposits := depositsCell at: 1.
	statementCell at: 1 put: balance + deposits + interest - fee.
	^ balance
]

{ #category : #ledger }
Example20Level0SuffixRecovery class >> deposit: anAmount into: depositsCell after: aCheckpoint noting: aNote [
	"The teller of the oracle's leg: once the bookkeeper has arrived at aCheckpoint — a note of its
	own program, which only the bookkeeper arrives at — deposit anAmount and note aNote."
	Checkpoint await: aCheckpoint.
	depositsCell at: 1 put: (depositsCell at: 1) + anAmount.
	Checkpoint reach: aNote.
	^ #deposited
]

{ #category : #ledger }
Example20Level0SuffixRecovery class >> deposit: anAmount into: depositsCell afterNoting: aStart noting: aNote [
	"The teller of the Level 0 leg: it notes aStart, which the script orders after the bookkeeper's
	#level0Published — for the bookkeeper's role, where the bookkeeper is held —, then deposits
	anAmount — an ordinary write, established at once — and notes aNote, which releases the
	bookkeeper."
	Checkpoint reach: aStart.
	depositsCell at: 1 put: (depositsCell at: 1) + anAmount.
	Checkpoint reach: aNote.
	^ #deposited
]

{ #category : #running }
Example20Level0SuffixRecovery >> forgetLedgerPredictions [
	"Start broader Level 0's predictor afresh on every worker (RuntimeDiagnostics
	resetLevelZeroPredictor; ADR-028 J.4, R.1), once every actor is idle (Level0Case >>
	forgetPredictions' reason), so that the two computations are candidate sends here: nothing an
	earlier seed or test taught the predictor of them — a method whose attempts the owner always
	helps is suppressed after a few zero-overlap observations (ADR-022 H.2) — and no record left by
	what ran before keeps them from a record of their own (the records made after the reset, some
	18, were the class comment's known limit). A method finds its record in a set of two ways
	chosen by its class index and selector; until slice WS-K69 it was no candidate on a worker whose
	set held two other methods' histories (H.2: a method the predictor cannot follow is not tried),
	and since then such a set gives it a way (ADR-022 H.2 as amended). Until slice
	WS-K50 this method installed the two computations again from their sources instead: the in-image
	compiler ran under Level 0 right before the program and left some 160 records with a history,
	so that at some layouts of the image — three classes more in a package loaded before this one
	(WS-K46's two counting fixtures were one such) — interestOn:'s set was full, interestOn: ran
	inline, and no segment held the balance's publication to be followed by a recovery
	(0.7.0's release gate). The test's harness, not the program: the program has nothing of Level 0
	in it."
	1 to: 2000000 do: [ :i |
		(RuntimeDiagnostics actors allSatisfy: [ :each | (each at: 3) isNil and: [ (each at: 4) = 0 ] ])
			ifTrue: [ ^ RuntimeDiagnostics resetLevelZeroPredictor ].
		Processor yield ].
	self fail: 'the actors never became idle'
]

{ #category : #examples }
Example20Level0SuffixRecovery >> testTheSuffixIsRecoveredAfterThePublishedBalance [
	<conforms: 'E-33.6-20'>
	| balanceCell depositsCell statementCell before script var balance after |
	"§33.6 item 20 under manytalk --level0=broad, order depositAfterPublishedBalance: the balance is
	published at the first segment's release (#level0Published), the bookkeeper is held there while
	the teller deposits 250, and the second segment, which read the deposits as 0, is recovered
	(#level0Recovered, cause interference) and re-executed: the statement is 1490, the balance 1200
	published once. The script's orders are the trace's: the teller starts after the bookkeeper's
	release, and the bookkeeper's recovery comes after the deposit (a wrong order holds a process
	for ever, a deadlock the runner reports). The bookkeeper's task allocates before the program —
	the harness's line, not the program's: a process issues attempts only once its home region
	exists, which a fresh task's first allocation creates (ADR-022 C.1 item 3)."
	RuntimeDiagnostics levelZeroMode == #broad ifFalse: [
		self skip: 'needs manytalk --level0=broad (ADR-028 A.2, N.1: a broad test runs under --level0=broad only)' ].
	self forgetLedgerPredictions.
	balanceCell := SharedStorage size: 1 initial: 1000.
	depositsCell := SharedStorage size: 1 initial: 0.
	statementCell := SharedStorage size: 1 initial: 0.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #depositAfterPublishedBalance.
	script checkpoint: #level0Published for: 'bookkeeper20' occurrence: 1.
	script checkpoint: #teller20.
	script order: #level0Published before: #teller20.
	script checkpoint: #deposited20.
	script order: #deposited20 before: #level0Published.
	script checkpoint: #level0Recovered for: 'bookkeeper20' occurrence: 1.
	script order: #deposited20 before: #level0Recovered.
	self runSchedule: script during: [
		| teller bookkeeper |
		teller := Task execute: [ Example20Level0SuffixRecovery deposit: 250 into: depositsCell afterNoting: #teller20 noting: #deposited20 ].
		bookkeeper := Task execute: [
			Array new: 1.
			Example20Level0SuffixRecovery closeBalance: balanceCell deposits: depositsCell statement: statementCell as: 'bookkeeper20' ].
		balance := bookkeeper observation value.
		teller observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: 1200 equals: balance.
	self assert: 1200 equals: (balanceCell at: 1).
	self assert: 250 equals: (depositsCell at: 1).
	self assert: 1490 equals: (statementCell at: 1).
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
	answers: balance 1200, statement 1490."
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
	self assert: 1200 equals: balance.
	self assert: 1200 equals: (balanceCell at: 1).
	self assert: 1490 equals: (statementCell at: 1)
]
