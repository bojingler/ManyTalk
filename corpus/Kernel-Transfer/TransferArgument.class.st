"I hand a unit to an actor, in a message (spec §15.11): one sealed unit and its root. Whoever owns the unit makes me
and sends me. When the message is accepted, the unit becomes the actor's, in the same step; if it is refused, nothing has
changed.

	region := OwnedRegion create.
	catalog := region allocateDuring: [ OrderedCollection with: 'ink' with: 'pen' ].
	unit := TransferUnit define: region.
	inventory send: #adopt: with: (TransferArgument root: catalog unit: unit)

and in the actor:

	adopt: argument
		catalog := argument root.
		argument region unit unseal

root, unit and region answer the owner of the unit alone: the sender before the message is accepted, and every turn of the actor
after it, as long as the actor owns the unit. I can also lie in a value or in a read-only Array that is sent, and the message may
refer into the unit elsewhere. One message can take several units along, each with an argument of its own, and these may refer to each
other. So may those of one Actor class >> createWith:arguments:.

I go once. state is #prepared, and #accepted once a message has taken me along, for everybody who holds me. A message with an accepted
one is refused with TransferStateError, and so is one whose unit has been dissolved, one that names a unit twice, and one to the actor that
owns the unit already. It is OwnershipError if the sender doesn't own the unit, BorrowConflict while something of it is lent, and
BoundaryViolation if a member of the unit may not go along (see TransferUnit). Whatever refuses a message, I am still prepared, and can
be sent again. I cross no other boundary.

I am runtime-protected (tag RUNTIME; mt_core::layout::transfer_argument). The transfer of a result is another matter, with an
endpoint that is claimed: TransferResult and TransferReceiver."
Class {
	#name : #TransferArgument,
	#superclass : #IdentityObject,
	#category : 'Kernel-Transfer'
}

{ #category : #'instance creation' }
TransferArgument class >> new [
	"Arguments are made with root:unit:."
	^ self shouldNotImplement
]

{ #category : #'instance creation' }
TransferArgument class >> root: anObject unit: aTransferUnit [
	"An argument for aTransferUnit, a sealed unit that the sender owns, with anObject as its root: storage in the unit, or a
	value. Changes nothing for the unit's owner, who can still write into it and dissolve it. InvalidArgument for what is no
	TransferUnit, OwnershipError for a unit in a region of somebody else's, whether it is sealed or not, TransferStateError for
	one that the sender has dissolved, and BoundaryViolation for a root outside the unit."
	<primitive: #transferArgumentCreate>
	^ InvalidArgument signal: 'root:unit: takes a TransferUnit'
]

{ #category : #accessing }
TransferArgument >> root [
	"The root, for the owner of the unit."
	^ self privatePart: 0
]

{ #category : #accessing }
TransferArgument >> unit [
	"The TransferUnit, for its owner. Whoever has received it dissolves it with unseal, or hands it on with another argument."
	^ self privatePart: 1
]

{ #category : #accessing }
TransferArgument >> region [
	"The region of the unit, for its owner (§4.17.5). It doesn't depend on what the root is."
	^ self privatePart: 2
]

{ #category : #accessing }
TransferArgument >> state [
	"#prepared, or #accepted once a message has taken me along, for everybody who holds me."
	^ self isAccepted ifTrue: [ #accepted ] ifFalse: [ #prepared ]
]

{ #category : #testing }
TransferArgument >> isAccepted [
	<primitive: #transferArgumentIsAccepted>
	^ self primitiveFailed
]

{ #category : #private }
TransferArgument >> privatePart: anInteger [
	"The root, the unit or the region: 0, 1 or 2."
	<primitive: #transferArgumentPart>
	^ OwnershipError signal: 'only who owns the unit gets what its argument holds'
]

{ #category : #printing }
TransferArgument >> printOn: aStream [
	aStream nextPutAll: 'a TransferArgument'
]
