"Restricted Level 0 over a copy of a shared object (slice WS-K72, the administrator's decision D178;
ADR-022 B.2, C.7; ADR-019's amendment of the slice): copy asks basicIsShared, whose primitive
objectIsShared has no speculative column, so a speculative attempt that copies a shared region's
collection meets a guard there and is dropped, and the send runs again inline, where the copy is
made inside Transaction atomic: — one transaction entered, after the drop — and answers what the
reference execution answers. The collection reaches the attempt inside an Association, a value: an
attempt admits no shared argument (C.1 item 2), so passed directly it would run inline from the
start, and the script's #level0Dropped would never come. Not a row: a check beside the stage-7
matrix (K.3), run only under the session flag, as every test of the package."
Class {
	#name : #Level0SharedCopyTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #tests }
Level0SharedCopyTest >> testACopyOfASharedObjectIsAGuardThenRunsInline [
	| shared holder before script var answer var after |
	"The test process, named copy72, issues sumTo: 200 thenCopyOfValueOf: holder noting: #copied72,
	holder a value Association whose value is an OrderedCollection of a shared region: the attempt
	meets basicIsShared's guard and is dropped (#level0Dropped, then #level0Rewound, for the role),
	and the send runs again inline, where the copy enters its transaction once (#atomicEntered after
	the rewind) and the note is passed once. The counters count the guard's drop; the answer is the
	reference execution's, the copy the caller's own."
	self requireLevelZero.
	self forgetPredictions.
	shared := SharedRegion create allocateDuring: [ OrderedCollection withAll: #(1 2 3) ].
	holder := Association key: #shared value: shared.
	self assert: holder isReadOnly.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #sharedCopyIsAGuard.
	script checkpoint: #level0Dropped for: 'copy72' occurrence: 1.
	script checkpoint: #level0Rewound for: 'copy72' occurrence: 1.
	script checkpoint: #atomicEntered for: 'copy72' occurrence: 1.
	script checkpoint: #copied72.
	script order: #level0Dropped before: #level0Rewound.
	script order: #level0Rewound before: #atomicEntered.
	script order: #atomicEntered before: #copied72.
	self runSchedule: script during: [
		Processor activeProcess name: 'copy72'.
		answer := Level0Fixture sumTo: 200 thenCopyOfValueOf: holder noting: #copied72.
		after := RuntimeDiagnostics levelZero ].
	self assert: 1 equals: (self arrivalsAt: #copied72).
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: (self delta: #droppedByGuard from: before to: after) >= 1.
	self assert: 0 equals: (self count: #liveAttempts in: after).
	self assert: 20100 equals: (answer at: 1).
	self assert: #(1 2 3) asArray equals: (answer at: 2) asArray.
	self deny: (answer at: 2) basicIsShared.
	self assert: #process equals: ((RuntimeDiagnostics ownerOf: (answer at: 2)) at: 1)
]
