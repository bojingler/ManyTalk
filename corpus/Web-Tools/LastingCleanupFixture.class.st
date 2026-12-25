"Fixture of slice WS-LIM's tests: a cleanup of ensure: that goes on until the test releases it, which nothing else ends (section 8.3), and which therefore outlives every limit put on what runs it. hold: says of which kind: #waiting parks until the release signals it, #computing never parks; release ends it, and the test that held it sends that on every exit, so that no process outlives the test. Not held — which is how manytalk test meets the fixture — the cleanup ends at once and every test here passes.

cleanUpAfter42 is what an evaluation runs: its body has ended when the cleanup begins. cleanUpFailing parks until a cancel, whose cleanup fails; cleanUpAndFail has a held cleanup that fails once released. goOnAfterItsScopeFailed would go on after its cancel for another reason: the cancel ends the body of a task scope, whose cleanup fails, and the scope's failure takes the cancelled outcome's place (section 8.9); its handler for that failure would go on until the release, but the cancelled evaluation asks it no more, and ends. With holdPrinting my printOn: has such a cleanup too, for an inspection that never answers; with loopPrinting it goes on until the release in no cleanup, so that a cancel ends it, and the next one begins the same again. With holdUnnamed a held test gives its process no name. testParksAndCleansUpWhenHeld is what a test run cancels at its limit: held, its body parks far past any limit and the cancel begins the cleanup; testFailsAndCleansUpWhenHeld has failed when its cleanup begins; testAPassesBefore and testZPassesAfterwards stand on either side of it in a run's order. hasBegun says whether a cleanup has begun since hold:, for a test that must not cancel or let a limit pass before; the body has begun when the test's process has the name processName.

I am also a clock for TestRunner (limitMillis:clock:) on which real time passes under both executors: sleepMillis: yields until SystemClock's monotonic time has passed, or, below a second, yields that many times, so that what a test allocates does not depend on the time (the release gate compares the collections of two runs). The reference executor's own sleeps are virtual and end only when no process can run, which a computing cleanup prevents. A sleep of parkMillis or more, which no test waits for, ends as soon as a held test is where its limit is to find it — its body parked, or failed and cleaning up —, once for each: the limit of the held test passes then, however busy the machine is, and no other test's.

Kind, Gate, Begun, BodyRuns, Prints and Named are rebound at run time, so they are declared var (ADR-014 §2); their writers are the class-side initialize (the boot phase), hold:, holdPrinting, loopPrinting, holdUnnamed, release and the held processes; Symbols, a SharedStorage, a SmallInteger, Booleans and nil, which every process may read. Gate is one hold's: its cell is nil until the release."
Class {
	#name : #LastingCleanupFixture,
	#superclass : #TestCase,
	#classVars : [ 'var Kind', 'var Gate', 'var Begun', 'var BodyRuns', 'var Prints', 'var Named' ],
	#category : 'Web-Tools'
}

