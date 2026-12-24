"WriteOnce (Foundation §4.9.1; ADR-014's D19 amendment, item 2; ADR-019 K.1; ADR-021 F.1; slice
WS-C8.1): the facility behind the once form. A cell binds once and refuses a second store with
ImmutableError; nil is bindable, the unbound marker being a private object; the rule runs once, in
the reading process, and never again once the cell is bound; under parallel readers the first
store wins and every reader answers the winner's value, under parallel writers exactly one store
wins; inside a transaction the first store is tentative and publishes with the outer commit, and a
transaction whose first store lost to another process retries and re-reads the winner (K.1); the
rule's failure or an inadmissible result leaves the cell unbound; the standard form of a boot-time
once constant on WriteOnceFixture is shared by every process. The facilities the tests share with
futures are allocated inside a SharedRegion (a process-owned facility crosses no boundary, as the
class-side ones of the boot phase do from region 0)."
Class {
	#name : #WriteOnceTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
WriteOnceTest >> sharedWriteOnceWithRule: aBlockOrNil [
	"A WriteOnce every process may reach: allocated inside a fresh shared region (ADR-019 J)."
	^ SharedRegion create allocateDuring: [ WriteOnce rule: aBlockOrNil ]
]

{ #category : #tests }
WriteOnceTest >> testBindsOnceAndRefusesASecondStore [
	| w |
	w := WriteOnce rule: [ 3 ].
	self deny: w isBound.
	self assert: 5 equals: (w value: 5).
	self assert: w isBound.
	self assert: 5 equals: w value.
	self should: [ w value: 6 ] raise: ImmutableError.
	self should: [ w value: 5 ] raise: ImmutableError.
	self assert: 5 equals: w value.
	self assert: (w printString includesSubstring: 'bound')
]

{ #category : #tests }
WriteOnceTest >> testNilIsBindable [
	"The unbound marker is a private object, so nil binds like any value: a read of a cell bound to nil answers nil without evaluating the rule, and a store is then refused."
	| w counted |
	w := WriteOnce new.
	self deny: w isBound.
	self assert: w value isNil.
	self assert: w isBound.
	self should: [ w value: 3 ] raise: ImmutableError.
	counted := WriteOnce rule: [ #neverRun ].
	self assert: (counted value: nil) isNil.
	self assert: counted isBound.
	self assert: counted value isNil.
	self deny: WriteOnce unbound isNil.
	self deny: (WriteOnce rule: nil) isBound
]

{ #category : #tests }
WriteOnceTest >> testTheRuleRunsOnceInTheReadingProcess [
	<conforms: 'F-34.3-474'>
	"A read while unbound evaluates the rule in the reading process and publishes its result; later reads answer it without the rule."
	| counter w |
	counter := SharedStorage size: 1 initial: 0.
	w := self sharedWriteOnceWithRule: [ counter at: 1 put: (counter at: 1) + 1. Processor activeProcess name ].
	self deny: w isBound.
	self assert: 'reader' equals: ([ Processor activeProcess name: 'reader'. w value ] future value).
	self assert: w isBound.
	self assert: 1 equals: (counter at: 1).
	self assert: 'reader' equals: w value.
	self assert: 'reader' equals: ([ Processor activeProcess name: 'another'. w value ] future value).
	self assert: 1 equals: (counter at: 1).
	self should: [ w value: 'late' ] raise: ImmutableError.
	self assert: 'reader' equals: w value
]

{ #category : #tests }
WriteOnceTest >> testFirstStoreWinsUnderParallelReaders [
	"ADR-019 K.1's compare-and-swap: eight readers find the cell unbound at about the same time; each may evaluate the rule, one result is published, and every reader answers that one."
	| counter w readers answers |
	counter := SharedStorage size: 1 initial: 0.
	w := self sharedWriteOnceWithRule: [
		Transaction atomic: [ counter at: 1 put: (counter at: 1) + 1 ].
		Processor activeProcess name ].
	readers := (1 to: 8) collect: [ :i | [ Processor activeProcess name: 'reader-', i printString. w value ] future ].
	answers := readers collect: [ :each | each value ].
	self assert: w isBound.
	self assert: (w value includesSubstring: 'reader-').
	self assert: (answers allSatisfy: [ :each | each = w value ]).
	self assert: ((counter at: 1) between: 1 and: 8).
	self assert: w value equals: ([ w value ] future value)
]

{ #category : #tests }
WriteOnceTest >> testFirstStoreWinsUnderParallelWriters [
	"Eight writers store at once: exactly one wins, the others fail with ImmutableError before effect, and the cell holds the winner's value."
	| w writers outcomes |
	w := self sharedWriteOnceWithRule: nil.
	writers := (1 to: 8) collect: [ :i | [ [ w value: i. #won ] on: ImmutableError do: [ :e | e return: #lost ] ] future ].
	outcomes := writers collect: [ :each | each value ].
	self assert: 1 equals: (outcomes select: [ :each | each == #won ]) size.
	self assert: 7 equals: (outcomes select: [ :each | each == #lost ]) size.
	self assert: w isBound.
	self assert: ((1 to: 8) includes: w value)
]

{ #category : #tests }
WriteOnceTest >> testInsideATransactionTheFirstStorePublishesWithTheCommit [
	<conforms: 'F-34.3-464'>
	<conforms: 'F-34.3-466'>
	"ADR-019 K.1; §4.9.1: a read inside a transaction that finds the cell unbound evaluates the rule inside the attempt and stores tentatively — the attempt's later reads answer it, another process still sees the cell unbound — and the commit publishes it; an abort leaves the cell unbound."
	| script counter w var insideBefore var insideAfter var seenOutside var seenAfter |
	counter := SharedStorage size: 1 initial: 0.
	w := self sharedWriteOnceWithRule: [ counter at: 1 put: (counter at: 1) + 1. #ruled ].
	[ Transaction atomic: [ w value: #tentative. Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self deny: w isBound.
	script := ScheduleScript named: #onceWithTheCommit.
	script checkpoint: #stored.
	script checkpoint: #observed.
	script checkpoint: #atomicBeforeCommit for: 'storer' occurrence: 1.
	script order: #stored before: #observed.
	script order: #observed before: #atomicBeforeCommit.
	self runSchedule: script during: [ | storer observer |
		storer := [
			Processor activeProcess name: 'storer'.
			Transaction atomic: [
				| first |
				first := w isBound.
				w value.
				Checkpoint reach: #stored.
				{ first. w isBound. w value } asReadOnlyCopy ] ] future.
		observer := [ | seen |
			Checkpoint await: #stored.
			seen := w isBound.
			Checkpoint reach: #observed.
			seen ] future.
		seenOutside := observer value.
		insideBefore := storer value first.
		insideAfter := storer value ].
	self deny: insideBefore.
	self assert: (insideAfter at: 2).
	self assert: #ruled equals: (insideAfter at: 3).
	self deny: seenOutside.
	self assert: w isBound.
	self assert: #ruled equals: w value.
	self assert: 1 equals: (counter at: 1).
	self should: [ Transaction atomic: [ w value: #again ] ] raise: ImmutableError.
	seenAfter := [ w value ] future value.
	self assert: #ruled equals: seenAfter
]

{ #category : #tests }
WriteOnceTest >> testATransactionWhoseFirstStoreLostRetriesAndReadsTheWinner [
	"ADR-019 K.1: the transaction's first store is tentative; while it holds before its commit another process binds the cell; the commit finds the read changed, the transaction retries from its start and its read now answers the winner's value. The rule ran in the discarded attempt only, and its effects were the attempt's: the counter it incremented is rolled back with it (§16.5), so the counter reads 0."
	| script counter w var answer |
	counter := SharedStorage size: 1 initial: 0.
	w := self sharedWriteOnceWithRule: [ counter at: 1 put: (counter at: 1) + 1. #ruled ].
	script := ScheduleScript named: #onceLostToAWinner.
	script checkpoint: #stored.
	script checkpoint: #won.
	script checkpoint: #atomicBeforeCommit for: 'loser' occurrence: 1.
	script order: #stored before: #won.
	script order: #won before: #atomicBeforeCommit.
	self runSchedule: script during: [ | loser winner |
		loser := [
			Processor activeProcess name: 'loser'.
			Transaction atomic: [
				| read |
				read := w value.
				Checkpoint reach: #stored.
				read ] ] future.
		winner := [ Checkpoint await: #stored. w value: #winner. Checkpoint reach: #won. #done ] future.
		self assert: #done equals: winner value.
		answer := loser value ].
	self assert: #winner equals: answer.
	self assert: #winner equals: w value.
	self assert: 0 equals: (counter at: 1).
	self assert: #winner equals: ([ w value ] future value)
]

{ #category : #tests }
WriteOnceTest >> testTheRulesFailureAndAnInadmissibleResultLeaveTheCellUnbound [
	"The rule's effects are the reader's (inside the attempt when there is one): a rule that fails leaves the cell unbound and its exception reaches the reader; a result that is not admissible for repeated sharing is refused with BoundaryViolation, the cell unbound (ADR-011 E.3); so is such a value: store."
	| failing owned |
	failing := WriteOnce rule: [ Error signal: 'no value' ].
	self should: [ failing value ] raise: Error.
	self deny: failing isBound.
	self should: [ Transaction atomic: [ failing value ] ] raise: Error.
	self deny: failing isBound.
	self assert: 4 equals: (failing value: 4).
	owned := WriteOnce rule: [ OrderedCollection new ].
	self should: [ owned value ] raise: BoundaryViolation.
	self deny: owned isBound.
	self should: [ owned value: (Array with: 1) ] raise: BoundaryViolation.
	self deny: owned isBound.
	self assert: #(1) equals: (owned value: #(1)).
	self assert: owned isBound
]

{ #category : #tests }
WriteOnceTest >> testABootBoundOnceConstantIsSharedByEveryProcess [
	"ADR-021 F.1's standard form on WriteOnceFixture: a sealed class variable holding a WriteOnce the boot phase allocated in region 0; the first reader of the image computes the rule, every process answers the same value, and a store is refused."
	| default |
	default := WriteOnceFixture default.
	self assert: 'WriteOnceFixture default' equals: default.
	self assert: WriteOnceFixture isDefaultBound.
	self assert: default equals: ([ WriteOnceFixture default ] future value).
	self assert: default equals: WriteOnceFixture default.
	self should: [ WriteOnceFixture default: 'other' ] raise: ImmutableError.
	self should: [ Transaction atomic: [ WriteOnceFixture default: 'other' ] ] raise: ImmutableError.
	self assert: default equals: WriteOnceFixture default.
	self assert: (RuntimeDiagnostics isSealed: WriteOnceFixture)
]

{ #category : #tests }
WriteOnceTest >> testArgumentsAreChecked [
	self should: [ WriteOnce rule: 3 ] raise: InvalidArgument.
	self should: [ WriteOnce rule: [ :x | x ] ] raise: InvalidArgument.
	self assert: 1 equals: (WriteOnce rule: [ 1 ] asSafeCallable) value.
	self assert: (WriteOnce rule: [ 1 ]) rule numArgs = 0.
	self assert: (WriteOnce new) rule isNil.
	self should: [ Transaction atomic: [ WriteOnce rule: [ 1 ] ] ] raise: TransactionEffectError
]
