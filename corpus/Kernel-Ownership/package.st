"Explicit owned regions, allocation domains and registered footprints (spec §4.11–4.13): the
stage-1 slice of the ownership protocol. Shared storage and transfer units arrived with stage 2
(Kernel-Shared, Kernel-Transfer). Borrowing and allocation leases are stage 4's (spec §4.15–4.16,
§4.21–4.23; ADR-018 B, C): BorrowRequest and AllocationRequest describe what a structured
operation's one under: plan asks for — values that read no protected contents and grant nothing
—, and an accepted request becomes the child's BorrowLease or AllocationLease, holder-bound
handles that return explicitly or at the child's settlement; AllocationDelegationDepthExceeded
bounds redelegation. Slice M4.0 added them as skeletons whose primitives fail into their bodies,
with FootprintDescriptor >> release, RegionControl >> wholeRegionFootprint and OwnedRegion >>
grants, until WS-A6 and WS-A8. Since WS-A8 an AllocationLease selects its fresh storage
(allocateDuring:): the program's allocations there belong to the destination region and only the
holder reaches them until the lease returns."
Package { #name : #'Kernel-Ownership', #requires : [ #'Kernel-Processes' ] }
