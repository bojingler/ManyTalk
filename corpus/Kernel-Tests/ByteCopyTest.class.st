"The bulk byte copies (ADR-T01 F row H11, slice tessera-hood-bytes):
ByteBuffer >> replaceFrom:to:with:startingAt: and ByteArray >> copyFrom:to: as primitives. Each
result is compared with the inherited loop's, spelled out here with an explicit to:do: over
at:put: (loop:from:to:with:startingAt:, bufferOf:): every range of a 13-byte buffer, which ends
inside its second 64-bit unit, from a ByteArray, another ByteBuffer and the receiver itself,
overlapping both ways; empty ranges; the bounds and kinds the primitive refuses, whose loop
signals as before after the stores it makes; the inherited copies that go through the replace;
a mebibyte copied each way; inside Transaction atomic: a replace kept and replaces rolled back by
an abort; and, with PrimitiveBarrierTest's keeper actor, a buffer another principal owns refused
with OwnershipError before any effect, as a write and as a source. The replace is a managed
write that Level 0's speculative attempts run through the guarded barrier and the copy is pure,
so these tests run under --level0 and --level0=broad as well as under both executors."
Class {
	#name : #ByteCopyTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ByteCopyTest >> counting: aCount [
	"aCount bytes counting up from 1 modulo 256."
	^ ByteArray withAll: ((1 to: aCount) collect: [ :i | i \\ 256 ])
]

