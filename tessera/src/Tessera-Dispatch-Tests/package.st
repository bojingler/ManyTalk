"The tests of Tessera-Dispatch against TESSERA §6.4.1, §6.4.2 and §6.4.5: a registration idempotent for the same association and quarantined for another; at most one outstanding attempt for a recipient without idempotency; reconciliation as the operator's part; createIfAbsent creating one order and rejecting other data for its ID; the faults; and the counterexample of a recipient that marks seen before it creates."
Package {
	#name : #'Tessera-Dispatch-Tests',
	#requires : [ #'Tessera-Dispatch', #SUnit ]
}
