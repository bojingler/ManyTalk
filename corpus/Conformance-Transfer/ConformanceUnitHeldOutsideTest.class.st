"A member of a unit that somebody other than its owner holds (§4.17.4, §4.12.4): a process that had the unit before, in a
variable, in an Array of its own, or in one that its transaction has written in, and an actor that nothing can reach."
Class {
	#name : #ConformanceUnitHeldOutsideTest,
	#superclass : #ConformanceTransferUnitCase,
	#category : 'Conformance-Transfer'
}

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> holderAndEnvelope [
	"An Array of the current process that holds a member of a unit, and an envelope with the unit, whose root holds the
	member as well."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| region member root |
		region := OwnedRegion create.
		member := region allocateDuring: [ Array new: 1 ].
		root := region allocateDuring: [ Array with: member ].
		(Array with: member) -> (TransferArgument root: root unit: (TransferUnit define: region)) ]
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> weakArrayAndEnvelope [
	"As holderAndEnvelope, with a weak array."
	| pair |
	pair := self holderAndEnvelope.
	^ (WeakArray with: (pair key at: 1)) -> pair value
]

{ #category : #'tests - variables' }
ConformanceUnitHeldOutsideTest >> testAVariableOfAProcessThatWaits [
	<conforms: 'F-34.3-279'>
	"This process had the unit before. It waits for the answer of the actor that tries to pass the unit on, and its
	variable alone holds the member, which it reads after the wait."
	| region member root outcome |
	region := OwnedRegion create.
	member := region allocateDuring: [ Array new: 1 ].
	root := region allocateDuring: [ Array with: member ].
	outcome := (self actor
		request: #spoil:thenPassOnTo:
		with: (TransferArgument root: root unit: (TransferUnit define: region))
		with: self actor) value.
	self assert: #BoundaryViolation equals: outcome.
	self should: [ member at: 1 ] raise: OwnershipError
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testWhatATransactionOverwritesAndRestores [
	<conforms: 'F-34.3-280'>
	"This process had the unit before, and its Array alone holds the stray. Its transaction overwrites that and aborts."
	| pair keeper recipient before during after |
	pair := self class holderAndEnvelope.
	keeper := self actor.
	recipient := self actor.
	before := (keeper request: #spoil:thenPassOnTo: with: pair value with: recipient) value.
	during := keeper request: #after:passOnTo:thenReach: withArguments: { #overwritten280. recipient. #tried280 }.
	[ Transaction atomic: [
		pair key at: 1 put: nil.
		Checkpoint reach: #overwritten280.
		Checkpoint await: #tried280.
		ZeroDivide signal ] ] on: ZeroDivide do: [ :e | e return: nil ].
	after := (keeper request: #passOnTo: with: recipient) value.
	self
		assert: #(#BoundaryViolation #BoundaryViolation #BoundaryViolation) asArray
		equals: { before. during value. after }.
	self deny: (pair key at: 1) isNil
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testWhatATransactionOverwritesAndPublishes [
	<conforms: 'F-34.3-281'>
	"As above, and the transaction publishes: then nothing holds the stray."
	| pair keeper recipient before during |
	pair := self class holderAndEnvelope.
	keeper := self actor.
	recipient := self actor.
	before := (keeper request: #spoil:thenPassOnTo: with: pair value with: recipient) value.
	during := keeper request: #after:passOnTo:thenReach: withArguments: { #overwritten281. recipient. #tried281 }.
	Transaction atomic: [
		pair key at: 1 put: nil.
		Checkpoint reach: #overwritten281.
		Checkpoint await: #tried281 ].
	self
		assert: #(#BoundaryViolation #BoundaryViolation #accepted) asArray
		equals: { before. during value. (keeper request: #passOnTo: with: recipient) value }
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testAnAttemptThatReadTheStrayFromAWeakReference [
	<conforms: 'F-34.3-330'>
	"The transaction of this process reads the weak reference, the transfer leaves the stray out, and the transaction
	runs again and reads that the reference is cleared."
	| pair keeper passed answer |
	pair := self class weakArrayAndEnvelope.
	keeper := self actor.
	(keeper request: #receive: with: pair value) value.
	(keeper request: #spoil) value.
	passed := keeper request: #after:passOnTo:thenReach: withArguments: { #read330. self actor. #passed330 }.
	answer := Transaction atomic: [
		| seen |
		seen := pair key at: 1.
		Checkpoint reach: #read330.
		Checkpoint await: #passed330.
		seen isNil ].
	self assert: #accepted equals: passed value.
	self assert: answer.
	self assert: (pair key at: 1) isNil
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testWhatAChildOfATransactionOverwrites [
	"A transaction of this process lends two cells to the children of a collection, and the second child overwrites the only
	reference to the stray. It still runs as the actor tries to pass the unit on, or it has finished and waits for the
	first one. Then the transaction fails, and the cell has the stray again."
	#(#running #finished) do: [ :second |
		| keeper region cells passed names plan |
		names := second == #running ifTrue: [ #(#written1C #tried1C) ] ifFalse: [ #(#written2C #tried2C) ].
		keeper := self actor.
		region := OwnedRegion create.
		cells := region allocateDuring: [ Array with: (Array with: #first) with: (Array with: #second) ].
		plan := BorrowRequest exclusiveEach: (cells collect: [ :cell | region control registerRangeOf: cell from: 1 length: 1 ]).
		self class give: keeper aUnitWithItsMemberIn: (cells at: 2).
		(keeper request: #spoil) value.
		passed := keeper request: #after:passOnTo:thenReach: withArguments: { names at: 1. self actor. names at: 2 }.
		[ Transaction atomic: [
			cells
				parallelDo: [ :cell :authority |
					(cell at: 1) == #first
						ifTrue: [ second == #finished ifTrue: [
							Checkpoint await: #second2C.
							300 timesRepeat: [ Processor yield ].
							Checkpoint reach: (names at: 1).
							Checkpoint await: (names at: 2) ] ]
						ifFalse: [
							cell at: 1 put: nil.
							second == #finished
								ifTrue: [ Checkpoint reach: #second2C ]
								ifFalse: [
									Checkpoint reach: (names at: 1).
									Checkpoint await: (names at: 2) ] ] ]
				under: plan.
			ZeroDivide signal ] ] on: ZeroDivide do: [ :e | e return: nil ].
		self assert: { second. #BoundaryViolation } equals: { second. passed value }.
		self deny: ((cells at: 2) at: 1) isNil ]
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> give: anActorReference aUnitWithItsMemberIn: anArray [
	"Nothing else of this process has the member afterwards."
	(anActorReference request: #receive: with: (self envelopeWithItsMemberIn: anArray)) value
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> envelopeWithItsMemberIn: anArray [
	| region member |
	region := OwnedRegion create.
	member := region allocateDuring: [ Array new: 1 ].
	anArray at: 1 put: member.
	^ TransferArgument root: (region allocateDuring: [ Array with: member ]) unit: (TransferUnit define: region)
]

{ #category : #'tests - variables' }
ConformanceUnitHeldOutsideTest >> testWhatTheResultOfAFinishedChildHolds [
	"Outside any transaction, the second child of a collection takes the stray out of a cell that it has been lent and answers it in
	an Array of its own. It has finished, and the first child still runs. So nothing but the record of the collection leads to the
	stray, and this process gets it with the results."
	| keeper region cells plan passed results |
	keeper := self actor.
	region := OwnedRegion create.
	cells := region allocateDuring: [ Array with: (Array with: #first) with: (Array with: #second) ].
	plan := BorrowRequest exclusiveEach: (cells collect: [ :cell | region control registerRangeOf: cell from: 1 length: 1 ]).
	self class give: keeper aUnitWithItsMemberIn: (cells at: 2).
	(keeper request: #spoil) value.
	passed := keeper request: #after:passOnTo:thenReach: withArguments: { #finished1K. self actor. #passed1K }.
	results := cells
		parallelCollect: [ :cell :authority |
			| taken |
			taken := Array with: (cell at: 1).
			(taken at: 1) == #first
				ifTrue: [
					Checkpoint await: #second1K.
					300 timesRepeat: [ Processor yield ].
					Checkpoint reach: #finished1K.
					Checkpoint await: #passed1K ]
				ifFalse: [
					cell at: 1 put: nil.
					Checkpoint reach: #second1K ].
			taken ]
		under: plan.
	self assert: #BoundaryViolation equals: passed value.
	self deny: ((results asArray at: 2) at: 1) isNil
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testWhatTheChildrenOfATransactionHaveIsTentative [
	"The transaction has read the key from a weak reference, and the block of a collection has captured it. Its children wait, or
	the second one has finished already. Nothing of that is established, so nobody holds the key, and the transfer clears
	it. The transaction runs again and reads that it is cleared."
	#(#running #finished) do: [ :second |
		| made keeper passed answer names |
		names := second == #running ifTrue: [ #(#read1C #passed1C) ] ifFalse: [ #(#read2C #passed2C) ].
		made := self class weakArraysAndEnvelope.
		keeper := self actor.
		(keeper request: #receive: with: made value) value.
		(keeper request: #spoilTheEphemeron) value.
		passed := keeper request: #after:passOnTo:thenReach: withArguments: { names at: 1. self actor. names at: 2 }.
		answer := Transaction atomic: [
			| seen |
			seen := (made key at: 1) at: 1.
			(#(1 2) parallelCollect: [ :i |
				(i = 2 and: [ second == #finished ])
					ifTrue: [ Checkpoint reach: #second2T ]
					ifFalse: [
						second == #finished ifTrue: [
							Checkpoint await: #second2T.
							300 timesRepeat: [ Processor yield ] ].
						Checkpoint reach: (names at: 1).
						Checkpoint await: (names at: 2) ].
				seen isNil ]) asArray ].
		self assert: { second. #accepted } equals: { second. passed value }.
		self assert: { second. true. true } equals: { second. answer at: 1. answer at: 2 }.
		self assert: ((made key at: 1) at: 1) isNil ]
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testWhatAFinishedChildOfATransactionHasWritten [
	"The second child of a collection in a transaction has been lent a weak reference to the key and a cell. It takes the key
	out of the weak reference, or puts it into the cell as well, and has finished. The transfer clears the key. So the
	transaction that fails then does not bring it back, and the other one runs again and writes nil."
	#(#takenOut #written) do: [ :what |
		| made keeper region lent plan passed names |
		names := what == #takenOut ifTrue: [ #(#second1W #ready1W #passed1W) ] ifFalse: [ #(#second2W #ready2W #passed2W) ].
		made := self class weakArraysAndEnvelope.
		keeper := self actor.
		(keeper request: #receive: with: made value) value.
		(keeper request: #spoilTheEphemeron) value.
		region := OwnedRegion create.
		lent := region allocateDuring: [ {
			{ Array with: #first }.
			{ WeakArray with: ((made key at: 1) at: 1). Array with: #cell } } ].
		plan := BorrowRequest exclusiveEach: (lent collect: [ :each |
			region control registerSubregionContaining: each , { each } ]).
		passed := keeper request: #after:passOnTo:thenReach: withArguments: { names at: 2. self actor. names at: 3 }.
		[ Transaction atomic: [
			lent
				parallelDo: [ :each :authority |
					each size = 1
						ifTrue: [
							Checkpoint await: (names at: 1).
							300 timesRepeat: [ Processor yield ].
							Checkpoint reach: (names at: 2).
							Checkpoint await: (names at: 3) ]
						ifFalse: [
							what == #takenOut
								ifTrue: [ (each at: 1) at: 1 put: nil ]
								ifFalse: [ (each at: 2) at: 1 put: ((each at: 1) at: 1) ].
							Checkpoint reach: (names at: 1) ] ]
				under: plan.
			what == #takenOut ifTrue: [ ZeroDivide signal ] ] ] on: ZeroDivide do: [ :e | e return: nil ].
		self assert: { what. #accepted } equals: { what. passed value }.
		self assert: { what. nil } equals: { what. ((lent at: 2) at: 1) at: 1 }.
		what == #written ifTrue: [ self assert: (((lent at: 2) at: 2) at: 1) isNil ] ]
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testWhatAFinishedChildOfATransactionHasRead [
	"One child of a collection in a transaction reads the key from a weak reference that it has been lent, answers it, and has
	finished. Its result is in the operation's record if it was the first child, and else in what it has handed in. The transfer
	clears the key, so the transaction runs again and answers nil."
	#(1 2) do: [ :reader |
		| made keeper region arrays plan passed answer names |
		names := #(#(#answered1R #read1R #passed1R) #(#answered2R #read2R #passed2R)) at: reader.
		made := self class weakArraysAndEnvelope.
		keeper := self actor.
		(keeper request: #receive: with: made value) value.
		(keeper request: #spoilTheEphemeron) value.
		region := OwnedRegion create.
		arrays := region allocateDuring: [ | weak |
			weak := WeakArray with: ((made key at: 1) at: 1).
			reader = 1 ifTrue: [ { weak. Array with: #other } ] ifFalse: [ { Array with: #other. weak } ] ].
		plan := BorrowRequest exclusiveEach: (arrays collect: [ :each | region control registerRangeOf: each from: 1 length: 1 ]).
		passed := keeper request: #after:passOnTo:thenReach: withArguments: { names at: 2. self actor. names at: 3 }.
		answer := Transaction atomic: [
			(arrays
				parallelCollect: [ :array :authority |
					| read |
					read := array at: 1.
					read == #other
						ifTrue: [
							Checkpoint await: (names at: 1).
							300 timesRepeat: [ Processor yield ].
							Checkpoint reach: (names at: 2).
							Checkpoint await: (names at: 3) ]
						ifFalse: [ Checkpoint reach: (names at: 1) ].
					read ]
				under: plan) asArray at: reader ].
		self assert: { reader. #accepted } equals: { reader. passed value }.
		self assert: { reader. nil } equals: { reader. answer } ]
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testAnAttemptThatReadWhatWasCleared [
	"§28.4: the transfer clears an ephemeron of the unit, since nobody holds its key, and with it the weak references of this
	process, one to the key and one to an object that has nothing to do with it. A transaction that has read one of them
	runs again, and reads that it is cleared if it is. So does one that has the key in a shared object of its own alone."
	#(1 2 3) do: [ :which |
		| made keeper read tried passed answer shared |
		made := self class weakArraysAndEnvelope.
		shared := SharedRegion create.
		keeper := self actor.
		(keeper request: #receive: with: made value) value.
		(keeper request: #spoilTheEphemeron) value.
		read := #(#read1 #read2 #read3) at: which.
		tried := #(#passed1 #passed2 #passed3) at: which.
		passed := keeper request: #after:passOnTo:thenReach: withArguments: { read. self actor. tried }.
		answer := Transaction atomic: [
			| seen |
			seen := which = 3
				ifTrue: [ shared allocateDuring: [ Array with: ((made key at: 1) at: 1) ] ]
				ifFalse: [ { (made key at: which) at: 1 } ].
			Checkpoint reach: read.
			Checkpoint await: tried.
			(seen at: 1) isNil ].
		self assert: #accepted equals: passed value.
		self assert: ((made key at: 1) at: 1) isNil.
		self assert: { which. ((made key at: (which min: 2)) at: 1) isNil } equals: { which. answer } ]
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> weakArraysAndEnvelope [
	"Two weak arrays of the current process, the first one for the key of the ephemeron in the unit, and the unit."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| region key root |
		region := OwnedRegion create.
		key := { #a. #key } asReadOnlyCopy.
		root := region allocateDuring: [ Array with: #root with: (Ephemeron key: key value: 5) ].
		{ WeakArray with: key. WeakArray with: (Array with: #unrelated) }
			-> (TransferArgument root: root unit: (TransferUnit define: region)) ]
]

{ #category : #'tests - variables' }
ConformanceUnitHeldOutsideTest >> testWhatAWeakReferenceOfAnEarlierOwnerLeadsTo [
	"This process has a weak reference to an object of its own that holds a member of the unit, or a variable of an
	activation that has ended. Nothing else holds that object when the unit goes. Then this process takes it out of the weak
	reference, and with it it holds the member. A collection in between may have cleared that. Out of the variable nobody takes
	anything any more (§28.1)."
	#(#nothingBeside #aStrayBeside) do: [ :unit |
		#(#weak #ended) do: [ :way |
			| made keeper holder outcome |
			keeper := self actor.
			made := self class leadTo: way aHolderOfAMemberThatGoesTo: keeper with: unit.
			holder := way == #weak ifTrue: [ made at: 1 ] ifFalse: [ nil ].
			(keeper request: #spoil) value.
			outcome := (keeper request: #passOnTo: with: self actor) value.
			self
				assert: { unit. way. outcome }
				equals: { unit. way. holder isNil ifTrue: [ #accepted ] ifFalse: [ #BoundaryViolation ] } ] ]
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> leadTo: way aHolderOfAMemberThatGoesTo: anActorReference with: unit [
	"Nothing of this process has the unit afterwards but what the answer leads to."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| leading |
		leading := Array new: 1.
		(anActorReference request: #receive: with: (self envelopeWith: unit leading: way into: leading)) value.
		leading at: 1 ]
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> envelopeWith: unit leading: way into: anArray [
	| region member root holder own |
	region := OwnedRegion create.
	own := OrderedCollection new.
	member := region allocateDuring: [ Array new: 1 ].
	root := region allocateDuring: [ Array with: member ].
	unit == #aStrayBeside ifTrue: [ region allocateDuring: [ Array with: own ] ].
	holder := Array with: member.
	anArray at: 1 put: (way == #weak
		ifTrue: [ WeakArray with: holder ]
		ifFalse: [ ConformanceUnitHoldersTest endedActivationWith: holder ]).
	^ TransferArgument root: root unit: (TransferUnit define: region)
]

{ #category : #'tests - actors' }
ConformanceUnitHeldOutsideTest >> testAStrayThatAnIdleActorHolds [
	<conforms: 'F-34.3-862'>
	"The first actor keeps the member and passes the unit on; nothing can reach that actor any more. It holds an object of
	a shared region as well, whose weak reference tells whether the actor has been collected. Until an actor can be created
	by transfer, that object stands for its receiver, to which no other process can have a weak reference."
	| weak keeper outcome |
	weak := WeakArray new: 1.
	keeper := self keeperOfAUnitWhoseMemberAnIdleActorHolds: weak.
	outcome := (keeper request: #passOnTo: with: self actor) value.
	outcome == #BoundaryViolation ifFalse: [
		self assert: #accepted equals: outcome.
		self assert: (weak at: 1) isNil ]
]

{ #category : #support }
ConformanceUnitHeldOutsideTest >> keeperOfAUnitWhoseMemberAnIdleActorHolds: aWeakArray [
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| pair idle keeper witness |
		pair := self class holderAndEnvelope.
		pair key at: 1 put: nil.
		witness := SharedRegion create allocateDuring: [ Array with: #witness ].
		aWeakArray at: 1 put: witness.
		idle := self actor.
		keeper := self actor.
		(idle request: #receive:besides: with: pair value with: witness) value.
		self assert: #accepted equals: (idle request: #passOnTo: with: keeper) value.
		(keeper request: #spoil) value.
		keeper ]
]

{ #category : #'tests - several' }
ConformanceUnitHeldOutsideTest >> testWhatAnotherActorHolds [
	<conforms: 'F-34.3-271'>
	"The actor had the unit before and has kept a member in its state. Once it has let go, the unit may go, and the weak
	reference that this process has kept is cleared."
	| pair first second third |
	pair := self class weakArrayAndEnvelope.
	first := self actor.
	second := self actor.
	third := self actor.
	(first request: #receive:besides: with: pair value with: nil) value.
	self assert: #accepted equals: (first request: #passOnTo: with: second) value.
	(second request: #spoil) value.
	self assert: #BoundaryViolation equals: (second request: #passOnTo: with: third) value.
	self deny: (pair key at: 1) isNil.
	(first request: #hold: with: nil) value.
	self assert: #accepted equals: (second request: #passOnTo: with: third) value.
	self assert: (pair key at: 1) isNil
]

{ #category : #'tests - several' }
ConformanceUnitHeldOutsideTest >> testWhatWaitsInAMessage [
	"The weak array of the unit designates the root of another one, which waits in a message for an actor. Nobody else
	holds that root, until the actor receives it."
	| keeper busy outcomes |
	keeper := self actor.
	busy := self actor.
	outcomes := OrderedCollection new.
	busy send: #waitFor: with: #mayReceive.
	(keeper request: #receive: with: (self envelope: [ Array with: (WeakArray new: 1) ])) value.
	(keeper request: #designate:thenSendItTo: with: (self envelope: [ Array with: #another ]) with: busy) value.
	outcomes add: (keeper request: #passOnTo: with: self actor) value.
	Checkpoint reach: #mayReceive.
	outcomes add: (keeper request: #passOnTo: with: self actor) value.
	(busy request: #letGo) value.
	outcomes add: (keeper request: #passOnTo: with: self actor) value.
	self assert: #(#BoundaryViolation #BoundaryViolation #accepted) asArray equals: outcomes asArray
]

{ #category : #'tests - several' }
ConformanceUnitHeldOutsideTest >> testWhatWaitsToBeClaimed [
	"The same with a unit that is the answer of a request and waits for this process to claim it."
	| keeper receiver outcomes claimed |
	keeper := self actor.
	receiver := TransferReceiver new.
	outcomes := OrderedCollection new.
	(keeper request: #receive: with: (self envelope: [ Array with: (WeakArray new: 1) ])) value.
	keeper request: #designateAndAnswer: withArguments: { self envelope: [ Array with: #another ] } transferTo: receiver.
	outcomes add: (keeper request: #passOnTo: with: self actor) value.
	claimed := Array with: receiver claim.
	outcomes add: (keeper request: #passOnTo: with: self actor) value.
	self assert: #another equals: ((claimed at: 1) at: 1).
	claimed at: 1 put: nil.
	outcomes add: (keeper request: #passOnTo: with: self actor) value.
	self assert: #(#BoundaryViolation #BoundaryViolation #accepted) asArray equals: outcomes asArray
]

{ #category : #'tests - several' }
ConformanceUnitHeldOutsideTest >> testTheStopsAreCounted [
	"§31: all processes stand still for a unit that had another owner, where something in it may not go along."
	| first before after |
	first := self actor.
	(first request: #receive: with: (self envelope: [ Array with: (Array new: 1) ])) value.
	before := RuntimeDiagnostics transferStops.
	(first request: #spoil) value.
	self assert: #accepted equals: (first request: #passOnTo: with: self actor) value.
	after := RuntimeDiagnostics transferStops.
	self assert: 3 equals: after size.
	self assert: (after at: 1) > (before at: 1).
	self assert: (after at: 2) >= (before at: 2).
	self assert: (after at: 3) <= (after at: 2)
]

{ #category : #'tests - variables' }
ConformanceUnitHeldOutsideTest >> testAVariableOfAProcessThatRuns [
	"The process that had the unit before computes meanwhile, on another worker where there is one."
	| cells keeper busy outcomes |
	cells := SharedStorage size: 2 initial: false.
	keeper := self actor.
	busy := [ ConformanceUnitHeldOutsideTest keepWhileComputing: cells sendingTo: keeper ] future.
	[ (cells at: 1) == true ] whileFalse: [ Processor yield ].
	(keeper request: #spoil) value.
	outcomes := OrderedCollection with: (keeper request: #passOnTo: with: self actor) value.
	cells at: 2 put: true.
	self assert: #Array equals: busy value.
	outcomes add: (keeper request: #passOnTo: with: self actor) value.
	self assert: #(#BoundaryViolation #accepted) asArray equals: outcomes asArray
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> keepWhileComputing: cells sendingTo: anActorReference [
	| region member root var n |
	region := OwnedRegion create.
	member := region allocateDuring: [ Array new: 1 ].
	root := region allocateDuring: [ Array with: member ].
	(anActorReference request: #receive: with: (TransferArgument root: root unit: (TransferUnit define: region))) value.
	cells at: 1 put: true.
	n := 0.
	[ (cells at: 2) == true ] whileFalse: [ n := n + 1 \\ 1000 ].
	^ member class name asSymbol
]

{ #category : #support }
ConformanceUnitHeldOutsideTest >> envelope: aBlock [
	"A unit of its own with what aBlock answers."
	| region |
	region := OwnedRegion create.
	^ TransferArgument root: (region allocateDuring: aBlock) unit: (TransferUnit define: region)
]

{ #category : #'tests - several' }
ConformanceUnitHeldOutsideTest >> testAThirdOwner [
	"This process holds the second member. The second owner spoils the first one, which nobody holds, and passes the unit
	on. That this process holds something of it is not forgotten: the third owner spoils the second member, and the unit stays
	there until this process lets go."
	| region var root held second third |
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: (Array new: 1) with: (Array new: 1) ].
	held := Array with: (root at: 2).
	second := self actor.
	third := self actor.
	(second request: #receive: with: (TransferArgument root: root unit: (TransferUnit define: region))) value.
	root := nil.
	(second request: #spoil) value.
	self assert: #accepted equals: (second request: #passOnTo: with: third) value.
	(third request: #spoilAt: with: 2) value.
	self assert: #BoundaryViolation equals: (third request: #passOnTo: with: self actor) value.
	held at: 1 put: nil.
	self assert: #accepted equals: (third request: #passOnTo: with: self actor) value
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> footprintAndEnvelope [
	"As holderAndEnvelope, with the footprint of a range over the Array in place of it. The Array lies in another region of this
	process, and nobody holds it."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| region member root another array |
		region := OwnedRegion create.
		member := region allocateDuring: [ Array new: 1 ].
		root := region allocateDuring: [ Array with: member ].
		another := OwnedRegion create.
		array := another allocateDuring: [ Array with: member ].
		(another control registerRangeOf: array from: 1 length: 1)
			-> (TransferArgument root: root unit: (TransferUnit define: region)) ]
]

{ #category : #'tests - several' }
ConformanceUnitHeldOutsideTest >> testAFootprintOfAnEarlierOwner [
	"§4.12.4: the footprint holds nothing, and once the member has been left out it yields nothing that leads there."
	| pair keeper |
	pair := self class footprintAndEnvelope.
	self assert: pair key isValid.
	keeper := self actor.
	(keeper request: #receive: with: pair value) value.
	(keeper request: #spoil) value.
	self assert: #accepted equals: (keeper request: #passOnTo: with: self actor) value.
	self deny: pair key isValid.
	self assert: pair key target isNil
]

{ #category : #'tests - several' }
ConformanceUnitHeldOutsideTest >> testWhatAScopeOfAnEarlierOwnerKeeps [
	"The member is the result of a child, and the open scope alone still has the child, for nextSettled."
	| region keeper |
	region := OwnedRegion create.
	keeper := self actor.
	TaskScope run: [ :scope |
		| var handle |
		scope keepSettled.
		region allocateDuring: [
			handle := scope fork: [ Array new: 1 ].
			scope join ].
		self hand: (region allocateDuring: [ Array with: handle value ]) of: region to: keeper.
		handle := nil.
		(keeper request: #spoil) value.
		self assert: #BoundaryViolation equals: (keeper request: #passOnTo: with: self actor) value.
		scope nextSettled.
		self assert: #accepted equals: (keeper request: #passOnTo: with: self actor) value ]
]

{ #category : #support }
ConformanceUnitHeldOutsideTest >> hand: aRoot of: aRegion to: anActorReference [
	"In a method of its own, so that no variable keeps the root."
	(anActorReference request: #receive: with: (TransferArgument root: aRoot unit: (TransferUnit define: aRegion))) value
]

{ #category : #'tests - several' }
ConformanceUnitHeldOutsideTest >> testTheRefusalSaysThatSomebodyElseHoldsIt [
	| pair keeper text |
	pair := self class holderAndEnvelope.
	keeper := self actor.
	(keeper request: #receive: with: pair value) value.
	(keeper request: #spoil) value.
	text := (keeper request: #refusalOfPassingOnTo: with: self actor) value.
	self assert: (text includesSubstring: 'somebody other than its owner still holds it').
	self assert: (text includesSubstring: 'an instance of Array').
	self assert: 1 equals: pair key size
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testAWeakReferenceThatATransactionHasOverwritten [
	"The published contents of the weak array designate the stray, and the transaction of this process has put something
	else there. The transfer leaves the stray out, so the abort brings no reference to it back. What the
	transaction has put there stays for as long as it runs."
	| pair keeper passed other |
	pair := self class weakArrayAndEnvelope.
	keeper := self actor.
	(keeper request: #receive: with: pair value) value.
	(keeper request: #spoil) value.
	passed := keeper request: #after:passOnTo:thenReach: withArguments: { #overwrittenWeakly. self actor. #passedMeanwhile }.
	other := Array with: #other.
	[ Transaction atomic: [
		pair key at: 1 put: other.
		Checkpoint reach: #overwrittenWeakly.
		Checkpoint await: #passedMeanwhile.
		self assert: other == (pair key at: 1).
		ZeroDivide signal ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: #accepted equals: passed value.
	self assert: (pair key at: 1) isNil
]

{ #category : #'tests - transactions' }
ConformanceUnitHeldOutsideTest >> testAStrayThatATransactionHasPutSomewhere [
	"The transaction has read the stray from a weak reference and put it into an Array of this process, which its
	variables no longer tell. It runs again, and finds the reference cleared."
	| pair place keeper passed rounds |
	pair := self class weakArrayAndEnvelope.
	place := Array new: 1.
	rounds := SharedStorage size: 1 initial: 0.
	keeper := self actor.
	(keeper request: #receive: with: pair value) value.
	(keeper request: #spoil) value.
	passed := keeper request: #after:passOnTo:thenReach: withArguments: { #putAway. self actor. #passedAfterwards }.
	Transaction atomic: [
		place at: 1 put: (pair key at: 1).
		Checkpoint reach: #putAway.
		Checkpoint await: #passedAfterwards.
		rounds at: 1 put: (rounds at: 1) + 1 ].
	self assert: #accepted equals: passed value.
	self assert: (place at: 1) isNil.
	self assert: 1 equals: (rounds at: 1)
]

{ #category : #'tests - actors' }
ConformanceUnitHeldOutsideTest >> testWhatAnActorWasOnlyOffered [
	"This process creates an actor while a dynamic binding of it has the member. The record of the actor keeps the value as
	an offer for the actor's environment until its next turn. Nobody can get it from there, so it holds nothing."
	| pair keeper offered dynamic |
	pair := self class weakArrayAndEnvelope.
	dynamic := DynamicBinding default: nil.
	offered := dynamic value: (pair key at: 1) during: [ self actor ].
	keeper := self actor.
	(keeper request: #receive: with: pair value) value.
	(keeper request: #spoil) value.
	self assert: #accepted equals: (keeper request: #passOnTo: with: self actor) value.
	self assert: (pair key at: 1) isNil.
	self deny: offered isNil
]

{ #category : #'random units' }
ConformanceUnitHeldOutsideTest class >> planFrom: aRandom [
	"What becomes of a unit of ten nodes, whose root lists them all. #links: of each node the two that it refers to, 0 for
	none. Then who has which nodes: this process holds some and has weak references to all, the actor that receives the
	unit spoils some with a reference to its own storage, holds some, and leaves some in the root."
	| some |
	some := [ :one :of | (1 to: 10) asArray select: [ :i | (aRandom nextInt: of) <= one ] ].
	^ Dictionary new
		at: #links put: ((1 to: 10) asArray collect: [ :i |
			{ (aRandom nextInt: 14) - 4 max: 0. (aRandom nextInt: 20) - 10 max: 0 } ]);
		at: #heldHere put: (some value: 1 value: 6);
		at: #spoiled put: (some value: 1 value: 5);
		at: #heldByTheKeeper put: (some value: 1 value: 6);
		at: #inTheRoot put: (some value: 1 value: 4);
		yourself
]

{ #category : #'random units' }
ConformanceUnitHeldOutsideTest class >> build: aPlan in: aRegion [
	"{ the envelope. the nodes that this process holds. a weak array with all of them }."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| nodes weak |
		weak := WeakArray new: 10.
		nodes := aRegion allocateDuring: [ (1 to: 10) asArray collect: [ :i | Array with: i with: nil with: nil with: nil ] ].
		(aPlan at: #links) doWithIndex: [ :pair :i |
			pair doWithIndex: [ :to :k | to = 0 ifFalse: [ (nodes at: i) at: k + 1 put: (nodes at: to) ] ].
			weak at: i put: (nodes at: i) ].
		{ TransferArgument root: nodes unit: (TransferUnit define: aRegion).
			(aPlan at: #heldHere) collect: [ :i | nodes at: i ].
			weak } ]
]

{ #category : #'random units' }
ConformanceUnitHeldOutsideTest class >> reachedIn: aPlan from: numbers [
	"The numbers of the nodes that the given ones lead to, these included."
	| reached pending |
	reached := Set new.
	pending := OrderedCollection withAll: numbers.
	[ pending isEmpty ] whileFalse: [
		| i |
		i := pending removeFirst.
		(i = 0 or: [ reached includes: i ]) ifFalse: [
			reached add: i.
			pending addAll: ((aPlan at: #links) at: i) ] ].
	^ reached
]

{ #category : #'random units' }
ConformanceUnitHeldOutsideTest >> passTheUnitOf: seed [
	"1 if the unit could go on from the actor that had it to another one."
	| plan built keeper outcome reached lost |
	plan := self class planFrom: (Random seed: seed).
	built := self class build: plan in: OwnedRegion create.
	keeper := self actor.
	(keeper request: #receive: with: (built at: 1)) value.
	built at: 1 put: nil.
	(keeper request: #changeByThePlanOf: with: seed) value.
	reached := self class reachedIn: plan from: (plan at: #heldHere) , (plan at: #heldByTheKeeper) , (plan at: #inTheRoot).
	outcome := (keeper request: #passOnTo: with: self actor) value.
	self
		assert: seed -> (((plan at: #spoiled) anySatisfy: [ :i | reached includes: i ]) ifTrue: [ #BoundaryViolation ] ifFalse: [ #accepted ])
		equals: seed -> outcome.
	"A node that nobody holds and that leads to a spoiled one is gone, and every node that somebody holds is there."
	lost := (1 to: 10) asArray select: [ :i |
		(reached includes: i) not and: [
			(self class reachedIn: plan from: { i }) anySatisfy: [ :each | (plan at: #spoiled) includes: each ] ] ].
	1 to: 10 do: [ :i |
		(reached includes: i) ifTrue: [ self deny: ((built at: 3) at: i) isNil description: 'seed ' , seed printString , ': cleared, node ' , i printString ].
		(outcome == #accepted and: [ lost includes: i ])
			ifTrue: [ self assert: ((built at: 3) at: i) isNil description: 'seed ' , seed printString , ': kept, node ' , i printString ] ].
	self assert: (plan at: #heldHere) size equals: (built at: 2) size.
	^ outcome == #accepted ifTrue: [ 1 ] ifFalse: [ 0 ]
]

{ #category : #'random units' }
ConformanceUnitHeldOutsideTest >> testRandomUnitsThatGoOn [
	<conforms: 'F-34.3-285'>
	"Both outcomes come up often."
	| accepted |
	accepted := (1 to: 200) inject: 0 into: [ :sum :seed | sum + (self passTheUnitOf: seed) ].
	self assert: (accepted between: 40 and: 160) description: accepted printString
]

{ #category : #'tests - received regions' }
ConformanceUnitHeldOutsideTest >> testWhatIsFoundAboutAReceivedRegion [
	"An actor has received two regions from this process and sends units of its own, until everybody has been asked who can get
	at something of them. Nothing here leads to the first one. Whatever leads to the second one counts. So what hangs on one of its members is refused
	afterwards, until this process has let go, and accepted if nothing has led there."
	self ways do: [ :way |
		| keeper kept |
		keeper := self actor.
		self class giveARegionTo: keeper keeping: [ :it | nil ].
		kept := Array with: (self class giveARegionTo: keeper keeping: (way value at: 1)).
		self assert: (keeper request: #sendUntilEverybodyIsAskedTo: with: self actor) value.
		kept at: 1 put: ((way value at: 2) value: (kept at: 1)).
		self
			assert: { way key. (kept at: 1) isNil ifTrue: [ #accepted ] ifFalse: [ #BoundaryViolation ] }
			equals: { way key. (keeper request: #sendAUnitWhoseStrayMyMemberHasTo: with: self actor) value }.
		(keeper request: #letGo) value ]
]

{ #category : #'tests - received regions' }
ConformanceUnitHeldOutsideTest >> testWhatAnIdleActorHasOfAReceivedRegion [
	"The actor that had the region before still holds a member, and has no turn while everybody is asked. So the next one can't pass the region
	on once it has spoiled the member, until the first has let go."
	| before after |
	before := self actor.
	after := self actor.
	(before request: #receive:besides: with: (self class regionKeeping: [ :it | nil ] in: (Array new: 1)) with: nil) value.
	self assert: #accepted equals: (before request: #passOnTo: with: after) value.
	self assert: (after request: #sendUntilEverybodyIsAskedTo: with: self actor) value.
	(after request: #spoil) value.
	self assert: #BoundaryViolation equals: (after request: #passOnTo: with: self actor) value.
	(before request: #letGo) value.
	self assert: #accepted equals: (after request: #passOnTo: with: self actor) value
]

{ #category : #'tests - received regions' }
ConformanceUnitHeldOutsideTest >> testWhatATransactionHasOverwrittenOfAReceivedRegion [
	"While everybody is asked, a transaction of this process has overwritten its only reference to the member. It fails, and
	the reference is there again."
	| keeper kept asked |
	keeper := self actor.
	kept := self class giveARegionTo: keeper keeping: [ :it | Array with: it ].
	asked := keeper request: #after:sendUntilEverybodyIsAskedTo:thenReach: withArguments: { #overwrittenRR. self actor. #askedRR }.
	[ Transaction atomic: [
		kept at: 1 put: nil.
		Checkpoint reach: #overwrittenRR.
		Checkpoint await: #askedRR.
		ZeroDivide signal ] ] on: ZeroDivide do: [ :e | e return: nil ].
	self assert: asked value.
	self deny: (kept at: 1) isNil.
	self assert: #BoundaryViolation equals: (keeper request: #sendAUnitWhoseStrayMyMemberHasTo: with: self actor) value
]

{ #category : #support }
ConformanceUnitHeldOutsideTest >> ways [
	^ { #nothing -> { [ :it | nil ]. [ :kept | nil ] }.
		#variable -> { [ :it | it ]. [ :kept | kept ] }.
		#weakReference -> { [ :it | WeakArray with: it ]. [ :kept | kept at: 1 ] }.
		#endedActivation -> {
			[ :it | ConformanceUnitHoldersTest endedActivationWith: it ].
			[ :kept | [ kept tempAt: 1 ] on: InvalidContextOperation do: [ :e | e return: nil ] ] }.
		#resultOfATask -> { [ :it | self class taskWhoseResultHolds: it ]. [ :kept | kept value ] } }
			, ConformanceUnitKeeper waysToAMember
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> taskWhoseResultHolds: anObject [
	"A task of a scope that has ended. It answered an Array of its own, which is this process's now."
	| var task |
	TaskScope run: [ :scope |
		task := scope fork: [ Array new: 1 ].
		scope join.
		task value at: 1 put: anObject ].
	^ task
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> giveARegionTo: anActorReference keeping: aBlock [
	"A region of 20,000 objects. Answer what aBlock has made from its first member; nothing else here leads to it."
	| cell |
	cell := Array new: 1.
	(anActorReference request: #receive: with: (self regionKeeping: aBlock in: cell)) value.
	^ cell at: 1
]

{ #category : #support }
ConformanceUnitHeldOutsideTest class >> regionKeeping: aBlock in: anArray [
	| region root |
	region := OwnedRegion create.
	root := region allocateDuring: [ (1 to: 20000) asArray collect: [ :i | Array with: i ] ].
	anArray at: 1 put: (aBlock value: (root at: 1)).
	^ TransferArgument root: root unit: (TransferUnit define: region)
]
