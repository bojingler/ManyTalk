"I am signalled when the identity authority refuses a request (TESSERA §6.4.1): a home it never issued, an incarnation that is not the home's current one, a session it never issued or that another caller asks to close. Nothing is recorded for a request that raised me."
Class {
	#name : #TesseraAuthorityRefused,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraAuthorityRefused, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Authority'
}
