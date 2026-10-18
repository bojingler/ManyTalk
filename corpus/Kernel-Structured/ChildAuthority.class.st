"I am what a structured child — a fork of a TaskScope, or one invocation of a parallel
collection or reduction — holds of the authority its plan granted it (ADR-018 E.1, F.1): the
BorrowLeases of its borrow requests in request order and the AllocationLeases of its
allocation requests with their names. A fork block or a callback that takes one more argument
receives me.

	scope fork: [ :authority | (authority allocationNamed: #growth) allocateDuring: [ ... ] ]
		under: (AllocationRequest into: region named: #growth)

allocationNamed: answers the AllocationLease the plan named so (KeyNotFound otherwise),
allocations all of them, leases every lease — fresh Arrays in the child's home region. I am
runtime-protected (mt_core::layout::child_authority) and holder-bound: only the child I was made
for may use me (§7.5, OwnershipError), and no boundary passes me. The leases return when the
child settles, whatever happens (§4.16.2); a lease the child returns explicitly reads as
returned. A read-only footprint lent to every invocation of a collection is one grant the
operation holds (ADR-018 B.7): its invocations read under it but hold no lease of their own, so
it is not among mine; a sequential lending's grant is, for the invocation it was granted to."
Class {
	#name : #ChildAuthority,
	#superclass : #IdentityObject,
	#category : 'Kernel-Structured'
}

{ #category : #'instance creation' }
ChildAuthority class >> new [
	"Child authorities are created by the runtime when a structured child materialises."
	^ self shouldNotImplement
]

{ #category : #accessing }
ChildAuthority >> allocationNamed: aSymbol [
	"The AllocationLease the plan named aSymbol; KeyNotFound when none has that name."
	<primitive: #childAuthorityAt>
	^ self primitiveFailed
]

{ #category : #accessing }
ChildAuthority >> allocations [
	"The AllocationLeases of the plan's allocation requests, in request order."
	<primitive: #childAuthorityAt>
	^ self primitiveFailed
]

{ #category : #accessing }
ChildAuthority >> leases [
	"Every lease the child holds: its BorrowLeases, then its AllocationLeases."
	<primitive: #childAuthorityAt>
	^ self primitiveFailed
]
