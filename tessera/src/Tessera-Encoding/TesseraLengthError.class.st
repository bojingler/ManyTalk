"I am signalled when the values that are being made into structures must take more bytes than their bound allows (TesseraByteBudget), before they are encoded. A home answers LimitExceeded with the name of the bound: resultBytes, effectBytes or transitionBytes (§1.3; TesseraHome bounding:during:)."
Class {
	#name : #TesseraLengthError,
	#superclass : #TesseraEncodingError,
	#escapeSchema : { #tag : #TesseraLengthError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Encoding'
}
