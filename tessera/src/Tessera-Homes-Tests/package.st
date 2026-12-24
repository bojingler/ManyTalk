"The tests of Tessera-Homes: one home in one image over a one-replica log, its sessions issued by the Phase 0 identity authority. A request commits once and its retry answers the same receipt; another binding under the key is a conflict; an application failure is recorded and stays rejected; an unrecorded session needs a statement of its issuance, a recorded one does not, and another caller is refused; an effect, a passed bound and what cannot be persisted are handled as §1.3 and §1.4 say; status lookups and strict queries are logged observations, a mutating query is refused; results are values or live references; a home rebuilt from its log has the same state. The fixtures are a shop, the root, and its items."
Package {
	#name : #'Tessera-Homes-Tests',
	#requires : [ #'Tessera-Homes', #'Tessera-Authority', #'Tessera-Trust-Tests', #SUnit ]
}
