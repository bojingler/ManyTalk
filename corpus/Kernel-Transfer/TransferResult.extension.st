Extension { #name : #TransferResult }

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
