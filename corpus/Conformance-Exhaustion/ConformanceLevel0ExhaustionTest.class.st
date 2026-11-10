"Conformance tests of row 6 of §27.6.10, 'After an ordinary Level 0 effect is published → Preserve
the irrevocable prefix; do not repeat or retract the effect' (X-27.6.10-06; spec §23.7.7, §27.6;
ADR-028 F.1, F.2, N.2), and with the seven other rows' tests of this package the row over rows
F-34.3-142, 'every exhaustion scenario in §27.6.10' (F.3: recorded passing by the stage-8 gate once
all eight pass, rows 1 to 5, 7 and 8 at their stages without the flag and row 6 behind
--level0=broad).

The scenario: a chain of two segments under manytalk --level0=broad, each segment's shared write an
increment, so that a repetition would show. In the fault-injection build the governor's point
#afterLevel0EffectPublished is consulted right after a segment's release, at #level0Published (F.2;
the review's finding 12): a release itself allocates nothing, so the failure injected there is the
chain's next bookkeeping request after a published effect — a log entry's reservation or a later
slot's snapshot, the mandatory resources of §23.7.7 —, which the armed governor answers as failed.

- testAnAdmissionFailureAfterAPublishedEffectPreservesThePrefix (class #admission): the runtime
  recovers every unreleased segment to the earliest unreleased slot's rewind point (cause
  exhaustion), suppresses candidacy for the re-execution's extent and re-executes the suffix
  inline: the released write stays, published once; the suffix's write is made once, as ordinary
  execution; no failure reaches the program, which answers the reference execution's result.
