"I am what a structured child — a fork of a TaskScope, or one invocation of a parallel
collection or reduction — holds of the authority its plan granted it (ADR-018 E.1, F.1): the
BorrowLeases of its borrow requests in request order and the AllocationLeases of its
allocation requests with their names. A fork block or a callback that takes one more argument
receives me.

	scope fork: [ :authority | (authority allocationNamed: #growth) allocateDuring: [ ... ] ]
		under: (AllocationRequest into: region named: #growth)

allocationNamed: answers the AllocationLease the plan named so (KeyNotFound otherwise),
allocations all of them, leases every lease. I am runtime-protected
(mt_core::layout::child_authority) and holder-bound: only the child I was made for may use me
(§7.5, OwnershipError), and no boundary passes me. The leases return when the child settles,
whatever happens (§4.16.2). Not available before ADR-018's round 2 (WS-F3.6, over WS-A6 and
WS-A8)."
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
	^ self error: 'ChildAuthority allocationNamed: is not available yet (primitive #childAuthorityAt, ADR-018 E.1)'
]

{ #category : #accessing }
ChildAuthority >> allocations [
	"The AllocationLeases of the plan's allocation requests, in request order."
	<primitive: #childAuthorityAt>
	^ self error: 'ChildAuthority allocations is not available yet (primitive #childAuthorityAt, ADR-018 E.1)'
]

{ #category : #accessing }
ChildAuthority >> leases [
	"Every lease the child holds: its BorrowLeases, then its AllocationLeases."
	<primitive: #childAuthorityAt>
	^ self error: 'ChildAuthority leases is not available yet (primitive #childAuthorityAt, ADR-018 E.1)'
]
