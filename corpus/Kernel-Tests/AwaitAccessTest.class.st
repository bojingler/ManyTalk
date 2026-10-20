"Suspended shared-storage and region access (spec §4.11.4, §4.14.2, §4.15.6; ADR-019 I.1,
WS-A9.1): an access whose authority a live ordinary grant suspends signals AccessSuspended, the
refinement of OwnershipError that every OwnershipError handler receives, and an access without
authority signals OwnershipError itself. The test covers the assertions of the row F-34.3-215,
whose row test is Conformance-SharedAccess's (WS-D5). Children report through SharedStorage cells
and the class-side faultOf:, never through the test case, which is process-owned and crosses no
boundary."
Class {
	#name : #AwaitAccessTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #probing }
AwaitAccessTest class >> faultOf: aBlock [
	"#ok after aBlock completed, or the class name of the OwnershipError it signalled as a Symbol —
	#AccessSuspended or #OwnershipError: one handler of OwnershipError receives both. Class-side,
	so that a child calls it without capturing the test case."
	^ [ aBlock value. #ok ] on: OwnershipError do: [ :e | e return: e class name asSymbol ]
]

{ #category : #waiting }
AwaitAccessTest >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #tests }
AwaitAccessTest >> testSuspendedAuthorityIsAccessSuspendedAndMissingAuthorityOwnershipError [
	"F-34.3-215 (§4.11.4, §4.15.4–4.15.6; ADR-019 I.1): while a child holds an exclusive borrow of
	a subregion and a read-only borrow of a shared storage, the owner's alias into the subregion
	and a write through the manager's read-write SharedReference signal AccessSuspended — the
	authority is present and the grants suspend it — and an on: OwnershipError do: handler
	receives it; reads of the storage proceed. A sibling that reaches the subregion's object
	through a footprint it borrowed has no authority there, and a write through a read-only
	SharedReference never had any: both are OwnershipError, not AccessSuspended. After the join
	the owner reaches both again."
	| region data holder part held control writer log flag |
	self assert: (AccessSuspended inheritsFrom: OwnershipError).
	region := OwnedRegion create.
	data := region allocateDuring: [ Array with: 1 with: 2 ].
	holder := region allocateDuring: [ Array with: data ].
	part := region registerSubregionContaining: (Array with: data).
	held := region registerSubregionContaining: (Array with: holder).
	control := SharedStorage managedSize: 1 initial: 0.
	writer := control readWrite.
	log := SharedStorage size: 2 initial: nil.
	flag := SharedStorage size: 1 initial: 0.
	TaskScope run: [ :scope |
		scope
			fork: [
				log at: 1 put: #holding.
				[ (flag at: 1) = 1 ] whileFalse: [ Processor yield ].
				#held ]
			under: (CapturePlan
				snapshotting: nil
				borrowing: { BorrowRequest exclusive: part. BorrowRequest readOnly: control footprint }
				allocating: nil).
		self waitUntil: [ (log at: 1) = #holding ].
		self assert: #AccessSuspended equals: (AwaitAccessTest faultOf: [ data at: 1 ]).
		self
			assert: AccessSuspended
			equals: ([ data at: 2 put: #owner. nil ] on: OwnershipError do: [ :e | e return: e class ]).
		self assert: #AccessSuspended equals: (AwaitAccessTest faultOf: [ writer at: 1 put: 5 ]).
		self assert: 0 equals: (writer at: 1).
		self assert: #OwnershipError equals: (AwaitAccessTest faultOf: [ writer readOnly at: 1 put: 6 ]).
		scope
			fork: [ log at: 2 put: (AwaitAccessTest faultOf: [ (holder at: 1) at: 1 ]) ]
			under: (BorrowRequest readOnly: held).
		self waitUntil: [ (log at: 2) notNil ].
		self assert: #OwnershipError equals: (log at: 2).
		flag at: 1 put: 1.
		scope join ].
	self assert: 1 equals: (data at: 1).
	data at: 2 put: #owner.
	self assert: #owner equals: (data at: 2).
	writer at: 1 put: 7.
	self assert: 7 equals: (writer at: 1)
]
