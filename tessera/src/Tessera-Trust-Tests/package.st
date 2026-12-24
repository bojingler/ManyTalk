"The tests of Tessera-Trust: the trust records of TESSERA's reproducibility part, edition 17 (TS-ISSUER, TS-MCRED, TS-FLOOR and TS-STMT vectors, with their credential identities), and the seam's behaviour under the open suite TS-0 — signing and verifying, a refused signer, a floor that refuses a revoked credential or an earlier epoch, a statement verified into its verification record or refused for its signer, its floor or its role."
Package {
	#name : #'Tessera-Trust-Tests',
	#requires : [ #'Tessera-Trust', #'Kernel-Shared', #SUnit ]
}
