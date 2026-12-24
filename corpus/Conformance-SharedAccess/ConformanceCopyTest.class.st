"Copies and raw instances of ordinary identity objects (§28.2; ADR-018 C.3, ADR-019 J; rows F-34.3-606 to
F-34.3-608, F-34.3-615 to F-34.3-617, F-34.3-622, F-34.3-624 and F-34.3-625; F-34.3-609, a copy under an
allocation lease, is ConformanceAllocationLeaseTest's). A field-for-field copy, shallowCopy, is one
allocation where new would allocate: accepted with its contents or not at all. copy sends the hook
postCopy after it, and deepCopy descends.

F-34.3-608, F-34.3-609 and F-34.3-616 speak of an enumeration of instances, too, which ManyTalk does not
provide (§28.4), so nothing could yield the storage of a copy that failed. What a program can observe is
shown: the failure, that no object is answered, and that the destination and the receiver are as they
were."
Class {
	#name : #ConformanceCopyTest,
	#superclass : #ConformanceSharedAccessCase,
	#category : 'Conformance-SharedAccess'
}

{ #category : #tasks }
ConformanceCopyTest class >> copyOf: aSlots into: aSharedRegion [
	"A copy of aSlots made while aSharedRegion is selected, or the name of the error."
	^ [ aSharedRegion allocateDuring: [ aSlots shallowCopy ] ]
		on: OwnershipError, BoundaryViolation
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #tests }
ConformanceCopyTest >> testACopyIsANewObjectWithTheSameFields [
	<conforms: 'F-34.3-606'>
	"§28.2: a new object of the class. Its fields refer to what the receiver's do, and are its own."
	| inside original |
	inside := OrderedCollection with: 1.
	original := ConformanceRegionSlots a: inside b: 'text'.
	{ original shallowCopy. original copy } do: [ :copy |
		self deny: copy == original.
		self assert: copy class == ConformanceRegionSlots.
		self assert: copy a == inside.
		self assert: copy b == original b.
		copy a: 1.
		self assert: original a == inside.
		original b: 'changed'.
		self assert: 'text' equals: copy b.
		original b: 'text' ]
]

{ #category : #tests }
ConformanceCopyTest >> testACopyHoldsTheSameCapabilityAndTheSameHandle [
	<conforms: 'F-34.3-607'>
	"§28.2, §8.11.4, §8.11.8: a reference is copied as a reference. The capability that both objects hold
	cancels the one target through either, and the region control still answers to its owner alone,
	though another execution may read the copy that holds it."
	| home controlled |
	home := OwnedRegion create.
	controlled := OwnedRegion create.
	#(#original #copy) do: [ :through |
		| task slots copy asked outcome |
		task := Task execute: [ [ true ] whileTrue: [ Processor yield ] ].
		slots := ConformanceRegionSlots a: task cancellation b: controlled control.
		copy := home allocateDuring: [ slots shallowCopy ].
		self deny: copy == slots.
		self assert: copy a == slots a.
		self assert: copy b == slots b.
		self assert: slots a isActive.
		asked := through == #copy ifTrue: [ copy ] ifFalse: [ slots ].
		asked a cancel.
		outcome := task awaitOutcome.
		self assert: outcome isCancelled.
		self deny: slots a isActive.
		self deny: copy a isActive.
		self assert: copy b registeredFootprints isEmpty.
		TaskScope run: [ :scope |
			| reader |
			reader := scope
				fork: [ {
					copy a isActive.
					ConformanceSharedAccessCase faultOf: [ copy b registeredFootprints ].
					ConformanceSharedAccessCase faultOf: [ copy b wholeRegionFootprint ] } ]
				under: (BorrowRequest readOnly: home control wholeRegionFootprint).
			scope join.
			self assert: { false. #OwnershipError. #OwnershipError } equals: reader value ] ]
]

{ #category : #tests }
ConformanceCopyTest >> testACopyThatFailsCreatesNoObject [
	<conforms: 'F-34.3-608'>
	"§28.2, steps 2 and 3: a child reaches an object that it was not lent through one that it was, and
	may no more copy it than read it; and a copy into a shared region holds what a store there may
	hold. The last field is the one refused, after the first was admitted."
	| region data other part shared slots owned |
	region := OwnedRegion create.
	data := region allocateDuring: [ ConformanceRegionSlots a: nil b: nil ].
	other := region allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	data a: other.
	part := region registerSubregionContaining: { data }.
	region registerSubregionContaining: { other }.
	TaskScope run: [ :scope |
		| child |
		child := scope
			fork: [
				| reached |
				reached := data a.
				data b: #untouched.
				{
					ConformanceSharedAccessCase faultOf: [ data b: reached shallowCopy ].
					ConformanceSharedAccessCase faultOf: [ data b: reached copy ].
					data b } ]
			under: (BorrowRequest exclusive: part).
		scope join.
		self assert: { #OwnershipError. #OwnershipError. #untouched } equals: child value ].
	self assert: 1 equals: other a.
	shared := SharedRegion create.
	owned := OrderedCollection with: 1.
	slots := ConformanceRegionSlots a: 'admitted' b: owned.
	self assert: #BoundaryViolation equals: (ConformanceCopyTest copyOf: slots into: shared).
	self assert: slots b == owned.
	slots b: 'admitted'.
	self assert: (ConformanceCopyTest copyOf: slots into: shared) basicIsShared
]

{ #category : #tests }
ConformanceCopyTest >> testACopyNeverWaitsForABorrowOfItsDestination [
	<conforms: 'F-34.3-615'>
	"§28.2, steps 1 and 4; §4.15.6: a future copies into a shared region while its manager lends the whole
	region exclusively. It answers a new object of the region or AccessSuspended, by who is first, and it
	answers while the borrower, who returns only after that, still holds the region."
	| shared source copies |
	shared := SharedRegion create.
	source := SharedRegion create allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ].
	copies := OrderedCollection new.
	20 timesRepeat: [
		| flag copier |
		flag := self newFlag.
		copier := [ ConformanceCopyTest copyOf: source into: shared ] future.
		TaskScope run: [ :scope |
			scope
				fork: [ ConformanceSharedAccessCase waitForFlag: flag ]
				under: (BorrowRequest exclusive: shared control wholeRegionFootprint).
			copies add: copier value.
			flag at: 1 put: 1.
			scope join ] ].
	"Both orders, each made certain."
	copies add: (ConformanceCopyTest copyOf: source into: shared).
	self assert: copies last class == ConformanceRegionSlots.
	TaskScope run: [ :scope |
		| flag holds |
		flag := self newFlag.
		holds := self newFlag.
		scope
			fork: [ holds at: 1 put: 1. ConformanceSharedAccessCase waitForFlag: flag ]
			under: (BorrowRequest exclusive: shared control wholeRegionFootprint).
		self waitUntil: [ (holds at: 1) = 1 ].
		copies add: [ ConformanceCopyTest copyOf: source into: shared ] future value.
		flag at: 1 put: 1.
		scope join ].
	self assert: #AccessSuspended equals: copies last.
	copies do: [ :copy |
		copy == #AccessSuspended ifFalse: [
			self deny: copy == source.
			self assert: copy basicIsShared.
			self assert: 1 equals: copy a.
			self assert: 2 equals: copy b ] ]
]

{ #category : #tests }
ConformanceCopyTest >> testACopyThatFailedInATransactionLeavesItsCommitAlone [
	<conforms: 'F-34.3-616'>
	"§28.2 'Transactions': the attempt has no allocation on account of a copy that failed. The handler goes
	on, the transaction commits what it wrote and allocated besides, and the copy's variable holds no
	object."
	| shared slots kept result |
	shared := SharedRegion create.
	kept := shared allocateDuring: [ ConformanceRegionSlots a: nil b: nil ].
	slots := ConformanceRegionSlots a: 'admitted' b: (OrderedCollection with: 1).
	result := Transaction atomic: [
		| failed |
		failed := ConformanceCopyTest copyOf: slots into: shared.
		kept a: failed.
		kept b: (shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 2 ]).
		failed ].
	self assert: #BoundaryViolation equals: result.
	self assert: #BoundaryViolation equals: kept a.
	self assert: 1 equals: kept b a.
	self assert: 2 equals: kept b b.
	self assert: 1 equals: slots b size
]

{ #category : #tests }
ConformanceCopyTest >> testACopyWhoseHookFailsLeavesAWholeObject [
	<conforms: 'F-34.3-617'>
	"§28.2 'Composite copies': the copy was accepted before its hook ran. The operation answers no object,
	and the one that the hook kept is whole and ordinary."
	| original var answered copy |
	original := ConformanceCopyHook new.
	original payload: (OrderedCollection with: 1).
	answered := #nothing.
	self should: [ answered := original copy ] raise: Error.
	self assert: #nothing equals: answered.
	self assert: 1 equals: original kept size.
	copy := original kept first.
	self deny: copy == original.
	self assert: copy class == ConformanceCopyHook.
	self assert: copy payload == original payload.
	self assert: copy kept == original kept.
	original payload: 2.
	self assert: 1 equals: copy payload size.
	copy payload: 3.
	self assert: 2 equals: original payload
]

{ #category : #tests }
ConformanceCopyTest >> testADescendingCopyKeepsFuturesAndActors [
	<conforms: 'F-34.3-622'>
	"§28.2: a descending copy keeps the reference to a protected runtime object that it reaches."
	| future actor inner graph copy |
	future := [ 7 ] future.
	actor := (Actor spawn: ConformanceCopyHook with: (ActorSpec named: 'copied622')) reference.
	inner := OrderedCollection with: actor with: future.
	graph := ConformanceRegionSlots a: inner b: (Array with: future with: inner).
	copy := graph deepCopy.
	self deny: copy == graph.
	self deny: copy a == inner.
	self assert: copy a class == OrderedCollection.
	self deny: copy b == graph b.
	self assert: copy a first == actor.
	self assert: copy a last == future.
	self assert: (copy b at: 1) == future.
	self assert: (copy b at: 2) == copy a.
	self assert: 7 equals: (copy b at: 1) value
]

{ #category : #tests }
ConformanceCopyTest >> testACopyInATransactionIsTheAttempts [
	<conforms: 'F-34.3-624'>
	"§28.2 'Transactions', §16.3: the first attempt reads one field and is held while another execution
	changes both; its copy cannot read the second field from another state than the first, so the attempt
	is discarded with whatever it copied and stored, and the second copies the state that it reads.
	An attempt that fails takes its copy with it."
	| shared source kept script var pair |
	shared := SharedRegion create.
	source := shared allocateDuring: [ ConformanceRegionSlots a: 1 b: 1 ].
	kept := shared allocateDuring: [ ConformanceRegionSlots a: nil b: nil ].
	script := ScheduleScript named: #copyInOneView624.
	script checkpoint: #firstFieldRead624 for: 'copier624' occurrence: 1.
	script checkpoint: #bothChanged624.
	script order: #bothChanged624 before: #firstFieldRead624.
	self runSchedule: script during: [
		| copier |
		copier := [
			Processor activeProcess name: 'copier624'.
			Transaction atomic: [
				| first copy |
				first := source a.
				Checkpoint reach: #firstFieldRead624.
				copy := shared allocateDuring: [ source shallowCopy ].
				kept a: copy.
				first -> (copy a -> copy b) ] ] future.
		Checkpoint await: #firstFieldRead624.
		Transaction atomic: [ source a: 2. source b: 2 ].
		Checkpoint reach: #bothChanged624.
		pair := copier value ].
	self assert: 2 -> (2 -> 2) equals: pair.
	self assert: 2 equals: (self arrivalsAt: #firstFieldRead624).
	self assert: 2 equals: kept a a.
	self assert: 2 equals: kept a b.
	self deny: kept a == source.
	self
		should: [ Transaction atomic: [
			kept b: (shared allocateDuring: [ source shallowCopy ]).
			self assert: 2 equals: kept b a.
			SubscriptOutOfBounds signalFor: 9 ] ]
		raise: Error.
	self assert: kept b isNil
]

{ #category : #tests }
ConformanceCopyTest >> testARawInstanceIsAnEmptyObjectOfItsDomain [
	<conforms: 'F-34.3-625'>
	"§28.2 'Raw instances': one allocation where new would allocate, and no initialize."
	| region shared inside outside |
	self assert: #initialized equals: ConformanceCopyHook new payload.
	outside := ConformanceCopyHook basicNew.
	region := OwnedRegion create.
	inside := region allocateDuring: [ ConformanceCopyHook basicNew ].
	shared := SharedRegion create allocateDuring: [ ConformanceCopyHook basicNew ].
	{ outside. inside. shared } do: [ :raw |
		self assert: raw class == ConformanceCopyHook.
		self assert: raw payload isNil.
		self assert: raw kept isNil.
		raw payload: 1.
		self assert: 1 equals: raw payload ].
	self shouldnt: [ region registerSubregionContaining: { inside } ] raise: Error.
	self should: [ region registerSubregionContaining: { outside } ] raise: Error.
	self assert: shared basicIsShared.
	self deny: outside basicIsShared
]
