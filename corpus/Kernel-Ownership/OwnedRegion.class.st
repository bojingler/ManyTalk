"I am an explicitly created owned region (spec §4.12): a unit of owned storage with one ownership
domain, created by OwnedRegion create in the invoking process's domain (or the actor's domain
inside a turn). Creation establishes my descriptor and my owner-bound RegionControl together,
as one acceptance (§4.12.1); it is forbidden inside a transaction.

allocateDuring: selects me as the dynamic default allocation domain of the current process for
the duration of the block (§4.12.2); the binding is restored on every exit by AllocationDomain,
whose comment tells what is refused while I am sealed or lent as a whole and once I am handed over,
and what is never mine: blocks, their variables and exceptions.
registerSubregionContaining:, registerRangeOf:from:length: and registerDisjointRanges: are
the structural registrations of §4.13, delegated to my control capability, which checks that the
caller holds the authority; registeredFootprints lists the registrations currently established
(owner only). isSealed reports whether a transfer unit has sealed me (§4.17).

My control follows my ownership (§4.17.5). When I am handed over, every operation through me signals
OwnershipError, and the new owner gets an instance of its own: OwnedRegion containing: anObject for an
object that lies in me, or from what the transfer came by (TransferReceiver >> region, Array >> regionAt:).
unit answers the unit that seals me, so the new owner can dissolve it or hand it on."
Class {
	#name : #OwnedRegion,
	#superclass : #IdentityObject,
	#instVars : [ 'descriptor', 'control' ],
	#category : 'Kernel-Ownership'
}

{ #category : #'instance creation' }
OwnedRegion class >> create [
	"Create a fresh, empty region owned by the invoking process (or actor), with its
	owner-bound control capability. TransactionEffectError inside a transaction;
	ResourceExhausted when no region can be established."
	<primitive: #regionCreate>
	^ ResourceExhausted signal: 'cannot create an owned region'
]

{ #category : #'instance creation' }
OwnedRegion class >> containing: anObject [
	"The region that anObject lies in, whatever registered subregion holds it, for the process or the
	actor that owns the region (§4.17.5). That region has been created with create, here or by an earlier
	owner. OwnershipError for everybody else, children and borrowers included, and for an object in no such
	region: a value, or an ordinary object that no region was selected for. It reads nothing of anObject,
	so it answers while anObject is lent. Another instance each time; those of one region have the same
	descriptor."
	<primitive: #ownedRegionContaining>
	^ OwnershipError signal: 'the object lies in no region that was created with OwnedRegion create and belongs to the sender'
]

{ #category : #'instance creation' }
OwnedRegion class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
OwnedRegion >> descriptor [
	^ descriptor
]

{ #category : #accessing }
OwnedRegion >> control [
	"The owner-bound RegionControl. Possessing it grants nothing to a non-owner (§4.11.2)."
	^ control
]

{ #category : #accessing }
OwnedRegion >> unit [
	"The TransferUnit that seals me, or nil, for my owner (§4.17.5). Whoever has received me dissolves the unit
	with it, or hands it on."
	^ control unit
]

{ #category : #allocating }
OwnedRegion >> allocateDuring: aBlock [
	"Evaluate aBlock with the receiver as the current process's default allocation domain;
	restore the previous domain on every exit (§4.12.2)."
	^ AllocationDomain select: control during: aBlock
]

{ #category : #registering }
OwnedRegion >> registerSubregionContaining: members [
	"Move the listed objects, allocated in me by their owner or by structured children whose leases
	have returned, into a fresh child subregion; answer its FootprintDescriptor (§4.13.2)."
	^ control registerSubregionContaining: members
]

{ #category : #registering }
OwnedRegion >> registerRangeOf: indexedObject from: first length: count [
	"Register the logical slots first to first + count - 1 of indexedObject, a member of the
	receiver, as a range footprint (§4.13.3)."
	^ control registerRangeOf: indexedObject from: first length: count
]

{ #category : #registering }
OwnedRegion >> registerDisjointRanges: specifications [
	"Register every range in specifications (an Array of Arrays {object. first. count}) or
	none (§4.13.3); answer an Array of FootprintDescriptors."
	^ control registerDisjointRanges: specifications
]

{ #category : #registering }
OwnedRegion >> unregister: aFootprintDescriptor [
	^ control unregister: aFootprintDescriptor
]

{ #category : #registering }
OwnedRegion >> registeredFootprints [
	"The valid registered footprints of the receiver, in registration order (§4.13.1); an
	owner-only observation that grants nothing."
	^ control registeredFootprints
]

{ #category : #testing }
OwnedRegion >> isSealed [
	^ descriptor isSealed
]

{ #category : #printing }
OwnedRegion >> printOn: aStream [
	aStream nextPutAll: 'an OwnedRegion('; print: descriptor regionId; nextPut: $)
]

{ #category : #inspecting }
OwnedRegion >> grants [
	"The ordinary grants the owner currently lends from the region, as read-only records {
	mode. footprintKind. holderPid. state } — #exclusive or #readOnly; #subregion, #range,
	#union or #region; the holder's pid; #active or #returning — for its owner only
	(OwnershipError). What a holder lends on from its lease is not listed. An ordinary inspection
	(spec §4.16.7): it reports the ordinary authority state without claiming that an access is
	available now (ADR-018 K)."
	<primitive: #regionGrants>
	^ OwnershipError signal: 'only the owner of a region inspects its grants'
]
