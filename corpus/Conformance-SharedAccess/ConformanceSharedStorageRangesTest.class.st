"The registration of ranges of a shared storage's slots (spec §4.14.1, under the rules of §4.13.3
and §4.13.5): its management capability takes the place of a region's, the storage that of the
indexed object. The rows of §34.3 on ranges that are lent are in ConformanceSharedStorageLoansTest; what
holds beside a loan of the whole storage is in SharedStorageRangeTest."
Class {
	#name : #ConformanceSharedStorageRangesTest,
	#superclass : #ConformanceSharedAccessCase,
	#category : 'Conformance-SharedAccess'
}

{ #category : #tests }
ConformanceSharedStorageRangesTest >> testDisjointRangesOfASharedStorageAreRegisteredAllOrNone [
	<conforms: 'F-34.3-853'>
	| control footprints |
	"§34.3 'all-or-none registration of disjoint ranges of one shared storage by its management
	capability': a batch with one range outside the storage, with two ranges that share a slot, or with
	one that shares a slot with a registered range registers nothing. A valid batch registers every
	range, in the order of the specifications. An empty range overlaps nothing (§4.13.4)."
	control := SharedStorage managedSize: 10 initial: 0.
	self assert: control registeredFootprints isEmpty.
	#(
		#( #(1 3) #(5 2) #(9 3) )
		#( #(0 2) #(5 2) )
		#( #(1 4) #(4 2) )
		#( #(4 2) #(8 1) #(1 4) )
		#( #(1 3) #(12 0) )
		#( #(1 3) #(5 -1) ) ) do: [ :each |
			self should: [ control registerDisjointRanges: each ] raise: InvalidFootprint.
			self assert: control registeredFootprints isEmpty ].
	footprints := control registerDisjointRanges: #( #(5 2) #(1 3) #(6 0) #(11 0) ).
	self assert: 4 equals: footprints size.
	self assert: (footprints allSatisfy: [ :each | each isRange and: [ each isValid ] ]).
	self assert: #(5 1 6 11) asArray equals: (footprints collect: [ :each | each first ]) asArray.
	self assert: #(2 3 0 0) asArray equals: (footprints collect: [ :each | each length ]) asArray.
	self should: [ control registerDisjointRanges: #( #(8 2) #(3 1) ) ] raise: InvalidFootprint.
	self assert: 4 equals: control registeredFootprints size.
	control registeredFootprints doWithIndex: [ :each :index | self assert: each == (footprints at: index) ].
	self assert: (control readOnly at: 5) = 0
]

{ #category : #tests }
ConformanceSharedStorageRangesTest >> testWhoHoldsOnlyAReferenceRegistersNothing [
	<conforms: 'F-34.3-853'>
	| control shared region box answers |
	"§34.3 'and OwnershipError for the same registration by an execution that holds only a shared
	reference': a child reads and writes the slots through the reference. It finds the control in an
	Array that is lent to it, and that gives it nothing: every operation of the management capability is
	OwnershipError for it, and nothing is registered. The manager registers the same ranges."
	control := SharedStorage managedSize: 4 initial: 0.
	shared := control readWrite.
	region := OwnedRegion create.
	box := region allocateDuring: [ Array with: control ].
	answers := TaskScope run: [ :scope |
		(scope
			fork: [
				| found |
				found := box at: 1.
				shared at: 1 put: 5.
				Array
					with: (ConformanceSharedAccessCase faultOf: [ found registerDisjointRanges: #( #(1 2) #(3 2) ) ])
					with: (ConformanceSharedAccessCase faultOf: [ found registerRangeFrom: 1 length: 2 ])
					with: (ConformanceSharedAccessCase faultOf: [ found registeredFootprints ])
					with: (shared at: 1) ]
			under: (BorrowRequest readOnly: (region registerRangeOf: box from: 1 length: 1))) value ].
	self assert: { #OwnershipError. #OwnershipError. #OwnershipError. 5 } equals: answers asArray.
	self assert: control registeredFootprints isEmpty.
	self assert: 2 equals: (control registerDisjointRanges: #( #(1 2) #(3 2) )) size
]
