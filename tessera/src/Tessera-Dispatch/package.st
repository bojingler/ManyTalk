"The dispatch of a home's outbox items in Phase 0's NonProduction mode (TESSERA §6.4.1 L1594–L1626, §6.4.2 L1628–L1638, §6.4.5 L1776–L1789; TM6's slices 6g and 6h): the test journal, which durably registers a key's complete association, authorizes each outbound attempt and keeps the reconciliation, and the test recipient, whose createIfAbsent creates one order for an effect ID; both kept outside image rollback, both with the faults §6.4.5 requires — unavailability, a lost reply, an ambiguous reply — and the recipient with a non-idempotent mode and the seeded defect of §7.6 L2658."
Package {
	#name : #'Tessera-Dispatch',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Tessera-Encoding' ]
}
