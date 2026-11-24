"I am signalled when a value has no canonical encoding (TESSERA edition 16, R1, and the port's edition) or when bytes are not the canonical encoding of any value: the decoder refuses them, as R1 requires, instead of guessing. My message names what was refused. A request whose key or binding does not decode is malformed and creates no request record (TESSERA §1.4); my escape schema carries the message across a transaction's boundary."
Class {
	#name : #TesseraEncodingError,
	#superclass : #Error,
	#escapeSchema : { #tag : #TesseraEncodingError, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Encoding'
}
