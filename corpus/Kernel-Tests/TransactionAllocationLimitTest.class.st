"Transaction allocationLimit: aByteCount during: aBlock, and the same with a key (ADR-019 B.12, 'a limit on what
a run allocates'): inside a transaction, aBlock's process allocates at most aByteCount bytes. Past them the transaction
ends as at a step limit, whose tests (TransactionStepLimitTest, TransactionStepChargeTest) these follow: no
handler or cleanup inside runs, everything is rolled back, and the handlers outside atomic: receive a
TransactionFailure with the reason #allocationLimit (isAllocationLimit) and the tag #AllocationLimitExceeded.
What one request asks for too much is refused before it is served, whichever message asks. How far a run can be past its
limit when it ends, the count in words and a refusal at each allocation of a run are checked in Rust
(crates/mt-heap/src/run_limit.rs, crates/mt-interp/tests/transactions.rs)."
Class {
	#name : #TransactionAllocationLimitTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TransactionAllocationLimitTest >> markTraceStart [
	"Pass a checkpoint named fresh for this run and answer its name, from which arrivalsAt:since:
	counts (as TransactionTest's)."
	| marker |
	marker := ('traceStart' , (Array new: 1) objectId printString) asSymbol.
	Checkpoint reach: marker.
	^ marker
]

{ #category : #fixture }
TransactionAllocationLimitTest >> arrivalsAt: aSymbol since: aMarker [
	"How many times the checkpoint aSymbol was passed after aMarker, by any process: an arrival
	is never rolled back, so it counts what an aborted transaction did too."
	| trace start |
	trace := RuntimeDiagnostics checkpointTrace.
	start := trace indexOf: aMarker.
	self assert: start > 0 description: 'the trace kept no pass of ' , aMarker printString.
	^ (trace copyFrom: start + 1 to: trace size) count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
TransactionAllocationLimitTest >> freshName: aString [
	"A checkpoint name never used before in this image (an object ID in it, §2.1)."
	^ (aString , (Array new: 1) objectId printString) asSymbol
]

{ #category : #fixture }
TransactionAllocationLimitTest >> failureOf: aBlock [
	"The TransactionFailure that evaluating aBlock delivers, or #none."
	^ [ aBlock value. #none ] on: TransactionFailure do: [ :e | e return: e ]
]

{ #category : #fixture }
TransactionAllocationLimitTest >> reasonOf: aBlock within: aByteCount [
	"The reason for which a transaction ends that evaluates aBlock with this limit, or what aBlock answers."
	^ [ Transaction atomic: [ Transaction allocationLimit: aByteCount during: aBlock ] ]
		on: TransactionFailure do: [ :e | e return: e reason ]
]

{ #category : #fixture }
TransactionAllocationLimitTest >> leaveEarlyWith: aValue [
	"Leave a limited region by a non-local return."
	Transaction allocationLimit: 4000 during: [ ^ aValue ].
	^ #notLeft
]

{ #category : #tests }
TransactionAllocationLimitTest >> testALimitNotReachedAnswersTheBlocksValue [
	"A limit not reached answers the block's value, and the transaction commits."
	| owned answer |
	owned := Array new: 1.
	answer := Transaction atomic: [
		owned at: 1 put: #written.
		Transaction allocationLimit: 100000 during: [ (Array new: 100) size ] ].
	self assert: 100 equals: answer.
	self assert: #written equals: (owned at: 1)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testPastTheLimitTheTransactionEndsWithAFailureOfItsOwn [
	"Many small objects, none of them kept: the transaction ends without a retry, its writes are rolled back, and the
	handlers outside receive the reserved TransactionFailure, which says that it was this limit and not the one on
	steps."
	| owned var n start failure |
	owned := Array with: #entry.
	n := 0.
	start := self markTraceStart.
	failure := self failureOf: [
		Transaction atomic: [
			owned at: 1 put: #tentative.
			Transaction allocationLimit: 3000000 during: [
				[ true ] whileTrue: [ n := n + 1. Array new: 10 ] ] ] ].
	self assert: (failure isKindOf: TransactionFailure).
	self assert: failure isAllocationLimit.
	self deny: failure isStepLimit.
	self deny: failure isExhaustion.
	self assert: #allocationLimit equals: failure reason.
	self assert: #AllocationLimitExceeded equals: failure tag.
	self assert: #AllocationLimitExceeded equals: failure messageText.
	self assert: #error equals: failure origin.
	self assert: failure description isNil.
	self assert: (failure minimal isKindOf: SmallInteger).
	self assert: #entry equals: (owned at: 1).
	self assert: 0 equals: n.
	self assert: 0 equals: (self arrivalsAt: #atomicRetrying since: start)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testOneLargeRequestIsRefusedBeforeItIsServed [
	"Whatever asks for it: a new Array, ByteArray or String longer than the whole heap or than any object may be, a text
	that doubles, a stream's buffer, the product of large Integers, a shift, a power, a copy and a read-only copy. Each is
	longer than a chunk, 65536 words: what fits into the chunk in hand is served, and what is left there depends on what
	ran before."
	| text bytes array large |
	text := String new: 600000 withAll: $a.
	bytes := ByteArray new: 600000.
	array := Array new: 70000.
	large := 1 bitShift: 4800000.
	{ [ Array new: 1000000000 ].
	  [ Array new: (1 bitShift: 50) ].
	  [ ByteArray new: 1000000000000 ].
	  [ String new: 1000000000 withAll: $a ].
	  [ | var doubled | doubled := 'ab'. [ true ] whileTrue: [ doubled := doubled , doubled ] ].
	  [ String streamContents: [ :s | [ true ] whileTrue: [ s nextPutAll: text ] ] ].
	  [ 1 bitShift: (1 bitShift: 40) ].
	  [ large * large ].
	  [ large + 1 ].
	  [ 3 raisedTo: 100000000 ].
	  [ array copy ].
	  [ array , array ].
	  [ array asReadOnlyCopy ].
	  [ bytes copyFrom: 1 to: 590000 ].
	  [ text asSymbol ].
	  [ text , 'b' ].
	  [ text asByteArray ] } doWithIndex: [ :request :index |
		self
			assert: index -> #allocationLimit
			equals: index -> (self reasonOf: request within: 100000) ]
]

{ #category : #tests }
TransactionAllocationLimitTest >> testTheFailureIsSignalledAndNeverAnswered [
	"The transaction's expression answers no exception, whichever limit ends it, in whichever order they nest, and by the
	count, a charge or a large request: the delivery is no part of the run, and its allocations are refused to nobody. Only
	one that finds its chunk full asks for a new one. A collection in the transaction takes the chunk away; without one it
	takes many."
	| key ends |
	key := IdentityObject new.
	ends := {
		[ Transaction allocationLimit: 80000 during: [ 1 to: 2000 do: [ :i | Array new: 3 ] ] ].
		[ Transaction allocationLimit: 2000 during: [ Array new: 300 ] ].
		[ Transaction allocationLimit: 2000 during: [
			Transaction stepLimit: 50000 key: key during: [
				Array new: 300. Transaction chargeSteps: 1000000 key: key ] ] ].
		[ Transaction stepLimit: 50000 key: key during: [
			Transaction allocationLimit: 2000 during: [
				Array new: 300. Transaction chargeSteps: 1000000 key: key ] ] ].
		[ Transaction allocationLimit: 2000 during: [ Array new: 240. Error signal ] ] }.
	self
		assert: #(0 0 0 0 0) asArray
		equals: (ends collect: [ :end |
			(1 to: 1500) count: [ :k |
				[ (Transaction atomic: [
						k <= 5 ifTrue: [ RuntimeDiagnostics collectGarbage ].
						end value ]) isKindOf: Exception ]
					on: Error do: [ :e | e return: false ] ] ])
]

{ #category : #fixture }
TransactionAllocationLimitTest >> recursive: aTest [
	"A block of 250 arguments that calls itself with the same ones until aTest answers true, and answers 0 then."
	| var deep all |
	all := Array new: 250.
	deep := nil.
	deep := [ :a1 :a2 :a3 :a4 :a5 :a6 :a7 :a8 :a9 :a10 :a11 :a12 :a13 :a14 :a15 :a16 :a17 :a18 :a19 :a20 :a21 :a22 :a23 :a24
		:a25 :a26 :a27 :a28 :a29 :a30 :a31 :a32 :a33 :a34 :a35 :a36 :a37 :a38 :a39 :a40 :a41 :a42 :a43 :a44 :a45 :a46
		:a47 :a48 :a49 :a50 :a51 :a52 :a53 :a54 :a55 :a56 :a57 :a58 :a59 :a60 :a61 :a62 :a63 :a64 :a65 :a66 :a67 :a68
		:a69 :a70 :a71 :a72 :a73 :a74 :a75 :a76 :a77 :a78 :a79 :a80 :a81 :a82 :a83 :a84 :a85 :a86 :a87 :a88 :a89 :a90
		:a91 :a92 :a93 :a94 :a95 :a96 :a97 :a98 :a99 :a100 :a101 :a102 :a103 :a104 :a105 :a106 :a107 :a108 :a109 :a110
		:a111 :a112 :a113 :a114 :a115 :a116 :a117 :a118 :a119 :a120 :a121 :a122 :a123 :a124 :a125 :a126 :a127 :a128
		:a129 :a130 :a131 :a132 :a133 :a134 :a135 :a136 :a137 :a138 :a139 :a140 :a141 :a142 :a143 :a144 :a145 :a146
		:a147 :a148 :a149 :a150 :a151 :a152 :a153 :a154 :a155 :a156 :a157 :a158 :a159 :a160 :a161 :a162 :a163 :a164
		:a165 :a166 :a167 :a168 :a169 :a170 :a171 :a172 :a173 :a174 :a175 :a176 :a177 :a178 :a179 :a180 :a181 :a182
		:a183 :a184 :a185 :a186 :a187 :a188 :a189 :a190 :a191 :a192 :a193 :a194 :a195 :a196 :a197 :a198 :a199 :a200
		:a201 :a202 :a203 :a204 :a205 :a206 :a207 :a208 :a209 :a210 :a211 :a212 :a213 :a214 :a215 :a216 :a217 :a218
		:a219 :a220 :a221 :a222 :a223 :a224 :a225 :a226 :a227 :a228 :a229 :a230 :a231 :a232 :a233 :a234 :a235 :a236
		:a237 :a238 :a239 :a240 :a241 :a242 :a243 :a244 :a245 :a246 :a247 :a248 :a249 :a250 |
		aTest value ifTrue: [ 0 ] ifFalse: [ deep valueWithArguments: all ] ].
	^ [ deep valueWithArguments: all ]
]

{ #category : #tests }
TransactionAllocationLimitTest >> testAnEndlessRecursionEndsAtTheLimit [
	"It allocates nothing, but the process's stacks count, so it ends as any run does that takes too much, with few arguments
	or many, and no handler inside has seen it."
	| handler start var bare var three |
	handler := self freshName: 'tmHandler'.
	start := self markTraceStart.
	bare := nil.
	bare := [ bare value ].
	three := nil.
	three := [ :a :b :c | three value: a value: b value: c ].
	{ bare. [ three value: 1 value: 2 value: 3 ]. self recursive: [ false ] } do: [ :endless |
		self
			assert: #allocationLimit
			equals: (self
				reasonOf: [ endless on: Error, ResourceExhausted do: [ :e | Checkpoint reach: handler ] ]
				within: 4000000) ].
	self assert: 0 equals: (self arrivalsAt: handler since: start)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testARecursionThatEndsIsPaidOnce [
	"A deep recursion within the limit answers, however often it is made, since its stack is charged for its height and not for
	each call. The same one is too deep for a limit below that height; an ordinary one costs nothing."
	| var deep |
	deep := nil.
	deep := [ :n | n = 0 ifTrue: [ 0 ] ifFalse: [ 1 + (deep value: n - 1) ] ].
	self
		assert: 400000
		equals: (self reasonOf: [ (1 to: 20) inject: 0 into: [ :sum :each | sum + (deep value: 20000) ] ] within: 5000000).
	self assert: #allocationLimit equals: (self reasonOf: [ deep value: 20000 ] within: 2000000).
	self assert: 1000 equals: (self reasonOf: [ deep value: 1000 ] within: 1000)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testTheLargestTurnOfTesseraFits [
	"TESSERA's homes run a turn within 192 MiB (TESSERA-A1, R5). The most that its bounds allow, a million units of work,
	10,000 objects and 4,096 activations at once, each of 256 slots at most, stays below."
	| all wide var left |
	all := Array new: 250.
	wide := [ :a1 :a2 :a3 :a4 :a5 :a6 :a7 :a8 :a9 :a10 :a11 :a12 :a13 :a14 :a15 :a16 :a17 :a18 :a19 :a20 :a21 :a22 :a23 :a24
		:a25 :a26 :a27 :a28 :a29 :a30 :a31 :a32 :a33 :a34 :a35 :a36 :a37 :a38 :a39 :a40 :a41 :a42 :a43 :a44 :a45 :a46
		:a47 :a48 :a49 :a50 :a51 :a52 :a53 :a54 :a55 :a56 :a57 :a58 :a59 :a60 :a61 :a62 :a63 :a64 :a65 :a66 :a67 :a68
		:a69 :a70 :a71 :a72 :a73 :a74 :a75 :a76 :a77 :a78 :a79 :a80 :a81 :a82 :a83 :a84 :a85 :a86 :a87 :a88 :a89 :a90
		:a91 :a92 :a93 :a94 :a95 :a96 :a97 :a98 :a99 :a100 :a101 :a102 :a103 :a104 :a105 :a106 :a107 :a108 :a109 :a110
		:a111 :a112 :a113 :a114 :a115 :a116 :a117 :a118 :a119 :a120 :a121 :a122 :a123 :a124 :a125 :a126 :a127 :a128
		:a129 :a130 :a131 :a132 :a133 :a134 :a135 :a136 :a137 :a138 :a139 :a140 :a141 :a142 :a143 :a144 :a145 :a146
		:a147 :a148 :a149 :a150 :a151 :a152 :a153 :a154 :a155 :a156 :a157 :a158 :a159 :a160 :a161 :a162 :a163 :a164
		:a165 :a166 :a167 :a168 :a169 :a170 :a171 :a172 :a173 :a174 :a175 :a176 :a177 :a178 :a179 :a180 :a181 :a182
		:a183 :a184 :a185 :a186 :a187 :a188 :a189 :a190 :a191 :a192 :a193 :a194 :a195 :a196 :a197 :a198 :a199 :a200
		:a201 :a202 :a203 :a204 :a205 :a206 :a207 :a208 :a209 :a210 :a211 :a212 :a213 :a214 :a215 :a216 :a217 :a218
		:a219 :a220 :a221 :a222 :a223 :a224 :a225 :a226 :a227 :a228 :a229 :a230 :a231 :a232 :a233 :a234 :a235 :a236
		:a237 :a238 :a239 :a240 :a241 :a242 :a243 :a244 :a245 :a246 :a247 :a248 :a249 :a250 | [ a1 ] ].
	left := 0.
	self
		assert: #answered
		equals: (self
			reasonOf: [
				10000 timesRepeat: [ wide valueWithArguments: all ].
				309000 timesRepeat: [ 1 bitShift: 4095 ].
				left := 4096.
				(self recursive: [ (left := left - 1) <= 0 ]) value.
				#answered ]
			within: 192 * 1024 * 1024)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testHandlersCleanupsAndDeferredBlocksInsideNeverRun [
	"Neither at a large request nor at the end of many small ones does a handler inside see the end, for ResourceExhausted
	either; no ensure: or ifCurtailed: block inside runs, and the afterCommit: registrations are dropped."
	| large |
	large := 1 bitShift: 1600000.
	{ [ Array new: 1000000000 ].
	  [ large * large ].
	  [ 1 bitShift: (1 bitShift: 40) ].
	  [ [ true ] whileTrue: [ Array new: 10 ] ] } do: [ :request | | handler cleanup deferred start failure |
		handler := self freshName: 'tmHandler'.
		cleanup := self freshName: 'tmCleanup'.
		deferred := self freshName: 'tmDeferred'.
		start := self markTraceStart.
		failure := self failureOf: [
			Transaction atomic: [
				Transaction afterCommit: [ Checkpoint reach: deferred ].
				[ [ Transaction allocationLimit: 100000 during: [
						[ [ request on: Error, ResourceExhausted do: [ :e | Checkpoint reach: handler ] ]
							ifCurtailed: [ Checkpoint reach: cleanup ] ]
							ensure: [ Checkpoint reach: cleanup ] ] ]
					on: TransactionFailure do: [ :e | Checkpoint reach: handler ] ]
					on: Error, ResourceExhausted do: [ :e | Checkpoint reach: handler ] ] ].
		self assert: failure isAllocationLimit.
		self assert: 0 equals: (self arrivalsAt: handler since: start).
		self assert: 0 equals: (self arrivalsAt: cleanup since: start).
		self assert: 0 equals: (self arrivalsAt: deferred since: start) ]
]

{ #category : #tests }
TransactionAllocationLimitTest >> testABlockThatHasPassedTheLimitNeverAnswers [
	"A chunk may have room for what the limit no longer allows. Then the block goes on to its end, and the transaction
	ends there; one that stays within its limit by a little answers."
	| used |
	used := 500 * 8.
	self assert: #allocationLimit equals: (self reasonOf: [ Array new: 500. #answered ] within: used - 100).
	self assert: #answered equals: (self reasonOf: [ Array new: 500. #answered ] within: used + 1000).
	self
		assert: #allocationLimit
		equals: ([ Transaction atomic: [
				Transaction allocationLimit: used - 100 during: [ Array new: 500 ].
				#committed ] ]
			on: TransactionFailure do: [ :e | e return: e reason ]).
	"By an exception that a handler outside the limit takes, and by a non-local return, as well."
	self
		assert: #allocationLimit
		equals: ([ Transaction atomic: [
				[ Transaction allocationLimit: used - 100 during: [ Array new: 500. Error signal ] ]
					on: Error do: [ :e | e return: #handled ] ] ]
			on: TransactionFailure do: [ :e | e return: e reason ])
]

{ #category : #tests }
TransactionAllocationLimitTest >> testAFinishedLimitNoLongerApplies [
	"After the block has answered, or has been left by a non-local return or an exception, the transaction
	allocates on far past the limit and commits."
	| answer |
	answer := Transaction atomic: [ | first second third |
		first := Transaction allocationLimit: 4000 during: [ 1 ].
		second := self leaveEarlyWith: 2.
		third := [ Transaction allocationLimit: 4000 during: [ Error signal ] ] on: Error do: [ :e | e return: 3 ].
		{ first. second. third. (Array new: 100000) size } ].
	self assert: #(1 2 3 100000) asArray equals: answer
]

{ #category : #tests }
TransactionAllocationLimitTest >> testAnInnerLimitOnlyLowersAnOuterOne [
	"The outer one holds inside an inner one that allows more, and what the inner block allocates counts for the outer
	one after it."
	self
		assert: #allocationLimit
		equals: (self reasonOf: [
			Transaction allocationLimit: 100000000 during: [ Array new: 1000000. #answered ] ] within: 1000000).
	self
		assert: #allocationLimit
		equals: (self reasonOf: [
			5 timesRepeat: [ Transaction allocationLimit: 300000 during: [ Array new: 30000 ] ].
			#answered ] within: 1000000).
	self
		assert: #answered
		equals: (self reasonOf: [
			4 timesRepeat: [ Transaction allocationLimit: 300000 during: [ Array new: 30000 ] ].
			#answered ] within: 1000000)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testBothLimitsAreInForceAtOnce [
	"Either message inside the other's block: the transaction ends at the limit that it meets, and says which."
	| ends |
	ends := [ :steps :bytes :block |
		{ [ Transaction stepLimit: steps during: [ Transaction allocationLimit: bytes during: block ] ].
		  [ Transaction allocationLimit: bytes during: [ Transaction stepLimit: steps during: block ] ] }
			collect: [ :each | [ Transaction atomic: each ]
				on: TransactionFailure do: [ :e | e return: e reason ] ] ].
	self
		assert: #(#stepLimit #stepLimit) asArray
		equals: (ends value: 2000 value: 10000000 value: [ [ true ] whileTrue: [ Array new: 1 ] ]).
	self
		assert: #(#allocationLimit #allocationLimit) asArray
		equals: (ends value: 10000000 value: 1000000 value: [ [ true ] whileTrue: [ Array new: 100 ] ]).
	self
		assert: #(7 7) asArray
		equals: (ends value: 2000 value: 100000 value: [ 7 ])
]

{ #category : #tests }
TransactionAllocationLimitTest >> testInsideAtomicNestedTheWholeTransactionEnds [
	"Exceeded inside a layer, the limit ends the whole transaction, as the one on steps does; and what a layer allocated
	counts after its end."
	| owned var failure |
	owned := Array with: #entry.
	{ [ Array new: 1000000 ]. [ [ true ] whileTrue: [ Array new: 10 ] ] } do: [ :request |
		failure := self failureOf: [
			Transaction atomic: [
				owned at: 1 put: #tentative.
				[ Transaction allocationLimit: 1000000 during: [ Transaction atomicNested: request ] ]
					on: TransactionFailure do: [ :e | e return: #caughtInside ].
				#committed ] ].
		self assert: failure isAllocationLimit.
		self assert: #entry equals: (owned at: 1) ].
	self
		assert: #allocationLimit
		equals: (self reasonOf: [
			10 timesRepeat: [
				[ Transaction atomicNested: [ Array new: 20000. Error signal ] ] on: Error do: [ :e | e return: nil ] ].
			#answered ] within: 1000000)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testWhatTheHolderOfTheKeyAllocatesInAPauseDoesNotCount [
	"uncounted:key: pauses the limit with its key: a large object inside it is served, and the limit counts on from where
	it stood. Another key's limit counts there, and so does one without a key."
	| key |
	key := IdentityObject new.
	self
		assert: 100000
		equals: (Transaction atomic: [
			Transaction allocationLimit: 100000 key: key during: [
				Array new: 5000.
				(Transaction uncounted: [ Array new: 100000 ] key: key) size ] ]).
	self
		assert: #allocationLimit
		equals: ([ Transaction atomic: [
				Transaction allocationLimit: 100000 key: key during: [
					Array new: 7000.
					Transaction uncounted: [ Array new: 100000 ] key: key.
					Array new: 7000 ] ] ]
			on: TransactionFailure do: [ :e | e return: e reason ]).
	self
		assert: #allocationLimit
		equals: (self reasonOf: [
			Transaction allocationLimit: 100000 key: key during: [
				Transaction uncounted: [ Array new: 100000 ] key: key ] ] within: 200000).
	"Steps charged to the key are no allocation, and those of a limit on steps with the same key count as ever."
	self
		assert: #(5 #stepLimit) asArray
		equals: ({ 10. 100000 } collect: [ :charged |
			[ Transaction atomic: [
				Transaction stepLimit: 50000 key: key during: [
					Transaction allocationLimit: 100000 key: key during: [
						Transaction chargeSteps: charged key: key.
						5 ] ] ] ]
				on: TransactionFailure do: [ :e | e return: e reason ] ])
]

{ #category : #tests }
TransactionAllocationLimitTest >> testWhatWasKeptOutlivesTheEnd [
	"What the key's holder put aside is there after the limit has ended the transaction, once."
	| key other |
	key := IdentityObject new.
	other := IdentityObject new.
	self
		assert: #allocationLimit
		equals: ([ Transaction atomic: [
				Transaction allocationLimit: 1000000 key: key during: [
					Transaction privateKeep: #[1 2 3] key: key.
					Array new: 1000000 ] ] ]
			on: TransactionFailure do: [ :e | e return: e reason ]).
	self assert: (Transaction privateKeptKey: other) isNil.
	self assert: #[1 2 3] equals: (Transaction privateKeptKey: key).
	self assert: (Transaction privateKeptKey: key) isNil
]

{ #category : #tests }
TransactionAllocationLimitTest >> testWhoeverAsksForTheLimitsToBeReadLiftsNone [
	"The message that the end of the block sends is no way out of a limit whose block still runs."
	self
		assert: #allocationLimit
		equals: (self reasonOf: [
			Transaction privateLimitsRead.
			Transaction allocationLimit: 100 during: [ Transaction privateLimitsRead ].
			Array new: 1000000 ] within: 1000000).
	self assert: Transaction privateLimitsRead isNil
]

{ #category : #tests }
TransactionAllocationLimitTest >> testACancellationAlreadyUnwindingWins [
	"A cancelled task's cleanup inside the limit allocates past it. The cancellation wins, as over a limit on steps:
	everything is rolled back, no TransactionFailure is delivered, and the task ends cancelled."
	| parked never report task |
	parked := self freshName: 'tmParked'.
	never := self freshName: 'tmNever'.
	report := SharedStorage size: 1 initial: nil.
	task := Task execute: [ | owned |
		owned := Array with: #entry.
		[ [ Transaction atomic: [
				owned at: 1 put: #tentative.
				Transaction allocationLimit: 1000000 during: [
					[ Checkpoint reach: parked. Checkpoint await: never ]
						ensure: [ owned at: 1 put: #cleaning. Array new: 1000000. owned at: 1 put: #cleaned ] ] ] ]
			on: TransactionFailure do: [ :e | report at: 1 put: e reason ] ]
			ensure: [ (report at: 1) isNil ifTrue: [ report at: 1 put: (owned at: 1) ] ] ].
	Checkpoint await: parked.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #entry equals: (report at: 1)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testUnderAnAllocationLeaseNobodyHandlesTheEnd [
	"An allocation under a lease that the heap refuses is a ResourceExhausted that the process handles. One that the limit
	refuses is not, though its quota would allow it; and the quota has back what the transaction had used."
	| destination log |
	destination := OwnedRegion create.
	log := SharedStorage size: 2 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | | growth |
				growth := authority allocationNamed: #growth.
				log at: 1 put: ([ Transaction atomic: [
						growth allocateDuring: [ Array new: 18 ].
						Transaction allocationLimit: 100000 during: [
							[ growth allocateDuring: [ Array new: 50000 ] ]
								on: ResourceExhausted do: [ :e | e return: nil ] ].
						#committed ] ]
					on: TransactionFailure do: [ :e | e return: e reason ]).
				log at: 2 put: ([ growth allocateDuring: [ Array new: 99998 ]. #withinTheQuota ]
					on: ResourceExhausted do: [ :e | e return: #exhausted ]) ]
			under: ((AllocationRequest into: destination named: #growth) withQuota: 100000).
		scope join ].
	self assert: #allocationLimit equals: (log at: 1).
	self assert: #withinTheQuota equals: (log at: 2)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testTheRuleOfAWriteOnceBindingIsInsideTheLimit [
	"The rule is evaluated in the process that reads the binding first, so what it allocates counts. The transaction
	that ends during it leaves the binding as it was: the next read evaluates the rule."
	| binding |
	binding := WriteOnce rule: [ | var n | n := 0. 1 to: 30000 do: [ :i | n := n + (Array new: 3) size ]. n ].
	self assert: #allocationLimit equals: (self reasonOf: [ binding value ] within: 1000000).
	self deny: binding isBound.
	self assert: 90000 equals: (self reasonOf: [ binding value ] within: 20000000).
	self assert: binding isBound
]

{ #category : #tests }
TransactionAllocationLimitTest >> testWhatOthersAllocateMeanwhileDoesNotCount [
	"The limit is the process's: a transaction that waits inside its limit while another process allocates many times as
	much answers."
	| waiting go task |
	waiting := self freshName: 'tmWaiting'.
	go := self freshName: 'tmGo'.
	task := Task execute: [
		Transaction atomic: [
			Transaction allocationLimit: 1000000 during: [
				Checkpoint reach: waiting.
				Checkpoint await: go.
				(Array new: 50000) size ] ] ].
	Checkpoint await: waiting.
	20 timesRepeat: [ Array new: 100000 ].
	Checkpoint reach: go.
	self assert: 50000 equals: task value
]

{ #category : #tests }
TransactionAllocationLimitTest >> testNoChildOfALimitedRunIsStarted [
	"What a child allocates would not count, so inside the limit none is started: a collection's or reduction's members are
	refused with TransactionEffectError before effect, and a future, a task and a task scope as in every
	transaction. Outside the limit, in the same transaction, the members run; inside one of them the message is refused."
	| cell answer |
	cell := SharedStorage size: 1 initial: 0.
	answer := Transaction atomic: [ | refusals outside |
		refusals := Transaction allocationLimit: 1000000 during: [
			{ [ #(1 2) parallelCollect: [ :x | cell at: 1 put: x. x ] ].
			  [ #(1 2) parallelDo: [ :x | cell at: 1 put: x ] ].
			  [ #(1 2 3) parallelReduce: [ :a :b | cell at: 1 put: a. a + b ] initial: 0 ].
			  [ #(1 2 3) parallelReduceFixed: [ :a :b | cell at: 1 put: a. a + b ] initial: 0 ].
			  [ [ cell at: 1 put: 1 ] future ].
			  [ Task execute: [ cell at: 1 put: 1 ] ].
			  [ TaskScope run: [ :scope | scope fork: [ cell at: 1 put: 1 ] ] ] }
				collect: [ :each | each on: TransactionEffectError do: [ :e | e return: #refused ] ] ].
		outside := #(1 2) parallelCollect: [ :x |
			[ Transaction allocationLimit: 1000000 during: [ x ] ]
				on: TransactionEffectError do: [ :e | e return: #refused ] ].
		{ refusals. outside } ].
	self assert: (Array new: 7 withAll: #refused) equals: (answer at: 1).
	self assert: #(#refused #refused) asArray equals: (answer at: 2).
	self assert: 0 equals: (cell at: 1)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testOutsideATransactionItSignalsTransactionEffectError [
	"Outside a transaction a limit has no attempt to end, and the block never runs; in an afterCommit: block the same."
	| ran later |
	ran := SharedStorage size: 1 initial: 0.
	self
		should: [ Transaction allocationLimit: 1000 during: [ ran at: 1 put: 1 ] ]
		raise: TransactionEffectError.
	self assert: 0 equals: (ran at: 1).
	later := SharedStorage size: 1 initial: nil.
	Transaction atomic: [
		Transaction afterCommit: [
			later at: 1 put: ([ Transaction allocationLimit: 1000 during: [ 1 ] ]
				on: TransactionEffectError do: [ :e | e return: #refused ]) ] ].
	self assert: #refused equals: (later at: 1)
]

{ #category : #tests }
TransactionAllocationLimitTest >> testTheArgumentsAreChecked [
	"A count that is not a positive SmallInteger, a block with arguments, and a key that somebody else can name signal
	InvalidArgument, inside a transaction and outside one."
	#(0 -1 1.5 nil #ten) do: [ :count |
		self should: [ Transaction allocationLimit: count during: [ 1 ] ] raise: InvalidArgument.
		self
			should: [ Transaction atomic: [ Transaction allocationLimit: count during: [ 1 ] ] ]
			raise: InvalidArgument ].
	self should: [ Transaction allocationLimit: 10 during: [ :x | x ] ] raise: InvalidArgument.
	self
		should: [ Transaction atomic: [ Transaction allocationLimit: 10 during: 3 ] ]
		raise: InvalidArgument.
	{ nil. true. 3. 'text'. #symbol. Object } do: [ :key |
		self
			should: [ Transaction atomic: [ Transaction allocationLimit: 1000 key: key during: [ 1 ] ] ]
			raise: InvalidArgument ]
]

{ #category : #tests }
TransactionAllocationLimitTest >> testTheReasonAndTheTagAreNamed [
	"TransactionFailure lists the reason and names the tag, a Symbol that names no class."
	self assert: (TransactionFailure reasons includes: #allocationLimit).
	self assert: #AllocationLimitExceeded equals: TransactionFailure allocationLimitTag.
	self deny: (Smalltalk includesKey: #AllocationLimitExceeded)
]
