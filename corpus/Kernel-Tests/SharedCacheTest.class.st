"SharedCache (ADR-014's D19 amendment, item 3; ADR-019 K.2; ADR-021 F.2; slice WS-C8.1): the cache
over shared cells with any number of writers. The protocol (at:ifAbsentPut:, at:ifAbsent:,
at:put:, includesKey:, removeKey:, flush, the read-only view); a fill's block runs once, outside
any bucket write; owned keys and values are refused before any cell changes; the lost fill —
scripted: a filler held between its read of the bucket and its write loses the fill another
process published meanwhile, the bucket stays a consistent chain and the lost entry is recomputed
at its next lookup —; consistency under writers in futures, no reader ever seeing a value that was
not put under its key; the deferred fill inside a transaction — recorded for the attempt,
consulted by its later lookups, invisible to another process until the commit publishes it,
dropped by an abort, and recorded again by a retried attempt so that it publishes once (K.2). The
stage-6 soak runs these tests over the parallel executor."
Class {
	#name : #SharedCacheTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
SharedCacheTest >> testCachesLooksUpRemovesAndFlushes [
	| cache |
	cache := SharedCache new: 4.
	self assert: 4 equals: cache bucketCount.
	self deny: (cache includesKey: #a).
	self assert: #none equals: (cache at: #a ifAbsent: [ #none ]).
	self assert: 1 equals: (cache at: #a ifAbsentPut: [ 1 ]).
	self assert: 1 equals: (cache at: #a ifAbsentPut: [ 2 ]).
	self assert: 1 equals: (cache at: #a ifAbsent: [ #none ]).
	self assert: (cache includesKey: #a).
	self assert: 10 equals: (cache at: #a put: 10).
	self assert: 10 equals: (cache at: #a ifAbsent: [ #none ]).
	self assert: 'two' equals: (cache at: 2 put: 'two').
	self assert: #three equals: (cache at: 'three' ifAbsentPut: [ #three ]).
	self assert: 10 equals: (cache removeKey: #a).
	self deny: (cache includesKey: #a).
	self assert: (cache removeKey: #a) isNil.
	self assert: 'two' equals: (cache at: 2 ifAbsent: [ nil ]).
	cache flush.
	self deny: (cache includesKey: 2).
	self deny: (cache includesKey: 'three').
	self assert: #none equals: (cache at: 2 ifAbsent: [ #none ]).
	self assert: 32 equals: SharedCache new bucketCount.
	self should: [ SharedCache new: 0 ] raise: InvalidArgument.
	self should: [ SharedCache on: 3 ] raise: InvalidArgument.
	self should: [ Transaction atomic: [ SharedCache new: 2 ] ] raise: TransactionEffectError
]

{ #category : #tests }
SharedCacheTest >> testOneBucketChainsEveryEntry [
	"Collisions never probe across cells: a one-bucket cache keeps every entry in one chain, a fill replaces the entry of its key in place of the chain, and a removal from the middle keeps the others."
	| cache |
	cache := SharedCache new: 1.
	1 to: 5 do: [ :i | cache at: i put: i * i ].
	self assert: 5 equals: (cache reference at: 1) size.
	cache at: 3 put: 30.
	self assert: 5 equals: (cache reference at: 1) size.
	self assert: 30 equals: (cache at: 3 ifAbsent: [ nil ]).
	self assert: 30 equals: (cache removeKey: 3).
	self assert: 4 equals: (cache reference at: 1) size.
	self assert: 16 equals: (cache at: 4 ifAbsent: [ nil ]).
	self assert: 25 equals: (cache at: 5 ifAbsent: [ nil ]).
	cache removeKey: 1; removeKey: 2; removeKey: 4; removeKey: 5.
	self assert: (cache reference at: 1) isNil
]

{ #category : #tests }
SharedCacheTest >> testAFillEvaluatesItsBlockOnceOutsideAnyBucketWrite [
	| cache var count |
	cache := SharedCache new: 2.
	count := 0.
	self assert: #filled equals: (cache at: #k ifAbsentPut: [ count := count + 1. #filled ]).
	self assert: #filled equals: (cache at: #k ifAbsentPut: [ count := count + 1. #again ]).
	self assert: 1 equals: count.
	"The block's failure fills nothing."
	self should: [ cache at: #failing ifAbsentPut: [ Error signal: 'no' ] ] raise: Error.
	self deny: (cache includesKey: #failing)
]

{ #category : #tests }
SharedCacheTest >> testOwnedKeysAndValuesAreRejectedBeforeAnyCellChanges [
	"The chain is validated for repeated sharing before the bucket is written (F-34.3-017), outside a transaction and inside one (deferred fills are checked in the attempt, so no commit is followed by a failed fill)."
	| cache |
	cache := SharedCache new: 1.
	cache at: #kept put: 1.
	self should: [ cache at: #owned put: OrderedCollection new ] raise: BoundaryViolation.
	self should: [ cache at: OrderedCollection new put: 2 ] raise: BoundaryViolation.
	self should: [ cache at: #owned ifAbsentPut: [ Array with: 1 ] ] raise: BoundaryViolation.
	self should: [ Transaction atomic: [ cache at: #owned ifAbsentPut: [ OrderedCollection new ] ] ] raise: BoundaryViolation.
	self deny: (cache includesKey: #owned).
	self assert: 1 equals: (cache at: #kept ifAbsent: [ nil ]).
	self assert: 1 equals: (cache reference at: 1) size.
	"Values, read-only literals, shared references and classes pass."
	cache at: #reference put: cache reference readOnly.
	cache at: #literal put: #(1 2).
	cache at: #class put: SharedCache.
	self assert: (cache at: #reference ifAbsent: [ nil ]) isReadOnly.
	self assert: #(1 2) equals: (cache at: #literal ifAbsent: [ nil ]).
	self assert: SharedCache == (cache at: #class ifAbsent: [ nil ])
]

{ #category : #tests }
SharedCacheTest >> testReadersUseTheReadOnlyView [
	"A reader builds its facade over the read-only reference: lookups work, a fill fails with OwnershipError before anything changes (§4.14.2)."
	| cache reader |
	cache := SharedCache new: 2.
	cache at: #answer put: 42.
	reader := cache readOnly.
	self assert: reader isReadOnly.
	self assert: 42 equals: (reader at: #answer ifAbsent: [ nil ]).
	self assert: 42 equals: (reader at: #answer ifAbsentPut: [ 0 ]).
	self should: [ reader at: #other ifAbsentPut: [ 1 ] ] raise: OwnershipError.
	self should: [ reader at: #answer put: 1 ] raise: OwnershipError.
	self should: [ reader removeKey: #answer ] raise: OwnershipError.
	self deny: (cache includesKey: #other).
	self assert: 42 equals: ([ :reference | [ (SharedCache on: reference) at: #answer ifAbsent: [ nil ] ] future ] value: reader reference) value
]

{ #category : #tests }
SharedCacheTest >> testALostFillLeavesTheBucketConsistentAndIsRecomputed [
	"ADR-021 F.2: one linearizable write per bucket, no transaction. The first filler is held between its read of the empty bucket and its write (#sharedCacheFilling, bound to its role); the second fills another key of the same bucket meanwhile; released, the first writes the chain it built over the empty bucket, so the second's fill is lost — the bucket holds a complete chain of one entry, never a half-updated one — and the lost entry is recomputed at its next lookup."
	| cache script var first var second |
	cache := SharedCache new: 1.
	script := ScheduleScript named: #lostFill.
	script checkpoint: #sharedCacheFilling for: 'first'.
	script checkpoint: #secondFilled.
	script order: #secondFilled before: #sharedCacheFilling.
	self runSchedule: script during: [
		first := [ :reference | [ Processor activeProcess name: 'first'. (SharedCache on: reference) at: #a ifAbsentPut: [ 1 ]. #done ] future ] value: cache reference.
		Checkpoint await: #sharedCacheFilling.
		second := [ :reference | [ Processor activeProcess name: 'second'. (SharedCache on: reference) at: #b ifAbsentPut: [ 2 ]. #done ] future ] value: cache reference.
		self assert: #done equals: second value.
		self assert: 2 equals: (cache at: #b ifAbsent: [ nil ]).
		self assert: 1 equals: (cache reference at: 1) size.
		Checkpoint reach: #secondFilled.
		self assert: #done equals: first value ].
	self assert: 1 equals: (cache at: #a ifAbsent: [ nil ]).
	self assert: #none equals: (cache at: #b ifAbsent: [ #none ]).
	self deny: (cache includesKey: #b).
	self assert: 1 equals: (cache reference at: 1) size.
	self assert: 2 equals: (cache at: #b ifAbsentPut: [ 2 ]).
	self assert: 2 equals: (cache reference at: 1) size.
	self assert: 1 equals: (cache at: #a ifAbsent: [ nil ])
]

{ #category : #tests }
SharedCacheTest >> testWritersNeverLeaveAnInconsistentBucket [
	"Four writers fill and remove keys of a two-bucket cache through facades of their own while two readers look every key up: a reader finds a key absent or bound to the value that was put under it — the value i * 10 for the key i — and never anything else; at the end every present entry is right. The sizes keep the test inside the parallel GC-stress run's time limit: every fill rebuilds a chain of up to sixty entries."
	| cache start writers readers |
	cache := SharedCache new: 2.
	start := SharedStorage size: 1 initial: false.
	writers := (1 to: 4) collect: [ :w |
		[ :reference :go |
			[ | mine |
			  mine := SharedCache on: reference.
			  [ go at: 1 ] whileFalse: [ Processor yield ].
			  1 to: 12 do: [ :k |
				mine at: w * 100 + k put: (w * 100 + k) * 10.
				k even ifTrue: [ mine removeKey: w * 100 + k - 1 ].
				mine at: k ifAbsentPut: [ k * 10 ].
				Processor yield ].
			  #done ] future ] value: cache reference value: start ].
	readers := (1 to: 2) collect: [ :r |
		[ :reference :go |
			[ | mine var wrong |
			  mine := SharedCache on: reference.
			  wrong := 0.
			  [ go at: 1 ] whileFalse: [ Processor yield ].
			  1 to: 8 do: [ :round |
				1 to: 4 do: [ :w | 1 to: 12 do: [ :k |
					| found |
					found := mine at: w * 100 + k ifAbsent: [ nil ].
					(found isNil or: [ found = ((w * 100 + k) * 10) ]) ifFalse: [ wrong := wrong + 1 ] ] ].
				1 to: 12 do: [ :k |
					| found |
					found := mine at: k ifAbsent: [ nil ].
					(found isNil or: [ found = (k * 10) ]) ifFalse: [ wrong := wrong + 1 ] ].
				Processor yield ].
			  wrong ] future ] value: cache readOnly reference value: start ].
	start at: 1 put: true.
	writers do: [ :each | self assert: #done equals: each value ].
	readers do: [ :each | self assert: 0 equals: each value ].
	1 to: 4 do: [ :w | 1 to: 12 do: [ :k |
		| found |
		found := cache at: w * 100 + k ifAbsent: [ nil ].
		self assert: (found isNil or: [ found = ((w * 100 + k) * 10) ]) ] ].
	1 to: 12 do: [ :k |
		| found |
		found := cache at: k ifAbsent: [ nil ].
		self assert: (found isNil or: [ found = (k * 10) ]) ].
	"Every bucket is a chain whose entries are all right."
	1 to: 2 do: [ :index |
		(cache reference at: index) ifNotNil: [ :chain |
			chain keysAndValuesDo: [ :key :value | self assert: key * 10 equals: value ] ] ]
]

{ #category : #tests }
SharedCacheTest >> testADeferredFillPublishesWithTheCommitAndAnAbortDropsIt [
	"ADR-019 K.2: a fill inside a transaction is recorded for the attempt — its later lookups answer it, another process sees the key absent — and published after the outer commit as an ordinary fill; an abort drops it."
	| cache script var inside var seenOutside |
	cache := SharedCache new: 2.
	[ Transaction atomic: [ cache at: #aborted ifAbsentPut: [ 8 ]. Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self deny: (cache includesKey: #aborted).
	script := ScheduleScript named: #deferredFill.
	script checkpoint: #deferred.
	script checkpoint: #observed.
	script checkpoint: #atomicBeforeCommit for: 'filler' occurrence: 1.
	script order: #deferred before: #observed.
	script order: #observed before: #atomicBeforeCommit.
	self runSchedule: script during: [ | filler observer |
		filler := [ :reference | [ | mine |
			Processor activeProcess name: 'filler'.
			mine := SharedCache on: reference.
			Transaction atomic: [
				| filled |
				filled := mine at: #k ifAbsentPut: [ 7 ].
				Checkpoint reach: #deferred.
				{ filled. mine at: #k ifAbsent: [ #none ]. mine includesKey: #k. mine at: #k ifAbsentPut: [ 9 ] } asReadOnlyCopy ] ] future ] value: cache reference.
		observer := [ :reference | [ | seen |
			Checkpoint await: #deferred.
			seen := (SharedCache on: reference) at: #k ifAbsent: [ #absent ].
			Checkpoint reach: #observed.
			seen ] future ] value: cache readOnly reference.
		seenOutside := observer value.
		inside := filler value ].
	self assert: #(7 7 true 7) asArray equals: inside.
	self assert: #absent equals: seenOutside.
	self assert: 7 equals: (cache at: #k ifAbsent: [ #none ]).
	self assert: 7 equals: ([ :reference | [ (SharedCache on: reference) at: #k ifAbsent: [ #none ] ] future ] value: cache readOnly reference) value.
	"Inside the caller's transaction a removal drops the attempt's own deferred fill too."
	Transaction atomic: [
		cache at: #dropped ifAbsentPut: [ 1 ].
		cache removeKey: #dropped.
		self deny: (cache includesKey: #dropped) ].
	self deny: (cache includesKey: #dropped)
]

{ #category : #tests }
SharedCacheTest >> testARetriedAttemptPublishesItsFillOnce [
	"ADR-019 K.2: the deferred fill of a discarded attempt is dropped with it — the pending entry rolled back, the afterCommit: registration gone — and the retried attempt records its own, so the cache ends with the value the committed attempt computed and exactly one fill was published (#sharedCacheFilling once in the trace). The attempt writes a cell too: a read-only attempt commits at its read version without validating (ADR-019 D.5), so only a writing one is retried by the conflicting write."
	| cache cell script var answer var fills |
	cache := SharedCache new: 2.
	cell := SharedStorage size: 2 initial: 1.
	script := ScheduleScript named: #retriedFill.
	script checkpoint: #recorded.
	script checkpoint: #changed.
	script checkpoint: #atomicBeforeCommit for: 'filler' occurrence: 1.
	script order: #recorded before: #changed.
	script order: #changed before: #atomicBeforeCommit.
	self runSchedule: script during: [ | filler changer |
		filler := [ :reference | [ | mine |
			Processor activeProcess name: 'filler'.
			mine := SharedCache on: reference.
			Transaction atomic: [
				| read |
				read := cell at: 1.
				cell at: 2 put: read * 10.
				mine at: #k ifAbsentPut: [ read ].
				Checkpoint reach: #recorded.
				read ] ] future ] value: cache reference.
		changer := [ Checkpoint await: #recorded. cell at: 1 put: 2. Checkpoint reach: #changed. #done ] future.
		self assert: #done equals: changer value.
		answer := filler value.
		fills := (RuntimeDiagnostics checkpointTrace select: [ :each | each == #sharedCacheFilling ]) size ].
	self assert: 2 equals: answer.
	self assert: 20 equals: (cell at: 2).
	self assert: 2 equals: (cache at: #k ifAbsent: [ #none ]).
	self assert: 1 equals: fills
]

{ #category : #tests }
SharedCacheTest >> testALimitDropsTheOldestFill [
	"new:keeping: in one bucket, where the order is plain: a fill beyond the limit drops what was filled first, whether it was looked up since or not. Filling a key again makes it the newest and drops nobody."
	| cache |
	cache := SharedCache new: 1 keeping: 3.
	#(#a #b #c) do: [ :each | cache at: each put: each size ].
	self assert: 1 equals: (cache at: #a ifAbsent: [ nil ]).
	cache at: #d put: 4.
	self assert: #(false true true true) equals: (#(#a #b #c #d) collect: [ :each | cache includesKey: each ]) asLiteralArray.
	cache at: #b put: 2.
	self assert: #(true true true) equals: (#(#b #c #d) collect: [ :each | cache includesKey: each ]) asLiteralArray.
	self assert: 5 equals: (cache at: #e ifAbsentPut: [ 5 ]).
	self assert: #(true false true true) equals: (#(#b #c #d #e) collect: [ :each | cache includesKey: each ]) asLiteralArray.
	self assert: 3 equals: (cache reference at: 1) size.
	cache flush.
	self deny: (cache includesKey: #e).
	1 to: 9 do: [ :i | cache at: i put: i ].
	self assert: 3 equals: (cache reference at: 1) size
]

{ #category : #tests }
SharedCacheTest >> testALimitHoldsForAllBucketsTogether [
	"Every facade over the reference knows it, a read-only one and one in another process too. 64 buckets for 1000 entries keep 16 each; a limit below the buckets makes fewer buckets."
	| var cache filled |
	cache := SharedCache new: 64 keeping: 1000.
	self assert: 1000 equals: cache limit.
	self assert: 64 equals: cache bucketCount.
	self assert: 1000 equals: (SharedCache on: cache reference) limit.
	self assert: 1000 equals: cache readOnly limit.
	filled := [ :reference | [ | mine | mine := SharedCache on: reference. 1 to: 3000 do: [ :i | mine at: i put: i * i ]. #done ] future ] value: cache reference.
	self assert: #done equals: filled value.
	self assert: 1024 equals: ((1 to: 3000) count: [ :i | cache includesKey: i ]).
	self assert: (cache includesKey: 3000).
	cache := SharedCache new: 64 keeping: 5.
	1 to: 100 do: [ :i | cache at: i put: i ].
	self assert: 5 equals: ((1 to: 100) count: [ :i | cache includesKey: i ]).
	self assert: 'a SharedCache(5 buckets keeping 5 readWrite)' equals: cache printString
]

{ #category : #tests }
SharedCacheTest >> testWithoutALimitNothingIsDropped [
	| cache |
	cache := SharedCache new: 2.
	1 to: 500 do: [ :i | cache at: i put: i ].
	self assert: 500 equals: ((1 to: 500) count: [ :i | cache includesKey: i ]).
	self assert: cache limit isNil.
	self assert: (SharedCache on: cache reference) limit isNil.
	self should: [ SharedCache new: 0 keeping: 3 ] raise: InvalidArgument.
	self should: [ SharedCache new: 3 keeping: 0 ] raise: InvalidArgument.
	self should: [ SharedCache new: 3 keeping: 2.5 ] raise: InvalidArgument
]

{ #category : #tests }
SharedCacheTest >> testTwoFillersOfAFullBucketKeepTheLimit [
	"One is held between its read of the full bucket and its write; the other fills meanwhile, and that fill is lost, as without a limit. The bucket never holds more than it keeps."
	| cache script var first |
	cache := SharedCache new: 1 keeping: 2.
	cache at: #x put: 1; at: #y put: 2.
	script := ScheduleScript named: #fullBucket.
	script checkpoint: #sharedCacheFilling for: 'first'.
	script checkpoint: #otherFilled.
	script order: #otherFilled before: #sharedCacheFilling.
	self runSchedule: script during: [
		first := [ :reference | [ Processor activeProcess name: 'first'. (SharedCache on: reference) at: #a put: 3 ] future ] value: cache reference.
		Checkpoint await: #sharedCacheFilling.
		cache at: #b put: 4.
		self assert: #(false true true) equals: (#(#x #y #b) collect: [ :each | cache includesKey: each ]) asLiteralArray.
		Checkpoint reach: #otherFilled.
		first value ].
	self assert: #(false true false true) equals: (#(#x #y #b #a) collect: [ :each | cache includesKey: each ]) asLiteralArray
]

{ #category : #tests }
SharedCacheTest >> testFillsOfATransactionKeepTheLimitAtTheCommit [
	"Inside, the transaction sees each of its own fills, more than the cache keeps too. The commit publishes them one after the other, and the limit holds."
	| cache |
	cache := SharedCache new: 1 keeping: 2.
	cache at: #old put: 0.
	Transaction atomic: [
		#(#a #b #c) do: [ :each | cache at: each put: each ].
		#(#a #b #c #old) do: [ :each | self assert: (cache includesKey: each) ] ].
	self assert: 2 equals: (cache reference at: 1) size.
	self deny: (cache includesKey: #old)
]
