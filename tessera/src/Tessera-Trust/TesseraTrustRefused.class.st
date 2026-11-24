"I am signalled when trust is refused (TESSERA §6.5): a signature that does not verify under the suite, a credential the floor refuses, a signer without the role a statement needs, a signed object that is not well formed. My message names what was refused. Nothing is staged, admitted or installed on a statement that raised me."
Class {
	#name : #TesseraTrustRefused,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraTrustRefused, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Trust'
}