- testAnApplicationFailureAfterAPublishedEffectIsSignalledAfterIt (class #application): the
  resumed continuation's next application allocation fails instead, which signals the ordinary
  ResourceExhausted at its logical position — after the published prefix, retracting nothing —,
  so the two classes are told apart as §27.6.10's last paragraph asks.

Each test asserts that the governor fired, so that no injection passes vacuously, and skips
without the cargo feature fault-injection ('needs feature fault-injection') and without
--level0=broad, under which alone a Level 0 effect is published provisionally (a test of row 6
under restricted Level 0 would be vacuous, F.3). The pure callee is this class's slowPure: (a
class-side method with a loop: a candidate send). Written by WS-D9.1 as skeletons (ADR-028 N.2),
skipping until WS-L2.1's chain and WS-L2.4's resources and injection point had merged; they run
since slice WS-L2.4, which consults the point right after every release while a governor is
installed."
Class {
	#name : #ConformanceLevel0ExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #fixtures }
ConformanceLevel0ExhaustionTest class >> slowPure: anInteger [
	"anInteger, after a loop over 2000: a pure method — no store into a managed location, no
	thisContext, no primitive — and so a candidate send under the flag (ADR-022 B.3)."
	| var sum |
	sum := 0.
	1 to: 2000 do: [ :i | sum := sum + i ].
	^ sum - 2001000 + anInteger
]

{ #category : #fixtures }
ConformanceLevel0ExhaustionTest class >> twoSegmentsIncrementing: x and: y [
	"Two segments: the first increments the shared cell x, the second y; the observation f + g
	resolves the chain, releasing segment 1 — the published effect after which the governor
	fails — and then segment 2. Answers 3."
	| f g |
	f := self slowPure: 1.
	x at: 1 put: (x at: 1) + 1.
	g := self slowPure: 2.
	y at: 1 put: (y at: 1) + 1.
	^ f + g
]

{ #category : #fixtures }
ConformanceLevel0ExhaustionTest class >> twoSegmentsIncrementing: x and: y thenAllocating: anInteger [
	"twoSegmentsIncrementing:and:, then the resumed continuation's next application allocation, an
	Array of anInteger slots; answers the total and the Array's size, { 3. anInteger }, unless the
	allocation fails."
	| total array |
	total := self twoSegmentsIncrementing: x and: y.
	array := Array new: anInteger.
	^ Array with: total with: array size
]

{ #category : #injecting }
ConformanceLevel0ExhaustionTest >> requireBroadLevelZero [
	"Skip the test unless the session runs broader Level 0, manytalk --level0=broad (ADR-028 A.2,
	N.1's flag broad): only there is an ordinary Level 0 effect published provisionally (F.3)."
	RuntimeDiagnostics levelZeroMode == #broad ifFalse: [
		self skip: 'needs manytalk --level0=broad (ADR-028 A.2, N.1: a broad test runs under --level0=broad only)' ]
]

{ #category : #injecting }
ConformanceLevel0ExhaustionTest >> requireFaultInjection [
	"Skip the test in an image without the fault hook (the primitive answers #notAvailable)."
	(RuntimeFaultInjection failAt: #afterLevel0EffectPublished class: #admission nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ self skip: 'needs feature fault-injection' ]
]

{ #category : #injecting }
ConformanceLevel0ExhaustionTest >> assertFired: anObject [
	"Fail unless the governor fired at #afterLevel0EffectPublished: no injection passes vacuously."
	self
		assert: anObject == true
		description: 'the injection point #afterLevel0EffectPublished was never reached'
]

{ #category : #counts }
ConformanceLevel0ExhaustionTest >> count: aSymbol in: aRecord [
	"The field aSymbol of aRecord, a RuntimeDiagnostics levelZero record (ADR-022 N.1; ADR-028
	R.1's chain counts after liveAttempts)."
	^ aRecord at: (#(#mode #candidates #attempts #accepted #dropped #droppedByGuard #droppedByException #droppedByEpoch #droppedByCancellation #droppedByPressure #helped #waited #rewinds #suppressed #liveAttempts #segments #released #recovered #recoveredByInterference #recoveredByDrop #recoveredByEpoch #recoveredByAuthority #recoveredByCancellation #recoveredByExhaustion #storesLogged #sharedReads #sharedWrites #writesReleased #resolvedByStepBound #resolvedAtPickEnd) indexOf: aSymbol)
]

{ #category : #tests }
ConformanceLevel0ExhaustionTest >> testAnAdmissionFailureAfterAPublishedEffectPreservesThePrefix [
	<conforms: 'X-27.6.10-06'>
	<conforms: 'F-34.3-142'>
	| x y before fired var answer after |
	"§27.6.10 row 6 with the admission class (§23.7.7; ADR-028 F.1, F.2): segment 1's increment of x
	is released (#level0Published) and the chain's next bookkeeping request fails there. The runtime
	recovers the unreleased segment 2 to slot 2's rewind point (cause exhaustion), suppresses
	candidacy for the re-execution's extent and runs the suffix inline: x is 1 — published once,
	neither retracted nor repeated —, y is 1 — the suffix's increment made once, as ordinary
	execution —, and the program answers the reference execution's 3, no failure reaching it."
	self requireBroadLevelZero.
	self requireFaultInjection.
	x := SharedStorage size: 1 initial: 0.
	y := SharedStorage size: 1 initial: 0.
	before := RuntimeDiagnostics levelZero.
	fired := RuntimeFaultInjection failAt: #afterLevel0EffectPublished class: #admission nth: 1 during: [
		answer := ConformanceLevel0ExhaustionTest twoSegmentsIncrementing: x and: y ].
	after := RuntimeDiagnostics levelZero.
	self assertFired: fired.
	self assert: 3 equals: answer.
	self assert: 1 equals: (x at: 1).
	self assert: 1 equals: (y at: 1).
	self assert: (self count: #released in: after) - (self count: #released in: before) >= 1.
	self assert: (self count: #recoveredByExhaustion in: after) - (self count: #recoveredByExhaustion in: before) >= 1
]

{ #category : #tests }
ConformanceLevel0ExhaustionTest >> testAnApplicationFailureAfterAPublishedEffectIsSignalledAfterIt [
	<conforms: 'X-27.6.10-06'>
	<conforms: 'F-34.3-142'>
	| x y fired var outcome |
	"§27.6.10 row 6 with the application class (§27.6.1, §27.6.10's last paragraph; ADR-028 F.2):
	armed at #afterLevel0EffectPublished, the governor fails the resumed continuation's next
	application allocation — the Array after the chain's resolution — instead of the chain's
	bookkeeping, which signals the ordinary ResourceExhausted at its logical position: after the
	published prefix, retracting nothing. The handler answers #exhausted; both increments stand,
	each made once."
	self requireBroadLevelZero.
	self requireFaultInjection.
	x := SharedStorage size: 1 initial: 0.
	y := SharedStorage size: 1 initial: 0.
	fired := RuntimeFaultInjection failAt: #afterLevel0EffectPublished class: #application nth: 1 during: [
		outcome := [ ConformanceLevel0ExhaustionTest twoSegmentsIncrementing: x and: y thenAllocating: 64 ]
			on: ResourceExhausted
			do: [ :error | error return: #exhausted ] ].
	self assertFired: fired.
	self assert: #exhausted equals: outcome.
	self assert: 1 equals: (x at: 1).
	self assert: 1 equals: (y at: 1)
]
