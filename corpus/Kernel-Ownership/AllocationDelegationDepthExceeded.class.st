"I am signalled when an allocation lease is redelegated deeper than its remaining depth allows
(spec §4.22.12.4; ADR-018 C.1): an AllocationRequest fromLease: whose requested depth does not fit
the source lease's remaining depth, or a redelegation from a lease whose depth is spent. Signalled
before anything of the operation is accepted (F-34.3-158, E-33.6-13)."
Class {
	#name : #AllocationDelegationDepthExceeded,
	#superclass : #Error,
	#category : 'Kernel-Ownership'
}
