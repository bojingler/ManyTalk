"Loans of a part of a shared storage outside a transaction (spec §4.14.1, §4.15, §4.16; ADR-018's
amendment on the loans of a part), beyond the rows of §34.3 (ConformanceSharedStorageLoansTest): which
two loans go together and who then reaches which slot, one plan that names a slot twice, a union, a
part that all invocations of an operation read or one after the other writes, a borrower that is
cancelled, a transaction whose slot is lent before it commits, and who may not lend. In accessTo: a
letter stands for each slot: w for who may write it, r for who may read it alone, - for neither."
Class {
	#name : #SharedStorageLoanTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tasks }
SharedStorageLoanTest class >> errorOf: aBlock [
	"#ok, or the class name of the Error that aBlock signals."
	^ [ aBlock value. #ok ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #tasks }
SharedStorageLoanTest class >> accessTo: aStorage [
	"What the running process may do with the slots of aStorage. It writes back what it has read."
	^ (String withAll: ((1 to: aStorage size) collect: [ :i |
		(self errorOf: [ aStorage at: i ]) == #ok
			ifFalse: [ $- ]
			ifTrue: [ (self errorOf: [ aStorage at: i put: (aStorage at: i) ]) == #ok ifTrue: [ $w ] ifFalse: [ $r ] ] ]))
		asSymbol
]

{ #category : #tasks }
SharedStorageLoanTest class >> arriveAt: anInteger of: aFlag [
	Transaction atomic: [ aFlag at: anInteger put: (aFlag at: anInteger) + 1 ]
]

{ #category : #tasks }
SharedStorageLoanTest class >> wait: aFlag at: anInteger for: aCount [
	[ (aFlag at: anInteger) < aCount ] whileTrue: [ Processor yield ]
]

{ #category : #tasks }
SharedStorageLoanTest class >> borrow: aStorage meetingAt: aFlag [
	"A borrower: it holds its loan, tries every slot when all the loans live, and goes when everybody has
	tried. Cells 1 and 3 of aFlag count the borrowers that hold and that have tried."
	| access |
	self arriveAt: 1 of: aFlag.
	self wait: aFlag at: 2 for: 1.
	access := self accessTo: aStorage.
	self arriveAt: 3 of: aFlag.
	self wait: aFlag at: 4 for: 1.
	^ access
]

{ #category : #lending }
SharedStorageLoanTest >> accessTo: aStorage under: requests [
	"Lend by each of requests to a child of its own, and answer what each child and last the manager may
	do with the slots of aStorage while all the loans live; or the name of the error with which a loan
	is refused."
	| flag |
	flag := SharedStorage size: 4 initial: 0.
	^ TaskScope run: [ :scope |
		| children refusal own |
		children := OrderedCollection new.
		refusal := SharedStorageLoanTest errorOf: [
			requests do: [ :each | children add: (scope fork: [ SharedStorageLoanTest borrow: aStorage meetingAt: flag ] under: each) ] ].
		SharedStorageLoanTest wait: flag at: 1 for: children size.
		flag at: 2 put: 1.
		SharedStorageLoanTest wait: flag at: 3 for: children size.
		own := SharedStorageLoanTest accessTo: aStorage.
		flag at: 4 put: 1.
		scope join.
		refusal == #ok
			ifTrue: [ (children collect: [ :each | each value ]) asArray , { own } ]
			ifFalse: [ refusal ] ]
]

{ #category : #tests }
SharedStorageLoanTest >> testWhichLoansGoTogetherAndWhoReachesWhatThen [
	"§4.13.4, §4.15.4, §4.15.5, §4.11.3: two loans go together where they share no slot, or where both are
	read-only; else the second is BorrowConflict. A loan says nothing about a slot that it does not
	cover. After each case nothing is lent."
	| control storage head middle none exclusive readOnly |
	control := SharedStorage managedSize: 4 initial: 0.
	storage := control readWrite.
	head := control registerRangeFrom: 1 length: 2.
	middle := control registerRangeFrom: 3 length: 1.
	none := control registerRangeFrom: 4 length: 0.
	exclusive := [ :footprint | BorrowRequest exclusive: footprint ].
	readOnly := [ :footprint | BorrowRequest readOnly: footprint ].
	{
		{ exclusive value: head. exclusive value: middle. { #'ww-w'. #'--ww'. #'---w' } }.
		{ exclusive value: head. readOnly value: middle. { #wwrw. #'--rw'. #'--rw' } }.
		{ readOnly value: middle. exclusive value: head. { #'--rw'. #wwrw. #'--rw' } }.
		{ readOnly value: head. readOnly value: middle. { #rrrw. #rrrw. #rrrw } }.
		{ readOnly value: head. readOnly value: head. { #rrww. #rrww. #rrww } }.
		{ readOnly value: head. readOnly value: control footprint. { #rrrr. #rrrr. #rrrr } }.
		{ readOnly value: control footprint. readOnly value: head. { #rrrr. #rrrr. #rrrr } }.
		{ exclusive value: none. exclusive value: control footprint. { #'----'. #wwww. #'----' } }.
		{ exclusive value: control footprint. exclusive value: none. { #wwww. #'----'. #'----' } }.
		{ exclusive value: none. exclusive value: none. { #wwww. #wwww. #wwww } }.
		{ exclusive value: head. exclusive value: head. #BorrowConflict }.
		{ exclusive value: head. readOnly value: head. #BorrowConflict }.
		{ readOnly value: head. exclusive value: head. #BorrowConflict }.
		{ exclusive value: head. readOnly value: control footprint. #BorrowConflict }.
		{ readOnly value: head. exclusive value: control footprint. #BorrowConflict }.
		{ readOnly value: control footprint. exclusive value: head. #BorrowConflict }.
		{ exclusive value: control footprint. readOnly value: middle. #BorrowConflict } }
		doWithIndex: [ :each :index |
			self
				assert: { index. each at: 3 }
				equals: { index. self accessTo: storage under: { each at: 1. each at: 2 } }.
			self assert: { index. #wwww } equals: { index. SharedStorageLoanTest accessTo: storage } ].
	self assert: 3 equals: control registeredFootprints size
]

{ #category : #tests }
SharedStorageLoanTest >> testOnePlanDoesNotNameASlotTwice [
	"§4.16.3: overlapping footprints of one mutable partition are InvalidFootprint, and so is one that is
	named twice, an empty one too. An empty one beside the storage overlaps nothing. No child runs."
	| control parts none ran |
	control := SharedStorage managedSize: 3 initial: 0.
	parts := control registerDisjointRanges: #( #(1 1) #(2 2) ).
	none := control registerRangeFrom: 2 length: 0.
	ran := SharedStorage size: 1 initial: 0.
	{
		{ parts first. parts first }.
		{ parts first. control footprint }.
		{ control footprint. parts at: 2 }.
		{ none. none } } do: [ :footprints |
			self
				should: [ #(1 2) parallelDo: [ :i | ran at: 1 put: i ] under: (BorrowRequest exclusiveEach: footprints) ]
				raise: InvalidFootprint ].
	self assert: 0 equals: (ran at: 1).
	#(1 2) parallelDo: [ :i | i = 2 ifTrue: [ ran at: 1 put: i ] ] under: (BorrowRequest exclusiveEach: { none. control footprint }).
	self assert: 2 equals: (ran at: 1)
]

{ #category : #tests }
SharedStorageLoanTest >> testManySlotsAreLentOneToEach [
	"§4.16.3, §20.13.2 outside a transaction: 300 slots, one to each invocation, which reads and writes its
	own. The parts are found by an index, not by comparing them pair by pair."
	| control storage parts answers |
	control := SharedStorage managedSize: 301 initial: 1.
	storage := control readWrite.
	parts := control registerDisjointRanges: ((1 to: 300) collect: [ :i | Array with: i with: 1 ]) asArray.
	answers := (1 to: 300) asArray
		parallelCollect: [ :i | storage at: i put: (storage at: i) + i. storage at: i ]
		under: (BorrowRequest exclusiveEach: parts).
	self assert: ((1 to: 300) collect: [ :i | i + 1 ]) asArray equals: answers asArray.
	self assert: 1 equals: (storage at: 301).
	self assert: ((1 to: 300) allSatisfy: [ :i | (storage at: i) = (i + 1) ])
]

{ #category : #tests }
SharedStorageLoanTest >> testAUnionOfPartsIsLentAndAPartOfItLentOn [
	"§4.13.1, §4.15.2: footprints of one storage that share no slot form a union. Its borrower reaches the
	slots of its parts and lends one part on; the slot comes back to it. While the union is lent none
	of its parts is unregistered (§4.13.5)."
	| control storage parts third union flag answers |
	control := SharedStorage managedSize: 4 initial: 0.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 1) #(2 1) #(4 1) ).
	third := parts at: 3.
	union := FootprintDescriptor unionOf: { parts first. third }.
	self assert: #union equals: union kind.
	self assert: union isValid.
	self assert: union region isNil.
	self assert: { parts first. third } equals: union parts asArray.
	flag := SharedStorage size: 1 initial: 0.
	answers := TaskScope run: [ :scope |
		| holder refusal own |
		holder := scope
			fork: [
				| before during after |
				before := SharedStorageLoanTest accessTo: storage.
				during := TaskScope run: [ :inner |
					| met child lender |
					met := SharedStorage size: 4 initial: 0.
					child := inner
						fork: [ SharedStorageLoanTest borrow: storage meetingAt: met ]
						under: (BorrowRequest exclusive: third).
					SharedStorageLoanTest wait: met at: 1 for: 1.
					met at: 2 put: 1.
					SharedStorageLoanTest wait: met at: 3 for: 1.
					lender := SharedStorageLoanTest accessTo: storage.
					met at: 4 put: 1.
					inner join.
					{ child value. lender } ].
				after := SharedStorageLoanTest accessTo: storage.
				flag at: 1 put: 1.
				SharedStorageLoanTest wait: flag at: 1 for: 2.
				({ before } , during , { after }) asReadOnlyCopy ]
			under: (BorrowRequest exclusive: union delegation: #partition).
		SharedStorageLoanTest wait: flag at: 1 for: 1.
		refusal := SharedStorageLoanTest errorOf: [ control unregister: third ].
		own := SharedStorageLoanTest accessTo: storage.
		flag at: 1 put: 2.
		scope join.
		{ holder value asArray. refusal. own } ].
	self assert: { #wwww. #'-www'. #'www-'. #wwww } equals: answers first.
	self assert: #BorrowConflict equals: (answers at: 2).
	self assert: #'-ww-' equals: (answers at: 3).
	control unregister: third.
	self deny: union isValid
]

{ #category : #tests }
SharedStorageLoanTest >> testWhatFormsNoUnion [
	"§4.13.1: footprints of two storages, of a storage and a region, and two that share a slot."
	| control other region part array range |
	control := SharedStorage managedSize: 3 initial: 0.
	other := SharedStorage managedSize: 3 initial: 0.
	part := control registerRangeFrom: 1 length: 1.
	region := OwnedRegion create.
	array := region allocateDuring: [ Array new: 2 ].
	range := region registerRangeOf: array from: 1 length: 1.
	{
		{ part. other registerRangeFrom: 2 length: 1 }.
		{ part. other registerRangeFrom: 1 length: 0 }.
		{ part. range }.
		{ range. part }.
		{ part. control footprint }.
		{ part. part } } do: [ :each | self should: [ FootprintDescriptor unionOf: each ] raise: InvalidFootprint ].
	self assert: (FootprintDescriptor unionOf: { part. control registerRangeFrom: 1 length: 0 }) isValid
]

{ #category : #tests }
SharedStorageLoanTest >> testAllInvocationsReadOnePartAndOneAfterTheOtherWritesIt [
	"§4.16.4: a read-only part is one grant for all invocations. A sequential one is granted to one
	invocation after the other, so that none misses what another has written, and the slot beside it stays
	everybody's."
	| control storage part var answers |
	control := SharedStorage managedSize: 2 initial: 3.
	storage := control readWrite.
	part := control registerRangeFrom: 1 length: 1.
	answers := #(1 2 3 4)
		parallelCollect: [ :i | (SharedStorageLoanTest accessTo: storage) , (storage at: 1) printString ]
		under: (BorrowRequest readOnly: part).
	self assert: #('rw3' 'rw3' 'rw3' 'rw3') asArray equals: answers asArray.
	answers := (1 to: 20) asArray
		parallelCollect: [ :i |
			| before |
			before := storage at: 1.
			Processor yield.
			storage at: 1 put: before + i.
			SharedStorageLoanTest accessTo: storage ]
		under: (BorrowRequest sequential: part).
	self assert: (answers allSatisfy: [ :each | each == #ww ]).
	self assert: 213 equals: (storage at: 1).
	self assert: #ww equals: (SharedStorageLoanTest accessTo: storage)
]

{ #category : #tests }
SharedStorageLoanTest >> testACancelledBorrowerGivesItsPartBack [
	"§4.16.2: the end of a borrower returns its loan however it ends."
	| control storage part flag |
	control := SharedStorage managedSize: 2 initial: 0.
	storage := control readWrite.
	part := control registerRangeFrom: 2 length: 1.
	flag := SharedStorage size: 1 initial: 0.
	self
		should: [
			TaskScope run: [ :scope |
				scope
					fork: [ storage at: 2 put: #kept. flag at: 1 put: 1. [ true ] whileTrue: [ Processor yield ] ]
					under: (BorrowRequest exclusive: part).
				SharedStorageLoanTest wait: flag at: 1 for: 1.
				flag at: 1 put: (SharedStorageLoanTest accessTo: storage).
				Error signal: 'the scope fails and cancels its child' ] ]
		raise: Error.
	self assert: #'w-' equals: (flag at: 1).
	self assert: #ww equals: (SharedStorageLoanTest accessTo: storage).
	self assert: #kept equals: (storage at: 2)
]

{ #category : #tests }
SharedStorageLoanTest >> testATransactionMeetsALoanThatCameBeforeItCommitted [
	"§3.4.1, §4.14.2, §4.15.6: a transaction has written a slot, and a loan of the slot is accepted before
	it commits. It publishes nothing under the loan: it begins again and meets AccessSuspended. So does
	one that has read the slot and written elsewhere, under an exclusive loan; a read-only one leaves
	what it has read as it was. One that has written another slot of the storage commits."
	| control storage other parts |
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	other := SharedStorage size: 1 initial: 0.
	parts := control registerDisjointRanges: #( #(1 1) #(2 1) ).
	#(#exclusive: #readOnly:) doWithIndex: [ :mode :round |
		| flag accessed lent tasks answers |
		flag := SharedStorage size: 1 initial: 0.
		accessed := ('accessed' , round printString) asSymbol.
		lent := ('lent' , round printString) asSymbol.
		tasks := {
			[ SharedStorageLoanTest inTransaction: [ storage at: 1 put: #lost ] passing: accessed until: lent ].
			[ SharedStorageLoanTest inTransaction: [ other at: 1 put: (storage at: 1) + round ] passing: accessed until: lent ].
			[ SharedStorageLoanTest inTransaction: [ storage at: 3 put: round ] passing: accessed until: lent ] }
			collect: [ :each | Task execute: each ].
		self waitForArrivals: 3 at: accessed.
		answers := TaskScope run: [ :scope |
			| seen |
			scope
				fork: [ storage at: 1. SharedStorageLoanTest wait: flag at: 1 for: 1 ]
				under: (BorrowRequest perform: mode with: parts first).
			Checkpoint reach: lent.
			seen := tasks collect: [ :each | each observation value ].
			flag at: 1 put: 1.
			scope join.
			seen ].
		self
			assert: { mode. { #AccessSuspended. mode == #readOnly: ifTrue: [ #ok ] ifFalse: [ #AccessSuspended ]. #ok } }
			equals: { mode. answers }.
		self assert: { mode. 0. round } equals: { mode. storage at: 1. storage at: 3 } ].
	self assert: 2 equals: (other at: 1)
]

{ #category : #tasks }
SharedStorageLoanTest class >> inTransaction: aBlock passing: aSymbol until: anotherSymbol [
	"Evaluate aBlock in a transaction whose attempts pass aSymbol after it and end when anotherSymbol
	has been reached. Answer the name of the error that aBlock signals in the attempt that commits, or
	#ok."
	^ Transaction atomic: [
		| answer |
		answer := self errorOf: aBlock.
		Checkpoint reach: aSymbol.
		[ RuntimeDiagnostics checkpointTrace includes: anotherSymbol ] whileFalse: [ Processor yield ].
		answer ]
]

{ #category : #lending }
SharedStorageLoanTest >> waitForArrivals: anInteger at: aSymbol [
	[ (RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]) < anInteger ]
		whileTrue: [ Processor yield ]
]

{ #category : #tasks }
SharedStorageLoanTest class >> count: aNumber in: aStorage beginningAt: anInteger [
	"Raise the first four slots of aStorage in turn, each time in a transaction, aNumber times in all, and
	the slot that nobody lends each time without one. Answer how often each of the four was raised: not
	where a loan suspended it."
	| raised |
	raised := Array new: 4 withAll: 0.
	(1 to: aNumber) do: [ :k |
		| slot |
		slot := anInteger + k \\ 4 + 1.
		([ Transaction atomic: [ aStorage at: slot put: (aStorage at: slot) + 1 ]. true ]
			on: AccessSuspended
			do: [ :e | e return: false ]) ifTrue: [ raised at: slot put: (raised at: slot) + 1 ].
		aStorage at: 4 + anInteger put: k ].
	^ raised asReadOnlyCopy
]

{ #category : #tests }
SharedStorageLoanTest >> testLoansBesideWritersLoseNothing [
	"§3.4, §4.15.4, §4.15.5: three tasks raise four slots in transactions while single slots and pairs of
	them are lent, by turns to a writer, which raises its slot in several steps, and to a reader, which
	finds it unchanged. Every raise that was made is there in the end, and a slot beside them that each
	task writes without a transaction has its last value."
	| control storage parts tasks lent raised |
	control := SharedStorage managedSize: 7 initial: 0.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 1) #(2 1) #(3 1) #(4 1) ).
	lent := Array new: 4 withAll: 0.
	tasks := (1 to: 3) collect: [ :each | Task execute: [ SharedStorageLoanTest count: 120 in: storage beginningAt: each ] ].
	(1 to: 30) do: [ :round |
		| slots read stable |
		slots := { round \\ 4 + 1. round + 1 + (round // 4 \\ 3) \\ 4 + 1 }.
		slots asSet size = 2 ifTrue: [
			slots
				parallelDo: [ :slot |
					1 to: 3 do: [ :k |
						| before |
						before := storage at: slot.
						Processor yield.
						storage at: slot put: before + 1 ] ]
				under: (BorrowRequest exclusiveEach: (slots collect: [ :slot | parts at: slot ])).
			slots do: [ :slot | lent at: slot put: (lent at: slot) + 3 ] ].
		read := slots first.
		stable := #(1 2)
			parallelCollect: [ :i |
				| before |
				before := storage at: read.
				Processor yield.
				before = (storage at: read) ]
			under: (BorrowRequest readOnly: (parts at: read)).
		self assert: (stable allSatisfy: [ :each | each ]) ].
	raised := tasks collect: [ :each | each observation value ].
	self
		assert: ((1 to: 4) collect: [ :i | raised inject: (lent at: i) into: [ :sum :each | sum + (each at: i) ] ]) asArray
		equals: ((1 to: 4) collect: [ :i | storage at: i ]) asArray.
	self assert: #(120 120 120) asArray equals: ((5 to: 7) collect: [ :i | storage at: i ]) asArray
]

{ #category : #lending }
SharedStorageLoanTest >> isWaiting: aString [
	"Whether a live process named aString is parked on an access."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == #access ] ] ]
]

{ #category : #tests }
SharedStorageLoanTest >> testAWaitingAccessInATransactionWaitsForItsOwnSlotAlone [
	"§4.14.2, 'Waiting accesses inside a transaction': a transaction waits for a slot that is lent. The
	return of a loan beside it ends no wait, and a waiting access to a slot that nobody has lent
	proceeds at once. When its own slot has come back the transaction commits."
	| control storage parts flags var waiter |
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 1) #(2 1) ).
	flags := { SharedStorage size: 2 initial: 0. SharedStorage size: 2 initial: 0 }.
	TaskScope run: [ :scope |
		| held |
		held := (1 to: 2) collect: [ :i |
			| flag |
			flag := flags at: i.
			scope
				fork: [ flag at: 1 put: 1. SharedStorageLoanTest wait: flag at: 2 for: 1 ]
				under: (BorrowRequest exclusive: (parts at: i)) ].
		flags do: [ :flag | SharedStorageLoanTest wait: flag at: 1 for: 1 ].
		waiter := Task execute: [
			Processor activeProcess name: 'waitsForSlot1'.
			Transaction atomic: [ storage awaitAt: 1 put: (storage awaitAt: 3) + 1. storage awaitAt: 1 ] ].
		[ self isWaiting: 'waitsForSlot1' ] whileFalse: [ Processor yield ].
		(flags at: 2) at: 2 put: 1.
		(held at: 2) value.
		storage at: 2 put: #back.
		100 timesRepeat: [ Processor yield ].
		self assert: (self isWaiting: 'waitsForSlot1').
		(flags at: 1) at: 2 put: 1.
		self assert: 1 equals: waiter observation value.
		scope join ].
	self assert: { 1. #back. 0 } equals: ((1 to: 3) collect: [ :i | storage at: i ]) asArray
]

{ #category : #tests }
SharedStorageLoanTest >> testWhoMayNotLendAPart [
	"§4.15.2: the manager lends, and the holder of a loan that permits it. A shared reference and a
	descriptor give nobody the right. An unregistered part is lent no more (§4.13.5). Within a
	transaction the storage is lent as a whole (§20.13.2)."
	| control storage part var answers |
	control := SharedStorage managedSize: 2 initial: 0.
	storage := control readWrite.
	part := control registerRangeFrom: 1 length: 1.
	answers := TaskScope run: [ :scope |
		(scope fork: [
			{
				BorrowRequest exclusive: part.
				BorrowRequest readOnly: part } collect: [ :each |
					TaskScope run: [ :inner | SharedStorageLoanTest errorOf: [ inner fork: [ 1 ] under: each ] ] ] ]) value ].
	self assert: { #OwnershipError. #OwnershipError } equals: answers asArray.
	"A holder lends no more than it has, and nothing without the right to."
	#(#partition #readOnly #none) with: #(#(ok ok OwnershipError) #(OwnershipError ok OwnershipError) #(OwnershipError OwnershipError OwnershipError)) do: [ :delegation :expected |
		| other |
		other := control registerRangeFrom: 2 length: 1.
		answers := TaskScope run: [ :scope |
			(scope
				fork: [
					({ BorrowRequest exclusive: part. BorrowRequest readOnly: part. BorrowRequest readOnly: other } collect: [ :each |
						TaskScope run: [ :inner | SharedStorageLoanTest errorOf: [ inner fork: [ 1 ] under: each. inner join ] ] ])
						asReadOnlyCopy ]
				under: (BorrowRequest exclusive: part delegation: delegation)) value ].
		control unregister: other.
		self assert: { delegation. expected asArray } equals: { delegation. answers asArray } ].
	self assert: 'outside a transaction' equals: (Transaction atomic: [
		[ #(1) parallelDo: [ :i | storage at: i put: 7 ] under: (BorrowRequest exclusiveEach: { part }). 'lent' ]
			on: InvalidFootprint
			do: [ :e | e return: ((e messageText includesSubstring: 'outside a transaction only') ifTrue: [ 'outside a transaction' ] ifFalse: [ e messageText ]) ] ]).
	self assert: 0 equals: (storage at: 1).
	control unregister: part.
	self should: [ #(1) parallelDo: [ :i | i ] under: (BorrowRequest exclusiveEach: { part }) ] raise: InvalidFootprint
]

{ #category : #tests }
SharedStorageLoanTest >> testALeaseOverAPartSaysSoToTheDiagnostics [
	"RuntimeDiagnostics leases (§31): the lease of a part is one over a range, and it has no region."
	| control part rows |
	control := SharedStorage managedSize: 2 initial: 0.
	part := control registerRangeFrom: 1 length: 1.
	rows := TaskScope run: [ :scope |
		| child |
		child := scope fork: [ RuntimeDiagnostics leases ] under: (BorrowRequest readOnly: part).
		scope join.
		child value ].
	self assert: (rows anySatisfy: [ :row | (row at: 1) == #readOnly and: [ (row at: 6) == #range and: [ (row at: 8) isNil ] ] ])
]
