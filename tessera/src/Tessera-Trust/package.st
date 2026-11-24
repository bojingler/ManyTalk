"TESSERA's machine trust (§6.5) as a seam (ADR-T01 H): the records of edition 16, R9 — issuer and machine credentials, the floor, signed statements, signed objects [tbs, signature] with their contexts — as values over their bytes; the credential's identity H(tbs); the floor that refuses a credential below its epoch or revoked; the verification record that staging keeps (§1.2, rule 5); and the trust suite every caller signs and verifies through. The suite of the first milestones is the open stub TS-0, which checks structure and identities, signs nothing, and can be told to refuse a signer, so that every path on which a floor or a suite refuses runs before real keys exist; the real suite TS-1 replaces it in TM7 without changing its callers."
Package {
	#name : #'Tessera-Trust',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Tessera-Encoding' ]
}
