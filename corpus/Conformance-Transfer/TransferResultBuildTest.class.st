"The transfer-result construction helper of spec §33.5 (row R-33.5-01; ADR-011 H.3):
TransferResult build: creates a fresh owned region, runs the block in the calling process under
that region's allocation domain, restores the domain on every exit, seals the region into a
transfer unit on success and answers the descriptor whose root is the block's result; a failing
block leaves the region unsealed and its mutations in place. Membership of the region is observed
through registration (§4.13.3): an object allocated under the domain registers, one allocated
outside fails with InvalidFootprint. The transaction leg (TransactionEffectError) is appended in
M5. Kept apart from ConformanceTransferTest so that the endpoint rows (WS-D) and the helper
(WS-C) merge without conflict."
Class {
	#name : #TransferResultBuildTest,
	#superclass : #TestCase,
	#category : 'Conformance-Transfer'
}

{ #category : #fixture }
TransferResultBuildTest >> escapeFromBuildRecording: anOrderedCollection [
	"A non-local return out of the construction block: build: never completes."
	TransferResult build: [ anOrderedCollection add: AllocationDomain current. ^ #escaped ].
	^ #notEscaped
]

{ #category : #tests }
TransferResultBuildTest >> testBuildRunsLocallyUnderAFreshRegionAndSealsIt [
	<conforms: 'R-33.5-01'>
	| before outside control inside result |
	before := AllocationDomain current.
	outside := Array new: 2.
	result := TransferResult build: [
		control := AllocationDomain current.
		"The block runs in this process (self is reachable, the assertions below run here)
		under the fresh region's domain: what it allocates is a member of the region, what was
		allocated before is not (§4.13.3)."
		inside := Array new: 3.
		control registerRangeOf: inside from: 1 length: 3.
		self should: [ control registerRangeOf: outside from: 1 length: 2 ] raise: InvalidFootprint.
		inside ].
	self assert: before == AllocationDomain current.
	self assert: result root == inside.
	self assert: result unit isSealed.
	self assert: control descriptor isSealed.
	self assert: result unit region regionId equals: control descriptor regionId.
	"A sealed region accepts no allocation until unseal or a transfer (§4.17.1)."
	self should: [ AllocationDomain select: control during: [ Array new: 1 ] ] raise: RegionSealed.
	self assert: before == AllocationDomain current.
	"The descriptor is not shareable data: it is accepted only by the transfer publication of a
	transfer-mode child (§7.5, ADR-011 C.5)."
	self should: [ [ result unit ] futureSnapshotting: #(result) ] raise: BoundaryViolation.
	"Nothing was published: the helper neither transfers nor publishes (§33.5)."
	result unit unseal.
	self deny: result unit isSealed.
	self assert: 1 equals: (AllocationDomain select: control during: [ Array new: 1 ]) size
]

{ #category : #tests }
TransferResultBuildTest >> testFailingConstructionLeavesTheRegionUnsealedAndMutationsInPlace [
	<conforms: 'R-33.5-01'>
	| before log control |
	before := AllocationDomain current.
	log := OrderedCollection new.
	"Exception: the block's failure propagates, the domain is restored, the region stays
	unsealed and usable, and the ordinary mutation made before the failure stays (§33.5)."
	self
		should: [
			TransferResult build: [
				control := AllocationDomain current.
				log add: #started.
				Error signal: 'construction failed' ] ]
		raise: Error.
	self assert: before == AllocationDomain current.
	self assert: #(#started) equals: log asArray.
	self deny: control descriptor isSealed.
	self assert: 1 equals: (AllocationDomain select: control during: [ Array new: 1 ]) size.
	"Non-local return: the same, through a block that returns from its home method."
	self assert: #escaped equals: (self escapeFromBuildRecording: log).
	self assert: before == AllocationDomain current.
	self assert: 2 equals: log size.
	self deny: log last descriptor isSealed
]

{ #category : #tests }
TransferResultBuildTest >> testDescriptorConstructionChecksTheUnit [
	<conforms: 'R-33.5-01'>
	| region unit |
	region := OwnedRegion create.
	unit := TransferUnit define: region.
	self assert: (TransferResult root: 3 unit: unit) unit == unit.
	self should: [ TransferResult root: 3 unit: region ] raise: InvalidArgument.
	unit unseal.
	self should: [ TransferResult root: 3 unit: unit ] raise: TransferStateError.
	self should: [ TransferResult new ] raise: Error
]