{ #category : #'class initialization' }
LastingCleanupFixture class >> initialize [
	"Boot: not held (ADR-009 P1)."
	Kind := nil.
	Gate := nil.
	Begun := 0.
	BodyRuns := false.
	Prints := nil.
	Named := true
]

{ #category : #holding }
LastingCleanupFixture class >> hold: aKind [
	"From now on a cleanup of mine goes on until release: aKind is one of kinds."
	Begun := 0.
	BodyRuns := false.
	Prints := nil.
	Named := true.
	Gate := SharedStorage size: 1 initial: nil.
	Kind := aKind
]

{ #category : #holding }
LastingCleanupFixture class >> holdPrinting [
	"Until the next hold: my instances' printOn: runs the cleanup too."
	Prints := #cleaningUp
]

{ #category : #holding }
LastingCleanupFixture class >> loopPrinting [
	"Until the next hold: my instances' printOn: goes on until the release, in no cleanup; begun counts how many have."
	Prints := #looping
]

{ #category : #holding }
LastingCleanupFixture class >> holdUnnamed [
	"Until the next hold: a held test gives its process no name."
	Named := false
]

{ #category : #holding }
LastingCleanupFixture class >> release [
	"Every cleanup of mine ends now."
	Kind := nil.
	Gate isNil ifFalse: [ Gate at: 1 put: true ]
]

{ #category : #holding }
LastingCleanupFixture class >> isHeld [
	^ Kind notNil
]

{ #category : #holding }
LastingCleanupFixture class >> isComputing [
	"Whether a held cleanup computes, which leaves the reference executor's virtual clock no moment to move."
	^ Kind == #computing
]

{ #category : #holding }
LastingCleanupFixture class >> kinds [
	^ #(#waiting #computing)
]

{ #category : #holding }
LastingCleanupFixture class >> begun [
	"How many cleanups of mine have begun since hold: (a test lets them begin one after another when it counts them)."
	^ Begun
]

{ #category : #holding }
LastingCleanupFixture class >> hasBegun [
	"Whether a cleanup of mine has begun since hold:."
	^ Begun > 0
]

{ #category : #holding }
LastingCleanupFixture class >> bodyRuns [
	"Whether a held test is where its limit is to find it, and no limit has passed there yet."
	^ BodyRuns == true
]

{ #category : #constants }
LastingCleanupFixture class >> processName [
	"The name the held test gives its process."
	^ 'LastingCleanupFixture held'
]

{ #category : #constants }
LastingCleanupFixture class >> parkMillis [
	"How long the held test's body parks: far past any limit."
	^ 600000
]

{ #category : #testing }
LastingCleanupFixture class >> isRunning [
	"Whether the held test's process lives: whether one of a hundred looks shows it, since a process woken for nothing is for a moment without its name (ADR-011 B.2)."
	1 to: 100 do: [ :look |
		(RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = self processName ]) ifTrue: [ ^ true ].
		Processor yield ].
	^ false
]

{ #category : #running }
LastingCleanupFixture class >> cleanUp [
	"The cleanup: nothing when not held; else it goes on until the release of this hold — a waiting one parked for the signal of the gate's write (SharedReference >> watchAt:), and looking again after any other wake."
	| kind gate var epoch |
	kind := Kind.
	gate := Gate.
	kind isNil ifTrue: [ ^ self ].
	Begun := Begun + 1.
	kind == #computing ifTrue: [
		[ (gate at: 1) isNil ] whileTrue.
		^ self ].
	gate watchAt: 1.
	[ epoch := Processor eventCount.
	  (gate at: 1) isNil ] whileTrue: [ Processor awaitEventAfter: epoch forMillis: self parkMillis ].
	gate unwatchAt: 1
]

{ #category : #running }
LastingCleanupFixture class >> cleanUpAfter42 [
	"42, after a cleanup of mine."
	^ [ 42 ] ensure: [ self cleanUp ]
]

{ #category : #running }
LastingCleanupFixture class >> cleanUpFailing [
	"Park, held, until a cancel, whose cleanup then fails."
	^ [ BodyRuns := true.
	    SystemClock sleepMillis: self parkMillis ] ensure: [ self error: 'the fixture''s cleanup fails on purpose' ]
]

{ #category : #running }
LastingCleanupFixture class >> cleanUpAndFail [
	"42, but for a cleanup of mine that fails at its end."
	^ [ 42 ] ensure: [
		self cleanUp.
		self error: 'the fixture''s cleanup fails on purpose' ]
]

{ #category : #running }
LastingCleanupFixture class >> goOnAfterItsScopeFailed [
	"Park, held, in the body of a task scope until a cancel; the cleanup it begins fails, so the scope fails instead of delivering the cancellation (section 8.9), and I end with it. Were that failure handled, I would wait for the release outside any cleanup and answer 42."
	[ TaskScope run: [ :scope |
		[ BodyRuns := true.
		  SystemClock sleepMillis: self parkMillis ] ensure: [
			Begun := Begun + 1.
			self error: 'the fixture''s cleanup fails on purpose' ] ] ]
		on: ScopeFailure
		do: [ :failure | failure return: nil ].
	[ Kind isNil ] whileFalse: [ SystemClock sleepMillis: 1 ].
	^ 42
]

{ #category : #clock }
LastingCleanupFixture class >> monotonicMillis [
	^ SystemClock monotonicMillis
]

{ #category : #clock }
LastingCleanupFixture class >> sleepMillis: milliseconds [
	"Yield until milliseconds of real time have passed, or that many times when they are fewer than a thousand; at parkMillis or more only until the held body has begun since the last such sleep ended."
	| end |
	milliseconds < 1000 ifTrue: [
		milliseconds timesRepeat: [ Processor yield ].
		^ self ].
	end := SystemClock monotonicMillis + milliseconds.
	[ milliseconds >= self parkMillis
		ifTrue: [ BodyRuns == true ]
		ifFalse: [ SystemClock monotonicMillis >= end ] ] whileFalse: [ Processor yield ].
	milliseconds >= self parkMillis ifTrue: [ BodyRuns := false ]
]

{ #category : #printing }
LastingCleanupFixture >> printOn: aStream [
	Prints == #cleaningUp ifTrue: [ self class cleanUpAfter42 ].
	Prints == #looping ifTrue: [ self class cleanUp ].
	aStream nextPutAll: 'a LastingCleanupFixture'
]

{ #category : #tests }
LastingCleanupFixture >> testAPassesBefore [
	self assert: 6 * 7 = 42
]

{ #category : #tests }
LastingCleanupFixture >> testParksAndCleansUpWhenHeld [
	self class isHeld ifFalse: [ ^ self ].
	self class nameHeldProcess.
	self class parkAndCleanUp
]

{ #category : #running }
LastingCleanupFixture class >> nameHeldProcess [
	"The held test's process gets its name, unless holdUnnamed."
	Named == true ifTrue: [ Processor activeProcess name: self processName ]
]

{ #category : #running }
LastingCleanupFixture class >> parkAndCleanUp [
	"Park far past any limit, then clean up: a cancel ends the park alone."
	[ BodyRuns := true.
	  SystemClock sleepMillis: self parkMillis ] ensure: [ self cleanUp ]
]

{ #category : #tests }
LastingCleanupFixture >> testFailsAndCleansUpWhenHeld [
	self class isHeld ifFalse: [ ^ self ].
	self class nameHeldProcess.
	[ self fail: 'the fixture fails on purpose' ] ensure: [
		BodyRuns := true.
		self class cleanUp ]
]

{ #category : #tests }
LastingCleanupFixture >> testZPassesAfterwards [
	self assert: 3 + 4 = 7
]
