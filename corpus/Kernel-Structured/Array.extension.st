Extension { #name : #Array }

{ #category : #'*Kernel-Structured' }
Array >> regionAt: index [
	"The region of the unit that parallelCollectTransfer: handed over at index, if I am its answer: for the
	process or the actor that received it, as long as it owns the unit (§11.9.3). It doesn't depend on what
	I hold at index, so it serves an element that is a value as well, and a later at:put: changes nothing.

		parts := files parallelCollectTransfer: [ :each | TransferResult build: [ self parse: each ] ].
		(parts regionAt: 1) unit unseal

	OwnershipError once the unit has been handed on, for everybody else, and for any other Array: a copy of
	me knows no regions."
	^ (self privateRegionAt: index) ifNil: [ SubscriptOutOfBounds signalFor: index ]
]

{ #category : #'*Kernel-Structured' }
Array >> privateRegionAt: index [
	"regionAt: index, or nil where I have no such index."
	<primitive: #arrayRegionAt>
	^ OwnershipError signal: 'only who received the units of a parallelCollectTransfer: and owns them still gets their regions, from its answer itself'
]
