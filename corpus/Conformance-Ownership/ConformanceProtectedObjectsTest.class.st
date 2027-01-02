"No reflection copies a protected runtime object, makes one or stores into one (spec §28.2): ProtectedObjectError, before anything is looked at, and the
object is as it was."
Class {
	#name : #ConformanceProtectedObjectsTest,
	#superclass : #TestCase,
	#category : 'Conformance-Ownership'
}

{ #category : #support }
ConformanceProtectedObjectsTest class >> refusalOf: aBlock [
	"The name of the error that aBlock signals, or #none."
	^ [ aBlock value. #none ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #support }
ConformanceProtectedObjectsTest class >> attemptsOn: anObject [
	"Each way to copy anObject or to store into it, by its name."
	^ {
		#shallowCopy -> [ anObject shallowCopy ].
		#copy -> [ anObject copy ].
		#deepCopy -> [ anObject deepCopy ].
		#performed -> [ anObject perform: #shallowCopy ].
		#instVarAtPut -> [ anObject instVarAt: 1 put: nil ].
		#outOfBounds -> [ anObject instVarAt: 99 put: nil ].
		#instVarNamedPut -> [ anObject instVarNamed: 'control' at: 1 put: nil ].
		#basicAtPut -> [ anObject basicAt: 1 put: nil ].
		#namedSlotsReplace -> [ anObject basicReplaceNamedSlots: { nil } by: { 3 } from: 1 to: 1 after: nil ] }
]

{ #category : #support }
ConformanceProtectedObjectsTest class >> notRefusedOf: anObject [
	"The attempts on anObject that aren't refused as §28.2 demands, each with what came instead, in an Array of Symbols."
	| found |
	found := (self attemptsOn: anObject) collect: [ :each | (each key , ': ' , (self refusalOf: each value)) asSymbol ].
	^ found asArray reject: [ :each | each endsWith: ': ProtectedObjectError' ]
]

{ #category : #support }
ConformanceProtectedObjectsTest >> assertProtected: anObject named: aString [
	self assert: #() asArray equals: (self class notRefusedOf: anObject).
	self assert: anObject basicIsProtected description: aString.
	self assert: { anObject } deepCopy first == anObject description: aString , ' is kept in a deep copy'
]

{ #category : #tests }
ConformanceProtectedObjectsTest >> testNoCopyIsMade [
	<conforms: 'F-34.3-618'>
	<conforms: 'F-34.3-621'>
	"Each of the objects, and after every attempt it does what it did before."
	| future task region shared storage receiver argument safe block process cancellation creation |
	future := [ 3 ] future.
	self assertProtected: future named: 'a future'.
	self assert: 3 equals: future value.
	task := Task execute: [ 4 ].
	cancellation := task cancellation.
	{ task. task observation. cancellation } do: [ :each | self assertProtected: each named: each class name ].
	self assert: 4 equals: task value.
	region := OwnedRegion create.
	{ region. region control. region descriptor. region control wholeRegionFootprint } do: [ :each | self assertProtected: each named: each class name ].
	self assert: (region allocateDuring: [ Array new: 1 ]) size equals: 1.
	shared := SharedRegion create.
	self assertProtected: shared named: 'a shared region'.
	self assert: (shared allocateDuring: [ Array new: 1 ]) basicIsShared.
	storage := SharedStorage managedSize: 1 initial: 5.
	{ storage. storage readWrite. storage readOnly } do: [ :each | self assertProtected: each named: each class name ].
	self assert: 5 equals: (storage readWrite at: 1).
	receiver := TransferReceiver new.
	self assertProtected: receiver named: 'a transfer receiver'.
	self assert: receiver isPending.
	argument := TransferArgument root: (region allocateDuring: [ Array new: 1 ]) unit: (TransferUnit define: region).
	{ argument. argument unit. TransferResult build: [ Array new: 1 ] } do: [ :each | self assertProtected: each named: each class name ].
	self deny: argument isAccepted.
	safe := [ :x | x + 1 ] asSafeCallable.
	block := [ :x | x + 2 ].
	self assertProtected: safe named: 'a safe callable'.
	self assertProtected: block named: 'a block'.
	self assertProtected: block compiledBlock named: 'a compiled block'.
	self assertProtected: IdentityObject >> #copy named: 'a method'.
	self assert: #(4 5) asArray equals: { safe value: 3. block value: 3 }.
	process := Processor activeProcess.
	{ process. Processor. Array. Array class. Fraction valueDescriptor } do: [ :each | self assertProtected: each named: each class name ].
	creation := Actor createWith: [ OrderedCollection new ] asSafeCallable arguments: #() asArray.
	{ creation reference. creation control } do: [ :each | self assertProtected: each named: each class name ].
	creation initialization value.
	creation control close.
	self assert: process == Processor activeProcess
]

{ #category : #tests }
ConformanceProtectedObjectsTest >> testAContextIsNotCopiedEither [
	<conforms: 'F-34.3-603'>
	"A copy of a context is a copy of its activation, which §28.1 rejects with the error that it names."
	| context |
	context := thisContext.
	self
		assert: #(#'shallowCopy: InvalidContextOperation' #'copy: InvalidContextOperation' #'deepCopy: InvalidContextOperation'
			#'performed: InvalidContextOperation') asArray
		equals: (self class notRefusedOf: context).
	self assert: { context } deepCopy first == context.
	self assert: context isLive
]

{ #category : #tests }
ConformanceProtectedObjectsTest >> testOneShotObjectsStayOneShot [
	<conforms: 'F-34.3-618'>
	<conforms: 'F-34.3-619'>
	"One claim, one acceptance, one return and one answer, after every attempt to have a second object."
	| endpoint object region argument creation told lender lentOut |
	endpoint := TransferReceiver new.
	(Task execute: [ TransferResult build: [ Array with: 7 ] ] transferTo: endpoint) join.
	self assert: #() asArray equals: (self class notRefusedOf: endpoint).
	self assert: 7 equals: (endpoint claim at: 1).
	self assert: #() asArray equals: (self class notRefusedOf: endpoint).
	self should: [ endpoint claim ] raise: AlreadyClaimed.
	region := OwnedRegion create.
	object := region allocateDuring: [ OrderedCollection new ].
	argument := TransferArgument root: object unit: (TransferUnit define: region).
	self assert: #() asArray equals: (self class notRefusedOf: argument).
	creation := Actor createFrom: argument.
	self assert: argument isAccepted.
	self assert: #() asArray equals: (self class notRefusedOf: argument).
	self should: [ Actor createFrom: argument ] raise: TransferStateError.
	creation control close.
	told := SharedStorage size: 8 initial: nil.
	lender := OwnedRegion create.
	lentOut := lender allocateDuring: [ Array new: 2 ].
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| lent grown |
				lent := authority leases first.
				told at: 1 put: (ConformanceProtectedObjectsTest notRefusedOf: lent) size.
				told at: 2 put: (ConformanceProtectedObjectsTest notRefusedOf: authority) size.
				lent return.
				told at: 3 put: (ConformanceProtectedObjectsTest notRefusedOf: lent) size.
				told at: 4 put: lent isReturned.
				grown := authority allocationNamed: #growth.
				told at: 5 put: (ConformanceProtectedObjectsTest notRefusedOf: grown) size.
				grown return.
				told at: 6 put: (ConformanceProtectedObjectsTest refusalOf: [ grown allocateDuring: [ Array new: 1 ] ]).
				told at: 7 put: (ConformanceProtectedObjectsTest notRefusedOf: grown) size ]
			under: (BorrowRequest exclusive: (lender registerRangeOf: lentOut from: 1 length: 2)) ,
				(AllocationRequest into: OwnedRegion create named: #growth).
		told at: 8 put: (ConformanceProtectedObjectsTest notRefusedOf: scope) size ].
	self assert: #(0 0 0 true 0 #OwnershipError 0 0) asArray equals: ((1 to: 8) collect: [ :i | told at: i ]) asArray
]

{ #category : #tests }
ConformanceProtectedObjectsTest >> testALiveOfferIsAnsweredOnce [
	<conforms: 'F-34.3-618'>
	<conforms: 'F-34.3-619'>
	| task offer |
	task := Task executeSupervised: [ [ Error signal ] withRestart: #skip offering: #() do: [ #skipped ] ].
	offer := task awaitOutcomeOrOffer.
	self assertProtected: offer named: 'a live offer'.
	self assert: (offer includes: #skip).
	offer answer: #skip.
	self assert: #() asArray equals: (self class notRefusedOf: offer).
	self should: [ offer answer: #skip ] raise: OfferStateError.
	self assert: #skipped equals: task value
]

{ #category : #tests }
ConformanceProtectedObjectsTest >> testNoInstanceIsMade [
	<conforms: 'F-34.3-620'>
	"Of the protected classes, of one below, and of the value classes that the runtime alone completes. The other value classes answer construction storage,
	which is no value before its completion and goes nowhere (§1.3)."
	| cell |
	{ Future. Task. CancellationCapability. Process. TaskScope. ScopedResult. ChildAuthority. OwnedRegion. RegionControl. RegionDescriptor.
	FootprintDescriptor. SharedRegion. SharedStorage. SharedStorageControl. SharedReference. BorrowLease. AllocationLease. TransferUnit. TransferResult.
	TransferReceiver. TransferArgument. ActorReference. ActorControl. ActorMessage. LiveOffer. SafeCallable. BlockClosure. Context. CompiledMethod.
	CompiledBlock. CaptureManifest. ValueDescriptor. Behavior. Class. Metaclass. Array class. ProcessorScheduler. AllocationDomain. ConformanceKindOfFuture.
	SmallInteger. Float. Character. UndefinedObject. True. False } do: [ :class |
		self
			assert: #(#ProtectedObjectError #ProtectedObjectError #ProtectedObjectError) asArray
			equals: {
				self class refusalOf: [ class basicNew ].
				self class refusalOf: [ class basicNew: 2 ].
				self class refusalOf: [ class perform: #basicNew ] } ].
	cell := SharedStorage size: 1 initial: nil.
	{ Point basicNew. String basicNew: 2. Symbol basicNew: 2. LargeInteger basicNew: 2. Fraction basicNew } do: [ :storage |
		self deny: storage isCompleted.
		self should: [ cell at: 1 put: storage ] raise: Error.
		self assert: (cell at: 1) isNil ]
]

{ #category : #tests }
ConformanceProtectedObjectsTest >> testFieldsMakeNoHandle [
	<conforms: 'F-34.3-620'>
	"An ordinary object that holds all that a region does, in the same variables, is no region, and what it holds makes it none."
	| region imitation |
	region := OwnedRegion create.
	imitation := ActorCreation basicNew.
	1 to: 2 do: [ :i | imitation instVarAt: i put: (region instVarAt: i) ].
	self assert: imitation control == region control.
	self deny: imitation basicIsProtected.
	self should: [ TransferUnit define: imitation ] raise: InvalidArgument.
	self deny: #none == (self class refusalOf: [
		TaskScope run: [ :scope | scope fork: [ 3 ] under: (AllocationRequest into: imitation named: #growth) ] ]).
	self deny: region isSealed
]

{ #category : #tests }
ConformanceProtectedObjectsTest >> testARegionKeepsItsParts [
	<conforms: 'F-34.3-621'>
	"The two variables of an OwnedRegion, which its owner can read, and no change of its class."
	| region other parts |
	region := OwnedRegion create.
	other := OwnedRegion create.
	parts := { region descriptor. region control }.
	1 to: 2 do: [ :i | self should: [ region instVarAt: i put: (other instVarAt: i) ] raise: ProtectedObjectError ].
	OwnedRegion allInstanceVariableNames do: [ :name |
		self should: [ region instVarNamed: name put: (other instVarNamed: name) ] raise: ProtectedObjectError ].
	self should: [ region become: other ] raise: Error.
	self assert: region descriptor == (parts at: 1).
	self assert: region control == (parts at: 2).
	self assert: (region allocateDuring: [ Array new: 1 ]) size equals: 1
]

{ #category : #tests }
ConformanceProtectedObjectsTest >> testTheRefusalComesBeforeEverythingElse [
	<conforms: 'F-34.3-618'>
	<conforms: 'F-34.3-620'>
	"Before the destination is looked at, which would refuse or make the process wait for a loan; whoever owns the object; and in a transaction, which goes on."
	| sealed shared future flag holding answers own |
	future := [ 3 ] future.
	own := [ 5 ].
	answers := SharedStorage size: 5 initial: nil.
	sealed := OwnedRegion create.
	sealed allocateDuring: [
		TransferUnit define: sealed.
		answers at: 4 put: (self class refusalOf: [ future shallowCopy ]).
		answers at: 5 put: (self class refusalOf: [ Future basicNew ]) ].
	shared := SharedRegion create.
	flag := SharedStorage size: 1 initial: false.
	holding := SharedStorage size: 1 initial: false.
	TaskScope run: [ :scope |
		scope
			fork: [ holding at: 1 put: true. [ flag at: 1 ] whileFalse: [ Processor yield ] ]
			under: (BorrowRequest exclusive: shared control wholeRegionFootprint).
		[ holding at: 1 ] whileFalse: [ Processor yield ].
		"Were the destination asked first, these would wait for the child, which waits for the flag."
		SharedRegion awaitAccessDuring: [ shared allocateDuring: [
			answers at: 1 put: (self class refusalOf: [ future shallowCopy ]).
			answers at: 2 put: (self class refusalOf: [ Future basicNew ]) ] ].
		flag at: 1 put: true ].
	answers at: 3 put: [ (ConformanceProtectedObjectsTest notRefusedOf: future) size ] future value.
	self
		assert: #(#ProtectedObjectError #ProtectedObjectError 0 #ProtectedObjectError #ProtectedObjectError) asArray
		equals: ((1 to: 5) collect: [ :i | answers at: i ]) asArray.
	self assert: #(#ProtectedObjectError #ProtectedObjectError 8) asArray equals: (Transaction atomic: [
		{ self class refusalOf: [ own copy ]. self class refusalOf: [ Future basicNew ]. 3 + own value } asReadOnlyCopy ]) asArray
]
