"The tests of F-34.3-191, 'identity hash observed inside a speculative attempt, then validated at
acceptance' (spec §34.3, §2.2–2.5, §28.3; ADR-022 F.5, K.2; docs/conformance.md 'Stage 7 plan'),
four legs, each a test (F.5's (a) to (d)):

- (a) sunit, both executors, over seeds — testTheHashObservedInsideAnAttemptIsTheHashAfterAcceptance:
  a pure send allocates identity keys, builds an IdentitySet and an IdentityDictionary keyed by
  them and answers them with the hashes it observed; accepted, every key is found in both, each
  key's identityHash is the hash observed inside, and the structures hold exactly the keys (§2.2:
  a hash definitive before application execution receives it, inside a Level 0 attempt too; §2.4:
  every hash-dependent decision stands).
- (b) order hashSurvivesAcceptance — testTheHashSurvivesACollectionWhileTheAttemptIsHeld: the
  attempt held at #level0Completed while a collection moves its objects, then accepted, its
  hashes unchanged (address-independent, ADR-001).
- (c) order droppedHashIsGone — testADroppedAttemptsKeysAreGoneAndTheReexecutionsStand: the
  computation reads an ordinary object's instance variable after allocating, a guard; the attempt
  is dropped, the frame rewound and the send re-executed inline, whose keys are the ones answered
  (§2.3: a replacement allocation in a new attempt is a different object).
- (d) order codeChangeDropsAtAcceptance — testACodeChangeDropsTheResultAtAcceptance: a method
  installed through PackageManager apply: while the attempt is held; at acceptance the epoch
  differs, the result is dropped and the inline re-execution answers the new code's result.

