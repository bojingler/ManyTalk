"I am signalled when a home's allocation block cannot supply an OID (TESSERA §1.1.1, §2.5): the attempt that allocates is not admitted, NotAdmitted(…, AllocationExhausted), nothing is recorded, and the home asks the authority for more serials; work that allocates nothing goes on."
Class {
	#name : #TesseraAllocationExhausted,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraAllocationExhausted, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Objects'
}
