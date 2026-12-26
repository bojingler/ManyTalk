"I am signalled when a value would pass one of the two bounds of the canonical encoding (TESSERA edition 18, R1): arrays and maps nested deeper than TesseraTce nestingBound, an array that holds itself among them, or an Integer whose bignum is longer than TesseraTce bignumBytes; and when a value nests so deep that a record that will hold it would pass the bound (TesseraTce encode:under:; TESSERA §1.3). A binding that signals me is malformed, as whatever does not decode is. A turn's result, an object it would write or an instruction that signals me ends the attempt NotAdmitted(LimitExceeded(nesting)), and a query Unavailable, nothing recorded (§1.3; TesseraHome bounding:during:)."
Class {
	#name : #TesseraEncodingBoundError,
	#superclass : #TesseraEncodingError,
	#escapeSchema : { #tag : #TesseraEncodingBoundError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Encoding'
}
