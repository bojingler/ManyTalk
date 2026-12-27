"The rows of §34.3 on lending a part of a shared storage (spec §4.14.1, §4.15, §4.16.3; ADR-018's
amendment on the loans of a part): two slots lent to two children, a slot that nobody has lent, a
slot lent on by the holder of the whole storage, the waiting order beside a loan that lives on, and
the registration of ranges and their end while one of them is lent. The children and the tasks meet
through the cells of flags; faultOf: names what an access signals."
Class {
	#name : #ConformanceSharedStorageLoansTest,
	#superclass : #ConformanceSharedAccessCase,
	#category : 'Conformance-SharedAccess'
}

{ #category : #tasks }
ConformanceSharedStorageLoansTest class >> child: anInteger of: aStorage meetingAt: aFlag [
	"One of the two children that hold a slot each: write and read the slot, meet the other one, and
	answer the slot's value and what a read and a write of the other slot signal while both live."
	| other mine |
	other := 3 - anInteger.
	aStorage at: anInteger put: anInteger * 10.
	mine := aStorage at: anInteger.
	aFlag at: anInteger put: 1.
	[ (aFlag at: other) = 1 ] whileFalse: [ Processor yield ].
	^ {
		mine.
		ConformanceSharedAccessCase faultOf: [ aStorage at: other ].
		ConformanceSharedAccessCase faultOf: [ aStorage at: other put: 0 ].
		self left: anInteger at: aFlag }
]

{ #category : #tasks }
ConformanceSharedStorageLoansTest class >> left: anInteger at: aFlag [
	"The child has tried the other slot; it lives until the other one has, too."
	aFlag at: anInteger + 2 put: 1.
	[ (aFlag at: 5 - anInteger) = 1 ] whileFalse: [ Processor yield ].
	^ #together
]

{ #category : #tasks }
ConformanceSharedStorageLoansTest class >> hold: aFlag until: anInteger [
	"Tell in cell 1 that the borrow is held, and hold it until cell 2 is at least anInteger."
	aFlag at: 1 put: (aFlag at: 1) + 1.
	[ (aFlag at: 2) < anInteger ] whileTrue: [ Processor yield ]
]

{ #category : #tests }
ConformanceSharedStorageLoansTest >> testEachChildOfADisjointPlanReachesItsOwnSlotAlone [
	<conforms: 'F-34.3-854'>
	| control storage parts flag answers |
	"§34.3 'a disjoint-borrow plan outside a transaction that lends two slots of one shared storage
	exclusively to two children' (§4.16.3, §4.15.4): each child reads and writes its own slot. While
	both live, each one's read and write of the other slot signal AccessSuspended: its lease says
	nothing about that slot. Afterwards the manager finds both values, and nothing is lent."
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 1) #(2 1) ).
	flag := SharedStorage size: 4 initial: 0.
	answers := TaskScope run: [ :scope |
		| children |
		children := scope
			forkAll: {
				[ (ConformanceSharedStorageLoansTest child: 1 of: storage meetingAt: flag) asReadOnlyCopy ].
				[ (ConformanceSharedStorageLoansTest child: 2 of: storage meetingAt: flag) asReadOnlyCopy ] }
			under: (BorrowRequest exclusiveEach: parts).
		scope join.
		children collect: [ :each | each value asArray ] ].
	self assert: { 10. #AccessSuspended. #AccessSuspended. #together } equals: answers first.
	self assert: { 20. #AccessSuspended. #AccessSuspended. #together } equals: (answers at: 2).
	self assert: #(10 20 0) asArray equals: ((1 to: 3) collect: [ :i | storage at: i ]) asArray.
	1 to: 3 do: [ :i | storage at: i put: i ].
	self assert: #(1 2 3) asArray equals: ((1 to: 3) collect: [ :i | storage at: i ]) asArray
]

{ #category : #tests }
ConformanceSharedStorageLoansTest >> testASlotThatNobodyHasLentIsReachedBesideALoan [
	<conforms: 'F-34.3-855'>
	| control storage lent flag answers |
	"§34.3 'an access of a third execution to a slot that no live grant covers proceeding while another
	range of the same storage is lent exclusively, outside a transaction and inside one' (§4.13.4,
	§4.15.4): a task that is neither the manager nor the borrower reads and writes slot 3, by both
	forms and in a transaction, while slots 1 and 2 are lent. The same accesses to slot 2 signal
	AccessSuspended, in the transaction too."
	control := SharedStorage managedSize: 4 initial: 0.
	storage := control readWrite.
	lent := control registerRangeFrom: 1 length: 2.
	flag := SharedStorage size: 2 initial: 0.
	answers := TaskScope run: [ :scope |
		| seen |
		scope
			fork: [ storage at: 2 put: #lent. ConformanceSharedStorageLoansTest hold: flag until: 1. #done ]
			under: (BorrowRequest exclusive: lent).
		self waitUntil: [ (flag at: 1) = 1 ].
		seen := (Task execute: [
			{
				storage at: 3 put: 1.
				storage at: 3.
				storage awaitAt: 3 put: 2.
				storage awaitAt: 3.
				Transaction atomic: [ storage at: 3 put: (storage at: 3) + 1. storage at: 3 ].
				storage at: 3.
				ConformanceSharedAccessCase faultOf: [ storage at: 2 ].
				ConformanceSharedAccessCase faultOf: [ storage at: 2 put: 0 ].
				Transaction atomic: [
					storage at: 4 put: #beside.
					ConformanceSharedAccessCase faultOf: [ storage at: 2 ] ].
				Transaction atomic: [ ConformanceSharedAccessCase faultOf: [ storage at: 2 put: 0 ] ].
				storage at: 4 } asReadOnlyCopy ]) observation value asArray.
		flag at: 2 put: 1.
		scope join.
		seen ].
	self
		assert: { 1. 1. 2. 2. 3. 3. #AccessSuspended. #AccessSuspended. #AccessSuspended. #AccessSuspended. #beside }
		equals: answers.
	self assert: #lent equals: (storage at: 2).
	self assert: 3 equals: (storage at: 3)
]

{ #category : #tests }
ConformanceSharedStorageLoansTest >> testASlotLentOnFromAWholeStorageComesBackToItsLenderAlone [
	<conforms: 'F-34.3-856'>
	| control storage slot flag answers |
	"§34.3 'the holder of an exclusive borrow of a shared storage that permits exclusive delegation
	(§4.15.2) lending on one of its slots, whose range was registered before the storage was lent'
	(§4.15.4, §4.16.1): while slot 2 is lent on, the holder's access to it signals AccessSuspended and
	its access to slots 1 and 3 proceeds. When the slot has come back the holder reaches it with what
	was written there, and the manager and a task reach none of the slots before the holder has
	returned the storage."
	control := SharedStorage managedSize: 3 initial: 0.
	storage := control readWrite.
	slot := control registerRangeFrom: 2 length: 1.
	flag := SharedStorage size: 2 initial: 0.
	answers := TaskScope run: [ :scope |
		| holder outside |
		holder := scope
			fork: [
				| during after |
				during := TaskScope run: [ :inner |
					| begun seen |
					begun := SharedStorage size: 2 initial: 0.
					inner
						fork: [ storage at: 2 put: #inner. ConformanceSharedStorageLoansTest hold: begun until: 1. #done ]
						under: (BorrowRequest exclusive: slot).
					[ (begun at: 1) = 1 ] whileFalse: [ Processor yield ].
					seen := {
						ConformanceSharedAccessCase faultOf: [ storage at: 2 ].
						ConformanceSharedAccessCase faultOf: [ storage at: 2 put: 0 ].
						storage at: 1 put: #first.
						storage at: 3 put: #third.
						storage at: 1.
						storage at: 3 }.
					begun at: 2 put: 1.
					inner join.
					seen ].
				after := { storage at: 2. storage at: 2 put: #holder. storage at: 2 }.
				ConformanceSharedStorageLoansTest hold: flag until: 1.
				(during , after) asReadOnlyCopy ]
			under: (BorrowRequest exclusive: control footprint delegation: #partition).
		self waitUntil: [ (flag at: 1) = 1 ].
		outside := (1 to: 3) collect: [ :i | {
			ConformanceSharedAccessCase faultOf: [ storage at: i ].
			(Task execute: [ ConformanceSharedAccessCase faultOf: [ storage at: i put: 0 ] ]) observation value } ].
		flag at: 2 put: 1.
		scope join.
		{ holder value asArray. outside asArray } ].
	self
		assert: { #AccessSuspended. #AccessSuspended. #first. #third. #first. #third. #inner. #holder. #holder }
		equals: answers first.
	(answers at: 2) do: [ :each | self assert: { #AccessSuspended. #AccessSuspended } equals: each ].
	self assert: { #first. #holder. #third } equals: ((1 to: 3) collect: [ :i | storage at: i ]) asArray.
	storage at: 2 put: 0.
	self assert: 0 equals: (storage at: 2)
]

{ #category : #tests }
ConformanceSharedStorageLoansTest >> testAnAccessWaitsForTheLoanOfItsOwnSlotAlone [
	<conforms: 'F-34.3-434'>
	| control storage parts flags var first var second |
	"§34.3 'a waiting access to a slot of a range whose borrow has returned proceeding while an earlier
	waiting access to a slot of a still borrowed, disjoint range of the same storage stays suspended'
	(§4.14.2, 'Waiting order'): two children hold a range each. A task waits for slot 1 first and
	another one for slot 3. The borrow of slot 3 returns, and its waiter writes, although the earlier
	one waits on; that one writes when the borrow of slot 1 has returned."
	control := SharedStorage managedSize: 4 initial: #before.
	storage := control readWrite.
	parts := control registerDisjointRanges: #( #(1 2) #(3 2) ).
	flags := { SharedStorage size: 2 initial: 0. SharedStorage size: 2 initial: 0 }.
	TaskScope run: [ :scope |
		flags doWithIndex: [ :flag :i |
			scope
				fork: [ ConformanceSharedStorageLoansTest hold: flag until: 1. #done ]
				under: (BorrowRequest exclusive: (parts at: i)).
			self waitUntil: [ (flag at: 1) = 1 ] ].
		first := Task execute: [
			Processor activeProcess name: 'waiter1of434'.
			storage awaitAt: 1 put: #first ].
		self waitUntil: [ self isProcessNamed: 'waiter1of434' waitingOn: #access ].
		second := Task execute: [
			Processor activeProcess name: 'waiter3of434'.
			storage awaitAt: 3 put: #second ].
		self waitUntil: [ self isProcessNamed: 'waiter3of434' waitingOn: #access ].
		(flags at: 2) at: 2 put: 1.
		self assert: #second equals: second observation value.
		self assert: #second equals: (storage at: 3).
		self assert: (self isProcessNamed: 'waiter1of434' waitingOn: #access).
		self assert: #AccessSuspended equals: (ConformanceSharedAccessCase faultOf: [ storage at: 1 ]).
		(flags at: 1) at: 2 put: 1.
		self assert: #first equals: first observation value.
		scope join ].
	self assert: { #first. #before. #second. #before } equals: ((1 to: 4) collect: [ :i | storage at: i ]) asArray
]

{ #category : #tests }
ConformanceSharedStorageLoansTest >> testALentRangeStaysRegistered [
	<conforms: 'F-34.3-857'>
	| control storage range |
	"§34.3 'the unregistration of a range of a shared storage failing with BorrowConflict while the
	range is lent, and the registration remaining valid' (§4.13.5): under either kind of borrow. When
	the borrow has returned the range is lent again and then unregistered."
	control := SharedStorage managedSize: 2 initial: 0.
	storage := control readWrite.
	range := control registerRangeFrom: 1 length: 1.
	#(#exclusive: #readOnly:) do: [ :mode |
		| flag |
		flag := SharedStorage size: 2 initial: 0.
		TaskScope run: [ :scope |
			scope
				fork: [ ConformanceSharedStorageLoansTest hold: flag until: 1. storage at: 1 ]
				under: (BorrowRequest perform: mode with: range).
			self waitUntil: [ (flag at: 1) = 1 ].
			self assert: #BorrowConflict equals: (ConformanceSharedAccessCase faultOf: [ control unregister: range ]).
			self assert: range isValid.
			self assert: 1 equals: control registeredFootprints size.
			self assert: #AccessSuspended equals: (ConformanceSharedAccessCase faultOf: [ storage at: 1 put: 1 ]).
			flag at: 2 put: 1.
			scope join ] ].
	control unregister: range.
	self deny: range isValid.
	self assert: control registeredFootprints isEmpty
]

{ #category : #tests }
ConformanceSharedStorageLoansTest >> testARangeIsRegisteredBesideALentOne [
	<conforms: 'F-34.3-858'>
	| control storage lent flag |
	"§34.3 'a range of a shared storage registered while another, disjoint range of it is lent'
	(§4.13.3): accepted, singly and in a batch, and the live grant stays as it is: its holder writes
	its slots and nobody else does. A range that shares a slot with the lent one is BorrowConflict,
	alone and in a batch, and nothing is registered then."
	control := SharedStorage managedSize: 6 initial: 0.
	storage := control readWrite.
	lent := control registerRangeFrom: 2 length: 2.
	flag := SharedStorage size: 2 initial: 0.
	TaskScope run: [ :scope |
		scope
			fork: [ ConformanceSharedStorageLoansTest hold: flag until: 1. storage at: 2 put: #kept. storage at: 3 put: #kept. #done ]
			under: (BorrowRequest exclusive: lent).
		self waitUntil: [ (flag at: 1) = 1 ].
		self assert: #BorrowConflict equals: (ConformanceSharedAccessCase faultOf: [ control registerRangeFrom: 3 length: 2 ]).
		self
			assert: #BorrowConflict
			equals: (ConformanceSharedAccessCase faultOf: [ control registerDisjointRanges: #( #(5 1) #(1 2) ) ]).
		self assert: 1 equals: control registeredFootprints size.
		self assert: (control registerRangeFrom: 4 length: 1) isValid.
		self assert: ((control registerDisjointRanges: #( #(5 2) #(1 1) )) allSatisfy: [ :each | each isValid ]).
		self assert: 4 equals: control registeredFootprints size.
		self assert: lent isValid.
		#(2 3) do: [ :i |
			self assert: #AccessSuspended equals: (ConformanceSharedAccessCase faultOf: [ storage at: i put: 0 ]) ].
		#(1 4 5 6) do: [ :i | storage at: i put: i ].
		flag at: 2 put: 1.
		scope join ].
	self assert: { 1. #kept. #kept. 4. 5. 6 } equals: ((1 to: 6) collect: [ :i | storage at: i ]) asArray
]
