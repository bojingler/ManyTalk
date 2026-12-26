"What children have built under their allocation leases, registered as part of a subregion or by a
range (spec §4.13.2, §4.13.3, §4.13.4, §4.21.9, §4.22.6; ADR-018's amendment to C.4 and C.8): such an
object belongs to the leaf subdivision in which the owner's own allocations lie from its allocation
onward, so an owner that let its children build a graph lends it on in parts.

- Objects of several children, of a grandchild, of a parallel collection and of the owner in one
  registration, and those that a failed child, a cancelled one and a child that returned its lease
  left (F-34.3-863).
- While a live lease covers one of the named objects, explicit or default, the registration is
  BorrowConflict and changes nothing, for a subregion, a range and a batch of ranges; what a
  grandchild built is covered until the outermost lease has returned. Afterwards the same
  registration is accepted (F-34.3-864).
- A member of another subregion, an object of another region and one named twice stay
  InvalidFootprint.
- What comes after a registration: the part lent while children build again, unregister:, a
  collection and the transfer of the region.

The builders are class-side methods. Two processes meet by checkpoints alone."
Class {
	#name : #ConformanceBuiltPartsTest,
	#superclass : #ConformanceAllocationCase,
	#category : 'Conformance-Allocation'
}

{ #category : #builders }
ConformanceBuiltPartsTest class >> payloadsOf: anArray [
	"The first elements of the Arrays in anArray."
	^ (anArray collect: [ :each | each at: 1 ]) asArray
]

{ #category : #builders }
ConformanceBuiltPartsTest class >> buildWithAGrandchild: aSymbol [
	"An Array that a grandchild built, answered by the child, whose own Array it holds: { mine. its }."
	| its |
	its := TaskScope run: [ :scope |
		| grandchild |
		grandchild := scope fork: [ Array with: aSymbol ].
		scope join.
		grandchild value ].
	^ Array with: (Array with: #child) with: its
]

{ #category : #builders }
ConformanceBuiltPartsTest class >> buildInto: slots authority: anAuthority explicit: aBoolean [
	"Build an Array under the lease #growth, or under the default lease, install it into the borrowed
	slot 1 of slots and return the slot's borrow, so that the owner has the reference while the lease
	lives; wait for #ownerTried, then for the lease's end give up an explicit lease at once and a
	default one by settling."
	| built |
	built := aBoolean
		ifTrue: [ (anAuthority allocationNamed: #growth) allocateDuring: [ Array with: #built ] ]
		ifFalse: [ Array with: #built ].
	slots at: 1 put: built.
	anAuthority leases first return.
	Checkpoint reach: #installed.
	Checkpoint await: #ownerTried.
	aBoolean ifFalse: [ ^ #settled ].
	(anAuthority allocationNamed: #growth) return.
	Checkpoint reach: #returned.
	Checkpoint await: #ownerRegistered.
	^ #settled
]

{ #category : #builders }
ConformanceBuiltPartsTest class >> buildUnderALease: slots authority: anAuthority [
	^ self buildInto: slots authority: anAuthority explicit: true
]

{ #category : #builders }
ConformanceBuiltPartsTest class >> buildByDefault: slots authority: anAuthority [
	^ self buildInto: slots authority: anAuthority explicit: false
]

{ #category : #builders }
ConformanceBuiltPartsTest class >> letAGrandchildBuildInto: slots authority: anAuthority [
	"A grandchild builds an Array under a lease redelegated from #growth and settles; this child
	installs it into the borrowed slot 1 of slots and returns the borrow, keeping #growth: the array is
	#growth's now. After #ownerTried it returns #growth."
	| growth built |
	growth := anAuthority allocationNamed: #growth.
	built := TaskScope run: [ :scope |
		| grandchild |
		grandchild := scope
			fork: [ :inner | (inner allocationNamed: #inner) allocateDuring: [ Array with: #grandchild ] ]
			under: (AllocationRequest fromLease: growth named: #inner).
		scope join.
		grandchild value ].
	slots at: 1 put: built.
	anAuthority leases first return.
	Checkpoint reach: #installed.
	Checkpoint await: #ownerTried.
	growth return.
	Checkpoint reach: #returned.
	Checkpoint await: #ownerRegistered.
	^ #settled
]

{ #category : #fixtures }
ConformanceBuiltPartsTest >> slotsIn: aRegion [
	"An Array of one empty slot, a member of aRegion."
	^ aRegion allocateDuring: [ Array new: 1 ]
]

{ #category : #fixtures }
ConformanceBuiltPartsTest >> assert: aFootprint in: aRegion lends: anArray [
	"The objects in anArray are aFootprint's members: a child that borrows it exclusively reads and
	writes each of them and what the owner reads meanwhile is suspended; afterwards the owner finds
	the writes. The child has the references from an Array that it borrows read-only."
	| tag written looked list range contents |
	tag := aFootprint identityHash printString.
	written := ('written' , tag) asSymbol.
	looked := ('looked' , tag) asSymbol.
	list := aRegion allocateDuring: [ Array withAll: anArray ].
	range := aRegion registerRangeOf: list from: 1 length: list size.
	contents := self class payloadsOf: anArray.
	TaskScope run: [ :scope |
		| child |
		child := scope
			fork: [
				| before after |
				before := ConformanceBuiltPartsTest payloadsOf: list.
				1 to: list size do: [ :i | (list at: i) at: 1 put: #lent ].
				after := ConformanceBuiltPartsTest payloadsOf: list.
				Checkpoint reach: written.
				Checkpoint await: looked.
				{ before asReadOnlyCopy. after asReadOnlyCopy } asReadOnlyCopy ]
			under: (BorrowRequest exclusive: aFootprint) , (BorrowRequest readOnly: range).
		Checkpoint await: written.
		anArray do: [ :each |
			self assert: #AccessSuspended equals: (self class faultOf: [ each at: 1 ]) ].
		Checkpoint reach: looked.
		scope join.
		self assert: contents equals: (child value at: 1) asArray.
		self assert: (Array new: list size withAll: #lent) equals: (child value at: 2) asArray ].
	anArray do: [ :each | self assert: #lent equals: (each at: 1) ].
	self assert: (aRegion registeredFootprints includes: aFootprint)
]

{ #category : #fixtures }
ConformanceBuiltPartsTest >> registrationsOf: built with: own in: aRegion [
	"The registrations that name built, a range, a batch of ranges and a subregion: blocks, each of which
	answers the footprints that it has registered."
	^ {
		[ { aRegion registerRangeOf: built from: 1 length: 1 } ].
		[ aRegion registerDisjointRanges: { { own. 1. 1 }. { built. 1. 1 } } ].
		[ { aRegion registerSubregionContaining: { own. built } } ] }
]

{ #category : #fixtures }
ConformanceBuiltPartsTest >> assertALiveLeaseRefuses: aSelector explicit: aBoolean [
	"The builder aSelector, which takes the slots and the child's authority, installs an Array while its lease
	lives. The owner names it in a range, and beside an Array of its own in a batch and in a subregion:
	each is BorrowConflict and registers nothing. Once the lease has returned the same registrations are
	accepted, one after the other, and the owner's Array, still where it was, is a member as well. The
	subregion comes last, since its members keep their subdivision when it is unregistered."
	| region slots footprint own request accepted |
	region := OwnedRegion create.
	slots := self slotsIn: region.
	own := region allocateDuring: [ Array with: #own ].
	footprint := region registerRangeOf: slots from: 1 length: 1.
	request := aBoolean
		ifTrue: [ (BorrowRequest exclusive: footprint) , (AllocationRequest into: region named: #growth) ]
		ifFalse: [ (BorrowRequest exclusive: footprint) asCapturePlan ].
	accepted := [
		| built registrations |
		built := slots at: 1.
		registrations := self registrationsOf: built with: own in: region.
		1 to: 2 do: [ :i |
			(registrations at: i) value do: [ :range |
				self assert: range isValid.
				region unregister: range ] ].
		self assert: registrations last value first in: region lends: { own. built } ].
	region allocateDuring: [
		TaskScope run: [ :scope |
			scope
				fork: [ :authority | ConformanceBuiltPartsTest perform: aSelector with: slots with: authority ]
				under: request.
			Checkpoint await: #installed.
			AllocationDomain select: nil during: [
				| before |
				before := region registeredFootprints size.
				(self registrationsOf: (slots at: 1) with: own in: region) do: [ :each |
					self assert: #BorrowConflict equals: (self class faultOf: each) ].
				self assert: before equals: region registeredFootprints size.
				self assert: #own equals: (own at: 1).
				Checkpoint reach: #ownerTried.
				aBoolean ifTrue: [
					Checkpoint await: #returned.
					accepted value.
					Checkpoint reach: #ownerRegistered ] ].
			scope join ] ].
	aBoolean ifFalse: [ accepted value ]
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testObjectsOfSeveralLeasesFormOneSubregion [
	<conforms: 'F-34.3-863'>
	"§34.3 'objects of an explicitly created region that several children, a grandchild and the callbacks
	of a parallel collection allocated under their allocation leases being registered with one of the
	owner's in one subregion after all these leases have returned' (§4.13.2, §4.22.6). Two children build
	under their default leases, a third under an explicit one, a grandchild beneath the first, two
	callbacks after them, and the owner adds an Array of its own. All are members of one subregion; a
	child borrows it and reads and writes each of them. Nobody's identity changes."
	| region own built collected members part hashes |
	region := OwnedRegion create.
	own := region allocateDuring: [ Array with: #own ].
	built := region allocateDuring: [
		TaskScope run: [ :scope |
			| first second third pair |
			first := scope fork: [ ConformanceBuiltPartsTest buildWithAGrandchild: #grandchild ].
			second := scope fork: [ Array with: #second ].
			third := scope
				fork: [ :authority | (authority allocationNamed: #growth) allocateDuring: [ Array with: #third ] ]
				under: (AllocationRequest into: region named: #growth).
			scope join.
			pair := first value.
			{ pair at: 1. pair at: 2. second value. third value } ] ].
	self assert: #(#child #grandchild #second #third) asArray equals: (self class payloadsOf: built).
	collected := region allocateDuring: [ #(5 6) parallelCollect: [ :i | Array with: i ] ].
	members := built , collected asArray , { own }.
	hashes := (members collect: [ :each | each identityHash ]) asArray.
	part := region registerSubregionContaining: members.
	self assert: part isValid.
	self assert: hashes equals: (members collect: [ :each | each identityHash ]) asArray.
	self assert: #(#child #grandchild #second #third 5 6 #own) asArray equals: (self class payloadsOf: members).
	self assert: part in: region lends: members
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testWhatAFailedAndACancelledChildLeftIsRegistered [
	<conforms: 'F-34.3-863'>
	"§34.3 'after a failure and a cancellation of a child as well' (§4.13.2, §4.21.8, §4.21.9). Each child
	installs an Array into a borrowed slot of the owner's and does not come to its end: one fails, the
	other waits until its scope is cancelled. What it left is registered with an Array of the owner's."
	#(#fails #isCancelled) do: [ :end |
		| region slots footprint installed built own |
		installed := ('installed' , end) asSymbol.
		region := OwnedRegion create.
		slots := self slotsIn: region.
		footprint := region registerRangeOf: slots from: 1 length: 1.
		region allocateDuring: [
			TaskScope run: [ :scope |
				scope
					fork: [
						slots at: 1 put: (Array with: end).
						Checkpoint reach: installed.
						end == #fails ifTrue: [ Error signal: 'the child fails after installing its Array' ].
						Checkpoint await: #neverReached ]
					under: (BorrowRequest exclusive: footprint).
				Checkpoint await: installed.
				end == #isCancelled ifTrue: [ scope cancel ].
				[ scope join ] on: ScopeFailure do: [ :e | e return: nil ] ] ].
		built := slots at: 1.
		self assert: end equals: (built at: 1).
		own := region allocateDuring: [ Array with: #own ].
		self assert: (region registerSubregionContaining: { built. own }) in: region lends: { built. own } ]
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testTheResultsOfAParallelCollectionAreRegistered [
	"§4.13.2, §12.2: the Arrays that the callbacks of a parallelCollect: built under their default
	leases, and the results' own Array."
	| region results |
	region := OwnedRegion create.
	results := region allocateDuring: [ #(1 2 3 4 5 6 7 8) parallelCollect: [ :i | Array with: i * i ] ].
	self assert: #(1 4 9 16 25 36 49 64) asArray equals: (self class payloadsOf: results).
	self assert: (region registerSubregionContaining: results asArray) in: region lends: results asArray
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testALiveExplicitLeaseRefusesTheRegistration [
	<conforms: 'F-34.3-864'>
	"§34.3 'a registration of a subregion, a range or a batch of ranges that names an object under a live
	ordinary allocation lease, explicit or default, signaling BorrowConflict and registering nothing,
	until the outermost lease that covers the object has returned, and the same registration being
	accepted afterwards' (§4.13.2, §4.13.3). The explicit lease ends by the child's return, while the child
	runs on."
	self assertALiveLeaseRefuses: #buildUnderALease:authority: explicit: true
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testALiveDefaultLeaseRefusesTheRegistration [
	<conforms: 'F-34.3-864'>
	"testALiveExplicitLeaseRefusesTheRegistration for a default allocation lease, which returns when the
	child settles (§4.21.9)."
	self assertALiveLeaseRefuses: #buildByDefault:authority: explicit: false
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testAGrandchildsObjectIsCoveredUntilTheOutermostLeaseReturns [
	<conforms: 'F-34.3-864'>
	"§4.13.2, §4.22.6: a grandchild's lease has returned and passed its Array to the child's lease, so the
	registration is BorrowConflict still; it is accepted after the child's return."
	self assertALiveLeaseRefuses: #letAGrandchildBuildInto:authority: explicit: true
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testOtherMembersStayRefused [
	"§4.13.2 ('every member belongs to the specified subdivision', 'members are distinct'): an object
	that belongs to a subregion already, one of another region, one that a child built privately or in
	another region of the owner's, and one named twice are InvalidFootprint, and the refused call leaves
	the others where they are."
	| region elsewhere built taken foreign part |
	region := OwnedRegion create.
	elsewhere := OwnedRegion create.
	built := region allocateDuring: [ #(1 2 3) parallelCollect: [ :i | Array with: i ] ].
	taken := built at: 1.
	part := region registerSubregionContaining: { taken }.
	foreign := (elsewhere allocateDuring: [ #(4) parallelCollect: [ :i | Array with: i ] ]) at: 1.
	{ taken. foreign. (elsewhere allocateDuring: [ Array with: 5 ]). Array with: 6. built at: 2. 7. nil } do: [ :other |
		self
			assert: #InvalidFootprint
			equals: (self class faultOf: [ region registerSubregionContaining: { built at: 2. built at: 3. other } ]) ].
	self assert: { part } equals: region registeredFootprints asArray.
	self assert: part in: region lends: { taken }.
	self
		assert: (region registerSubregionContaining: { built at: 2. built at: 3 })
		in: region
		lends: { built at: 2. built at: 3 }
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testABuiltPartIsLentWhileChildrenBuildAgain [
	"§4.13.2, §4.21.6: one child borrows the part that two others built and fills it while a second one
	builds in the region; what that one built makes the next part. After unregister: the owner has its
	objects as before, and lends the next part still."
	| region built first second part next |
	region := OwnedRegion create.
	built := region allocateDuring: [ #(1 2) parallelCollect: [ :i | Array with: i ] ].
	first := built at: 1.
	second := built at: 2.
	part := region registerSubregionContaining: { first. second }.
	next := region allocateDuring: [
		TaskScope run: [ :scope |
			| builder |
			scope
				fork: [
					Checkpoint await: #built.
					first at: 1 put: #first.
					second at: 1 put: #second ]
				under: (BorrowRequest exclusive: part).
			builder := scope fork: [
				| fresh |
				fresh := Array with: #next.
				Checkpoint reach: #built.
				fresh ].
			scope join.
			builder value ] ].
	self assert: #(#first #second) asArray equals: (self class payloadsOf: built).
	region unregister: part.
	self deny: part isValid.
	first at: 1 put: #owner.
	self assert: #owner equals: (first at: 1).
	self assert: (region registerRangeOf: second from: 1 length: 1) isValid.
	self assert: (region registerSubregionContaining: { next }) in: region lends: { next }
]

{ #category : #tests }
ConformanceBuiltPartsTest >> testABuiltPartSurvivesACollectionAndATransfer [
	"§4.13.2, §4.17.3: a graph that children built holds references across its parts; after a collection
	each part lends its members, and the region is transferred with its parts to another process, which
	reads the graph and registers a range of it."
	| endpoint region root |
	endpoint := TransferReceiver new.
	Task
		execute: [
			| own built first second third |
			own := OwnedRegion create.
			built := own allocateDuring: [
				#(1 2 3) parallelCollect: [ :i | Array with: i with: (Array with: i * 10) ] ].
			first := built at: 1.
			second := built at: 2.
			third := built at: 3.
			own registerSubregionContaining: { first. second }.
			third at: 1 put: first.
			RuntimeDiagnostics collectGarbage.
			TaskScope run: [ :scope |
				scope
					fork: [ first at: 1 put: (second at: 1) + 5 ]
					under: (BorrowRequest exclusive: own registeredFootprints first).
				scope join ].
			TransferResult root: third unit: (TransferUnit define: own) ]
		transferTo: endpoint.
	root := endpoint claim.
	RuntimeDiagnostics collectGarbage.
	self assert: 30 equals: ((root at: 2) at: 1).
	self assert: 7 equals: ((root at: 1) at: 1).
	self assert: 10 equals: (((root at: 1) at: 2) at: 1).
	(root at: 1) at: 1 put: #claimed.
	self assert: #claimed equals: ((root at: 1) at: 1).
	region := OwnedRegion create.
	self
		assert: #InvalidFootprint
		equals: (self class faultOf: [ region registerSubregionContaining: { root at: 1 } ])
]
