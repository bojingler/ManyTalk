"WriteOnce (Foundation §4.9.1; ADR-014's D19 amendment, item 2; ADR-019 K.1; ADR-021 F.1; slice
WS-C8.1): the facility behind the once form. A cell binds once and refuses a second store with
ImmutableError; the rule runs once, in the reading process, and never again once the cell is bound;
under parallel readers the first store wins and every reader answers the winner's value, under
parallel writers exactly one store wins; the rule's failure or an inadmissible result leaves the
cell unbound; the standard form of a boot-time once constant on WriteOnceFixture is shared by every
process. What §34.3 demands of a write-once binding — nil, a read without a rule, a first store in a
transaction, and what a rule may read and do — is shown by Conformance-Transactions'
ConformanceWriteOnceTest and ConformanceInitializationRuleTest. The facilities the tests share with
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
WriteOnceTest >> testTheRuleRunsOnceInTheReadingProcess [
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

{ #category : #'tests - rules' }
WriteOnceTest >> testTheRestrictionEndsWithTheRuleAndHoldsItAfterAResume [
	"§4.9.5's restriction covers the rule, outside a transaction as inside one, and nothing else: a
	handler that encloses the read runs free of it, although above the rule, and the rule it resumes
	is held to it again; after an unhandled failure the process is free too. Transaction
	restrictsEffects answers what holds."
	| w log |
	log := OrderedCollection new.
	w := WriteOnce rule: [ | resumed |
		resumed := Warning signal: Transaction restrictsEffects printString.
		{ resumed. [ OwnedRegion create. #created ] on: TransactionEffectError do: [ :e | e return: #refused ] } asReadOnlyCopy ].
	self deny: Transaction restrictsEffects.
	self assert: #(#resumed #refused) asArray equals: ([ w value ]
		on: Warning
		do: [ :e |
			log add: e messageText; add: Transaction restrictsEffects; add: (SharedStorage size: 1 initial: 7) size.
			e resume: #resumed ]).
	self assert: { 'true'. false. 1 } equals: log asArray.
	self should: [ (WriteOnce rule: [ OwnedRegion create ]) value ] raise: TransactionEffectError.
	self deny: Transaction restrictsEffects.
	self assert: (Transaction atomic: [ Transaction restrictsEffects ]).
	self assert: 3 equals: [ 3 ] future value
]

{ #category : #'tests - rules' }
WriteOnceTest >> testARuleMayRunATransactionAndDeferABlock [
	"What a transaction accepts a rule may do outside one: Transaction atomic:, a shared write, a
	parallel collection, and afterCommit:, whose block runs free of the restriction — at once outside
	a transaction, after the commit inside one. The Transcript, which defers its output so, is
	accepted."
	| cell rule outside inside |
	cell := SharedStorage size: 2 initial: 0.
	rule := [
		Transaction atomic: [ cell at: 1 put: (cell at: 1) + 1 ].
		Transaction afterCommit: [ cell at: 2 put: (cell at: 2) + (SharedStorage size: 1 initial: 0) size ].
		Transcript flush.
		(#(1 2) parallelCollect: [ :each | each * 10 ]) asArray asReadOnlyCopy ].
	outside := WriteOnce rule: rule.
	self assert: #(10 20) asArray equals: outside value.
	self assert: 1 equals: (cell at: 1).
	self assert: 1 equals: (cell at: 2).
	inside := WriteOnce rule: rule.
	self assert: #(10 20) asArray equals: (Transaction atomic: [ inside value ]).
	self assert: 2 equals: (cell at: 1).
	self assert: 2 equals: (cell at: 2)
]

{ #category : #'tests - rules' }
WriteOnceTest >> testARuleIsRefusedWhatATransactionIsRefusedInPart [
	"What a transaction refuses by the receiver, another process's name; the return of a lease the
	process holds; and what the image refuses itself, compiling a method and binding a global
	(ADR-019 H.1, H.3)."
	| other rule held answer |
	held := SharedRegion create allocateDuring: [ ProcessLocal default: nil ].
	other := [ Processor activeProcess ] future value.
	rule := [ :operation |
		(WriteOnce rule: [ [ operation value. #ok ] on: TransactionEffectError do: [ :e | e return: #refused ] ]) value ] asSafeCallable.
	self assert: #ok equals: (rule value: [ Processor activeProcess name ] asSafeCallable).
	self assert: #refused equals: (rule value: [ other name ] asSafeCallable).
	self assert: #refused equals: (rule value: [ Smalltalk at: #WriteOnceTestRefused put: 1 ] asSafeCallable).
	self assert: #refused equals: (rule value: [ MethodCompiler compile: 'probe ^ 1' in: WriteOnceTest classified: nil ] asSafeCallable).
	self assert: #absent equals: (Smalltalk at: #WriteOnceTestRefused ifAbsent: [ #absent ]).
	answer := TaskScope run: [ :scope |
		| fork region cells |
		region := OwnedRegion create.
		cells := region registerRangeOf: (region allocateDuring: [ Array new: 1 ]) from: 1 length: 1.
		fork := scope
			fork: [ :authority | | lease refused |
				lease := authority leases first.
				held value: lease.
				refused := rule value: [ held value return ] asSafeCallable.
				{ refused. lease isReturned. (lease return; isReturned) } asReadOnlyCopy ]
			under: (BorrowRequest exclusive: cells).
		scope join.
		fork value ].
	self assert: #(#refused false true) asArray equals: answer
]

{ #category : #'tests - rules' }
WriteOnceTest >> testARuleIsRefusedInCompiledCodeToo [
	"The gate holds a rule whose loop runs compiled (ADR-036): each of its creations is refused, the
	same loop outside a rule performs each, before and after."
	| refusals w |
	refusals := [ | var count |
		count := 0.
		1 to: 3000 do: [ :i |
			[ SharedStorage size: 1 initial: i ] on: TransactionEffectError do: [ :e | count := count + 1 ] ].
		count ] asSafeCallable.
	self assert: 0 equals: refusals value.
	w := WriteOnce rule: refusals.
	self assert: 3000 equals: w value.
	self assert: 0 equals: refusals value
]