The stance (the plan's ambiguity entry, K.2): 'validated at acceptance' is the code epoch, the one
validation acceptance makes (C.5) — a hash needs none, being definitive at allocation by ADR-001's
construction, which legs (a) and (b) show. In the scripted legs the test process names itself for
the leg's role (hash191b, hash191c, code191d), which the script binds, the helper's checkpoints
included (Level0Case), and issues the send itself, so that the structures it observes never cross
a boundary (a task's result must be a value or a read-only Array); a watcher task acts while the
attempt is held — it forces the collection of (b), it installs the new code of (d). Written by
WS-D8.1 as skeletons (ADR-022 K.2): each skips until the slices it names have merged — WS-L1.1's
attempt, acceptance, drop and rewind; WS-L1.2's holds on a helper's checkpoint for (b) and (d)."
Class {
	#name : #LevelZeroHashTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
LevelZeroHashTest class >> collectWhileHeld [
	"The watcher of leg (b): once an attempt is held at #level0Completed it forces a full
	collection, which moves every object, the attempt's included, notes #collected191 — releasing
	the hold — and answers the collection count."
	| collections |
	Checkpoint await: #level0Completed.
	collections := RuntimeDiagnostics collectGarbage.
	Checkpoint reach: #collected191.
	^ collections
]

{ #category : #bodies }
LevelZeroHashTest class >> installWhileHeld [
	"The watcher of leg (d): once an attempt is held at #level0Completed it installs the new
	versionedAnswer through PackageManager apply:, which moves the code-modification epoch, and
	notes #methodInstalled191, releasing the hold."
	Checkpoint await: #level0Completed.
	self installVersionedAnswer: #new.
	Checkpoint reach: #methodInstalled191.
	^ #installed
]

{ #category : #fixtures }
LevelZeroHashTest class >> versionedAnswerSource: aSymbol [
	"The source of Level0Fixture class >> versionedAnswer answering aSymbol: #old is the corpus's
	method, #new the version leg (d) installs while an attempt of it is held."
	^ 'versionedAnswer
	"{ #' , aSymbol , '. 5050 }, by a loop: F-34.3-191''s code-change leg replaces this method through
	PackageManager apply: while an attempt of it is held (LevelZeroHashTest >>
	testACodeChangeDropsTheResultAtAcceptance), and restores it afterwards."
	| var sum |
	sum := 0.
	1 to: 100 do: [ :i | sum := sum + i ].
	^ Array with: #' , aSymbol , ' with: sum'
]

{ #category : #fixtures }
LevelZeroHashTest class >> installVersionedAnswer: aSymbol [
	"Install the version of Level0Fixture class >> versionedAnswer answering aSymbol through the one
	writer of code modification (ADR-021 C.1): the code-modification epoch moves."
	^ PackageManager apply: (MethodSave
		behavior: Level0Fixture class
		source: (self versionedAnswerSource: aSymbol)
		category: #pure)
]

{ #category : #tests }
LevelZeroHashTest >> testTheHashObservedInsideAnAttemptIsTheHashAfterAcceptance [
	<conforms: 'F-34.3-191'>
	| before answer after |
	"§34.3 F-34.3-191, leg (a), both executors and over seeds (§2.2, §2.4; ADR-022 F.5 (a), B.2,
	C.5): the candidate send hashedStructuresOf: 64 allocates 64 identity keys, an IdentitySet and
	an IdentityDictionary keyed by them, and answers them with the hashes it observed — its result a
	deferred reference until the next barrier, the read of RuntimeDiagnostics levelZero (a
	diagnostics primitive, E.1 row 12), resolves it. The attempt was accepted; every key is found in
	both structures, each key's identityHash is the hash observed inside the attempt, and the
	structures hold exactly the keys: the hash the attempt observed is the hash after acceptance, and
	every bucket it chose by that hash stands. The predictor is forgotten first (Level0Case), so the
	send is a candidate in every seed."
	self skip: 'needs WS-L1.1 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	answer := Level0Fixture hashedStructuresOf: 64.
	after := RuntimeDiagnostics levelZero.
	self assert: (self delta: #attempts from: before to: after) >= 1.
	self assert: (self delta: #accepted from: before to: after) >= 1.
	self assertKeys: (answer at: 1) hashes: (answer at: 4) set: (answer at: 2) dictionary: (answer at: 3)
]

{ #category : #tests }
LevelZeroHashTest >> testTheHashSurvivesACollectionWhileTheAttemptIsHeld [
	<conforms: 'F-34.3-191'>
	| before script var collections var answer after |
	"§34.3 F-34.3-191, leg (b), order hashSurvivesAcceptance (ADR-022 F.5 (b), F.4; ADR-001: hashes
	are address-independent, drawn from the allocating worker's stream): the test process, named
	hash191b, issues hashedStructuresOf: 64 and observes its result at once; the attempt, its result
	computed and not yet published, is held at #level0Completed while a watcher task forces a full
	collection (RuntimeDiagnostics collectGarbage), which moves the attempt's objects with every
	other. Released, the attempt is accepted (#level0Accepted for the role). The hashes observed
	inside, before the objects moved, are their identityHash after acceptance and the collection,
	and the structures still find every key."
	self skip: 'needs WS-L1.1, WS-L1.2 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #hashSurvivesAcceptance.
	script checkpoint: #level0Completed for: 'hash191b' occurrence: 1.
	script checkpoint: #collected191.
	script order: #collected191 before: #level0Completed.
	script checkpoint: #level0Accepted for: 'hash191b' occurrence: 1.
	self runSchedule: script during: [
		| watcher |
		watcher := Task execute: [ LevelZeroHashTest collectWhileHeld ].
		Processor activeProcess name: 'hash191b'.
		answer := Level0Fixture hashedStructuresOf: 64.
		collections := watcher observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: collections > 0.
	self assert: 1 equals: (self arrivalsAt: #collected191).
	self assert: (self delta: #accepted from: before to: after) >= 1.
	self assertKeys: (answer at: 1) hashes: (answer at: 4) set: (answer at: 2) dictionary: (answer at: 3)
]

{ #category : #tests }
LevelZeroHashTest >> testADroppedAttemptsKeysAreGoneAndTheReexecutionsStand [
	<conforms: 'F-34.3-191'>
	| fixture before script var answer var after |
	"§34.3 F-34.3-191, leg (c), order droppedHashIsGone (§2.3: a replacement allocation in a new
	attempt is a different object and may receive a different hash; ADR-022 F.5 (c), B.2, C.7): the
	test process, named hash191c, issues hashedStructuresOf: 64 readingDatumOf: fixture noting:
	#keysBuilt191c, which allocates its keys and structures and then reads the datum of fixture, an
	ordinary object of the test process — owned mutable storage, a guard inside an attempt. The
	attempt is dropped and the issuing frame rewound to the send (#level0Dropped, then
	#level0Rewound, for the role; ordered so, the same process arriving at both), and the send runs
	again inline at its own position, where the read is allowed and the note #keysBuilt191c is
	passed — once, after the rewind: the keys answered are the re-execution's, built after the drop,
	and nothing the dropped attempt allocated reached the continuation, no attempt of the test
	living afterwards. The counters count the guard's drop and the rewind; the answer's hashes are
	its keys' and its datum the fixture's."
	self skip: 'needs WS-L1.1 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	fixture := Level0Fixture datum: 191.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #droppedHashIsGone.
	script checkpoint: #level0Dropped for: 'hash191c' occurrence: 1.
	script checkpoint: #level0Rewound for: 'hash191c' occurrence: 1.
	script checkpoint: #keysBuilt191c.
	script order: #level0Dropped before: #level0Rewound.
	script order: #level0Rewound before: #keysBuilt191c.
	self runSchedule: script during: [
		Processor activeProcess name: 'hash191c'.
		answer := Level0Fixture hashedStructuresOf: 64 readingDatumOf: fixture noting: #keysBuilt191c.
		after := RuntimeDiagnostics levelZero ].
	self assert: 1 equals: (self arrivalsAt: #keysBuilt191c).
	self assert: (self delta: #droppedByGuard from: before to: after) >= 1.
	self assert: (self delta: #rewinds from: before to: after) >= 1.
	self assert: 0 equals: (self count: #liveAttempts in: after).
	self assert: 191 equals: (answer at: 5).
	self assertKeys: (answer at: 1) hashes: (answer at: 4) set: (answer at: 2) dictionary: (answer at: 3)
]

{ #category : #tests }
LevelZeroHashTest >> testACodeChangeDropsTheResultAtAcceptance [
	<conforms: 'F-34.3-191'>
	| epoch before script var answer after |
	"§34.3 F-34.3-191, leg (d), order codeChangeDropsAtAcceptance (§28.3: a code modification
	settles speculation; ADR-022 F.5 (d), C.5, I): the test process, named code191d, issues
	Level0Fixture versionedAnswer and observes it at once; the attempt, the old code's #old
	computed, is held at #level0Completed while a watcher task installs a new versionedAnswer
	through PackageManager apply:, which moves the code-modification epoch. Released, the result is
	not accepted: at acceptance the attempt's epoch differs from the session's, so the result is
	dropped with the cause epoch (#level0Dropped for the role) and the send re-executed inline,
	where the method cache misses on the epoch and the new code answers #new — the one validation
	acceptance makes (K.2's stance). The corpus's method is restored on every exit."
	self skip: 'needs WS-L1.1, WS-L1.2 (ADR-022 L)'.
	self requireLevelZero.
	self forgetPredictions.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #codeChangeDropsAtAcceptance.
	script checkpoint: #level0Completed for: 'code191d' occurrence: 1.
	script checkpoint: #methodInstalled191.
	script order: #methodInstalled191 before: #level0Completed.
	script checkpoint: #level0Dropped for: 'code191d' occurrence: 1.
	[ self runSchedule: script during: [
		| installer |
		installer := Task execute: [ LevelZeroHashTest installWhileHeld ].
		Processor activeProcess name: 'code191d'.
		answer := Level0Fixture versionedAnswer.
		self assert: #installed equals: installer observation value ] ]
		ensure: [ LevelZeroHashTest installVersionedAnswer: #old ].
	after := RuntimeDiagnostics levelZero.
	self assert: #(#new 5050) equals: answer.
	self assert: RuntimeDiagnostics codeModificationEpoch > epoch.
	self assert: (self delta: #droppedByEpoch from: before to: after) >= 1.
	self assert: #(#old 5050) equals: Level0Fixture versionedAnswer
]
