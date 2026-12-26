"A home's further ranges on a simulated group of three under leases (TM4's slice 4f5; §1.1.1; Appendix A, Identity reservations; §7.2 L2427–L2437), the home's root the shop fixture of Tessera-Homes-Tests. As a gate run may, the case shrinks the authority's ranges to 24 OIDs and 12 effect IDs (prepare:) and the home's blocks to 2 OIDs and 1 effect ID (configure:), so that the home asks for a further range once fewer than 8 OIDs or 4 effect IDs remain — four blocks of each — and reports them here. A home whose reservation runs low obtains its next range before it is spent and allocates on past the first; with the authority away, work that allocates is refused AllocationExhausted once the reservation is spent, on every attempt and with no record, while work that allocates nothing commits and reads are answered, and the first key commits once the authority is back — for OIDs and for effect IDs; and with the authority withholding its ranges while it grants leases, the home's leaders change one after another, each allocating from a block of its own, until the reservation cannot supply one, and allocation resumes once ranges are answered again."
Class {
	#name : #TesseraFurtherRangeTest,
	#superclass : #TesseraGroupCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraFurtherRangeTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture)
]

{ #category : #running }
TesseraFurtherRangeTest >> configure: aConfiguration [
	"Blocks of 2 OIDs and 1 effect ID, a turn allocating at most 1 of each: the home asks for a further range once fewer than 8 OIDs or 4 effect IDs remain."
	^ aConfiguration withBlocksOf: 2 effects: 1 reserving: 1 and: 1
]

{ #category : #helpers }
TesseraFurtherRangeTest >> do: aSelector with: someArguments token: aToken attempt: anInteger [
	"The leader's response to a keyed request of alice's."
	^ self submit: (self attempt: aSelector with: someArguments token: aToken session: alice attempt: anInteger) at: self leader
]

{ #category : #running }
TesseraFurtherRangeTest >> prepare: anAuthority [
	"Ranges of 24 OIDs and 12 effect IDs (Appendix A: a gate run MAY use smaller ranges, no smaller than one turn may allocate, and MUST report them)."
	(anAuthority request: #rangeSizes: with: #(24 12)) observation value.
	^ anAuthority
]

{ #category : #helpers }
TesseraFurtherRangeTest >> rangeReservations [
	"The RSVs of the committed log, each [79, home, kind, incarnation, number, low, high] decoded."
	^ ((self ask: #committedLog) select: [ :each | each type = #rangeReservation ]) asArray collect: [ :each | TesseraTce decode: each payload ]
]

{ #category : #helpers }
TesseraFurtherRangeTest >> retryUntilCommitted: aSelector with: someArguments token: aToken [
	"Retry a key, a fresh attempt each time, the group running a while between, until it commits; the attempt that did, or nil after ten."
	2 to: 11 do: [ :attempt | | response |
		self runFor: 300.
		response := self do: aSelector with: someArguments token: aToken attempt: attempt.
		(response notNil and: [ response isCommitted ]) ifTrue: [ ^ attempt ] ].
	^ nil
]

{ #category : #running }
TesseraFurtherRangeTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #helpers }
TesseraFurtherRangeTest >> serialsOfLastTransition [
	"The serials of the OIDs whose versions the committed log's last transition records."
	| transition |
	transition := ((self ask: #committedLog) select: [ :each | each type = #mutationCompletion ]) last.
	^ (TesseraHomeEntries versionsOf: (TesseraTce decode: transition payload)) collect: [ :each | TesseraOids serialOf: (TesseraObjectVersions oidOf: each) ]
]

{ #category : #tests }
TesseraFurtherRangeTest >> testAHomeObtainsItsNextRangeBeforeItsReservationIsSpent [
	"§1.1.1 ('A home asks the authority for a further range outside the slot, and SHOULD ask before its reservation is spent, at the profile's threshold'): thirty publications of one object each; once fewer than four blocks remain the leader asks for range 2, which the authority answers (25 to 48, after the first's 1 to 24), commits it as RSV, and allocates on past the first range: every publication commits."
	| responses ranges serials |
	responses := (1 to: 30) collect: [ :i | self do: #publishNew:count: with: { 'item-' , i printString. 1 } token: 'item-' , i printString attempt: 1 ].
	self assert: (responses allSatisfy: [ :each | each notNil and: [ each isCommitted ] ]) description: 'every publication commits, past the first range'.
	ranges := self rangeReservations select: [ :each | (each at: 3) = 1 ].
	self assert: ranges notEmpty description: 'a further range of OIDs is committed'.
	self assert: (ranges first copyFrom: 5 to: 7) asArray equals: #(2 25 48) asArray.
	serials := self serialsOfLastTransition.
	self assert: (serials allSatisfy: [ :each | each between: 25 and: 48 ]) description: 'published from the second range'
]

{ #category : #tests }
TesseraFurtherRangeTest >> testAllocationWaitsForTheAuthorityAndNothingElse [
	"§7.2, 'Allocation as a dependency' (L2433–L2436): with the authority away, the home spends its reserved OIDs; then a request that allocates one object is refused AllocationExhausted on every attempt and leaves no record, while a request that allocates none commits and a strict read is answered; once the authority is back, the home obtains a further range and the first key commits."
	| refused |
	self assert: (self do: #stock:count: with: #('p' 10) token: 'stock' attempt: 1) isCommitted.
	self fault: #(#authority #stop).
	refused := self untilRefused: [ :i | self do: #publishNew:count: with: { 'item-' , i printString. 1 } token: 'item-' , i printString attempt: 1 ].
	self assert: refused first kind equals: #notAdmitted.
	self assert: refused first text equals: #AllocationExhausted.
	self assert: (self do: #publishNew:count: with: { 'item-' , refused last printString. 1 } token: 'item-' , refused last printString attempt: 2) text equals: #AllocationExhausted.
	self assert: (self lookUp: (self attempt: #publishNew:count: with: { 'item-' , refused last printString. 1 } token: 'item-' , refused last printString session: alice attempt: 3) at: self leader) kind equals: #unrecorded.
	self assert: (self do: #stock:count: with: #('p' 1) token: 'restock' attempt: 1) isCommitted description: 'work that allocates nothing goes on'.
	self assert: (self queryAt: self leader selector: #countOf: with: #('p')) result equals: 11.
	self fault: #(#authority #start).
	self assert: (self retryUntilCommitted: #publishNew:count: with: { 'item-' , refused last printString. 1 } token: 'item-' , refused last printString) notNil description: 'the first key commits once the authority is back'.
	self assert: (self rangeReservations anySatisfy: [ :each | (each at: 3) = 1 ])
]

{ #category : #tests }
TesseraFurtherRangeTest >> testEffectsWaitForTheAuthorityAndNothingElse [
	"§7.2, 'Allocation as a dependency' (L2437), with effect IDs: with the authority away the home spends its reserved effect IDs; then a request that produces an effect is refused AllocationExhausted, while one that produces none commits; once the authority is back the first key commits."
	| refused |
	self assert: (self do: #stock:count: with: #('p' 100) token: 'stock' attempt: 1) isCommitted.
	self fault: #(#authority #stop).
	refused := self untilRefused: [ :i | self do: #ship:of: with: #(1 'p') token: 'ship-' , i printString attempt: 1 ].
	self assert: refused first kind equals: #notAdmitted.
	self assert: refused first text equals: #AllocationExhausted.
	self assert: (self do: #stock:count: with: #('p' 1) token: 'restock' attempt: 1) isCommitted description: 'work that produces no effect goes on'.
	self fault: #(#authority #start).
	self assert: (self retryUntilCommitted: #ship:of: with: #(1 'p') token: 'ship-' , refused last printString) notNil description: 'the first key commits once the authority is back'.
	self assert: (self rangeReservations anySatisfy: [ :each | (each at: 3) = 2 ])
]

{ #category : #tests }
TesseraFurtherRangeTest >> testWithheldRangesLetAllocationGoOnAcrossLeaderChangesUntilSpent [
	"§7.2, 'An abort with no record, then a crash' (L2427–L2432): the authority answers no request for a range while it goes on granting leases; after each publication the leader's machine stops and another voter leads, committing a block of its own; work that allocates goes on from the home's reservation until it cannot supply a block, is then refused AllocationExhausted while work that allocates nothing goes on, and resumes once the authority answers again. The run reports how many changes of leader the reservation survived."
	| var changes refused |
	self assert: (self do: #stock:count: with: #('p' 10) token: 'stock' attempt: 1) isCommitted.
	self fault: #(#withholdRanges true).
	changes := 0.
	refused := self untilRefused: [ :i | | response var old |
		response := self do: #publishNew:count: with: { 'item-' , i printString. 1 } token: 'item-' , i printString attempt: 1.
		(response notNil and: [ response isCommitted ]) ifTrue: [
			old := self leader.
			self fault: { #crash. old } asReadOnlyCopy.
			self runFor: 2000.
			self fault: { #restart. old } asReadOnlyCopy.
			self runFor: 500.
			changes := changes + 1 ].
		response ].
	self assert: refused first text equals: #AllocationExhausted.
	self assert: changes >= 4 description: 'the reservation survives at least the four changes of leader its threshold provides for (§1.1.1)'.
	self assert: (self do: #stock:count: with: #('p' 1) token: 'restock' attempt: 1) isCommitted description: 'work that allocates nothing goes on'.
	self fault: #(#withholdRanges false).
	self assert: (self retryUntilCommitted: #publishNew:count: with: { 'item-' , refused last printString. 1 } token: 'item-' , refused last printString) notNil description: 'allocation resumes once the authority answers again'.
	Transcript show: 'withheld ranges: the reservation survived ' , changes printString , ' changes of leader'; cr
]

{ #category : #helpers }
TesseraFurtherRangeTest >> untilRefused: aBlock [
	"Value aBlock with 1, 2, ... until it answers a response that is not committed, at most 60 times: { that response. its number }."
	1 to: 60 do: [ :i | | response |
		response := aBlock value: i.
		(response notNil and: [ response isCommitted ]) ifFalse: [ ^ { response. i } ] ].
	^ self fail: 'never refused'
]
