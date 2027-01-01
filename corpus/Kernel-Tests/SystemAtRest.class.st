"I wait until nothing runs beside a test. The counts of the admission ledger and the budget of tags are the whole
image's (RuntimeDiagnostics ledgerCounts, tagBudget), so a test that compares them before and after an operation means
the operation's share only while nothing else runs. What an earlier test left can end long after that test, and would take
itself out of the second count: a child, or a message that an actor has still to serve, such as the
SystemChangeNotifier's after a test that installs methods.

A test case sends me awaitFor: in its setUp, and compares as strictly as before. Something that an earlier test left for
good makes the next test fail, which says what still runs. In a served image others work beside the tests all the time, so
there I don't wait.

What I look at is cheap, whatever number of actors there is, since a slow machine makes me look often: every accepted
message holds a child's record until its turn has ended, and so does every future, task and fork."
Class {
	#name : #SystemAtRest,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
SystemAtRest class >> new [
	^ self shouldNotImplement
]

{ #category : #waiting }
SystemAtRest class >> awaitFor: aTestCase [
	"Return once nothing else runs; fail aTestCase after about half a minute. The others get their turns by a yield at
	first. Under the reference executor that goes on for long before I look at the clock, for a seed's run has to stay the
	same; with several workers the others run anyway, and I sleep between two looks."
	| looks deadline |
	TestCase isServed ifTrue: [ ^ self ].
	looks := (RuntimeDiagnostics workers at: 1) == #reference ifTrue: [ 20000 ] ifFalse: [ 200 ].
	1 to: looks do: [ :i |
		self isAtRest ifTrue: [ ^ self ].
		Processor yield ].
	deadline := SystemClock monotonicMillis + 30000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		self isAtRest ifTrue: [ ^ self ].
		SystemClock sleepMillis: 10 ].
	aTestCase fail: 'something of an earlier test still runs beside this process: ' , self whatRuns
]

{ #category : #testing }
SystemAtRest class >> isAtRest [
	"Whether the process that asks is the only one, and its own record, if it has one, the only one of a child."
	^ (RuntimeDiagnostics ledgerCounts at: 1) <= 1 and: [ RuntimeDiagnostics processes size = 1 ]
]

{ #category : #printing }
SystemAtRest class >> whatRuns [
	"The processes { pid. name. state. waitKind }, this one among them, and the actors with a turn or a message."
	^ ((RuntimeDiagnostics processes collect: [ :row | { row at: 1. row at: 2. row at: 4. row at: 5 } ])
		, ((RuntimeDiagnostics actors reject: [ :row | (row at: 3) isNil and: [ (row at: 4) = 0 ] ])
			collect: [ :row | row at: 1 ])) printString
]
