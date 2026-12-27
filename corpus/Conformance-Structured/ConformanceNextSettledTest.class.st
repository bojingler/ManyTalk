"The owner of a task scope waits for the next child that has settled (§10.3; keepSettled and nextSettled of
TaskScope; ADR-018's amendment 'the owner waits for the next settled child').

- F-34.3-871 to F-34.3-873: the order, each child once, the handle of the fork itself, also one that nobody
  holds any more; nil, which is final only once no fork can follow.
- F-34.3-874, F-34.3-875: a wait that a cancellation of the owner or the handler of an offer ends has used
  up no child.
- F-34.3-876: a child has settled when its loans have returned.
- F-34.3-877, F-34.3-881, F-34.3-882: where the two are refused.
- F-34.3-878, F-34.3-879: beside the failure of the scope, and the loop for a first success.
- F-34.3-883: what the scope keeps, and until when.

F-34.3-880 is ConformanceStructuredExhaustionTest's. An order is made with flags: a child ends when its flag
is set, and the next flag is set when that child has settled."
Class {
	#name : #ConformanceNextSettledTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceNextSettledTest class >> after: aFlag answer: anObject [
	"The body of a child that ends when aFlag is set."
	self waitForFlag: aFlag.
	^ anObject
]

{ #category : #fixtures }
ConformanceNextSettledTest class >> after: aFlag fail: aString [
	"The body of a child that fails when aFlag is set."
	self waitForFlag: aFlag.
	^ Error signal: aString
]

{ #category : #fixtures }
ConformanceNextSettledTest class >> begin: aStart andStopAfter: aFlag with: aBlock [
	"The body of a child that sets aStart, waits to be cancelled, and ends its cleanup when aFlag is set,
	with aBlock."
	^ [ aStart at: 1 put: 1. self spinUntilCancelled ] ensure: [ self waitForFlag: aFlag. aBlock value ]
]

{ #category : #fixtures }
ConformanceNextSettledTest class >> whenWaiting: aName set: aFlag [
	"A task that sets aFlag once the process aName waits in its scope, or after many looks in vain."
	^ Task execute: [
		| var looks |
		looks := 0.
		[ (looks := looks + 1) > 2000000 or: [
			RuntimeDiagnostics processes anySatisfy: [ :row |
				(row at: 2) = aName and: [ (row at: 4) == #waiting and: [ (row at: 5) == #scope ] ] ] ] ]
					whileFalse: [ Processor yield ].
		aFlag at: 1 put: 1 ]
]

{ #category : #fixtures }
ConformanceNextSettledTest >> end: aResult by: aFlag [
	"Set aFlag, for which the child of aResult waits, and go on when that child has settled."
	aFlag at: 1 put: 1.
	self waitUntil: [ aResult isSettled ]
]

{ #category : #fixtures }
ConformanceNextSettledTest >> waitUntilTheChildrenHaveSettledOf: aName [
	"Until the task scope of the process aName has no unsettled child. The rows of RuntimeDiagnostics scopes
	are { kind. state. ownerPid. positions. unsettled. cancelled }."
	| pid |
	pid := self class pidOfProcessNamed: aName.
	self waitUntil: [ RuntimeDiagnostics scopes anySatisfy: [ :row | (row at: 3) = pid and: [ (row at: 5) = 0 ] ] ]
]

{ #category : #'tests - order' }
ConformanceNextSettledTest >> testChildrenAreAnsweredInTheOrderOfTheirSettlement [
	<conforms: 'F-34.3-871'>
	"Two have settled before the owner asks, in another order than they were forked; the last
	one, which was forked between them, fails while the owner waits."
	| one two three |
	one := self newFlag.
	two := self newFlag.
	three := self newFlag.
	Processor activeProcess name: 'owner871'.
	TaskScope run: [ :scope |
		| a b c |
		self assert: scope keepSettled == scope.
		a := scope fork: [ ConformanceNextSettledTest after: one answer: #a ].
		b := scope fork: [ ConformanceNextSettledTest after: two fail: 'b' ].
		c := scope fork: [ ConformanceNextSettledTest after: three answer: #c ].
		self end: c by: three.
		self end: a by: one.
		self assert: scope nextSettled == c.
		self assert: scope nextSettled == a.
		ConformanceNextSettledTest whenWaiting: 'owner871' set: two.
		self assert: scope nextSettled == b.
		self assert: #failed equals: b state.
		self assert: scope nextSettled isNil.
		self should: [ scope join ] raise: ScopeFailure ]
]

{ #category : #'tests - order' }
ConformanceNextSettledTest >> testChildrenThatHaveSettledBeforeAreAnswered [
	<conforms: 'F-34.3-872'>
	"Nobody holds the handle of the second child, and a collection has run."
	Processor activeProcess name: 'owner872'.
	TaskScope run: [ :scope |
		| first |
		scope keepSettled.
		first := scope fork: [ 1 ].
		self waitUntil: [ first isSettled ].
		scope fork: [ { 6. 7 } asReadOnlyCopy ].
		self waitUntilTheChildrenHaveSettledOf: 'owner872'.
		RuntimeDiagnostics collectGarbage.
		self assert: scope nextSettled == first.
		self assert: #(6 7) asArray equals: scope nextSettled value asArray.
		self assert: scope nextSettled isNil.
		scope join ]
]

{ #category : #'tests - order' }
ConformanceNextSettledTest >> testNilIsFinalOnlyWhereNoForkCanFollow [
	<conforms: 'F-34.3-873'>
	"A join answers its scope, or signals the scope failure, which the body handles. The children that are
	left are answered after either."
	#(false true) do: [ :fails |
		| flag var left |
		flag := self newFlag.
		TaskScope run: [ :scope |
			| first second third joined |
			left := scope.
			scope keepSettled.
			self assert: scope nextSettled isNil.
			first := scope fork: [ 1 ].
			self assert: scope nextSettled == first.
			self assert: scope nextSettled isNil.
			second := scope fork: [
				ConformanceNextSettledTest after: flag answer: nil.
				fails ifTrue: [ Error signal: 'second' ] ].
			third := scope fork: [ 3 ].
			self waitUntil: [ third isSettled ].
			flag at: 1 put: 1.
			joined := [ scope join. #joined ] on: ScopeFailure do: [ :e | e return: #failed ].
			self assert: (fails ifTrue: [ #failed ] ifFalse: [ #joined ]) equals: joined.
			self assert: scope nextSettled == third.
			self assert: scope nextSettled == second.
			self assert: scope nextSettled isNil.
			self assert: scope nextSettled isNil ].
		self should: [ left nextSettled ] raise: ScopeStateError.
		self should: [ left keepSettled ] raise: ScopeStateError ]
]

{ #category : #'tests - order' }
ConformanceNextSettledTest >> testManyChildrenThatEndTogether [
	"F-34.3-871 where the children race: each is answered once, and one that the owner has seen settled while
	another had not comes before that other."
	1 to: 30 do: [ :round |
		TaskScope run: [ :scope |
			| handles before after answers |
			scope keepSettled.
			handles := (1 to: 8) collect: [ :i | scope fork: [ i ] ].
			before := handles collect: [ :each | each isSettled ].
			after := handles collect: [ :each | each isSettled ].
			answers := (1 to: 8) collect: [ :i | scope nextSettled ].
			self assert: scope nextSettled isNil.
			self assert: (handles allSatisfy: [ :each | (answers occurrencesOf: each) = 1 ]).
			1 to: 8 do: [ :i |
				1 to: 8 do: [ :j |
					((before at: i) and: [ (after at: j) not ])
						ifTrue: [ self assert: (answers indexOf: (handles at: i)) < (answers indexOf: (handles at: j)) ] ] ].
			scope join ] ]
]

{ #category : #'tests - ended waits' }
ConformanceNextSettledTest >> testACancelledWaitUsesUpNoChild [
	<conforms: 'F-34.3-874'>
	"The cancellation of the owner reaches the children, whose cleanup ends one by one at the
	owner's word; its own cleanup block asks again. Both may end before it does, so that a child that the
	wait had used up would show as another answer and not as a wait."
	| log one two task begun begunToo |
	log := self newLog.
	begun := self newFlag.
	begunToo := self newFlag.
	one := self newFlag.
	two := self newFlag.
	task := Task execute: [
		Processor activeProcess name: 'owner874'.
		TaskScope run: [ :scope |
			| first second |
			scope keepSettled.
			first := scope fork: [ ConformanceNextSettledTest begin: begun andStopAfter: one with: [ nil ] ].
			second := scope fork: [ ConformanceNextSettledTest begin: begunToo andStopAfter: two with: [ nil ] ].
			[ scope nextSettled.
			  ConformanceStructuredCase logEntry: #answered in: log ]
				ensure: [
					two at: 1 put: 1.
					[ second isSettled ] whileFalse: [ Processor yield ].
					one at: 1 put: 1.
					ConformanceStructuredCase logEntry: scope nextSettled == second in: log.
					ConformanceStructuredCase logEntry: scope nextSettled == first in: log.
					ConformanceStructuredCase logEntry: scope nextSettled isNil in: log ] ] ].
	self class waitForFlag: begun.
	self class waitForFlag: begunToo.
	self waitUntil: [ self isProcessNamed: 'owner874' waitingOn: #scope ].
	task cancel.
	self assert: (self settle: task observation) awaitOutcome isCancelled.
	self assert: { true. true. true } equals: (self entriesOf: log)
]

{ #category : #'tests - ended waits' }
ConformanceNextSettledTest >> testAnOfferIsSignalledWhileTheOwnerWaits [
	<conforms: 'F-34.3-875'>
	"§19.12.9, §19.12.12. The first handler leaves the wait while no child has settled: the offer stays
	pending, and the next invocation signals it again. Once it has been answered the invocation goes on
	waiting and answers the child."
	| log |
	log := self newLog.
	#(false true) do: [ :leaves |
		TaskScope run: [ :scope |
			| child var offers answered |
			offers := 0.
			scope keepSettled.
			child := scope forkSupervised: [ ConformanceOfferTest askIn: log ].
			leaves ifTrue: [
				self
					assert: #left
					equals: ([ scope nextSettled. #answered ] on: RestartOffered do: [ :offer | offer return: #left ]).
				self assert: #pending equals: child state ].
			answered := [ scope nextSettled ]
				on: RestartOffered
				do: [ :offer |
					offers := offers + 1.
					self deny: child isSettled.
					offer answer: #useValue with: 7 ].
			self assert: 1 equals: offers.
			self assert: answered == child.
			self assert: 7 equals: child value.
			self assert: scope nextSettled isNil.
			scope join ] ]
]

{ #category : #'tests - ended waits' }
ConformanceNextSettledTest >> testAChildThatHasSettledComesBeforeAPendingOffer [
	"As in a result request, which does not wait for a child that has settled (§10.3)."
	| log flag |
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		| asking other var offers |
		offers := 0.
		scope keepSettled.
		asking := scope forkSupervised: [ ConformanceOfferTest ask: 'asking875' in: log ].
		other := scope fork: [ ConformanceNextSettledTest after: flag answer: #other ].
		self waitUntil: [ self isProcessNamed: 'asking875' waitingOn: #offer ].
		self end: other by: flag.
		[ self assert: scope nextSettled == other.
		  self assert: 0 equals: offers.
		  self assert: scope nextSettled == asking ]
			on: RestartOffered
			do: [ :offer | offers := offers + 1. offer answer: #skip ].
		self assert: 1 equals: offers.
		self assert: #skipped equals: asking value.
		self assert: scope nextSettled isNil.
		scope join ]
]

{ #category : #'tests - ended waits' }
ConformanceNextSettledTest >> testAnOfferThatNobodyHandlesFailsItsChild [
	"§19.12.9: without an accepting handler the offer is declined and the wait goes on."
	| log |
	log := self newLog.
	TaskScope run: [ :scope |
		| child |
		scope keepSettled.
		child := scope forkSupervised: [ ConformanceOfferTest askIn: log ].
		self assert: scope nextSettled == child.
		self assert: #failed equals: child state.
		self should: [ scope join ] raise: ScopeFailure ]
]

{ #category : #'tests - ended waits' }
ConformanceNextSettledTest >> testAChildIsAnsweredWhenItsLoanHasReturned [
	<conforms: 'F-34.3-876'>
	"A child has settled when its authority has returned (§10.3, §4.22.6)."
	| region buffer footprint |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 1 ].
	footprint := region registerSubregionContaining: { buffer }.
	1 to: 40 do: [ :round |
		TaskScope run: [ :scope |
			| child |
			scope keepSettled.
			child := scope fork: [ buffer at: 1 put: round. round ] under: (BorrowRequest exclusive: footprint).
			self assert: scope nextSettled == child.
			self assert: round equals: (buffer at: 1).
			buffer at: 1 put: 0.
			scope join ] ]
]

{ #category : #fixtures }
ConformanceNextSettledTest class >> lend: aRange of: anArray at: anInteger ending: aSymbol [
	"The body of a child that holds aRange, slot anInteger of anArray, and lends it to a child of its own.
	It returns, fails with that child unfinished, or ends by the cancellation of its scope."
	TaskScope run: [ :scope |
		scope
			fork: [
				[ anArray at: anInteger put: anInteger.
				  aSymbol == #cancelled ifTrue: [ ConformanceStructuredCase spinUntilCancelled ] ]
					ensure: [ anArray at: anInteger put: anInteger + 100 ] ]
			under: (BorrowRequest exclusive: aRange).
		aSymbol == #failed ifTrue: [ Error signal: 'the failing child' ].
		scope join ].
	^ anInteger
]

{ #category : #'tests - ended waits' }
ConformanceNextSettledTest >> testEachLoanIsBackWhenItsChildIsAnswered [
	<conforms: 'F-34.3-876'>
	"Five children with a slot each, which each lends on, end at about the same time. The owner writes to
	a slot as soon as the child that had it is answered. In every other round the last child fails, which
	cancels the others; one or two of them end by that alone."
	| region buffer ranges |
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 5 withAll: 0 ].
	ranges := (1 to: 5) collect: [ :i | region registerRangeOf: buffer from: i length: 1 ].
	1 to: 60 do: [ :round |
		| fails var answered ending |
		fails := round odd.
		answered := 0.
		ending := [ TaskScope run: [ :scope |
			| children var child |
			scope keepSettled.
			children := (1 to: 5) collect: [ :i |
				| range how |
				range := ranges at: i.
				how := (fails and: [ i = 5 ])
					ifTrue: [ #failed ]
					ifFalse: [ (fails and: [ (round + i) \\ 3 = 0 ]) ifTrue: [ #cancelled ] ifFalse: [ #returned ] ].
				scope
					fork: [ ConformanceNextSettledTest lend: range of: buffer at: i ending: how ]
					under: (BorrowRequest exclusive: range delegation: #partition) ].
			[ (child := scope nextSettled) notNil ] whileTrue: [
				buffer at: (children indexOf: child) put: 0.
				answered := answered + 1 ].
			self assert: (buffer allSatisfy: [ :each | each = 0 ]).
			#returned ] ] on: ScopeFailure do: [ :e | e return: e failures size ].
		self assert: 5 equals: answered.
		self assert: (fails ifTrue: [ 1 ] ifFalse: [ #returned ]) equals: ending ]
]

{ #category : #'tests - refusals' }
ConformanceNextSettledTest >> testATransactionRefusesBothBeforeEffect [
	<conforms: 'F-34.3-877'>
	"§10.6: whether the wait is refused does not depend on what has settled meanwhile."
	| flag |
	flag := self newFlag.
	TaskScope run: [ :scope |
		| child |
		scope keepSettled.
		child := scope fork: [ ConformanceNextSettledTest after: flag answer: 1 ].
		self should: [ Transaction atomic: [ scope nextSettled ] ] raise: TransactionEffectError.
		self end: child by: flag.
		self should: [ Transaction atomic: [ scope nextSettled ] ] raise: TransactionEffectError.
		TaskScope run: [ :inner |
			self should: [ Transaction atomic: [ inner keepSettled ] ] raise: TransactionEffectError.
			self should: [ inner nextSettled ] raise: ScopeStateError ].
		self assert: scope nextSettled == child.
		self assert: scope nextSettled isNil.
		scope join ]
]

{ #category : #'tests - refusals' }
ConformanceNextSettledTest >> testWithoutTheDeclarationTheOperationFails [
	<conforms: 'F-34.3-881'>
	"Also without any child, where nil would say that every child has been answered."
	| flag |
	flag := self newFlag.
	TaskScope run: [ :scope |
		| child |
		self should: [ scope nextSettled ] raise: ScopeStateError.
		child := scope fork: [ ConformanceNextSettledTest after: flag answer: 1 ].
		self should: [ scope nextSettled ] raise: ScopeStateError.
		self end: child by: flag.
		self should: [ scope nextSettled ] raise: ScopeStateError.
		self assert: scope join == scope.
		self assert: 1 equals: child value ]
]

{ #category : #'tests - refusals' }
ConformanceNextSettledTest >> testTheDeclarationComesBeforeTheFirstChild [
	<conforms: 'F-34.3-882'>
	"A fork that was refused is no child."
	| flag |
	flag := self newFlag.
	TaskScope run: [ :scope |
		| child |
		child := scope fork: [ ConformanceNextSettledTest after: flag answer: 1 ].
		self should: [ scope keepSettled ] raise: ScopeStateError.
		self end: child by: flag.
		self should: [ scope keepSettled ] raise: ScopeStateError.
		self should: [ scope nextSettled ] raise: ScopeStateError.
		self assert: #open equals: scope state.
		self assert: 2 equals: (scope fork: [ 2 ]) value.
		self assert: scope join == scope.
		self assert: 1 equals: child value ].
	TaskScope run: [ :scope |
		| child |
		self should: [ scope fork: [ scope state ] ] raise: BoundaryViolation.
		self assert: scope keepSettled == scope.
		self assert: scope keepSettled == scope.
		child := scope fork: [ 1 ].
		self should: [ scope keepSettled ] raise: ScopeStateError.
		self assert: scope nextSettled == child.
		self assert: scope nextSettled isNil.
		scope join ]
]

{ #category : #'tests - failures' }
ConformanceNextSettledTest >> testAFailedChildIsAnsweredLikeAnyOther [
	<conforms: 'F-34.3-878'>
	"The middle one fails first and cancels the others, which fail in their cleanup, the last
	before the first. The scope failure has them in the order of the forks."
	| one two three begun begunToo |
	one := self newFlag.
	two := self newFlag.
	three := self newFlag.
	begun := self newFlag.
	begunToo := self newFlag.
	TaskScope run: [ :scope |
		| first second third var failure |
		scope keepSettled.
		first := scope fork: [ ConformanceNextSettledTest begin: begun andStopAfter: one with: [ Error signal: 'first' ] ].
		second := scope fork: [ ConformanceNextSettledTest after: two fail: 'second' ].
		third := scope fork: [ ConformanceNextSettledTest begin: begunToo andStopAfter: three with: [ Error signal: 'third' ] ].
		self class waitForFlag: begun.
		self class waitForFlag: begunToo.
		"The flags in the end: a body that fails before them would leave two cleanup blocks waiting."
		[ two at: 1 put: 1.
		  self assert: scope nextSettled == second.
		  self deny: first isSettled.
		  self should: [ second value ] raise: NoResult.
		  self end: third by: three.
		  self end: first by: one.
		  self assert: scope nextSettled == third.
		  self assert: scope nextSettled == first.
		  self assert: scope nextSettled isNil.
		  failure := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ].
		  self
			assert: #('first' 'second' 'third') asArray
			equals: (failure failures collect: [ :each | each messageText ]) asArray ]
			ensure: [ one at: 1 put: 1. three at: 1 put: 1 ] ]
]

{ #category : #'tests - failures' }
ConformanceNextSettledTest >> testTheLoopForAFirstSuccess [
	<conforms: 'F-34.3-879'>
	"The second example of §10.5. The first child ends first, by its flag; nil is no result."
	{ { nil. #second. #second }. { #first. #second. #first }. { nil. nil. nil } } do: [ :case |
		| one two answer results |
		one := self newFlag.
		two := self newFlag.
		results := case asReadOnlyCopy.
		answer := TaskScope run: [ :scope |
			| first second var child var result |
			scope keepSettled.
			second := scope fork: [ [ (ConformanceNextSettledTest after: two answer: (results at: 2)) ifNil: [ KeyNotFound signal ] ] on: Error do: [ :e | e return: nil ] ].
			first := scope fork: [ [ (ConformanceNextSettledTest after: one answer: (results at: 1)) ifNil: [ KeyNotFound signal ] ] on: Error do: [ :e | e return: nil ] ].
			self end: first by: one.
			self end: second by: two.
			result := nil.
			[ (child := scope nextSettled) notNil and: [ (result := child value) isNil ] ] whileTrue.
			scope cancel.
			scope join.
			result ].
		self assert: (case at: 3) equals: answer ]
]

{ #category : #'tests - what is kept' }
ConformanceNextSettledTest >> referTo: aWeakArray resultOf: aScope [
	"Fork a child whose result, a shared storage of its own, slot 1 of aWeakArray refers to, and drop its
	handle and the result."
	aWeakArray at: 1 put: (aScope fork: [ SharedStorage size: 1 initial: 42 ]) value
]

{ #category : #'tests - what is kept' }
ConformanceNextSettledTest >> takeAndDropAChildOf: aScope [
	self assert: 42 equals: (aScope nextSettled value at: 1)
]

{ #category : #'tests - what is kept' }
ConformanceNextSettledTest >> testAScopeKeepsAResultUntilItHasAnsweredTheChild [
	<conforms: 'F-34.3-883'>
	"A scope with the declaration holds the outcome of a settled child until the
	operation has answered it, also after a join."
	| weak |
	weak := WeakArray new: 1.
	TaskScope run: [ :scope |
		scope keepSettled.
		self referTo: weak resultOf: scope.
		RuntimeDiagnostics collectGarbage.
		self deny: (weak at: 1) isNil.
		scope join.
		RuntimeDiagnostics collectGarbage.
		self deny: (weak at: 1) isNil.
		self takeAndDropAChildOf: scope.
		RuntimeDiagnostics collectGarbage.
		self assert: (weak at: 1) isNil.
		self assert: scope nextSettled isNil ]
]

{ #category : #'tests - what is kept' }
ConformanceNextSettledTest >> testAScopeKeepsAResultUntilItsExit [
	| weak |
	weak := WeakArray new: 1.
	TaskScope run: [ :scope |
		scope keepSettled.
		self referTo: weak resultOf: scope.
		RuntimeDiagnostics collectGarbage.
		self deny: (weak at: 1) isNil ].
	RuntimeDiagnostics collectGarbage.
	self assert: (weak at: 1) isNil
]

{ #category : #'tests - what is kept' }
ConformanceNextSettledTest >> testAScopeWithoutTheDeclarationKeepsNothing [
	"§10.3: what a scope did before the operation existed."
	| weak |
	weak := WeakArray new: 1.
	TaskScope run: [ :scope |
		self referTo: weak resultOf: scope.
		RuntimeDiagnostics collectGarbage.
		self assert: (weak at: 1) isNil ]
]
