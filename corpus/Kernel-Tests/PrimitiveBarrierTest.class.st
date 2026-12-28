"Primitives that receive application storage meet the access barrier as ordinary code does. Spec
§4.1: every protected access, reflection and managed native interfaces included, is justified by
the current execution's authority, and an unauthorized read or write is rejected before it
touches contents. §4.2: an actor's storage belongs to its active turn. §4.11.4: the refusal is
OwnershipError. ADR-002 states the rule in its note on primitives (WS-K1).

Each test makes storage foreign the way an actor transfer does (§34.1: actor-private isolation
must hold through retained aliases, reflection and native interfaces). It builds an object in a
transfer unit (TransferResult build:, §33.5) and sends the envelope to a
PrimitiveBarrierTestKeeper actor, which owns the unit from acceptance on (ADR-017 B.4). It then
passes its retained alias to one primitive. A plain access through the alias signals
OwnershipError, and so does the primitive, before any effect. The keeper then reports, from
inside the actor, that the storage is untouched.

An exception is never a member of a region its maker selected (§4.12.2, §4.14.5), so no envelope
carries one. The two tests of exceptions reach another principal's another way: a structured child
finds its invoker's in the slot of an Array it borrowed.

The primitives: ValueObject >> complete; the StringBuilder appends, whose ByteBuffer is
authorized apart from the builder (§4.4); Exception >> signal; Error >> defaultAction, whose
report hands the messageText to the host; the host operations netWrite and fileRead and the
declaration of ValueClass, whose arguments the host reads without an authority context, so the
primitive authorizes them first; ScheduleScript's install and Checkpoint reach:; the range
specifications of temporary footprints, the Array and each pair in it (§4.23.4); the declaration
of an offerable restart and the Arrays of its kinds (§19.12.2); the arguments of an
answer plan's entry (§19.12.6).
testBuilderCountBeyondTheBufferFails covers a malformed builder that the same reflective stores
can make, which stopped the runtime before. No §34.3 row of stages 1 and 2 asks for this
behaviour (F-34.3-033 is managed discard, its alias leg a Rust row), so the tests carry no
conforms: pragma. They run under both executors and in the parallel soak."
Class {
	#name : #PrimitiveBarrierTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
PrimitiveBarrierTest >> withKeeper: aBlock [
	"Evaluate aBlock with the reference of a fresh keeper actor; close the actor afterwards."
	| control |
	control := Actor spawn: PrimitiveBarrierTestKeeper with: (ActorSpec named: 'primitiveBarrierKeeper').
	^ [ aBlock value: control reference ] ensure: [ control close ]
]

{ #category : #support }
PrimitiveBarrierTest >> foreign: aBlock keptBy: aKeeper [
	"Build aBlock's result in a fresh transfer unit (TransferResult build:, §33.5), send the
	envelope to aKeeper, and answer the retained alias of the root once the keeper's turn has
	taken it. The process may still compare the alias and send messages to it, but the contents
	are the actor's: existing aliases keep no revoked authority (§4.6)."
	| envelope root |
	envelope := TransferResult build: aBlock.
	root := envelope root.
	aKeeper send: #keep: with: envelope.
	(aKeeper request: #yourself) value.
	^ root
]

{ #category : #support }
PrimitiveBarrierTest >> childAnswering: aSelector for: anException [
	"What a structured child answers for this class's method aSelector, sent with anException. The
	exception is the test's own. The child reaches it through the slot of an Array it borrowed,
	and a borrow of the slot is none of what the slot refers to (§4.15.4)."
	| region holder footprint |
	region := OwnedRegion create.
	holder := region allocateDuring: [ Array with: anException ].
	footprint := region control registerRangeOf: holder from: 1 length: 1.
	^ TaskScope run: [ :scope |
		(scope
			fork: [ PrimitiveBarrierTest perform: aSelector with: (holder at: 1) ]
			under: (BorrowRequest exclusive: footprint)) value ]
]

{ #category : #support }
PrimitiveBarrierTest class >> outcomeOf: aBlock [
	"#refused when aBlock signals OwnershipError, its value otherwise."
	^ aBlock on: OwnershipError do: [ :e | e return: #refused ]
]

{ #category : #support }
PrimitiveBarrierTest class >> writeText: anException [
	^ self outcomeOf: [ anException messageText: 'changed'. #written ]
]

{ #category : #support }
PrimitiveBarrierTest class >> readText: anException [
	^ self outcomeOf: [ anException messageText. #read ]
]

{ #category : #support }
PrimitiveBarrierTest class >> signal: anException [
	^ self outcomeOf: [
		[ anException signal. #resumed ]
			on: ZeroDivide
			do: [ :e | e return: #handledTheForeignException ] ]
]

{ #category : #support }
PrimitiveBarrierTest class >> defaultActionOf: anException [
	^ self outcomeOf: [ anException defaultAction. #reported ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testCompleteRefusesForeignConstructionStorage [
	"ValueObject >> complete reads the fields of its receiver and rewrites its header into a value
	that every execution may read: a write. Another principal's construction storage is refused
	and stays construction storage."
	self withKeeper: [ :keeper | | storage |
		storage := self foreign: [ ReferenceFreeLinkFixture basicNew setPayload: #foreign next: nil ] keptBy: keeper.
		self should: [ storage payload ] raise: OwnershipError.
		self should: [ storage complete ] raise: OwnershipError.
		self deny: (keeper request: #keptIsCompleted) value.
		self should: [ storage payload ] raise: OwnershipError ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testBuilderAppendRefusesAForeignBuffer [
	"The ByteBuffer behind a StringBuilder is storage of its own (§4.4). A reflective store
	plants another principal's buffer in the process's own builder; appending in place would
	write the buffer, so both appends are refused and both objects keep their contents."
	self withKeeper: [ :keeper | | buffer builder |
		buffer := self foreign: [ ByteBuffer new: 8 ] keptBy: keeper.
		self should: [ buffer at: 1 ] raise: OwnershipError.
		builder := StringBuilder new.
		builder instVarAt: 1 put: buffer.
		self should: [ builder nextPut: $a ] raise: OwnershipError.
		self should: [ builder nextPutAll: 'abc' ] raise: OwnershipError.
		self assert: 0 equals: builder size.
		self assert: #[0 0 0 0 0 0 0 0] equals: (keeper request: #keptBytes) value ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testBuilderGrowthRefusesToCopyAForeignBuffer [
	"A full buffer is copied into a larger one in the process's own region: the copy would read
	another principal's bytes. It is refused, and the builder keeps its buffer and its count."
	self withKeeper: [ :keeper | | buffer builder |
		buffer := self foreign: [ (ByteBuffer new: 3) at: 1 put: 115; at: 2 put: 101; at: 3 put: 99; yourself ] keptBy: keeper.
		builder := StringBuilder new.
		builder instVarAt: 1 put: buffer; instVarAt: 2 put: 3; instVarAt: 3 put: 3.
		self should: [ builder nextPut: $! ] raise: OwnershipError.
		self should: [ builder nextPutAll: '!' ] raise: OwnershipError.
		self assert: 3 equals: builder size.
		self assert: (builder instVarAt: 1) == buffer.
		self assert: #[115 101 99] equals: (keeper request: #keptBytes) value ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testBuilderCountBeyondTheBufferFails [
	"The same reflective stores can plant a byte count beyond the builder's own buffer. The
	builder is then malformed: the append fails into its body instead of reading past the end
	of the buffer (which stopped the whole runtime before)."
	| builder |
	builder := StringBuilder new.
	builder instVarAt: 2 put: 100.
	self should: [ builder nextPut: $a ] raise: Error.
	self assert: 100 equals: (builder instVarAt: 2)
]

{ #category : #fixture }
PrimitiveBarrierTest >> spoilSlot: slot [
	"§4.4: a program can put anything into the slots of a builder. Every message of the class then answers,
	or signals an Error (a count of characters that one more did not fit into stopped the whole runtime
	before), and an append that is refused writes nothing."
	| kinds shared |
	shared := SharedRegion create.
	kinds := { nil. $a. 'text'. #symbol. 1.5. 1/3. Array new: 4. ByteBuffer new. ByteBuffer new: 5.
		String new: 40 withAll: $x. ByteArray new: 40. StringBuilder new. StringBuilder. -1. 0. 1. 3. 4. 31. 32. 33. 40.
		SmallInteger maxVal. SmallInteger minVal. SmallInteger maxVal + 1 }.
	#(#own #shared) do: [ :where |
		kinds do: [ :kind |
			self spoiledMessages do: [ :message | | builder before |
				builder := where == #own
					ifTrue: [ StringBuilder new ]
					ifFalse: [ shared allocateDuring: [ StringBuilder new ] ].
				builder nextPutAll: 'abcd'.
				"Another domain's object is refused where it is stored."
				[ builder instVarAt: slot put: kind ] on: BoundaryViolation do: [ :e | e return: nil ].
				before := (1 to: 3) collect: [ :i | builder instVarAt: i ].
				[ shared allocateDuring: [ message value: builder ] ] on: Error do: [ :e |
					1 to: 3 do: [ :i | self assert: (before at: i) == (builder instVarAt: i) ].
					e return: nil ] ] ] ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testAStringBuilderWithASpoiledBufferAnswersOrSignals [
	self spoilSlot: 1
]

{ #category : #tests }
PrimitiveBarrierTest >> testAStringBuilderWithASpoiledByteCountAnswersOrSignals [
	self spoilSlot: 2
]

{ #category : #tests }
PrimitiveBarrierTest >> testAStringBuilderWithASpoiledCharacterCountAnswersOrSignals [
	self spoilSlot: 3
]

{ #category : #tests }
PrimitiveBarrierTest >> testStringBuilderCountSetForwardShowsZerosOnly [
	"A count of bytes that is set forward within the buffer, by another process that appends without
	coordination or by reflection, shows what the allocation of the buffer has written there, which is
	zeros: never what the memory held before."
	| shared |
	shared := SharedRegion create.
	1 to: 20 do: [ :round | | filler var builder |
		filler := (1 to: 50) collect: [ :i | String new: 400 withAll: $x ].
		self assert: 50 equals: filler size.
		round \\ 5 = 0 ifTrue: [ RuntimeDiagnostics collectGarbage ].
		builder := round odd
			ifTrue: [ StringBuilder new ]
			ifFalse: [ shared allocateDuring: [ StringBuilder new ] ].
		shared allocateDuring: [ builder nextPutAll: (String new: 150 withAll: $a); nextPut: $b ].
		builder instVarAt: 2 put: 300.
		self assert: (String new: 150 withAll: $a) , 'b' , (String new: 149 withAll: (Character value: 0))
			equals: builder contents ]
]

{ #category : #fixture }
PrimitiveBarrierTest >> spoiledMessages [
	"Every message that StringBuilder implements, and how it is sent to a builder: none of them writes
	before it reads the slots."
	^ { [ :b | b size ]. [ :b | b contents ]. [ :b | b reset ]. [ :b | b nextPut: $z ].
		[ :b | b nextPut: (Character value: 8364) ]. [ :b | b nextPutAll: 'z' ]. [ :b | b nextPutAll: '' ].
		[ :b | b nextPutAll: (String new: 50 withAll: $z) ]. [ :b | b nextPutAll: #($z) ]. [ :b | b print: 7 ].
		[ :b | b display: 7 ]. [ :b | b << 'z' ]. [ :b | b cr ]. [ :b | b lf ]. [ :b | b tab ]. [ :b | b space ].
		[ :b | b space: 2 ]. [ :b | b tab: 2 ]. [ :b | b flush ]. [ :b | b close ].
		[ :b | b nextPutAll: 'z' times: 2 ]. [ :b | b printString ]. [ :b | b initialize ]. [ :b | b copy ] }
]

{ #category : #tests }
PrimitiveBarrierTest >> testSignalRefusesAForeignException [
	"Signalling records the signal context in the exception: a write, as the store of
	messageText: is. Another principal's exception is refused at the signal send (§5.1): no
	handler is searched for it, and no context is recorded in it."
	| exception |
	exception := ZeroDivide new.
	self assert: #refused equals: (self childAnswering: #writeText: for: exception).
	self assert: #refused equals: (self childAnswering: #signal: for: exception).
	self assert: exception signalContext isNil
]

{ #category : #tests }
PrimitiveBarrierTest >> testDefaultActionRefusesAForeignError [
	"Error >> defaultAction reports the exception through the host, its messageText included,
	and then terminates the process. Another principal's error is refused at the send: nothing
	is reported, and the process goes on."
	| error |
	error := Error new messageText: 'the invoker''s text'; yourself.
	self assert: #refused equals: (self childAnswering: #readText: for: error).
	self assert: #refused equals: (self childAnswering: #defaultActionOf: for: error).
	self assert: 'the invoker''s text' equals: error messageText
]

{ #category : #tests }
PrimitiveBarrierTest >> testHostOperationsRefuseForeignBytes [
	"netWrite and fileRead hand a byte object to the host, which reads it without an authority
	context. The primitive authorizes the object first, before anything is read or submitted."
	self withKeeper: [ :keeper | | bytes refusal |
		bytes := self foreign: [ ByteBuffer new: 4 ] keptBy: keeper.
		"No listener ever answered this handle: a write that reached the host would fail with
		NetError."
		self should: [ NetSocket primWrite: 999999 bytes: bytes timeout: 10 ] raise: OwnershipError.
		"The read is refused at its own send, in this method's activation. Its fallback body,
		which names the path, never runs: an OwnershipError from there would be signalled in an
		activation whose receiver is the path."
		refusal := [ SystemFile read: bytes. nil ] on: OwnershipError do: [ :e | e return: e ].
		self assert: (refusal isKindOf: OwnershipError).
		self assert: refusal signalerContext home receiver == self ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testHostOperationsRefuseForeignLists [
	"sourcesDiverged hands the host an Array of paths, and netReady one of handles. The host reads both
	without an authority context, so the primitive asks for the Array, empty or not, and for each text in
	it. This host has no sources root: a poll that reached it fails with another Error."
	self withKeeper: [ :keeper | | paths path none handles |
		paths := self foreign: [ Array with: 'Package/A.class.st' ] keptBy: keeper.
		path := self foreign: [ ByteBuffer new: 4 ] keptBy: keeper.
		none := self foreign: [ Array new: 0 ] keptBy: keeper.
		handles := self foreign: [ Array with: 999999 ] keptBy: keeper.
		self should: [ SystemSources primDiverged: paths texts: 0 ] raise: OwnershipError.
		self should: [ SystemSources primDiverged: { 'Package/A.class.st'. path } texts: 0 ] raise: OwnershipError.
		self should: [ SystemSources primDiverged: none texts: 0 ] raise: OwnershipError.
		self should: [ NetSocket primReady: handles timeout: 0 ] raise: OwnershipError ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testAListThatIsTooLongIsRefusedUnread [
	"A list for the host, and the graph of a declaration, are read without a point at which the worker
	stops (§27.2): with more than 65536 slots each is refused before the first is read. The last element is
	another principal's, so whoever has read as far as that signals OwnershipError."
	self withKeeper: [ :keeper | | foreign outcomes |
		"An object that can be printed without a look at its slots, as the text of a refusal does."
		foreign := self foreign: [ IdentityObject new ] keptBy: keeper.
		outcomes := #(65536 65537) collect: [ :size | | list |
			list := (Array new: size withAll: 7) at: size put: foreign; yourself.
			{ [ SystemSources primDiverged: list texts: 0 ].
				[ NetSocket primReady: list timeout: 0 ].
				[ ValueClass named: #PrimitiveBarrierLongFields fields: list ].
				[ Behavior privateDefine: (list copy at: 1 put: nil; yourself) ] } collect: [ :each |
					each on: Error do: [ :e | e return: e class name ] ] ].
		self assert: #(#OwnershipError #OwnershipError #OwnershipError #OwnershipError) asArray equals: (outcomes at: 1).
		self assert: #(#Error #NetError #InvalidDeclaration #InvalidDeclaration) asArray equals: (outcomes at: 2) ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testAListInASharedRegionReachesTheHostUnlessItIsLent [
	"The host is given a copy of an Array in a shared region, and refuses it itself: it has no sources
	root. While the region is lent, the process may not read the Array (§4.15.4)."
	| region paths handles asked poll |
	region := SharedRegion create.
	paths := region allocateDuring: [ Array with: (ByteBuffer new: 4) ].
	handles := region allocateDuring: [ Array with: 999999 ].
	asked := SharedStorage size: 1 initial: false.
	poll := [ [ SystemSources primDiverged: paths texts: 0 ] on: Error do: [ :e | e return: e class name ] ].
	self assert: #Error equals: poll value.
	TaskScope run: [ :scope |
		scope
			fork: [ [ asked at: 1 ] whileFalse: [ Processor yield ] ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint).
		[ self assert: #AccessSuspended equals: poll value.
		self should: [ NetSocket primReady: handles timeout: 0 ] raise: AccessSuspended ]
			ensure: [ asked at: 1 put: true ].
		scope join ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testASymbolUnderConstructionIsReadWithAuthority [
	"§1.3: a Symbol before complete is storage like any other. Each of these primitives takes one as a
	name and reads its bytes."
	self withKeeper: [ :keeper | | name scope model |
		name := self foreign: [ (Symbol basicNew: 3) basicAt: 1 put: 97; yourself ] keptBy: keeper.
		scope := ReferenceFreeLinkFixture.
		model := MethodCompiler modelFor: 'alpha ^ 1' in: scope.
		self should: [ name basicAt: 1 ] raise: OwnershipError.
		self should: [ Compiler primCompile: 'alpha ^ 1' in: scope classified: name ] raise: OwnershipError.
		self should: [ model privateAssembleIn: scope source: nil category: name ] raise: OwnershipError.
		self
			should: [ ValueClass privateNamed: name fields: #(alpha) equalityKey: #(alpha) constraints: nil ]
			raise: OwnershipError ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testValueClassDeclarationRefusesForeignArguments [
	"The host reads a declaration's Arrays, Dictionaries, Associations and Symbols, down to the
	pairs of an export projection. Each is authorized first, so a foreign one fails before any
	class exists, whether it is an argument or nested in a value."
	self withKeeper: [ :keeper | | fields pairs |
		fields := self foreign: [ Array with: #alpha with: #beta ] keptBy: keeper.
		pairs := self foreign: [ Array with: #alpha -> #immutableText with: #beta -> #immutableText ] keptBy: keeper.
		self should: [ fields at: 1 ] raise: OwnershipError.
		self should: [ ValueClass named: #PrimitiveBarrierForeignFields fields: fields ] raise: OwnershipError.
		self
			should: [ ValueClass named: #PrimitiveBarrierForeignProjection fields: #(alpha beta) equalityKey: #(alpha) constraints: nil
				exportProjection: { #fields -> pairs } ]
			raise: OwnershipError ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testARestartsDeclarationRefusesForeignArrays [
	"BlockClosure >> checkedDeclaration: reads the Array of a declaration and those of its kinds
	(§19.12.2) with the process's authority. A foreign one is refused before the protected block runs."
	self withKeeper: [ :keeper | | declaration kind ran |
		ran := OrderedCollection new.
		declaration := self foreign: [ Array with: #given -> #scalar ] keptBy: keeper.
		kind := self foreign: [ Array with: #optional with: #scalar ] keptBy: keeper.
		{ declaration. { #given -> kind } } do: [ :each |
			self
				should: [ [ ran add: each ] withRestart: #use offering: each do: [ :given | given ] ]
				raise: OwnershipError ].
		self assert: ran isEmpty ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testAnAnswerPlanRefusesForeignArrays [
	"The construction of an AnswerPlan reads the Array of an entry's arguments (§19.12.6) with the
	process's authority. An argument itself is only held: a foreign one makes a plan that goes nowhere."
	self withKeeper: [ :keeper | | arguments plan |
		arguments := self foreign: [ Array with: 1 ] keptBy: keeper.
		self should: [ AnswerPlan on: ZeroDivide choose: #use with: arguments ] raise: OwnershipError.
		plan := AnswerPlan on: ZeroDivide choose: #use with: { arguments }.
		self assert: (plan entries first arguments at: 1) == arguments ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testScheduleInstallRefusesForeignNames [
	"The test infrastructure reads names too: ScheduleScript's install reads its Arrays and the
	names in them, and Checkpoint reach: reads its name. Foreign ones are refused, and no
	script is installed: the one installed before, if any, is still the installed one, untouched
	(ADR-035 E.3: a test run in a live image never removes a script it did not install)."
	self withKeeper: [ :keeper | | checkpoints name found |
		checkpoints := self foreign: [ Array with: (Array with: #primitiveBarrierProbe with: nil with: nil) ] keptBy: keeper.
		name := self foreign: [ (ByteBuffer new: 1) at: 1 put: 120; yourself ] keptBy: keeper.
		found := ScheduleScript installedSerial.
		self
			should: [ (ScheduleScript named: #primitiveBarrier) primInstall: #primitiveBarrier checkpoints: checkpoints orders: #() ]
			raise: OwnershipError.
		self assert: found equals: ScheduleScript installedSerial.
		self should: [ Checkpoint reach: name ] raise: OwnershipError ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testRangeSpecificationsRefuseForeignArrays [
	"AllocationLease >> temporaryDisjointRangesOf:specifications: reads the Array of specifications
	and each { first. count } in it. One that belongs to an actor by now is refused for want of
	authority, the inner pair like the outer Array: OwnershipError. Only a specification that can be
	read and is no pair is malformed: InvalidFootprint (§4.11.4)."
	self withKeeper: [ :keeper | | region seen |
		region := OwnedRegion create.
		seen := TaskScope run: [ :scope |
			(scope
				fork: [ :authority | | lease array pair all |
					lease := authority allocationNamed: #growth.
					array := lease allocateDuring: [ Array new: 4 ].
					pair := PrimitiveBarrierTest new foreign: [ Array with: 1 with: 2 ] keptBy: keeper.
					all := PrimitiveBarrierTest new foreign: [ Array with: #(1 2) ] keptBy: keeper.
					{ all. Array with: pair. #(#(1)). #(#(1 #two)) } collect: [ :specifications |
						[ lease temporaryDisjointRangesOf: array specifications: specifications. #ok ]
							on: OwnershipError, InvalidFootprint
							do: [ :e | e return: e class name asSymbol ] ] ]
				under: (AllocationRequest into: region named: #growth)) value ].
		self assert: #(#OwnershipError #OwnershipError #InvalidFootprint #InvalidFootprint) asArray equals: seen ]
]

{ #category : #tests }
PrimitiveBarrierTest >> testAnAllocationIsFoundByTheCharactersOfItsName [
	"§1.1, §4.21.2: ChildAuthority >> allocationNamed: finds the lease under a completed Symbol that the program has
	built, in the request, in the question, or in both; no literal of this name exists."
	| region found |
	region := OwnedRegion create.
	found := #(#(true true) #(true false) #(false true)) collect: [ :which |
		TaskScope run: [ :scope |
			(scope
				fork: [ :authority | (authority allocationNamed: (PrimitiveBarrierTest nameMade: (which at: 2))) class name ]
				under: (AllocationRequest into: region named: (PrimitiveBarrierTest nameMade: (which at: 1)))) value ] ].
	self assert: { #AllocationLease. #AllocationLease. #AllocationLease } equals: found asArray
]

{ #category : #fixtures }
PrimitiveBarrierTest class >> nameMade: aBoolean [
	"A name of an allocation, built byte by byte, or the image's Symbol."
	| made |
	aBoolean ifFalse: [ ^ ('grow' , 'thOfItsOwn') asSymbol ].
	made := Symbol basicNew: 14.
	'growthOfItsOwn' asByteArray doWithIndex: [ :byte :index | made basicAt: index put: byte ].
	^ made complete
]
