"AllocationRequest and AllocationLease (spec §4.21–4.22; ADR-018 B.1, C): the request values a
structured operation's under: plan carries — descriptors, never controls, equal by their fields,
crossing into a child as values because creating one grants nothing (§4.21.2) — and what the image
observes of leases before the structured operations of WS-F3's round 2 hand them to children: a
lease is made by an acceptance only, and only a RegionControl or a live lease of its holder
selects an allocation domain. The runtime side — acceptance, fresh storage and its exclusion,
store validation and the primitive fills, runtime objects in the home region, consolidation,
quotas and exhaustion, temporary footprints — runs over the kernel image in mt-interp's
tests/allocation_leases.rs (WS-A8), which grants leases through the interpreter's acceptance API;
the corpus scenarios of the Conformance-Allocation rows arrive with fork:under: (WS-F3.6, WS-D4)."
Class {
	#name : #AllocationLeaseTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
AllocationLeaseTest >> testRequestsKeepDescriptorsAndCompareByTheirFields [
	| region a b |
	region := OwnedRegion create.
	a := AllocationRequest into: region named: #growth.
	b := AllocationRequest into: region descriptor named: #growth.
	self assert: a isValue.
	self assert: a destination == region descriptor.
	self assert: a equals: b.
	self assert: a depth equals: 0.
	self assert: a quota isNil.
	self assert: a source isNil.
	self deny: a = (AllocationRequest into: region named: #other).
	self deny: a = (AllocationRequest into: region named: #growth redelegationDepth: 2).
	self assert: (a withQuota: 100) quota equals: 100.
	self deny: a = (a withQuota: 100).
	self assert: (a withQuota: 100) equals: (b withQuota: 100)
]

{ #category : #tests }
AllocationLeaseTest >> testRequestsGrantNothingAndCrossAsValues [
	"Creating a request reads no protected contents and grants nothing (§4.21.2): it crosses into
	an independent child as a value whose descriptor is read-only."
	| request |
	request := AllocationRequest into: OwnedRegion create named: #growth redelegationDepth: 3.
	self assert: [ request name ] future value equals: #growth.
	self assert: [ request depth ] future value equals: 3
]

{ #category : #tests }
AllocationLeaseTest >> testRedelegationRequestsTakeTheirSourcesDepthLessOne [
	"A fromLease: request names no destination — it inherits its source's — and leaves the depth
	to the acceptance: the source's remaining depth less one (§4.22.3)."
	| request |
	request := AllocationRequest fromLease: nil named: #inner.
	self assert: request depth isNil.
	self assert: request destination isNil.
	self assert: (AllocationRequest fromLease: nil named: #inner redelegationDepth: 1) depth equals: 1
]

{ #category : #tests }
AllocationLeaseTest >> testLeasesAreMadeByAnAcceptanceOnly [
	self should: [ AllocationLease new ] raise: Error.
	self assert: (AllocationDelegationDepthExceeded inheritsFrom: Error)
]

{ #category : #tests }
AllocationLeaseTest >> testOnlyAControlOrALeaseSelectsAnAllocationDomain [
	self should: [ AllocationDomain select: (Array new: 1) during: [ 3 ] ] raise: OwnershipError.
	self assert: AllocationDomain current isNil
]
