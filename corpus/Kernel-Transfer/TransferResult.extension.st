Extension { #name : #TransferResult }

{ #category : #'instance creation' }
TransferResult class >> root: anObject unit: aTransferUnit [
	"The descriptor of a transfer result whose root is anObject inside the unit aTransferUnit
	(spec §4.18, §33.5; ADR-011 C.2, H.3): what a transfer-mode child answers and the runtime
	publishes at its settlement (C.3). aTransferUnit must be a TransferUnit that still seals its
	region (TransferStateError for a dissolved one); whether anObject lives in the unit and
	whether every outgoing reference is admissible for the recipient is decided at publication,
	not here (§7.5). Lands with WS-F2: the primitive transferResultCreate (receiver: the class;
	arguments: the root and the unit; answers the read-only descriptor tagged VALUE per
	mt_core::layout::transfer_result; fails into this body with OwnershipError when the current
	process does not own the unit's region) replaces the construction below, which answers an
	ordinary instance with the same two slots."
	(aTransferUnit isKindOf: TransferUnit) ifFalse: [ ^ InvalidArgument signal: 'root:unit: takes a TransferUnit' ].
	aTransferUnit isSealed ifFalse: [ ^ TransferStateError signal: 'the unit is dissolved: nothing to transfer' ].
	^ self basicNew setRoot: anObject unit: aTransferUnit
]

{ #category : #'instance creation' }
TransferResult class >> build: aBlock [
	"The transfer-result construction helper of spec §33.5 (R-33.5-01): create a fresh owned
	region, evaluate aBlock (an ordinary local block, invoked in the calling process, not a new
	logical process) with that region as the allocation domain — restored on every exit, normal
	return, exception or non-local return (OwnedRegion >> allocateDuring:, §4.12.2) — then, on
	normal completion, seal the region into a transfer unit (TransferUnit define:) and answer
	the descriptor whose root is the block's result. Every allocation made under the domain
	belongs to the unit, not only what the root reaches. Nothing is published or transferred
	here: the enclosing transfer-mode future or task publishes the result through its
	transfer-result contract (§4.18.3). A failing block leaves the region unsealed and its
	ordinary mutations in place; nothing is rolled back and nothing is transferred. Forbidden
	inside a transaction: OwnedRegion create signals TransactionEffectError first (M5)."
	| region root |
	region := OwnedRegion create.
	root := region allocateDuring: aBlock.
	^ self root: root unit: (TransferUnit define: region)
]

{ #category : #initialization }
TransferResult >> setRoot: anObject unit: aTransferUnit [
	root := anObject.
	unit := aTransferUnit
]

{ #category : #accessing }
TransferResult >> root [
	"The root object of the result, inside the unit."
	^ root
]

{ #category : #accessing }
TransferResult >> unit [
	"The TransferUnit the result lives in."
	^ unit
]

{ #category : #printing }
TransferResult >> printOn: aStream [
	aStream nextPutAll: 'a TransferResult('; print: unit; nextPut: $)
]
