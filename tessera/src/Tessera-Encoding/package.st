"TESSERA's canonical encoding and its digests (ADR-T01 E): TCE-1, the subset of CBOR in which every value has exactly one encoding (TESSERA edition 16, R1), with the data types of the port's own edition for ManyTalk's values that edition 16 cannot express, first the float type of decision T12; the values of R2 as ManyTalk objects; the records of R6 to R8 that a retry, a lookup or the journal compares (keys, bindings, queries, results, rejections, receipts, completions, observations, outbox items, journal registrations); and the digest H (SHA-384) and the checksum C of R0. Everything here is pure: values in, bytes out, and back, with every non-canonical input refused."
Package {
	#name : #'Tessera-Encoding',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Numbers', #'Kernel-Collections', #'Kernel-Text' ]
}