{ #category : #fixture }
ByteCopyTest >> above: aCount [
	"aCount bytes counting up from 201: none of them is among counting:'s first 200."
	^ ByteArray withAll: ((1 to: aCount) collect: [ :i | 200 + i \\ 256 ])
]

{ #category : #fixture }
ByteCopyTest >> bufferOf: aByteArray [
	"A fresh ByteBuffer holding aByteArray's bytes, stored one by one with at:put: — never by
	the primitive under test."
	| buffer |
	buffer := ByteBuffer new: aByteArray size.
	1 to: aByteArray size do: [ :i | buffer at: i put: (aByteArray at: i) ].
	^ buffer
]

{ #category : #fixture }
ByteCopyTest >> loop: aBuffer from: start to: stop with: replacement startingAt: repStart [
	"The inherited loop, spelled out (SequenceableCollection >> replaceFrom:to:with:startingAt:):
	forward, index by index, each read seeing the stores before it. Answers aBuffer."
	| offset |
	offset := repStart - start.
	start to: stop do: [ :index | aBuffer at: index put: (replacement at: index + offset) ].
	^ aBuffer
]

{ #category : #support }
ByteCopyTest >> withKeeper: aBlock [
	"Evaluate aBlock with the reference of a fresh keeper actor (PrimitiveBarrierTest's); close
	the actor afterwards."
	| control |
	control := Actor spawn: PrimitiveBarrierTestKeeper with: (ActorSpec named: 'byteCopyKeeper').
	^ [ aBlock value: control reference ] ensure: [ control close ]
]

{ #category : #support }
ByteCopyTest >> foreign: aBlock keptBy: aKeeper [
	"Build aBlock's result in a fresh transfer unit (TransferResult build:, §33.5), send the
	envelope to aKeeper, and answer the retained alias of the root once the keeper's turn has
	taken it: its contents are the actor's (§4.6), as in PrimitiveBarrierTest."
	| envelope root |
	envelope := TransferResult build: aBlock.
	root := envelope root.
	aKeeper send: #keep: with: envelope.
	(aKeeper request: #yourself) value.
	^ root
]

{ #category : #tests }
ByteCopyTest >> testEveryRangeStoresWhatTheLoopStores [
	"Every range of a 13-byte buffer — both ends, every length, the empty range at every
	position — replaced from a ByteArray and from another ByteBuffer at every start the source
	allows: the bytes the loop stores, the receiver answered, the source unchanged."
	| bytes array buffer |
	bytes := self counting: 13.
	array := self above: 13.
	buffer := self bufferOf: array.
	1 to: 14 do: [ :start |
		start - 1 to: 13 do: [ :stop |
			1 to: 14 - (stop - start + 1) do: [ :repStart |
				{ array. buffer } do: [ :source | | expected actual |
					expected := self loop: (self bufferOf: bytes) from: start to: stop with: source startingAt: repStart.
					actual := self bufferOf: bytes.
					self assert: (actual replaceFrom: start to: stop with: source startingAt: repStart) == actual.
					self assert: expected asByteArray equals: actual asByteArray ] ] ] ].
	self assert: array equals: buffer asByteArray
]

{ #category : #tests }
ByteCopyTest >> testTheReceiverAsItsOwnSourceOverlapsAsTheLoopDoes [
	"The receiver as its own source, every range and every start of a 13-byte buffer, against the
	loop: a source after the destination moves the old bytes toward the front; a source before it
	that overlaps repeats the bytes the loop has just stored; a source at the destination changes
	nothing."
	| bytes forward backward |
	bytes := self counting: 13.
	1 to: 14 do: [ :start |
		start - 1 to: 13 do: [ :stop |
			1 to: 14 - (stop - start + 1) do: [ :repStart | | expected actual |
				expected := self bufferOf: bytes.
				self loop: expected from: start to: stop with: expected startingAt: repStart.
				actual := self bufferOf: bytes.
				actual replaceFrom: start to: stop with: actual startingAt: repStart.
				self assert: expected asByteArray equals: actual asByteArray ] ] ].
	forward := self bufferOf: #[1 2 3 4 5 6 7 8 9 10].
	forward replaceFrom: 3 to: 10 with: forward startingAt: 1.
	self assert: #[1 2 1 2 1 2 1 2 1 2] equals: forward asByteArray.
	backward := self bufferOf: #[1 2 3 4 5 6 7 8 9 10].
	backward replaceFrom: 1 to: 8 with: backward startingAt: 3.
	self assert: #[3 4 5 6 7 8 9 10 9 10] equals: backward asByteArray
]

{ #category : #tests }
ByteCopyTest >> testAnEmptyRangeChangesNothing [
	"stop = start - 1, or any stop below start: the loop runs no iteration, so nothing is read,
	checked or written whatever the bounds and the replacement are, and the receiver is
	answered."
	| buffer |
	buffer := self bufferOf: #[1 2 3].
	self assert: (buffer replaceFrom: 1 to: 0 with: #[] startingAt: 1) == buffer.
	self assert: (buffer replaceFrom: 4 to: 3 with: #[9] startingAt: 1) == buffer.
	self assert: (buffer replaceFrom: 100 to: 99 with: nil startingAt: 1) == buffer.
	self assert: (buffer replaceFrom: 3 to: 1 with: #[9 9 9] startingAt: 5) == buffer.
	self assert: (buffer replaceFrom: 0 to: -1 with: 'abc' startingAt: 0) == buffer.
	self assert: (buffer replaceFrom: 2 to: 1 with: buffer startingAt: 3) == buffer.
	self assert: #[1 2 3] equals: buffer asByteArray
]

{ #category : #tests }
ByteCopyTest >> testARefusedBoundOrKindRunsTheLoop [
	"What the primitive refuses fails into the method's body, which runs the inherited loop: its
	error is the one it signals today — SubscriptOutOfBounds for an index outside the receiver or
	the source, an Error for a store of a non-byte — after the stores it made before it, and a
	source of another kind of bytes is copied by the loop."
	| buffer |
	buffer := self bufferOf: (ByteArray new: 6).
	self should: [ buffer replaceFrom: 0 to: 3 with: #[1 2 3 4] startingAt: 1 ] raise: SubscriptOutOfBounds.
	self assert: #[0 0 0 0 0 0] equals: buffer asByteArray.
	self should: [ buffer replaceFrom: 1 to: 3 with: #[1 2 3 4] startingAt: 0 ] raise: SubscriptOutOfBounds.
	self assert: #[0 0 0 0 0 0] equals: buffer asByteArray.
	self should: [ buffer replaceFrom: 5 to: 7 with: #[1 2 3] startingAt: 1 ] raise: SubscriptOutOfBounds.
	self assert: #[0 0 0 0 1 2] equals: buffer asByteArray.
	self should: [ buffer replaceFrom: 1 to: 4 with: #[7 8] startingAt: 1 ] raise: SubscriptOutOfBounds.
	self assert: #[7 8 0 0 1 2] equals: buffer asByteArray.
	buffer replaceFrom: 1 to: 3 with: #(4 5 6) startingAt: 1.
	self assert: #[4 5 6 0 1 2] equals: buffer asByteArray.
	buffer replaceFrom: 4 to: 6 with: (10 to: 20) startingAt: 2.
	self assert: #[4 5 6 11 12 13] equals: buffer asByteArray.
	self should: [ buffer replaceFrom: 1 to: 2 with: #(1 300) startingAt: 1 ] raise: Error.
	self assert: #[1 5 6 11 12 13] equals: buffer asByteArray.
	self should: [ buffer replaceFrom: 1 to: 1 with: 'a' startingAt: 1 ] raise: Error.
	self should: [ buffer replaceFrom: 1 to: 2 with: nil startingAt: 1 ] raise: MessageNotUnderstood.
	self assert: #[1 5 6 11 12 13] equals: buffer asByteArray
]

{ #category : #tests }
ByteCopyTest >> testCopyFromToAnswersAFreshByteArrayOfEveryRange [
	"ByteArray >> copyFrom:to: answers a read-only ByteArray of the bytes start to stop for every
	range of a 13-byte array, the empty one at each end included, against the loop; anything
	else runs the inherited method, which answers an empty ByteArray for a stop further below
	start and signals SubscriptOutOfBounds for a bound outside."
	| bytes |
	bytes := self counting: 13.
	1 to: 14 do: [ :start |
		start - 1 to: 13 do: [ :stop | | copy |
			copy := bytes copyFrom: start to: stop.
			self assert: (copy isKindOf: ByteArray).
			self assert: copy isReadOnly.
			self assert: stop - start + 1 equals: copy size.
			self assert: (ByteArray withAll: ((start to: stop) collect: [ :i | bytes at: i ])) equals: copy ] ].
	self assert: #[] equals: (bytes copyFrom: 5 to: 2).
	self assert: #[] equals: (bytes copyFrom: 20 to: 19).
	self assert: #[] equals: (#[] copyFrom: 1 to: 0).
	self should: [ bytes copyFrom: 0 to: 2 ] raise: SubscriptOutOfBounds.
	self should: [ bytes copyFrom: 12 to: 14 ] raise: SubscriptOutOfBounds
]

{ #category : #tests }
ByteCopyTest >> testTheInheritedCopiesOfAByteBufferGoThroughTheReplace [
	"SequenceableCollection's copyFrom:to: and , fill a fresh ByteBuffer, the species, with
	replaceFrom:to:with:startingAt:, so both copy in one primitive; so do ByteArray >>
	asByteBuffer and a WriteStream on a ByteBuffer when it grows."
	| buffer copy joined stream |
	buffer := self bufferOf: #[1 2 3 4 5].
	copy := buffer copyFrom: 2 to: 4.
	self assert: ByteBuffer equals: copy class.
	self assert: #[2 3 4] equals: copy asByteArray.
	self assert: #[] equals: (buffer copyFrom: 3 to: 2) asByteArray.
	joined := buffer , #[6 7].
	self assert: ByteBuffer equals: joined class.
	self assert: #[1 2 3 4 5 6 7] equals: joined asByteArray.
	self assert: #[1 2 3] equals: #[1 2 3] asByteBuffer asByteArray.
	stream := WriteStream on: (ByteBuffer new: 1).
	1 to: 100 do: [ :i | stream nextPut: i ].
	self assert: (ByteArray withAll: (1 to: 100)) equals: stream contents asByteArray
]

{ #category : #tests }
ByteCopyTest >> testAMebibyteIsCopiedEachWayInOneCall [
	"The largest entry a turn hands the encoding, 1 MiB, copied each way in one primitive: into a
	ByteBuffer from a ByteArray, from a ByteBuffer and from itself, overlapping both ways, and
	out of a ByteArray by copyFrom:to:. The bytes repeat every 256, which the checks use."
	| pattern big whole tail moved |
	pattern := ByteArray withAll: ((0 to: 255) collect: [ :i | 255 - i ]).
	big := ByteBuffer new: 1048576.
	1 to: 4096 do: [ :k | big replaceFrom: k - 1 * 256 + 1 to: k * 256 with: pattern startingAt: 1 ].
	whole := big asByteArray.
	self assert: 1048576 equals: whole size.
	#(1 256 257 4097 524288 1048576) do: [ :i | self assert: 255 - (i - 1 \\ 256) equals: (whole at: i) ].
	self assert: whole equals: (whole copyFrom: 1 to: 1048576).
	tail := whole copyFrom: 257 to: 1048576.
	self assert: 1048320 equals: tail size.
	self assert: (whole copyFrom: 1 to: 1048320) equals: tail.
	moved := ByteBuffer new: 1048576.
	moved replaceFrom: 1 to: 1048576 with: whole startingAt: 1.
	self assert: whole equals: moved asByteArray.
	moved replaceFrom: 1 to: 1048576 with: big startingAt: 1.
	self assert: whole equals: moved asByteArray.
	moved replaceFrom: 1 to: 1048320 with: moved startingAt: 257.
	self assert: whole equals: moved asByteArray.
	moved replaceFrom: 2 to: 1048576 with: moved startingAt: 1.
	#(1 2 257 524288 1048576) do: [ :i | self assert: 255 equals: (moved at: i) ].
	self assert: whole equals: big asByteArray
]

{ #category : #tests }
ByteCopyTest >> testInsideATransactionAReplaceIsKeptAndAnAbortUndoesIt [
	"Inside Transaction atomic: the replace stores through the attempt's undo log, one entry per
	64-bit unit it touches: a committed replace stays; an aborted one is undone, the edge units'
	other bytes included, from a ByteArray, from the buffer itself and when the loop's own error
	aborts after its stores; a buffer the transaction allocates is written in place."
	| source buffer expected fresh |
	source := self above: 40.
	buffer := self bufferOf: (self counting: 37).
	expected := self loop: (self bufferOf: (self counting: 37)) from: 5 to: 29 with: source startingAt: 11.
	self assert: buffer == (Transaction atomic: [ buffer replaceFrom: 5 to: 29 with: source startingAt: 11 ]).
	self assert: expected asByteArray equals: buffer asByteArray.
	[ Transaction atomic: [
		buffer replaceFrom: 1 to: 37 with: (ByteArray new: 37) startingAt: 1.
		buffer replaceFrom: 3 to: 37 with: buffer startingAt: 2.
		Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self assert: expected asByteArray equals: buffer asByteArray.
	[ Transaction atomic: [
		buffer replaceFrom: 6 to: 13 with: buffer startingAt: 1.
		Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self assert: expected asByteArray equals: buffer asByteArray.
	self
		should: [ Transaction atomic: [ buffer replaceFrom: 30 to: 40 with: source startingAt: 1 ] ]
		raise: SubscriptOutOfBounds.
	self assert: expected asByteArray equals: buffer asByteArray.
	Transaction atomic: [ buffer replaceFrom: 2 to: 9 with: buffer startingAt: 1 ].
	self loop: expected from: 2 to: 9 with: expected startingAt: 1.
	self assert: expected asByteArray equals: buffer asByteArray.
	fresh := Transaction atomic: [ | inside |
		inside := ByteBuffer new: 8.
		inside replaceFrom: 1 to: 8 with: source startingAt: 1.
		inside replaceFrom: 2 to: 8 with: inside startingAt: 1.
		inside asByteArray ].
	self assert: #[201 201 201 201 201 201 201 201] equals: fresh
]

{ #category : #tests }
ByteCopyTest >> testABufferTheProcessMayNotWriteOrReadIsRefused [
	"A ByteBuffer another principal owns — an actor's, reached through a retained alias
	(PrimitiveBarrierTest's way; §4.1, §4.11.4): replacing its bytes, from a ByteArray or from
	itself, and reading it as the source of a replace into the process's own buffer signal
	OwnershipError before any effect, and both buffers keep their bytes. An empty range touches
	nothing, so it is no refusal."
	self withKeeper: [ :keeper | | foreign own |
		foreign := self foreign: [ (ByteBuffer new: 4) at: 1 put: 9; yourself ] keptBy: keeper.
		own := self bufferOf: #[1 2 3 4].
		self should: [ foreign at: 1 ] raise: OwnershipError.
		self should: [ foreign replaceFrom: 1 to: 4 with: #[5 6 7 8] startingAt: 1 ] raise: OwnershipError.
		self should: [ foreign replaceFrom: 2 to: 4 with: foreign startingAt: 1 ] raise: OwnershipError.
		self should: [ own replaceFrom: 1 to: 4 with: foreign startingAt: 1 ] raise: OwnershipError.
		self assert: (foreign replaceFrom: 3 to: 2 with: #[5] startingAt: 1) == foreign.
		self assert: #[1 2 3 4] equals: own asByteArray.
		self assert: #[9 0 0 0] equals: (keeper request: #keptBytes) value ]
]

{ #category : #tests }
ByteCopyTest >> testAByteArrayIsCompleteWhenSomebodyHasIt [
	"new: and withAll: store into the ByteArray itself before it is complete. The collection that is enumerated keeps the block here and evaluates it again later: a store then would change a value, and is refused."
	| var kept source bytes |
	source := ByteArrayFillFixture new.
	bytes := ByteArray withAll: source.
	self assert: #[7 8 0] equals: bytes.
	self should: [ source again: 9 ] raise: ImmutableError.
	self assert: #[7 8 0] equals: bytes.
	self assert: #[7 8 0] hash equals: bytes hash.
	kept := ByteArray new: 3.
	self assert: kept == #[0 0 0].
	self assert: (Set withAll: { kept. #[0 0 0] }) size = 1.
	self should: [ kept basicAt: 1 put: 1 ] raise: ImmutableError.
	self assert: #[] == (ByteArray new: 0).
	self should: [ ByteArray new: -1 ] raise: Error.
	self should: [ ByteArray withAll: #(1 256) ] raise: Error.
	self should: [ ByteArray withAll: #(1 nil) ] raise: Error
]

{ #category : #tests }
ByteCopyTest >> testByteArraysAreMadeWhereverTheProgramAllocates [
	"In a transaction, in a region of its own and in a shared one, and they leave each as values."
	| make region shared |
	make := [ { ByteArray new: 2. ByteArray withAll: #(1 2). #[1] , #[2 3] } ].
	self assert: { #[0 0]. #[1 2]. #[1 2 3] } equals: (Transaction atomic: make).
	region := OwnedRegion create.
	self assert: { #[0 0]. #[1 2]. #[1 2 3] } equals: (region allocateDuring: [ make value ]) asArray.
	shared := SharedRegion create.
	self assert: #[1 2] equals: (shared allocateDuring: [ ByteArray withAll: #(1 2) ]).
	self assert: #[0 0] equals: [ ByteArray new: 2 ] future value
]
