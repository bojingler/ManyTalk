"Loans of a part of a shared storage within a transaction (spec §4.14.1, §4.16.5, §4.16.6, §20.13; the
amendments of ADR-018 and ADR-020 on the loans of a part), beside the counterexample of §20.13.2
(ConformanceAuthorityPlanTest) and F-34.3-428 (ConformanceLocalGrantTest): what each member reaches, in
input order and one after the other, what an abort and a retry leave, a slot lent on from an ordinary
loan, and who waits for whom: an access outside the transaction, another transaction's loan, or a
transaction at its retry point, for its own slots alone. As in SharedStorageLoanTest, whose accessTo: tells it, a letter stands for each slot: w
for who may write it, r for who may read it alone, - for neither.

A member waits by yields for what others are to do. Where a loan or an access waited for somebody at
another slot, two would wait for each other, and the test would never end."
Class {
	#name : #SharedStorageLocalLoanTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #waiting }
SharedStorageLocalLoanTest class >> waitUntil: aBlock [
	[ aBlock value ] whileFalse: [ Processor yield ]
]

{ #category : #waiting }
SharedStorageLocalLoanTest class >> waitForNote: aSymbol [
	self waitUntil: [ RuntimeDiagnostics checkpointTrace includes: aSymbol ]
]

{ #category : #waiting }
SharedStorageLocalLoanTest class >> waitForWaitOf: aString [
	"Until the process named aString waits for an access, or is held where it begins to."
	self waitUntil: [
		RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ #(access checkpoint) includes: (row at: 5) ] ] ] ]
]

{ #category : #waiting }
SharedStorageLocalLoanTest class >> waitForTheLender [
	"Until the process named 'lender' waits for an access, as at its retry point, or has lent again."
	self waitUntil: [
		(RuntimeDiagnostics checkpointTrace includes: #lentAgain) or: [
			RuntimeDiagnostics processes anySatisfy: [ :row |
				(row at: 2) = 'lender' and: [ (row at: 4) == #waiting and: [ (row at: 5) == #access ] ] ] ] ]
]

{ #category : #tasks }
SharedStorageLocalLoanTest class >> named: aString after: aSymbol do: aBlock [
	"A task named aString: when aSymbol has been passed, evaluate aBlock and pass the symbol of its name."
	Processor activeProcess name: aString.
	self waitForNote: aSymbol.
	aBlock value.
	Checkpoint reach: aString asSymbol.
	^ aString
]

{ #category : #tasks }
SharedStorageLocalLoanTest class >> lend: requests for: aBlock [
	"A transaction that lends by requests, one to each member, and has each member evaluate aBlock with
	its number."
	^ Transaction atomic: [ (1 to: requests size) asArray parallelCollect: aBlock under: (BorrowRequest exclusiveEach: requests) ]
]

{ #category : #running }
SharedStorageLocalLoanTest >> transactionLocalLoans [
	^ RuntimeDiagnostics leases count: [ :row | (row at: 2) == #transactionLocal ]
]

{ #category : #tests }
SharedStorageLocalLoanTest >> testEachMemberReachesItsSlotAndWhatNobodyHas [
	"§20.13.1, §4.16.5: a member meets the loans of those after it and none of those before it, whose loans
	have returned and whose writes it reads. The slot that nobody has lent is everybody's. A read-only
	part is all members' to read and nobody's to write, the transaction's own neither."
	| control storage parts var answers |
	control := SharedStorage managedSize: 4 initial: 0.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 1) #(2 1) #(3 1) ).
	answers := SharedStorageLocalLoanTest lend: parts for: [ :i |
		| access |
		access := SharedStorageLoanTest accessTo: storage.
		storage at: i put: (i = 1 ifTrue: [ 1 ] ifFalse: [ (storage at: i - 1) + 1 ]).
		access ].
	self assert: #(#'w--w' #'ww-w' #wwww) asArray equals: answers asArray.
	self assert: #(1 2 3 0) asArray equals: ((1 to: 4) collect: [ :i | storage at: i ]) asArray.
	answers := Transaction atomic: [
		| members |
		members := #(1 2)
			parallelCollect: [ :i | SharedStorageLoanTest accessTo: storage ]
			under: (BorrowRequest readOnly: (parts at: 2)).
		members , { SharedStorageLoanTest accessTo: storage } ].
	self assert: #(wrww wrww wwww) asArray equals: answers asArray.
	self assert: 0 equals: self transactionLocalLoans
]

{ #category : #tests }
SharedStorageLocalLoanTest >> testAUnionAndASequentialPart [
	"§4.13.1, §4.16.4, §4.16.5: a union of two parts is one loan; a sequential part is each member's in turn,
	and none misses what the one before it has written."
	| control storage parts union |
	control := SharedStorage managedSize: 5 initial: 0.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 1) #(3 1) #(4 2) ).
	union := FootprintDescriptor unionOf: { parts at: 1. parts at: 2 }.
	self
		assert: #(#'www--' #wwwww) asArray
		equals: (Transaction atomic: [
			#(1 2)
				parallelCollect: [ :i | (SharedStorageLoanTest accessTo: storage) ]
				under: (BorrowRequest exclusiveEach: { union. control registeredFootprints last }) ]) asArray.
	Transaction atomic: [
		(1 to: 9) asArray
			parallelDo: [ :i | storage at: 5 put: (storage at: 5) * 10 + i ]
			under: (BorrowRequest sequential: (parts at: 3)) ].
	self assert: 123456789 equals: (storage at: 5).
	self assert: #wwwww equals: (SharedStorageLoanTest accessTo: storage).
	self assert: 0 equals: self transactionLocalLoans
]

{ #category : #tests }
SharedStorageLocalLoanTest >> testAnAbortAndARetryGiveThePartsBack [
	"§4.11.6, §4.16.5: whatever ends an attempt returns its loans and takes back what was written under
	them: an abort for good, a retry before the next attempt lends the same parts again."
	| control storage parts other script |
	control := SharedStorage managedSize: 3 initial: #before.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 1) #(2 1) ).
	self
		should: [
			SharedStorageLocalLoanTest lend: parts for: [ :i |
				storage at: i put: #lost.
				i = 2 ifTrue: [ Error signal: 'the last member fails' ] ] ]
		raise: Error.
	self assert: #(before before before) asArray equals: ((1 to: 3) collect: [ :i | storage at: i ]) asArray.
	self assert: #www equals: (SharedStorageLoanTest accessTo: storage).
	self assert: 0 equals: self transactionLocalLoans.
	other := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #aRetryLendsAgain.
	script checkpoint: #partsLent for: 'lender' occurrence: 1.
	script checkpoint: #published for: 'publisher' occurrence: 1.
	script order: #published before: #partsLent.
	self runSchedule: script during: [
		| publisher |
		publisher := Task execute: [
			Processor activeProcess name: 'publisher'.
			other at: 1 put: 1.
			Checkpoint reach: #published ].
		Processor activeProcess name: 'lender'.
		Transaction atomic: [
			| read |
			read := other at: 1.
			#(1 2) parallelDo: [ :i | storage at: i put: i * 10 + read ] under: (BorrowRequest exclusiveEach: parts).
			Checkpoint reach: #partsLent.
			other at: 1 put: read + 1 ].
		publisher observation value ].
	self assert: 2 equals: (other at: 1).
	self assert: #(11 21 before) asArray equals: ((1 to: 3) collect: [ :i | storage at: i ]) asArray.
	self assert: 0 equals: self transactionLocalLoans
]

{ #category : #tests }
SharedStorageLocalLoanTest >> testAHolderLendsPartsOnWithinATransaction [
	"§4.15.2, §4.16.5: the holder of an ordinary loan of the whole storage lends two slots of it on within a
	transaction. Each member reaches its slot alone: the slot beside them is the holder's, and so is one
	that has come back. A stranger is refused all the time, for the ordinary loan is the reason, also
	between the return of the parts and that of the whole. An abort gives the holder back what it had."
	| control storage one two answers |
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	one := control registerRangeFrom: 1 length: 1.
	two := control registerRangeFrom: 2 length: 1.
	answers := TaskScope run: [ :scope |
		| child |
		child := scope
			fork: [
				| kept |
				kept := SharedStorageLocalLoanTest lend: { one. two } for: [ :i |
					| access |
					access := SharedStorageLoanTest accessTo: storage.
					Checkpoint reach: #partLentOn.
					SharedStorageLocalLoanTest waitForNote: #strangerTried.
					storage at: i put: i.
					access ].
				[ SharedStorageLocalLoanTest lend: { one. two } for: [ :i | storage at: i put: #lost. Error signal: 'no' ] ]
					on: Error
					do: [ :e | e return: nil ].
				Checkpoint reach: #partsReturned.
				SharedStorageLocalLoanTest waitForNote: #strangerTriedAgain.
				{ kept asArray asReadOnlyCopy. SharedStorageLoanTest accessTo: storage. storage at: 1. storage at: 2 } asReadOnlyCopy ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition).
		SharedStorageLocalLoanTest waitForNote: #partLentOn.
		self assert: #'---' equals: (SharedStorageLoanTest accessTo: storage).
		Checkpoint reach: #strangerTried.
		SharedStorageLocalLoanTest waitForNote: #partsReturned.
		self assert: #'---' equals: (SharedStorageLoanTest accessTo: storage).
		Checkpoint reach: #strangerTriedAgain.
		child value ].
	self assert: #(#'w--' #'-w-') asArray equals: answers first asArray.
	self assert: { #www. 1. 2 } equals: (answers copyFrom: 2 to: 4) asArray.
	self assert: #www equals: (SharedStorageLoanTest accessTo: storage)
]

{ #category : #tests }
SharedStorageLocalLoanTest >> testAStrangerWaitsForTheLoanOfItsOwnSlotAlone [
	"§4.16.6: while a member holds slot 1, an access to slot 1 from outside waits. A write to slot 2 and a
	transaction that reads it and writes slot 3 go on at once: the member goes on only when both are done."
	| control storage part tasks waited |
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	part := control registerRangeFrom: 1 length: 1.
	tasks := {
		[ SharedStorageLocalLoanTest named: 'waiting' after: #slotLent do: [ storage at: 1 ] ].
		[ SharedStorageLocalLoanTest named: 'beside' after: #slotLent do: [ storage at: 2 put: #beside ] ].
		[ SharedStorageLocalLoanTest named: 'transaction' after: #beside do: [
			Transaction atomic: [ storage at: 3 put: (storage at: 2) ] ] ] }
		collect: [ :each | Task execute: each ].
	waited := SharedStorageLocalLoanTest lend: { part } for: [ :i |
		Checkpoint reach: #slotLent.
		SharedStorageLocalLoanTest waitForNote: #transaction.
		SharedStorageLocalLoanTest waitForWaitOf: 'waiting'.
		storage at: 1 put: 5.
		(RuntimeDiagnostics checkpointTrace includes: #waiting) not ].
	self assert: waited first.
	tasks do: [ :each | each observation value ].
	self assert: #(5 beside beside) asArray equals: ((1 to: 3) collect: [ :i | storage at: i ]) asArray
]

{ #category : #tests }
SharedStorageLocalLoanTest >> testAWaitingAccessHoldsBackTheLoansOfItsOwnSlotAlone [
	"§4.16.6 'Progress': whoever has waited for slot 1 goes before the next transaction that lends slot 1,
	and nobody else has to wait for it. The processes named 'first' and 'third' wait for the loans of slots
	1 and 3, and a script holds 'first' before its write and 'third' where it parks. A transaction lends
	slot 2 meanwhile. The next one, over slot 2 and then slot 1, waits until 'first' has written, and not for
	'third', which goes on only after it."
	| control storage parts script |
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 1) #(2 1) #(3 1) ).
	script := ScheduleScript named: #theLoansOfItsOwnSlot.
	script checkpoint: #awaitBeforeAccess for: 'first' occurrence: 1.
	script checkpoint: #awaitParked for: 'third' occurrence: 1.
	script checkpoint: #lenderWaits for: 'watcher' occurrence: 1.
	script checkpoint: #firstLentAgain for: 'lender' occurrence: 1.
	script order: #lenderWaits before: #awaitBeforeAccess.
	script order: #firstLentAgain before: #awaitParked.
	self runSchedule: script during: [
		| tasks |
		Processor activeProcess name: 'lender'.
		tasks := {
			[ SharedStorageLocalLoanTest named: 'first' after: #lent do: [ storage at: 1 put: #first ] ].
			[ SharedStorageLocalLoanTest named: 'third' after: #lent do: [ storage at: 3 put: #third ] ].
			[ SharedStorageLocalLoanTest named: 'watching' after: #secondLent do: [
				Processor activeProcess name: 'watcher'.
				SharedStorageLocalLoanTest waitForWaitOf: 'lender'.
				Checkpoint reach: #lenderWaits ] ] }
			collect: [ :each | Task execute: each ].
		SharedStorageLocalLoanTest lend: { parts first. parts last } for: [ :i |
			Checkpoint reach: #lent.
			SharedStorageLocalLoanTest waitForWaitOf: 'first'.
			SharedStorageLocalLoanTest waitForWaitOf: 'third' ].
		SharedStorageLocalLoanTest lend: { parts at: 2 } for: [ :i | storage at: 2 put: #second ].
		Checkpoint reach: #secondLent.
		SharedStorageLocalLoanTest lend: { parts at: 2. parts first } for: [ :i |
			i = 2 ifTrue: [ storage at: 1 put: { storage at: 1. #again } asReadOnlyCopy ] ].
		Checkpoint reach: #firstLentAgain.
		tasks do: [ :each | each observation value ] ].
	self assert: #(first again second third) asArray equals: (storage at: 1) , { storage at: 2. storage at: 3 }
]

{ #category : #'tests - a doomed member' }
SharedStorageLocalLoanTest class >> doomTheLenderOver: aStorage [
	"A transaction that began before the lender's. It writes slot 3, which the lender has lent with the
	whole storage, so it waits, and being the older one it dooms the member that would lend on. It ends
	only when the lender waits at its retry point."
	Processor activeProcess name: 'older'.
	Transaction atomic: [
		| seen |
		seen := aStorage at: 3.
		Checkpoint reach: #olderBegun.
		self waitForNote: #wholeLent.
		aStorage at: 3 put: seen + 1.
		self waitForTheLender ].
	Checkpoint reach: #olderGone
]

{ #category : #'tests - a doomed member' }
SharedStorageLocalLoanTest class >> lend: aWhole andOn: aPart of: aStorage [
	"The lender's transaction: a member has aWhole and lends aPart on, to one invocation after the other.
	Between the two, the older transaction and an access begin to wait for the whole. After that attempt
	the transaction lends aPart alone. Answer how many attempts there were."
	Transaction atomic: [
		Checkpoint reach: #attempt.
		(RuntimeDiagnostics checkpointTrace includes: #wholeLent)
			ifTrue: [ #(1 2) parallelDo: [ :i | aStorage at: 1 put: i ] under: (BorrowRequest sequential: aPart) ]
			ifFalse: [
				#(1)
					parallelDo: [ :each |
						#(1 2)
							parallelDo: [ :i |
								i = 1 ifTrue: [
									Checkpoint reach: #wholeLent.
									self waitForWaitOf: 'older'.
									self waitForWaitOf: 'access' ].
								aStorage at: 1 put: i ]
							under: (BorrowRequest sequential: aPart) ]
					under: (BorrowRequest mode: #exclusive footprint: { aWhole } delegation: #partition assignment: #each) ] ].
	Checkpoint reach: #lentAgain.
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == #attempt ]
]

{ #category : #'tests - a doomed member' }
SharedStorageLocalLoanTest >> attemptsBesideAnAccessTo: slot heldUntil: aSymbol by: aString [
	"How many attempts the lender makes while an access to slot stays in the count of those who wait: a
	script holds it before it is performed, until the process named aString passes aSymbol."
	| control storage part script var tasks var attempts |
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	part := control registerRangeFrom: 1 length: 1.
	script := ScheduleScript named: #aDoomedMember.
	script checkpoint: #awaitBeforeAccess for: 'access' occurrence: 1.
	script checkpoint: aSymbol for: aString occurrence: 1.
	script order: aSymbol before: #awaitBeforeAccess.
	self runSchedule: script during: [
		Processor activeProcess name: 'lender'.
		tasks := {
			[ SharedStorageLocalLoanTest doomTheLenderOver: storage ].
			[ SharedStorageLocalLoanTest named: 'access' after: #wholeLent do: [ storage at: slot put: 7 ] ].
			[ SharedStorageLocalLoanTest named: 'watching' after: #olderGone do: [
				Processor activeProcess name: 'watcher'.
				SharedStorageLocalLoanTest waitForTheLender.
				Checkpoint reach: #lenderWaits ] ] }
			collect: [ :each | Task execute: each ].
		SharedStorageLocalLoanTest waitForNote: #olderBegun.
		attempts := SharedStorageLocalLoanTest lend: control footprint andOn: part of: storage.
		tasks do: [ :each | each observation value ] ].
	self assert: 1 equals: (storage at: 3).
	^ attempts
]

{ #category : #'tests - a doomed member' }
SharedStorageLocalLoanTest >> testADoomedMemberWaitsForTheSlotsOfItsPlanAlone [
	"§4.16.6 'Progress': a member that an older transaction dooms names what its plan lends, and its
	transaction waits for that at the retry point, also when the older one is gone and an access is left.
	One to slot 2 goes on only after the lender, which doesn't wait for it. One to slot 1 comes first, and
	the lender loses no further attempt to it."
	self assert: 2 equals: (self attemptsBesideAnAccessTo: 2 heldUntil: #lentAgain by: 'lender').
	self assert: 2 equals: (self attemptsBesideAnAccessTo: 1 heldUntil: #lenderWaits by: 'watcher')
]
