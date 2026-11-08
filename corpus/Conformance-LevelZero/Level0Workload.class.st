"I am a seeded pure workload of restricted Level 0's differential oracle (ADR-022 F.2, F.3; spec
§21.4, §21.5): Level0Workload seed: anInteger is a value, run answers my kernels' results in order,
and digest the String that is the committed projection's visible content of a run — the results'
printStrings, space-separated: values, the hash facts of the pairs a family compares (never a hash
value, which two executions draw differently: §21.4 preserves observed hashes within an execution,
not across executions) and the class names of the exceptions it handled —, which
Level0WorkloadTest and Level0ProgressTest compare between a run under the session's flag and one
inside RuntimeDiagnostics withoutLevelZeroDo:, and tools/level0_diff.py between sessions: the
digest of manytalk run --eval '(Level0Workload seed: N) digest' under --reference without the flag,
the oracle, against the same under --level0 with either executor (F.2's two levels).

A run is a Level0WorkloadRun: the driver, an ordinary object whose every method runs inline, which
draws the families' sizes from my seed and sends F.3's kernels — Level0Kernels' and Level0Fixture's
pure methods, class-side and instance-side — as candidate sends: numeric kernels (Integer and
LargeInteger arithmetic, gcd:, Fraction reduction, Float loops) in two- to eight-way independent
sends of about 10 to 1 000 µs; value-sequence pipelines over immutable sequences with blocks of
admissible and inadmissible manifests; string building with a new Symbol; hash-dependent structures
from fresh identity keys (F-34.3-191's shape) and of values; sends that signal ZeroDivide,
SubscriptOutOfBounds and MessageNotUnderstood, handled in the issuing frame; sends a guard drops
after their work, followed by a long prefix of the continuation that reads owned slots and a shared
cell, so that every rewind replays it (C.7); the thrash workload, twelve sends whose every attempt
a guard drops, which the predictor must suppress (H.2); and the corpus's own pure methods sampled
by their selectors. run and digest send two messages each and loop nowhere, so that neither is a
candidate itself (H.2's cost hint): sent from a test, they run inline and every kernel's send is
the candidate.

Broader Level 0's chain kinds (ADR-028 K.3; slice WS-D9.2): Level0Workload seed: anInteger kinds:
anArray runs the kinds anArray names, in its order, in place of F.3's families — stores
(independent pure sends separated by owned stores: an instance variable, a var cell, an Array the
family made, so that segments open and are released), shared (sends separated by shared reads and
writes of the run's own cells, one process: no interference, every release succeeding) and
recovered (a callee a guard drops after its segment stored owned state and buffered a shared
write, so that the recovery's undo and truncation run) —, each a family of Level0WorkloadRun's
whose digest Level0WorkloadTest and Level0ProgressTest compare with withoutLevelZeroDo:'s and
tools/level0_diff.py workloads --form broad across sessions; seed: alone runs F.3's families, its
digest unchanged.

WS-D8.1 wrote my skeleton (ADR-022 K.2, round 1) with two kernels; WS-D8.2 filled F.3's
workloads (K.3, round 2); WS-D9.2 added the chain kinds (ADR-028 K.3, M9's round 2)."
Class {
	#name : #Level0Workload,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #seed, #kinds ],
	#category : 'Conformance-LevelZero'
}

{ #category : #'instance creation' }
Level0Workload class >> seed: anInteger [
	"The workload of seed anInteger, a value: the same seed is the same workload, F.3's families."
	^ self seed: anInteger kinds: nil
]

{ #category : #'instance creation' }
Level0Workload class >> seed: anInteger kinds: anArray [
	"The workload of seed anInteger running broader Level 0's chain kinds anArray names, in its
	order (ADR-028 K.3: #stores, #shared, #recovered), or F.3's families for nil; a value."
	anArray isNil ifFalse: [
		anArray do: [ :each |
			(self chainKinds includes: each) ifFalse: [
				^ InvalidArgument signal: 'no chain kind ' , each printString , ' (ADR-028 K.3: ' , self chainKinds printString , ')' ] ] ].
	^ self basicNew
		setSeed: anInteger kinds: (anArray isNil ifTrue: [ nil ] ifFalse: [ anArray asArray asReadOnlyCopy ]);
		complete
]

{ #category : #'instance creation' }
Level0Workload class >> chainKinds [
	"The chain kinds of ADR-028 K.3, the families of Level0WorkloadRun that seed:kinds: runs."
	^ #(#stores #shared #recovered)
]

{ #category : #initialization }
Level0Workload >> setSeed: anInteger kinds: anArray [
	seed := anInteger.
	kinds := anArray
]

{ #category : #accessing }
Level0Workload >> seed [
	^ seed
]

{ #category : #accessing }
Level0Workload >> kinds [
	"The chain kinds this workload runs, a read-only Array, or nil for F.3's families."
	^ kinds
]

{ #category : #running }
Level0Workload >> sizes [
	"Two seeded Integers between 100 and 299, the skeleton's sizes, kept for the tests that read
	them; the families draw their own (Level0WorkloadRun >> next:)."
	^ Array
		with: 100 + (seed * 37 \\ 100)
		with: 200 + (seed * 53 \\ 100)
]

{ #category : #running }
Level0Workload >> run [
	"The kernels' results, in order: one Array per family of F.3, headed by the family's name, each
	family's kernels issued before any of their results is observed (Level0WorkloadRun)."
	^ (Level0WorkloadRun on: self) run
]

{ #category : #running }
Level0Workload >> digest [
	"A run's digest: its results' printStrings, space-separated (F.3)."
	^ (Level0WorkloadRun on: self) digest
]
